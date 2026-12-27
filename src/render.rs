//! Background page rendering (ADR-013, Mistral item 3).
//!
//! Page rendering runs on a worker thread so a cache-miss render no
//! longer blocks the frame. The worker opens its OWN `Document` from
//! the same file path — Poppler/GObject objects are never shared
//! across threads (thread-affinity); the main thread keeps its own
//! `Document` for text/search/selection/outline, which stay fast and
//! synchronous. Only raw RGBA pixel buffers cross the channel — never
//! textures (GPU resources, main thread only) and never Poppler
//! objects.
//!
//! Protocol: the main thread sends `RenderRequest`s (doc id, page,
//! scale, epoch); the worker renders with its own Document and sends
//! back `RenderResult`s. Each request carries the epoch at request
//! time; the main thread drops results whose epoch no longer matches
//! (zoom changed / jumped since the request was issued). If the worker
//! dies or its Document fails to open, the main thread falls back to
//! the old synchronous render path — the viewer never hangs or
//! crashes because of the worker.

use crate::pdf::Document;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

/// Maximum page textures held in the LRU (was 8).
///
/// Cache key for a render scale (ADR-088). Was `scale * 32` rounded:
/// two zooms within 1/64 shared a texture rendered at the other's
/// scale, so the page drew at up to ~1% off its texel grid and the
/// LINEAR sampling blurred it, most visibly at fit-width (an arbitrary
/// zoom). 1/1024 keeps the reuse error near a pixel on a 2000 px page
/// while still merging the sub-pixel jitter of a live window resize.
pub fn scale_key(scale: f64) -> u32 {
    (scale * 1024.0).round() as u32
}

/// Memory math (ADR-013): a full-page RGBA buffer at 200 DPI is ~15 MB
/// (1654x2341 px); at a typical fit-width zoom (~160%, ppp 1.0) it is
/// ~5 MB (952x1347 px), so 24 entries is ~120 MB typical and covers
/// the visible window plus the ~2-page pre-render margin in both
/// directions with generous scroll-back. But a fixed COUNT is the
/// wrong budget (GLM H1/F2): at 400% zoom each texture is ~32 MB
/// (24 entries ≈ 770 MB) and at DPR 2 ~128 MB (24 ≈ 2.9 GiB) —
/// aimed at the wrong machine for an 8 GB laptop with integrated
/// graphics. `capacity_for` therefore shrinks the effective capacity
/// as entries grow, under `TEXTURE_BUDGET`; 24 remains the ceiling
/// at ordinary zooms, where behaviour is unchanged.
pub const MAX_RENDER_CACHE: usize = 24;

/// Total texture budget across tabs (GLM F2): 384 MiB. Half is
/// allotted to page textures in `capacity_for` (the rest covers
/// thumbnails, in-flight worker buffers and a second tab).
pub const TEXTURE_BUDGET: usize = 384 * 1024 * 1024;

/// Effective LRU capacity for entries of `entry_bytes` (w*h*4):
/// half the texture budget divided by the entry size, floored at 8
/// (the visible window + pre-render margin — never thrash the pages
/// on screen) and capped at `MAX_RENDER_CACHE`. At fit-width
/// (~5 MB) this stays 24; at 400% (~32 MB) the raw fit is 6 and the
/// floor holds it at 8; at DPR 2 (~128 MB) likewise 8 — bounded,
/// instead of 24 entries approaching 2.9 GiB. Pure, unit-tested.
pub fn capacity_for(entry_bytes: usize) -> usize {
    // ADR-087: above 64 MiB an entry (a whole page at ~800%) gets a
    // floor of 2, not 8: 8 such pages would be ~1 GiB of textures.
    let floor = if entry_bytes > 64 * 1024 * 1024 { 2 } else { 8 };
    let fit = TEXTURE_BUDGET / 2 / entry_bytes.max(1);
    fit.max(floor).min(MAX_RENDER_CACHE)
}

/// Thumbnail LRU capacity per tab (GLM F2): roughly
/// (visible rail rows + 10) * 3. The old insert-only HashMap kept
/// every thumbnail of a 1,000-page document resident (~120+ MiB)
/// plus a stranded set per rail-width bucket crossed while resizing.
pub const THUMB_CACHE_CAPACITY: usize = 90;

/// Next per-tab document id (unique across tabs, so a result can never
/// be applied to the wrong tab).
static NEXT_DOC_ID: AtomicU64 = AtomicU64::new(1);

pub fn next_doc_id() -> u64 {
    NEXT_DOC_ID.fetch_add(1, Ordering::Relaxed)
}

