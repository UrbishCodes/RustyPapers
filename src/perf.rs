//! Scroll performance instrumentation (ADR-115): F3 HUD
//! metrics + `--bench-scroll` CSV driver state.
//!
//! Counters are process-global atomics so the page-texture
//! path (an associated fn without `&mut self`) and the drain
//! can record without plumbing. The app snapshots deltas once
//! per frame for the HUD / bench CSV.

use std::sync::atomic::{AtomicU64, Ordering};

pub static CACHE_HITS: AtomicU64 = AtomicU64::new(0);
pub static CACHE_MISSES: AtomicU64 = AtomicU64::new(0);
/// Textures created on the UI thread (page + thumb uploads).
pub static UPLOADS: AtomicU64 = AtomicU64::new(0);
pub static UPLOAD_BYTES: AtomicU64 = AtomicU64::new(0);
/// Nanoseconds inside load_texture + ColorImage conversion.
pub static UPLOAD_NS: AtomicU64 = AtomicU64::new(0);
/// Pages rasterized (worker arrivals + synchronous fallback).
pub static RASTERIZED: AtomicU64 = AtomicU64::new(0);
/// Worker results dropped as stale-generation.
pub static STALE_DROPS: AtomicU64 = AtomicU64::new(0);
/// Synchronous UI-thread page renders (worker-dead fallback).
pub static SYNC_RENDERS: AtomicU64 = AtomicU64::new(0);

/// ADR-124: one timing log for stalls (paint/GPU/fsync paths);
/// evidence for the next 73ms-class stall, no chasing.
pub fn log_stall(phase: &str, dur: std::time::Duration) {
    let ms = dur.as_secs_f64() * 1000.0;
    if ms >= 50.0 {
        eprintln!("[perf] stall {phase} {ms:.1} ms");
    }
}

fn load(c: &AtomicU64) -> u64 {
    c.load(Ordering::Relaxed)
}

/// Per-frame counter deltas since the last snapshot.
#[derive(Clone, Copy, Default, Debug)]
pub struct FrameCounters {
    pub hits: u64,
    pub misses: u64,
    pub uploads: u64,
    pub upload_bytes: u64,
    pub upload_ms: f64,
    pub rasterized: u64,
    pub stale: u64,
    pub sync_renders: u64,
}

#[derive(Default)]
pub struct CounterSnapshot {
    last: [u64; 8],
}

impl CounterSnapshot {
    pub fn delta(&mut self) -> FrameCounters {
        let now = [
            load(&CACHE_HITS),
            load(&CACHE_MISSES),
            load(&UPLOADS),
            load(&UPLOAD_BYTES),
            load(&UPLOAD_NS),
            load(&RASTERIZED),
            load(&STALE_DROPS),
            load(&SYNC_RENDERS),
        ];
        let d = |i: usize| now[i].saturating_sub(self.last[i]);
        let out = FrameCounters {
            hits: d(0),
            misses: d(1),
            uploads: d(2),
            upload_bytes: d(3),
            upload_ms: d(4) as f64 / 1e6,
            rasterized: d(5),
            stale: d(6),
            sync_renders: d(7),
        };
        self.last = now;
        out
    }
}

/// Time a texture upload (ColorImage conversion + load_texture)
/// into the global counters. Returns the closure's value.
pub fn timed_upload<T>(bytes: usize, f: impl FnOnce() -> T) -> T {
    let t0 = std::time::Instant::now();
    let out = f();
    UPLOAD_NS.fetch_add(t0.elapsed().as_nanos() as u64, Ordering::Relaxed);
    UPLOADS.fetch_add(1, Ordering::Relaxed);
    UPLOAD_BYTES.fetch_add(bytes as u64, Ordering::Relaxed);
    out
}

/// Percentile (nearest-rank) of a sample set; 0 when empty.
pub fn percentile(samples: &[f64], p: f64) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut v = samples.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let rank = ((p / 100.0) * v.len() as f64).ceil() as usize;
    v[rank.saturating_sub(1).min(v.len() - 1)]
}