/// One render request: which document, which page, at which scale.
/// `epoch` is the tab's generation at request time (see
/// `RenderWorker::bump_epoch`). `rotation` is quarter-turns clockwise
/// (ADR-016): a rotated page renders different pixels, so it is part
/// of the request — a rotation change bumps the epoch, and the cache
/// key carries it too. `dark` (ADR-026) is the same: a dark-mode page
/// is the luminance-inverted pixels, so it is part of the request and
/// the cache key, and a mode toggle bumps the epoch (stale light
/// results are dropped, never uploaded into a dark view).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RenderRequest {
    pub doc_id: u64,
    pub page: usize,
    pub scale: f64,
    pub scale_key: u32,
    pub epoch: u64,
    pub rotation: u8,
    pub dark: bool,
    /// Thumbnail render (F15/M11): routed to the thumb cache on
    /// arrival, exempt from epoch staleness (its cache key —
    /// page/rotation/width/dark — fully describes the pixels, so a
    /// jump or zoom does not invalidate it).
    pub thumb: bool,
    /// ADR-115 priority: 0 = visible page, 1 = prefetch margin,
    /// 2 = thumbnail. Visible renders outrank prefetch in
    /// `prepare_batch` (was: most-recent wins, which favoured
    /// the furthest prefetch page during a fling).
    pub priority: u8,
}

/// One render result from the worker thread.
pub enum RenderResult {
    /// Pixels for a page. Only the main thread turns these into a
    /// texture (egui textures are GPU resources).
    Ready {
        doc_id: u64,
        page: usize,
        scale_key: u32,
        epoch: u64,
        rotation: u8,
        dark: bool,
        thumb: bool,
        /// Converted on the worker (ADR-115): the RGBA ->
        /// ColorImage copy (~5 ms for a 7 MB page) used to run
        /// on the UI thread in the drain and dominated ui_ms.
        image: egui::ColorImage,
        width: usize,
        height: usize,
    },
    /// This page failed to render on the worker. The main thread falls
    /// back to a synchronous render for it (once per epoch — the key
    /// is remembered so a failing page is not re-requested every
    /// frame).
    Failed {
        doc_id: u64,
        page: usize,
        scale_key: u32,
        epoch: u64,
        rotation: u8,
        dark: bool,
        thumb: bool,
        message: String,
    },
    /// This request was dropped by the worker WITHOUT rendering (see
    /// `prepare_batch`): the queue held newer requests for the
    /// current viewport, so this one was superseded. The main thread
    /// removes it from the in-flight set — if the page is still
    /// visible it is re-requested next frame, so nothing gets stuck.
    Skipped {
        doc_id: u64,
        page: usize,
        scale_key: u32,
        epoch: u64,
        rotation: u8,
        dark: bool,
        thumb: bool,
    },
    /// The worker could not open its own Document (file moved/deleted,
    /// corrupt) — it is exiting; the main thread falls back to
    /// synchronous rendering for everything.
    WorkerError { message: String },
}

/// A result is fresh only when it is for this tab's document AND the
/// epoch it was requested under is still current. Anything else is
/// stale and must be dropped, never uploaded. Pure, unit-tested.
pub fn result_is_fresh(result_doc: u64, result_epoch: u64, want_doc: u64, want_epoch: u64) -> bool {
    result_doc == want_doc && result_epoch == want_epoch
}

/// Collapse a batch of queued requests to one render per page: the
/// LAST request for each page wins (later requests supersede earlier
/// ones — a zoom animation queues the same page at several transient
/// scales, and only the newest scale is worth rendering; fast
/// scrolling queues the same page many times, and one render covers
/// it). Pure, unit-tested.
pub fn dedup_requests(reqs: Vec<RenderRequest>) -> Vec<RenderRequest> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for r in reqs.into_iter().rev() {
        if seen.insert((r.page, r.thumb)) {
            out.push(r);
        }
    }
    out.reverse();
    out
}

/// Most requests the worker renders in one batch. The worker renders
/// ~1 page per 50–100 ms while frames issue ~5 requests each (visible
/// pages + pre-render margin), so after a long jump or a fast scroll
/// the queue holds dozens of pages the viewport already slid past. A
/// long jump's landing page would then wait behind all of them (the
/// v5 self-test caught exactly this: page 172's texture had not
/// landed after 120 frames). Capping the batch to the most recent
/// requests keeps the worker on the current viewport: older queued
/// requests are reported back as `Skipped` so the main thread drops
/// them from the in-flight set (a still-visible page is re-requested
/// next frame). 2 (GLM F2, was 8): queued Ready buffers are full
/// page pixels — 8 of them at 400%/DPR 2 is hundreds of MiB in
/// flight — and a smaller batch only ever drops pages that get
/// re-requested, never pages that get stuck. The worker also drops
/// queued requests whose epoch has been bumped past (zoom/jump)
/// instead of rendering pixels the main thread would discard.
pub const MAX_RENDER_BATCH: usize = 2;

/// Prepare one render batch from everything queued: collapse to one
/// render per page (`dedup_requests`), then keep only
/// `MAX_RENDER_BATCH` requests. Page renders outrank thumbnails
/// (ADR-111): at first open the rail queues its visible thumbs
/// before the canvas queues its pages, and the old most-recent
/// rule could spend the whole batch on thumbs while the page the
/// user is staring at waited — on a power-saving CPU that queue
/// is seconds. Within each class the most recent requests win
/// (they describe the current viewport). Returns (to render,
/// skipped). Pure, unit-tested.
pub fn prepare_batch(reqs: Vec<RenderRequest>) -> (Vec<RenderRequest>, Vec<RenderRequest>) {
    let deduped = dedup_requests(reqs);
    if deduped.len() <= MAX_RENDER_BATCH {
        return (deduped, Vec::new());
    }
    // Rank: pages before thumbs; later requests before earlier
    // ones within a class. Keep the best MAX_RENDER_BATCH, in
    // their original request order.
    let mut ranked: Vec<usize> = (0..deduped.len()).collect();
    ranked.sort_by_key(|&i| (deduped[i].priority, std::cmp::Reverse(i)));
    let keep: std::collections::HashSet<usize> =
        ranked.into_iter().take(MAX_RENDER_BATCH).collect();
    let mut kept = Vec::new();
    let mut skipped = Vec::new();
    for (i, req) in deduped.into_iter().enumerate() {
        if keep.contains(&i) {
            kept.push(req);
        } else {
            skipped.push(req);
        }
    }
    (kept, skipped)
}

/// Per-tab render bookkeeping (pure, unit-tested): the current epoch,
/// which (page, scale, rotation, dark) renders are in flight, and which pages failed
/// on the worker (sync fallback until the next epoch bump).
#[derive(Default)]
struct EpochTracker {
    epoch: u64,
    inflight: HashSet<(usize, u32, u8, bool, bool)>,
    failed: HashSet<(usize, u32, u8, bool, bool)>,
}

impl EpochTracker {
    fn epoch(&self) -> u64 {
        self.epoch
    }

    /// New generation: in-flight renders are stale (their results
    /// will be dropped on arrival) and failed keys are retried.
    fn bump(&mut self) {
        self.epoch += 1;
        self.inflight.clear();
        self.failed.clear();
    }

    /// Record a new request. `false` when the same (page, scale,
    /// rotation, dark) is already in flight — the caller must not send it again.
    fn note_requested(&mut self, key: (usize, u32, u8, bool, bool)) -> bool {
        self.inflight.insert(key)
    }

    fn resolve(&mut self, key: (usize, u32, u8, bool, bool)) {
        self.inflight.remove(&key);
    }

    fn fail(&mut self, key: (usize, u32, u8, bool, bool)) {
        self.inflight.remove(&key);
        self.failed.insert(key);
    }

    fn is_failed(&self, key: (usize, u32, u8, bool, bool)) -> bool {
        self.failed.contains(&key)
    }

    fn inflight_count(&self) -> usize {
        self.inflight.len()
    }

    fn page_inflight_count(&self) -> usize {
        self.inflight.iter().filter(|k| !k.4).count()
    }
}

/// Outcome of asking the worker for a render.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestOutcome {
    /// Sent to the worker (a new request).
    Sent,
    /// The same (page, scale) is already in flight — nothing sent.
    AlreadyInflight,
    /// The worker is dead — the caller must render synchronously.
    Dead,
}

/// The render worker handle (main thread side). One per tab: the
/// worker thread owns its own `Document` for that tab's file and
/// nothing else. Dropping the handle closes the request channel and
/// joins the thread, so no thread outlives its tab.
pub struct RenderWorker {
    tx: Option<Sender<RenderRequest>>,
    rx: Receiver<RenderResult>,
    handle: Option<std::thread::JoinHandle<()>>,
    tracker: EpochTracker,
    dead: bool,
    doc_id: u64,
    /// Current epoch, shared with the worker thread so it can drop
    /// queued stale-epoch requests without rendering them (F2).
    shared_epoch: Arc<AtomicU64>,
}