/// One bench CSV row.
#[derive(Clone, Debug)]
pub struct BenchRow {
    pub phase: &'static str,
    pub frame: u64,
    pub timestamp_ms: f64,
    pub frame_ms: f64,
    pub ui_ms: f64,
    pub upload_ms: f64,
    pub pages_rendered: u64,
    pub cache_hit: u64,
    pub cache_miss: u64,
    pub visible_blank_max_ms: f64,
    pub top_page_index: usize,
    pub page_kind: &'static str,
    pub queue_depth: usize,
    pub stale_drops: u64,
    pub raw_delta_pt: f64,
    pub applied_delta_pt: f64,
}

impl BenchRow {
    pub fn csv_header() -> &'static str {
        "phase,frame,timestamp_ms,frame_ms,ui_ms,upload_ms,pages_rendered,\
         cache_hit,cache_miss,visible_page_max_blank_ms,top_page_index,\
         page_kind,queue_depth,stale_drops,raw_delta_pt,applied_delta_pt"
    }
    pub fn to_csv(&self) -> String {
        format!(
            "{},{},{:.1},{:.3},{:.3},{:.3},{},{},{},{:.1},{},{},{},{},{:.1},{:.1}",
            self.phase,
            self.frame,
            self.timestamp_ms,
            self.frame_ms,
            self.ui_ms,
            self.upload_ms,
            self.pages_rendered,
            self.cache_hit,
            self.cache_miss,
            self.visible_blank_max_ms,
            self.top_page_index,
            self.page_kind,
            self.queue_depth,
            self.stale_drops,
            self.raw_delta_pt,
            self.applied_delta_pt,
        )
    }
}

/// Bench phases: warmup (settle + first renders), constant
/// 3 pages/sec, pause, fling 15 pages/sec, done.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum BenchPhase {
    Warmup,
    Constant,
    Pause,
    Fling,
    Done,
}

impl BenchPhase {
    pub fn name(&self) -> &'static str {
        match self {
            BenchPhase::Warmup => "warmup",
            BenchPhase::Constant => "constant",
            BenchPhase::Pause => "pause",
            BenchPhase::Fling => "fling",
            BenchPhase::Done => "done",
        }
    }
    pub fn pages_per_sec(&self) -> f64 {
        match self {
            BenchPhase::Constant => 3.0,
            BenchPhase::Fling => 15.0,
            _ => 0.0,
        }
    }
}

pub struct Bench {
    pub phase: BenchPhase,
    pub phase_started: std::time::Instant,
    pub started: std::time::Instant,
    pub frame: u64,
    pub rows: Vec<BenchRow>,
    pub out_path: String,
    /// Pages scrolled in the current moving phase.
    pub phase_start_page: f64,
    pub constant_pages: f64,
    pub fling_pages: f64,
    pub finished: bool,
}

impl Bench {
    pub fn new(out_path: String) -> Self {
        let now = std::time::Instant::now();
        Self {
            phase: BenchPhase::Warmup,
            phase_started: now,
            started: now,
            frame: 0,
            rows: Vec::new(),
            out_path,
            phase_start_page: 0.0,
            constant_pages: 120.0,
            fling_pages: 120.0,
            finished: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentile_nearest_rank() {
        let v: Vec<f64> = (1..=100).map(|i| i as f64).collect();
        assert_eq!(percentile(&v, 50.0), 50.0);
        assert_eq!(percentile(&v, 95.0), 95.0);
        assert_eq!(percentile(&v, 99.0), 99.0);
        assert_eq!(percentile(&[], 99.0), 0.0);
        assert_eq!(percentile(&[7.0], 99.0), 7.0);
    }

    #[test]
    fn bench_row_csv_shape() {
        let row = BenchRow {
            phase: "constant",
            frame: 1,
            timestamp_ms: 16.0,
            frame_ms: 16.7,
            ui_ms: 3.0,
            upload_ms: 1.0,
            pages_rendered: 1,
            cache_hit: 5,
            cache_miss: 1,
            visible_blank_max_ms: 0.0,
            top_page_index: 4,
            page_kind: "text",
            queue_depth: 2,
            stale_drops: 0,
            raw_delta_pt: 60.0,
            applied_delta_pt: 60.0,
        };
        assert_eq!(row.to_csv().split(',').count(), 16);
        assert_eq!(BenchRow::csv_header().split(',').count(), 16);
    }
}