impl RenderWorker {
    /// Spawn the worker thread for `path`. The thread opens its own
    /// `Document` — with `password` when the tab was opened with one
    /// (ADR-016: a protected document's worker must open with the same
    /// password, or it would fail every render and fall back to sync).
    /// If that fails it reports `WorkerError` and exits, and this
    /// handle is (or becomes) dead — the caller falls back to
    /// synchronous rendering.
    pub fn spawn(path: PathBuf, doc_id: u64, password: Option<String>) -> RenderWorker {
        let (req_tx, req_rx) = mpsc::channel::<RenderRequest>();
        let (res_tx, res_rx) = mpsc::channel::<RenderResult>();
        let shared_epoch = Arc::new(AtomicU64::new(0));
        let worker_epoch = Arc::clone(&shared_epoch);
        let handle = std::thread::Builder::new()
            .name(format!("pdf-render-{doc_id}"))
            .spawn(move || worker_main(path, password, req_rx, res_tx, worker_epoch));
        match handle {
            Ok(h) => RenderWorker {
                tx: Some(req_tx),
                rx: res_rx,
                handle: Some(h),
                tracker: EpochTracker::default(),
                dead: false,
                doc_id,
                shared_epoch,
            },
            Err(e) => {
                // Thread spawn failed: a worker that is already dead,
                // so the caller falls back to synchronous rendering.
                // (res_tx was moved into the failed spawn closure and
                // dropped with it, so the results channel reads as
                // disconnected.)
                eprintln!("[render] worker thread spawn failed: {e}");
                RenderWorker {
                    tx: None,
                    rx: res_rx,
                    handle: None,
                    tracker: EpochTracker::default(),
                    dead: true,
                    doc_id,
                    shared_epoch,
                }
            }
        }
    }

    /// A worker handle with no thread (ADR-100): Markdown and
    /// plain-text tabs render through egui, never Poppler, so
    /// they hold a dead handle instead of spawning a thread that
    /// would fail to open the file as a PDF. Every request reads
    /// as `Dead`; draining yields nothing.
    pub fn disabled(doc_id: u64) -> RenderWorker {
        let (_req_tx, _req_rx) = mpsc::channel::<RenderRequest>();
        let (_res_tx, res_rx) = mpsc::channel::<RenderResult>();
        RenderWorker {
            tx: None,
            rx: res_rx,
            handle: None,
            tracker: EpochTracker::default(),
            dead: true,
            doc_id,
            shared_epoch: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn doc_id(&self) -> u64 {
        self.doc_id
    }

    pub fn epoch(&self) -> u64 {
        self.tracker.epoch()
    }

    pub fn is_dead(&self) -> bool {
        self.dead
    }

    pub fn inflight_count(&self) -> usize {
        self.tracker.inflight_count()
    }

    /// Page (non-thumbnail) renders in flight — the thumbnail
    /// rail defers to these at open (ADR-111).
    pub fn page_inflight_count(&self) -> usize {
        self.tracker.page_inflight_count()
    }

    /// Bump the epoch (zoom changed / jumped): in-flight renders go
    /// stale and failed keys are retried.
    pub fn bump_epoch(&mut self) {
        self.tracker.bump();
        self.shared_epoch
            .store(self.tracker.epoch(), Ordering::Relaxed);
    }

    /// Ask for a render, unless the same (page, scale, rotation,
    /// dark) is already in flight or the worker is dead. A failed send marks
    /// the worker dead (its thread is gone).
    #[allow(clippy::too_many_arguments)]
    pub fn request(
        &mut self,
        page: usize,
        scale: f64,
        scale_key: u32,
        rotation: u8,
        dark: bool,
        thumb: bool,
        priority: u8,
    ) -> RequestOutcome {
        if self.dead {
            return RequestOutcome::Dead;
        }
        let key = (page, scale_key, rotation, dark, thumb);
        if !self.tracker.note_requested(key) {
            return RequestOutcome::AlreadyInflight;
        }
        let req = RenderRequest {
            doc_id: self.doc_id,
            page,
            scale,
            scale_key,
            epoch: self.tracker.epoch(),
            rotation,
            dark,
            thumb,
            priority,
        };
        match self.tx.as_ref().map(|tx| tx.send(req)) {
            Some(Ok(())) => RequestOutcome::Sent,
            _ => {
                self.tracker.resolve(key);
                self.mark_dead();
                RequestOutcome::Dead
            }
        }
    }

    /// Drain all finished results. A disconnected channel means the
    /// worker thread is gone: the worker is dead and anything still
    /// in flight will never resolve.
    pub fn drain_results(&mut self) -> Vec<RenderResult> {
        let mut out = Vec::new();
        loop {
            match self.rx.try_recv() {
                Ok(r) => out.push(r),
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.mark_dead();
                    break;
                }
            }
        }
        out
    }

    /// Mark one (page, scale, rotation, dark) resolved (its result arrived).
    pub fn mark_resolved(
        &mut self,
        page: usize,
        scale_key: u32,
        rotation: u8,
        dark: bool,
        thumb: bool,
    ) {
        self.tracker
            .resolve((page, scale_key, rotation, dark, thumb));
    }

    /// Mark one (page, scale, rotation, dark) failed on the worker: it will
    /// be rendered synchronously instead, until the next epoch bump.
    pub fn mark_failed(
        &mut self,
        page: usize,
        scale_key: u32,
        rotation: u8,
        dark: bool,
        thumb: bool,
    ) {
        self.tracker.fail((page, scale_key, rotation, dark, thumb));
    }

    /// True when this (page, scale, rotation, dark) failed on the worker and
    /// has not been retried since (no epoch bump in between).
    pub fn is_failed(
        &self,
        page: usize,
        scale_key: u32,
        rotation: u8,
        dark: bool,
        thumb: bool,
    ) -> bool {
        self.tracker
            .is_failed((page, scale_key, rotation, dark, thumb))
    }

    /// The worker is dead (thread gone / Document failed to open):
    /// the caller renders synchronously from now on.
    pub fn mark_dead(&mut self) {
        self.dead = true;
        self.tracker.inflight.clear();
    }
}

impl Drop for RenderWorker {
    fn drop(&mut self) {
        // Close the request channel first so the worker's recv()
        // fails and it exits; then join, so no thread outlives the
        // tab. The join blocks at most one in-flight render. The
        // results receiver stays alive until after the join (fields
        // drop after this body), so a worker finishing a render can
        // still send it instead of deadlocking on a closed channel.
        self.tx.take();
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

/// The worker thread: open our own Document, then render requests
/// one batch at a time. A batch is everything queued when the first
/// request arrived, collapsed to one render per page (see
/// `dedup_requests`). Exits when the request channel closes (tab
/// closed / app exit) or the main thread stops receiving results.
fn worker_main(
    path: PathBuf,
    password: Option<String>,
    rx: Receiver<RenderRequest>,
    tx: Sender<RenderResult>,
    shared_epoch: Arc<AtomicU64>,
) {
    let doc = match Document::open_with_password(&path, password.as_deref()) {
        Ok(d) => d,
        Err(e) => {
            let _ = tx.send(RenderResult::WorkerError {
                message: e.message(),
            });
            return;
        }
    };
    while let Ok(first) = rx.recv() {
        let mut batch = vec![first];
        while let Ok(r) = rx.try_recv() {
            batch.push(r);
        }
        let (to_render, mut skipped) = prepare_batch(batch);
        // F2: drop queued requests from a superseded epoch (zoom /
        // jump bumped it while they waited) — rendering them would
        // produce full-page buffers the main thread discards on
        // arrival. They are reported Skipped like batch-cap drops.
        let current_epoch = shared_epoch.load(Ordering::Relaxed);
        let mut fresh = Vec::with_capacity(to_render.len());
        for req in to_render {
            if !req.thumb && req.epoch < current_epoch {
                skipped.push(req);
            } else {
                fresh.push(req);
            }
        }
        let to_render = fresh;
        // Report the superseded requests first, so the main thread
        // drops them from the in-flight set and re-requests any page
        // that is still visible.
        for req in skipped {
            let res = RenderResult::Skipped {
                doc_id: req.doc_id,
                page: req.page,
                scale_key: req.scale_key,
                epoch: req.epoch,
                rotation: req.rotation,
                dark: req.dark,
                thumb: req.thumb,
            };
            if tx.send(res).is_err() {
                return;
            }
        }
        for req in to_render {
            if !req.thumb && req.epoch < shared_epoch.load(Ordering::Relaxed) {
                let res = RenderResult::Skipped {
                    doc_id: req.doc_id,
                    page: req.page,
                    scale_key: req.scale_key,
                    epoch: req.epoch,
                    rotation: req.rotation,
                    dark: req.dark,
                    thumb: req.thumb,
                };
                if tx.send(res).is_err() {
                    return;
                }
                continue;
            }
            let res = match doc.page(req.page) {
                Some(pg) => match pg.render(req.scale, req.rotation) {
                    Ok(mut image) => {
                        // Dark mode (ADR-026): invert luminance in the
                        // worker, before the pixels cross the channel —
                        // the main thread never pays for it, and the
                        // LRU holds inverted pixels only (never both
                        // modes at once — the toggle clears the cache).
                        if req.dark {
                            crate::pdf::invert_luminance_rgba(&mut image.rgba);
                        }
                        let (width, height) = (image.width, image.height);
                        RenderResult::Ready {
                            doc_id: req.doc_id,
                            page: req.page,
                            scale_key: req.scale_key,
                            epoch: req.epoch,
                            rotation: req.rotation,
                            dark: req.dark,
                            thumb: req.thumb,
                            image: image.to_color_image(),
                            width,
                            height,
                        }
                    }
                    Err(e) => RenderResult::Failed {
                        doc_id: req.doc_id,
                        page: req.page,
                        scale_key: req.scale_key,
                        epoch: req.epoch,
                        rotation: req.rotation,
                        dark: req.dark,
                        thumb: req.thumb,
                        message: e,
                    },
                },
                None => RenderResult::Failed {
                    doc_id: req.doc_id,
                    page: req.page,
                    scale_key: req.scale_key,
                    epoch: req.epoch,
                    rotation: req.rotation,
                    dark: req.dark,
                    thumb: req.thumb,
                    message: format!("no page {}", req.page + 1),
                },
            };
            if tx.send(res).is_err() {
                return;
            }
        }
    }
}

/// Least-recently-used cache with a fixed capacity: `get` refreshes
/// recency, `insert` evicts the oldest entry when full. Backs the
/// page-texture cache (see `MAX_RENDER_CACHE`).
pub struct LruCache<K: Eq + std::hash::Hash + Clone, V> {
    capacity: usize,
    map: HashMap<K, V>,
    /// Keys oldest-first.
    order: VecDeque<K>,
}

impl<K: Eq + std::hash::Hash + Clone, V> LruCache<K, V> {
    pub fn new(capacity: usize) -> Self {
        LruCache {
            capacity,
            map: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// Drop every entry (ADR-026: a dark-mode toggle clears the
    /// page-texture cache so the LRU never holds light and dark
    /// pixels at once — the mode switch re-renders instead of
    /// doubling memory).
    pub fn clear(&mut self) {
        self.map.clear();
        self.order.clear();
    }

    /// Resize the capacity, evicting oldest-first until the cache
    /// fits (F2: the page-texture LRU shrinks as entry bytes grow).
    pub fn set_capacity(&mut self, capacity: usize) {
        self.capacity = capacity;
        while self.map.len() > self.capacity {
            let Some(old) = self.order.pop_front() else {
                break;
            };
            self.map.remove(&old);
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Drop every entry whose key fails `keep` (F2: thumbnail
    /// entries from a superseded rail-width bucket).
    pub fn retain(&mut self, keep: impl Fn(&K) -> bool) {
        self.order.retain(|k| keep(k));
        self.map.retain(|k, _| keep(k));
    }

    pub fn contains_key(&self, key: &K) -> bool {
        self.map.contains_key(key)
    }

    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.order.iter()
    }

    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.map.values()
    }

    /// Look up a key, refreshing its recency.
    pub fn get(&mut self, key: &K) -> Option<&V> {
        if self.map.contains_key(key) {
            self.order.retain(|k| k != key);
            self.order.push_back(key.clone());
            self.map.get(key)
        } else {
            None
        }
    }

    /// Insert (or replace) a value, evicting the oldest entry when
    /// the cache is full. A zero capacity stores nothing.
    pub fn insert(&mut self, key: K, value: V) {
        if self.capacity == 0 {
            return;
        }
        if self.map.contains_key(&key) {
            self.order.retain(|k| *k != key);
        } else {
            while self.map.len() >= self.capacity {
                let Some(old) = self.order.pop_front() else {
                    break;
                };
                self.map.remove(&old);
            }
        }
        self.order.push_back(key.clone());
        self.map.insert(key, value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(page: usize, scale: f64, epoch: u64) -> RenderRequest {
        RenderRequest {
            thumb: false,
            doc_id: 1,
            page,
            scale,
            scale_key: scale_key(scale),
            epoch,
            rotation: 0,
            dark: false,
            priority: 1,
        }
    }

    #[test]
    fn dedup_keeps_last_request_per_page() {
        // A zoom animation queues the same page at several transient
        // scales; only the newest scale is worth rendering.
        let batch = vec![
            req(5, 1.0, 0),
            req(6, 1.0, 0),
            req(5, 1.5, 0),
            req(5, 2.0, 0),
        ];
        let out = dedup_requests(batch);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].page, 6);
        assert_eq!(out[1].page, 5);
        assert_eq!(out[1].scale, 2.0);
    }

    #[test]
    fn dedup_keeps_distinct_pages_in_order() {
        let batch = vec![req(1, 1.0, 0), req(2, 1.0, 0), req(3, 1.0, 0)];
        let out = dedup_requests(batch);
        assert_eq!(out.len(), 3);
        assert_eq!(
            out.iter().map(|r| r.page).collect::<Vec<_>>(),
            vec![1, 2, 3]
        );
    }

    #[test]
    fn dedup_empty_batch_is_empty() {
        assert!(dedup_requests(vec![]).is_empty());
    }

    #[test]
    fn prepare_batch_keeps_most_recent_two() {
        // F2: MAX_RENDER_BATCH is 2 — 20 distinct pages queued (a
        // long jump's glide path): only the 2 most recently
        // requested render; the rest are skipped (and re-requested
        // next frame if still visible).
        let batch: Vec<RenderRequest> = (0..20).map(|p| req(p, 1.0, 0)).collect();
        let (kept, skipped) = prepare_batch(batch);
        assert_eq!(kept.len(), MAX_RENDER_BATCH);
        assert_eq!(skipped.len(), 18);
        assert_eq!(
            kept.iter().map(|r| r.page).collect::<Vec<_>>(),
            vec![18, 19]
        );
        assert_eq!(
            skipped.iter().map(|r| r.page).collect::<Vec<_>>(),
            (0..18).collect::<Vec<_>>()
        );
    }

    #[test]
    fn prepare_batch_small_batch_unchanged() {
        let batch: Vec<RenderRequest> = (0..2).map(|p| req(p, 1.0, 0)).collect();
        let (kept, skipped) = prepare_batch(batch);
        assert_eq!(kept.len(), 2);
        assert!(skipped.is_empty());
    }

    #[test]
    fn prepare_batch_dedups_before_capping() {
        // The same page at 10 transient scales + 2 other pages: the
        // dedup leaves 3 requests (page 5 at its newest scale, 6, 7),
        // then the batch cap keeps the 2 most recent.
        let mut batch: Vec<RenderRequest> =
            (0..10).map(|i| req(5, 1.0 + i as f64 * 0.1, 0)).collect();
        batch.push(req(6, 1.0, 0));
        batch.push(req(7, 1.0, 0));
        let deduped = dedup_requests(batch.clone());
        assert_eq!(deduped.len(), 3);
        assert!((deduped[0].scale - 1.9).abs() < 1e-9, "newest scale wins");
        let (kept, skipped) = prepare_batch(batch);
        assert_eq!(kept.iter().map(|r| r.page).collect::<Vec<_>>(), vec![6, 7]);
        assert_eq!(skipped.len(), 1);
        assert_eq!(skipped[0].page, 5);
    }

    #[test]
    fn prepare_batch_pages_outrank_thumbs() {
        // ADR-111: at first open the rail queues thumbs before
        // the canvas queues pages; the batch must still render
        // pages first or the visible page waits behind thumbs.
        let mut batch: Vec<RenderRequest> = (0..4)
            .map(|p| RenderRequest {
                thumb: true,
                priority: 2,
                ..req(p, 0.25, 0)
            })
            .collect();
        batch.push(req(0, 1.5, 0));
        batch.push(req(1, 1.5, 0));
        let (kept, skipped) = prepare_batch(batch);
        assert_eq!(kept.len(), MAX_RENDER_BATCH);
        assert!(kept.iter().all(|r| !r.thumb), "pages win the batch");
        assert_eq!(kept.iter().map(|r| r.page).collect::<Vec<_>>(), vec![0, 1]);
        assert_eq!(skipped.len(), 4);
        assert!(skipped.iter().all(|r| r.thumb));
    }

    #[test]
    fn capacity_for_budgets_bytes_not_count() {
        // F2/H1, entry sizes from the GLM math (w*h*4).
        let fit_width = 952 * 1347 * 4; // ~5 MB
        assert_eq!(capacity_for(fit_width), MAX_RENDER_CACHE);
        let zoom_400 = 2380 * 3368 * 4; // ~32 MB
        assert_eq!(capacity_for(zoom_400), 8, "raw fit 6, floor 8");
        let dpr2_400 = 4760 * 6736 * 4; // ~128 MB
        assert_eq!(capacity_for(dpr2_400), 2, "huge entries: floor 2 (ADR-087)");
        // Mid-size entries scale with the budget: 192 MiB / 16 MiB.
        assert_eq!(capacity_for(16 * 1024 * 1024), 12);
        assert_eq!(capacity_for(0), MAX_RENDER_CACHE);
        assert_eq!(capacity_for(usize::MAX), 2);
    }

    #[test]
    fn lru_set_capacity_evicts_oldest_and_retain_drops_buckets() {
        let mut c: LruCache<(usize, u32), u32> = LruCache::new(24);
        for p in 0..10 {
            c.insert((p, 160), p as u32);
        }
        c.set_capacity(4);
        assert_eq!(c.len(), 4);
        assert!(c.get(&(5, 160)).is_none(), "oldest evicted first");
        assert!(c.get(&(9, 160)).is_some());
        // Thumbnail width-bucket eviction shape.
        c.insert((0, 320), 99);
        c.retain(|k| k.1 == 320);
        assert_eq!(c.len(), 1);
        assert_eq!(c.get(&(0, 320)), Some(&99));
    }

    #[test]
    fn result_is_fresh_needs_same_doc_and_epoch() {
        assert!(result_is_fresh(7, 3, 7, 3));
        // Epoch moved on (zoom / jump since the request): stale.
        assert!(!result_is_fresh(7, 3, 7, 4));
        // A result for another document: stale.
        assert!(!result_is_fresh(7, 3, 8, 3));
    }

    #[test]
    fn epoch_bump_discards_inflight() {
        let mut t = EpochTracker::default();
        assert!(t.note_requested((5, 64, 0, false, false)));
        // Same key twice: the second request must not be sent.
        assert!(!t.note_requested((5, 64, 0, false, false)));
        assert_eq!(t.inflight_count(), 1);
        // The same page at a different rotation is a different render.
        assert!(t.note_requested((5, 64, 1, false, false)));
        assert_eq!(t.inflight_count(), 2);
        // The same page in dark mode is a different render too
        // (ADR-026): light and dark pixels are never the same entry.
        assert!(t.note_requested((5, 64, 0, true, false)));
        assert_eq!(t.inflight_count(), 3);
        t.bump();
        assert_eq!(t.epoch(), 1);
        assert_eq!(t.inflight_count(), 0);
        // After the bump the page may be requested again (new epoch).
        assert!(t.note_requested((5, 64, 0, false, false)));
    }

    #[test]
    fn epoch_bump_clears_failed_keys() {
        let mut t = EpochTracker::default();
        t.fail((5, 64, 0, false, false));
        assert!(t.is_failed((5, 64, 0, false, false)));
        t.bump();
        assert!(!t.is_failed((5, 64, 0, false, false)));
    }

    #[test]
    fn epoch_resolve_clears_only_that_key() {
        let mut t = EpochTracker::default();
        t.note_requested((5, 64, 0, false, false));
        t.note_requested((6, 64, 0, false, false));
        t.resolve((5, 64, 0, false, false));
        assert_eq!(t.inflight_count(), 1);
        assert!(!t.note_requested((6, 64, 0, false, false)));
        assert!(t.note_requested((5, 64, 0, false, false)));
    }

    #[test]
    fn lru_evicts_oldest_at_capacity() {
        let mut c: LruCache<u32, &str> = LruCache::new(3);
        c.insert(1, "a");
        c.insert(2, "b");
        c.insert(3, "c");
        assert_eq!(c.len(), 3);
        c.insert(4, "d");
        assert_eq!(c.len(), 3);
        assert!(c.get(&1).is_none());
        assert_eq!(c.get(&2), Some(&"b"));
        assert_eq!(c.get(&4), Some(&"d"));
    }

    #[test]
    fn lru_get_refreshes_recency() {
        let mut c: LruCache<u32, &str> = LruCache::new(3);
        c.insert(1, "a");
        c.insert(2, "b");
        c.insert(3, "c");
        assert_eq!(c.get(&1), Some(&"a")); // 1 is now newest
        c.insert(4, "d"); // evicts 2, the oldest untouched entry
        assert!(c.get(&1).is_some());
        assert!(c.get(&2).is_none());
        assert!(c.get(&3).is_some());
    }

    #[test]
    fn lru_growth_to_24() {
        let mut c: LruCache<(usize, u32), u32> = LruCache::new(MAX_RENDER_CACHE);
        for p in 0..24 {
            c.insert((p, 64), p as u32);
        }
        assert_eq!(c.len(), 24);
        for p in 0..24 {
            assert_eq!(c.get(&(p, 64)), Some(&(p as u32)));
        }
        c.insert((24, 64), 24);
        assert_eq!(c.len(), 24);
        assert!(c.get(&(0, 64)).is_none());
        assert_eq!(c.get(&(24, 64)), Some(&24));
    }

    #[test]
    fn lru_replace_does_not_evict() {
        let mut c: LruCache<u32, &str> = LruCache::new(2);
        c.insert(1, "a");
        c.insert(2, "b");
        c.insert(1, "a2");
        assert_eq!(c.len(), 2);
        assert_eq!(c.get(&1), Some(&"a2"));
        assert_eq!(c.get(&2), Some(&"b"));
    }

    #[test]
    fn worker_open_failure_reports_and_goes_dead() {
        let mut w = RenderWorker::spawn(PathBuf::from("/nonexistent/nope.pdf"), 42, None);
        let mut err: Option<String> = None;
        for _ in 0..100 {
            for r in w.drain_results() {
                if let RenderResult::WorkerError { message } = r {
                    err = Some(message);
                }
            }
            if err.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(err.is_some(), "worker did not report its open failure");
        // The app marks it dead on WorkerError; a request must then
        // be refused so the caller renders synchronously instead.
        w.mark_dead();
        assert!(w.is_dead());
        assert_eq!(
            w.request(0, 1.0, 32, 0, false, false, 0),
            RequestOutcome::Dead
        );
    }

    #[test]
    fn worker_thread_exits_when_dropped() {
        // Spawned against a bogus path, so the thread exits on its
        // own; dropping the handle joins it — if the join hung, this
        // test would hang. The live-thread case is covered by the
        // pixel-equality probe in tests/render_test.rs, which drops
        // its worker at the end.
        let w = RenderWorker::spawn(PathBuf::from("/nonexistent/nope.pdf"), 43, None);
        drop(w);
    }
}

#[cfg(test)]
mod scale_key_tests {
    use super::scale_key;

    #[test]
    fn nearby_scales_do_not_share_a_texture() {
        // 1% apart: old key (x32) merged these; the new key must not.
        assert_ne!(scale_key(1.63), scale_key(1.6464));
        // Sub-pixel jitter of one zoom still merges.
        assert_eq!(scale_key(1.6300), scale_key(1.63001));
    }
}
