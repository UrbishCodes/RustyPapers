//! Minimal PDF access via the system Poppler library (libpoppler-glib).
//!
//! Only the stable C API is used, verified against the installed headers
//! (`/usr/include/poppler/glib/poppler-document.h`, `poppler-page.h`).
//! All `unsafe` in this program lives in this file.

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_double, c_int, c_uint};
use std::path::Path;

// ---------------------------------------------------------------------------
// Opaque C types
// ---------------------------------------------------------------------------

#[repr(C)]
struct PopplerDocument {
    _private: [u8; 0],
}

#[repr(C)]
struct PopplerPage {
    _private: [u8; 0],
}

/// Opaque outline iterator (`PopplerIndexIter`).
#[repr(C)]
struct PopplerIndexIter {
    _private: [u8; 0],
}

/// The fields common to every `PopplerAction` (`PopplerActionAny`):
/// action type, then the title string. The `GOTO_DEST` variant adds a
/// `dest` pointer as the third field — see `PopplerActionGotoDest`.
#[repr(C)]
struct PopplerActionAny {
    type_: c_int,
    title: *mut c_char,
}

/// `PopplerActionGotoDest`: `type` (== POPPLER_ACTION_GOTO_DEST),
/// `title`, `dest`. The dest is owned by the action and freed by
/// `poppler_action_free` — never free it separately.
#[repr(C)]
struct PopplerActionGotoDest {
    type_: c_int,
    title: *mut c_char,
    dest: *mut PopplerDest,
}

/// `PopplerDest` (`poppler-action.h`, poppler-glib 26.11.0): type,
/// page number, coords, zoom, named dest, then three 1-bit flags.
/// Only the fields up to `named_dest` are read here, so the struct
/// stops before the bitfields — their exact packing does not matter
/// for the prefix we read.
/// NOTE: `page_num` is the PDF page number, 1-based (poppler core
/// convention — verified numerically by the outline probe in
/// tests/render_test.rs, which checks the entry title appears on the
/// resolved page). Convert with `page_num - 1` before use.
#[repr(C)]
struct PopplerDest {
    type_: c_int,
    page_num: c_int,
    left: c_double,
    bottom: c_double,
    right: c_double,
    top: c_double,
    zoom: c_double,
    named_dest: *mut c_char,
}

/// `POPPLER_ACTION_GOTO_DEST` (poppler-action.h enum order:
/// UNKNOWN=0, NONE=1, GOTO_DEST=2).
const POPPLER_ACTION_GOTO_DEST: c_int = 2;
/// `POPPLER_ACTION_URI` (same enum: GOTO_REMOTE=3, LAUNCH=4, URI=5).
const POPPLER_ACTION_URI: c_int = 5;
/// `POPPLER_DEST_NAMED` (poppler-action.h enum order: UNKNOWN=0,
/// XYZ=1, FIT=2, FITH=3, FITV=4, FITR=5, FITB=6, FITBH=7, FITBV=8,
/// NAMED=9).
const POPPLER_DEST_NAMED: c_int = 9;
/// Dest types that carry a usable vertical position (`top`, PDF
/// points from the page bottom): XYZ (explicit point), FITH (top
/// edge) and FITR (rect top). FIT / FITV / FITB / FITBH / FITBV
/// carry no top — a jump to one lands on the page top.
const POPPLER_DEST_XYZ: c_int = 1;
const POPPLER_DEST_FITH: c_int = 3;
const POPPLER_DEST_FITR: c_int = 5;

/// One link mapping on a page (`poppler-page.h`):
/// `PopplerLinkMapping { PopplerRectangle area; PopplerAction *action; }`.
/// The area is in PDF points, origin bottom-left — the same frame as
/// `poppler_page_find_text` (verified by the links probe in
/// tests/render_test.rs against a fixture PDF with links at known
/// rects). The action is owned by the mapping and freed by
/// `poppler_page_free_link_mapping` — never free it separately.
#[repr(C)]
struct PopplerLinkMapping {
    area: Rect,
    action: *mut PopplerActionAny,
}

/// `PopplerActionUri`: `type` (== POPPLER_ACTION_URI), `title`,
/// `uri`. The uri string is owned by the action.
#[repr(C)]
struct PopplerActionUri {
    type_: c_int,
    title: *mut c_char,
    uri: *mut c_char,
}

/// `POPPLER_ERROR_ENCRYPTED` (poppler.h enum order: INVALID=0,
/// ENCRYPTED=1, OPEN_FILE=2, BAD_CATALOG=3, DAMAGED=4, SIGNING=5).
/// A `GError` with domain `poppler_error_quark()` and this code means
/// the document is encrypted and the password was missing or wrong —
/// the signal the password prompt (ADR-016) keys on. Verified against
/// the installed header (poppler-glib 26.11.0) on the Dell.
const POPPLER_ERROR_ENCRYPTED: c_int = 1;

#[repr(C)]
struct GError {
    domain: c_uint,
    code: c_int,
    message: *mut c_char,
}

/// `GList` node layout (glib): data, next, prev.
#[repr(C)]
struct GList {
    data: *mut std::ffi::c_void,
    next: *mut GList,
    _prev: *mut GList,
}

/// A rectangle on a page, in PDF points, origin at the bottom-left corner.
/// Matches `struct _PopplerRectangle { gdouble x1, y1, x2, y2; }`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

impl Rect {
    pub fn width(&self) -> f64 {
        (self.x2 - self.x1).max(0.0)
    }
    pub fn height(&self) -> f64 {
        (self.y2 - self.y1).max(0.0)
    }
}

/// One entry in a document's outline (table of contents), as walked
/// from `poppler_index_iter_*`. `page` is a 0-based page index.
#[derive(Clone, Debug, PartialEq)]
pub struct OutlineEntry {
    pub title: String,
    pub page: usize,
    pub children: Vec<OutlineEntry>,
}

impl OutlineEntry {
    /// Total entries in this subtree, including this entry.
    pub fn count(&self) -> usize {
        1 + self.children.iter().map(OutlineEntry::count).sum::<usize>()
    }

    /// First leaf (no children) in depth-first order, if any.
    pub fn first_leaf(&self) -> Option<&OutlineEntry> {
        if self.children.is_empty() {
            Some(self)
        } else {
            self.children.iter().find_map(OutlineEntry::first_leaf)
        }
    }
}

/// Total entries across a whole outline tree.
pub fn outline_count(entries: &[OutlineEntry]) -> usize {
    entries.iter().map(OutlineEntry::count).sum()
}

/// First leaf (no children) in depth-first order across the tree.
pub fn outline_first_leaf(entries: &[OutlineEntry]) -> Option<&OutlineEntry> {
    entries.iter().find_map(OutlineEntry::first_leaf)
}

/// Look up an outline entry by index path (`[top, child, ...]`).
/// `None` for an empty path or any out-of-range index. Pure, so the
/// Contents-tab click path and its unit tests share it.
pub fn outline_entry_at<'a>(
    entries: &'a [OutlineEntry],
    path: &[usize],
) -> Option<&'a OutlineEntry> {
    let mut cur: &[OutlineEntry] = entries;
    let mut found: Option<&OutlineEntry> = None;
    for &i in path {
        found = cur.get(i);
        cur = &found?.children;
    }
    found
}

/// Flatten an outline tree depth-first into (index path, page)
/// pairs. Pure — shared by `outline_page_map` and the unit tests.
fn outline_flat(entries: &[OutlineEntry]) -> Vec<(Vec<usize>, usize)> {
    fn walk(entries: &[OutlineEntry], path: &mut Vec<usize>, out: &mut Vec<(Vec<usize>, usize)>) {
        for (i, e) in entries.iter().enumerate() {
            path.push(i);
            out.push((path.clone(), e.page));
            walk(&e.children, path, out);
            path.pop();
        }
    }
    let mut out = Vec::new();
    walk(entries, &mut Vec::new(), &mut out);
    out
}

/// Precomputed page → current-outline-entry map (ADR-022): one slot
/// per page, built ONCE at outline load so the per-frame sync lookup
/// is a single Vec index, never a tree walk. Page p maps to the
/// deepest entry whose page range contains p — the last entry in
/// depth-first order with page ≤ p, after a stable sort by page (so
/// a malformed out-of-order outline still resolves, and among
/// entries sharing a page the deeper one in DFS order wins).
/// Entries with page ≥ n_pages are skipped (they can never be
/// current). `None` for pages before the first entry and for
/// documents with no outline. Pure — the Contents tab reads it,
/// the self-test checks it against `deepest_outline_path`.
pub fn outline_page_map(entries: &[OutlineEntry], n_pages: usize) -> Vec<Option<Vec<usize>>> {
    let mut flat = outline_flat(entries);
    flat.retain(|(_, p)| *p < n_pages);
    flat.sort_by_key(|(_, p)| *p); // stable: DFS order kept among equal pages
    let mut map = vec![None; n_pages];
    let mut cur: Option<Vec<usize>> = None;
    let mut k = 0;
    for (p, slot) in map.iter_mut().enumerate() {
        while k < flat.len() && flat[k].1 <= p {
            cur = Some(flat[k].0.clone());
            k += 1;
        }
        *slot = cur.clone();
    }
    map
}

/// Index path of the deepest outline entry whose page range contains
/// `page` — the independent oracle for the sync highlight (ADR-022).
/// At each level, take the last child whose page is ≤ `page` and
/// recurse into it: a child starting after `page` cannot contain
/// it, and a deeper entry starting at or before `page` is more
/// specific. `None` when no entry starts at or before `page` (or
/// the outline is empty). Pure — the self-test checks the
/// precomputed map against this walk, so a map bug cannot hide
/// behind the function it tests.
pub fn deepest_outline_path(entries: &[OutlineEntry], page: usize) -> Option<Vec<usize>> {
    let mut path = Vec::new();
    let mut level = entries;
    loop {
        let mut next: Option<(usize, &OutlineEntry)> = None;
        for (i, e) in level.iter().enumerate() {
            if e.page <= page {
                next = Some((i, e));
            }
        }
        let Some((i, e)) = next else { break };
        path.push(i);
        level = &e.children;
    }
    if path.is_empty() {
        None
    } else {
        Some(path)
    }
}

// --- Links (ADR-028) ------------------------------------------------------
// One clickable link on a page, from `poppler_page_get_link_mapping`:
// its rect (PDF points, origin bottom-left, like `find` rects) and
// where a click on it goes. Only two action kinds are kept — the
// ones a reader can act on. Every other action (remote-document
// goto, launch, named, movie, JavaScript, …) is skipped: a viewer
// must never launch an app or run script from a PDF.
#[derive(Clone, Debug, PartialEq)]
pub enum LinkTarget {
    /// In-document jump: 0-based target page, plus the within-page
    /// landing fraction when the dest carries a vertical position
    /// (`top` from an XYZ / FITH / FITR dest, as the fraction of
    /// the page height the viewport top sits past the page top —
    /// the same `scroll_frac` frame ADR-021 uses). `None` means the
    /// page top (FIT-style dests carry no position).
    Internal { page: usize, frac: Option<f32> },
    /// External URL (`POPPLER_ACTION_URI`). Only http(s) URLs are
    /// ever opened (see `is_openable_url` in app.rs); other schemes
    /// are still reported here so the probe can see them.
    External(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub rect: Rect,
    pub target: LinkTarget,
}

/// Within-page landing fraction from a dest's vertical position
/// (ADR-028): `top` is the PDF y (bottom-left origin) the window
/// top should sit at, `page_h` the page height in points. A top at
/// the page top (== page height) lands frac 0.0; a top at the page
/// bottom lands 1.0. Clamped — a malformed dest must land on the
/// page, never past it. Pure, unit-tested.
pub fn dest_top_frac(top: f64, page_h: f64) -> f32 {
    if page_h <= 0.0 {
        return 0.0;
    }
    ((page_h - top) / page_h).clamp(0.0, 1.0) as f32
}

// ---------------------------------------------------------------------------
// FFI declarations (signatures copied from the installed headers)
// ---------------------------------------------------------------------------

#[link(name = "poppler-glib")]
extern "C" {
    fn poppler_document_new_from_file(
        uri: *const c_char,
        password: *const c_char,
        error: *mut *mut GError,
    ) -> *mut PopplerDocument;
    /// C: `GQuark poppler_error_quark(void);` (`poppler.h`) — the
    /// `GError` domain for document-open failures; the
    /// `POPPLER_ERROR` macro is this quark. A failure with this
    /// domain and code `POPPLER_ERROR_ENCRYPTED` means the document
    /// is encrypted (ADR-016).
    fn poppler_error_quark() -> c_uint;
    fn poppler_document_get_n_pages(document: *mut PopplerDocument) -> c_int;
    fn poppler_document_get_page(document: *mut PopplerDocument, index: c_int) -> *mut PopplerPage;
    fn poppler_document_get_title(document: *mut PopplerDocument) -> *mut c_char;
    /// C: `gchar *poppler_document_get_author(…)` /
    /// `get_subject` / `get_keywords` / `get_creator` /
    /// `get_producer` (`poppler-document.h`, poppler-glib 26.11.0)
    /// — the document information dictionary, one field per call.
    /// Each returns a transfer-full string (free with `g_free`)
    /// or NULL when the field is unset; an empty string is
    /// treated as unset by the caller, like `title()` does.
    fn poppler_document_get_author(document: *mut PopplerDocument) -> *mut c_char;
    fn poppler_document_get_subject(document: *mut PopplerDocument) -> *mut c_char;
    fn poppler_document_get_keywords(document: *mut PopplerDocument) -> *mut c_char;
    fn poppler_document_get_creator(document: *mut PopplerDocument) -> *mut c_char;
    fn poppler_document_get_producer(document: *mut PopplerDocument) -> *mut c_char;
    /// C: `time_t poppler_document_get_creation_date(…)` /
    /// `get_modification_date(…)` (`poppler-document.h`) — seconds
    /// since the Unix epoch, or -1 when the field is unset. Declared
    /// as `i64`: `time_t` is 64-bit on Linux x86_64.
    fn poppler_document_get_creation_date(document: *mut PopplerDocument) -> i64;
    fn poppler_document_get_modification_date(document: *mut PopplerDocument) -> i64;
    fn poppler_page_get_size(page: *mut PopplerPage, width: *mut c_double, height: *mut c_double);
    fn poppler_page_render(page: *mut PopplerPage, cairo: *mut cairo::ffi::cairo_t);
    fn poppler_page_get_text(page: *mut PopplerPage) -> *mut c_char;
    /// C: `poppler_page_find_text_with_options(page, text, flags)`
    /// (`poppler-page.h`); flags are `PopplerFindFlags` (c_int).
    fn poppler_page_find_text_with_options(
        page: *mut PopplerPage,
        text: *const c_char,
        options: c_int,
    ) -> *mut GList;
    /// C: `gboolean poppler_page_get_text_layout(PopplerPage *page,
    /// PopplerRectangle **rectangles, guint *n_rectangles);`
    /// (`/usr/include/poppler/glib/poppler-page.h`, poppler-glib 26.11.0)
    /// Returns one rect per character of the text from
    /// `poppler_page_get_text`, in the same order; the array is
    /// transfer-full and freed with `g_free`.
    /// NOTE: unlike `poppler_page_find_text` (origin bottom-left), the
    /// layout rects come back with origin TOP-left (y grows downward,
    /// like the rendered image) — verified numerically on the CDC notes
    /// (layout y 79.7–94.6 for "Compiler" vs find y 747.3–762.2 on an
    /// 841.89pt page). `text_layout()` flips them; do NOT use the raw
    /// FFI rects directly.
    fn poppler_page_get_text_layout(
        page: *mut PopplerPage,
        rectangles: *mut *mut Rect,
        n_rectangles: *mut c_uint,
    ) -> c_int;
    fn poppler_rectangle_free(rectangle: *mut Rect);
    /// C: `PopplerIndexIter *poppler_index_iter_new(PopplerDocument
    /// *document);` — NULL when the document has no outline.
    /// (`poppler-document.h`, poppler-glib 26.11.0)
    fn poppler_index_iter_new(document: *mut PopplerDocument) -> *mut PopplerIndexIter;
    fn poppler_index_iter_free(iter: *mut PopplerIndexIter);
    /// C: `PopplerIndexIter *poppler_index_iter_get_child(
    /// PopplerIndexIter *parent);` — NULL when the entry has no
    /// children; the child iterator is transfer-full, free it with
    /// `poppler_index_iter_free`.
    fn poppler_index_iter_get_child(parent: *mut PopplerIndexIter) -> *mut PopplerIndexIter;
    /// C: `PopplerAction *poppler_index_iter_get_action(
    /// PopplerIndexIter *iter);` — transfer-full, free with
    /// `poppler_action_free` (which also frees the action's dest).
    fn poppler_index_iter_get_action(iter: *mut PopplerIndexIter) -> *mut PopplerActionAny;
    /// C: `gboolean poppler_index_iter_next(PopplerIndexIter *iter);`
    /// — FALSE when the iterator is past the last sibling.
    fn poppler_index_iter_next(iter: *mut PopplerIndexIter) -> c_int;
    fn poppler_action_free(action: *mut PopplerActionAny);
    /// C: `PopplerDest *poppler_document_find_dest(PopplerDocument
    /// *document, const gchar *link_name);` — resolves a named
    /// destination; transfer-full, free with `poppler_dest_free`,
    /// NULL when the name is unknown.
    fn poppler_document_find_dest(
        document: *mut PopplerDocument,
        link_name: *const c_char,
    ) -> *mut PopplerDest;
    fn poppler_dest_free(dest: *mut PopplerDest);
    /// C: `GList *poppler_page_get_link_mapping(PopplerPage *page);`
    /// (`poppler-page.h`, poppler-glib 26.11.0) — one
    /// `PopplerLinkMapping` per link annotation on the page. Free
    /// the whole list with `poppler_page_free_link_mapping`, which
    /// also frees each mapping's action (never free an action from a
    /// mapping separately, unlike outline actions).
    fn poppler_page_get_link_mapping(page: *mut PopplerPage) -> *mut GList;
    fn poppler_page_free_link_mapping(list: *mut GList);
}

#[link(name = "glib-2.0")]
extern "C" {
    fn g_free(mem: *mut std::ffi::c_void);
    fn g_list_free(list: *mut GList);
    fn g_error_free(error: *mut GError);
}

#[link(name = "gobject-2.0")]
extern "C" {
    fn g_object_unref(object: *mut std::ffi::c_void);
}

// ---------------------------------------------------------------------------
// Safe wrapper
// ---------------------------------------------------------------------------

/// Why a document failed to open (ADR-016). The distinction matters:
/// an encrypted document gets a password prompt and a retry, every
/// other failure gets an error banner. Classified from the `GError`
/// Poppler hands back — domain `poppler_error_quark()`, code
/// `POPPLER_ERROR_ENCRYPTED` (= 1) — not from the message text, so a
/// translated or reworded Poppler message cannot misclassify it.
/// A wrong password and a missing password are the SAME signal here
/// (Poppler reports both as ENCRYPTED); the prompt retries either way.
#[derive(Clone, Debug, PartialEq)]
pub enum OpenError {
    /// Encrypted; the password was missing or wrong. Carries
    /// Poppler's message (usually "Document is encrypted").
    PasswordRequired(String),
    /// Anything else (missing file, corrupt, damaged, …).
    Other(String),
}

impl OpenError {
    pub fn is_password(&self) -> bool {
        matches!(self, OpenError::PasswordRequired(_))
    }

    /// Human-readable message, with the path's context already in
    /// `Other`; `PasswordRequired` keeps Poppler's message verbatim.
    pub fn message(&self) -> String {
        match self {
            OpenError::PasswordRequired(m) => m.clone(),
            OpenError::Other(m) => m.clone(),
        }
    }
}

// --- Rotation (ADR-016) -------------------------------------------------
// Rotation is quarter-turns clockwise, 0..=3, per tab. The helpers are
// pure and unit-tested; the canvas, the render path and the self-test
// share them so the coordinate frames cannot drift apart.
//
// Frames: unrotated PDF points have origin bottom-left, y up, page
// W x H pt. Rotated PDF points have origin bottom-left of the ROTATED
// page (size H x W at 90/270), y up. The rendered image is the rotated
// page, so screen mapping uses the rotated frame throughout.

/// Quarter-turns clockwise, normalised to 0..=3.
pub fn normalise_rotation(rotation: u8) -> u8 {
    rotation % 4
}

/// Rotated page size: 90/270 swap width and height, 0/180 keep them.
pub fn rotated_page_size(w: f64, h: f64, rotation: u8) -> (f64, f64) {
    if normalise_rotation(rotation) % 2 == 1 {
        (h, w)
    } else {
        (w, h)
    }
}

/// Map a PDF point (unrotated frame) into the rotated frame.
/// rot 1 (90 CW): (x, y) -> (y, W - x); rot 2 (180): (W - x, H - y);
/// rot 3 (270 CW): (H - y, x). Corners check out: the original
/// bottom-left (0, 0) lands at top-left after 90 CW (0, W) and at
/// bottom-right after 90 CCW (H, 0) — see the unit tests.
pub fn rotate_point(x: f64, y: f64, w: f64, h: f64, rotation: u8) -> (f64, f64) {
    match normalise_rotation(rotation) {
        1 => (y, w - x),
        2 => (w - x, h - y),
        3 => (h - y, x),
        _ => (x, y),
    }
}

/// Inverse of `rotate_point`: a point in the rotated frame back to
/// unrotated PDF points. `w`/`h` are the UNROTATED page size.
pub fn unrotate_point(x: f64, y: f64, w: f64, h: f64, rotation: u8) -> (f64, f64) {
    match normalise_rotation(rotation) {
        1 => (w - y, x),
        2 => (w - x, h - y),
        3 => (y, h - x),
        _ => (x, y),
    }
}

/// Map a rect (unrotated PDF points) into the rotated frame: rotate
/// all four corners, take the min/max — the rotation is axis-aligned,
/// so the corners stay the corners.
pub fn rotate_rect(r: Rect, w: f64, h: f64, rotation: u8) -> Rect {
    let (x1, y1) = rotate_point(r.x1, r.y1, w, h, rotation);
    let (x2, y2) = rotate_point(r.x2, r.y2, w, h, rotation);
    Rect {
        x1: x1.min(x2),
        y1: y1.min(y2),
        x2: x1.max(x2),
        y2: y1.max(y2),
    }
}

/// An opened PDF document.
///
/// Threading (ADR-013): the main thread keeps one `Document` per tab
/// for text/search/selection/outline. Page RENDERING also happens on
/// a worker thread — but only through a SEPARATE `Document` instance
/// opened by that thread from the same path. Never share a
/// `Document` (or a `Page`) across threads: Poppler/GObject objects
/// have thread affinity.
/// The document information dictionary (ADR-033): every field
/// Poppler's `poppler_document_get_*` family exposes, read once
/// per tab at open by `Document::metadata()`. `None` means Poppler
/// reported the field as unset — the display layer owns the
/// fallbacks (file stem for a missing title, "Unknown author"),
/// never this struct. Dates are Unix seconds; `None` is "unset".
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DocumentMetadata {
    pub title: Option<String>,
    pub author: Option<String>,
    pub subject: Option<String>,
    pub keywords: Option<String>,
    pub creator: Option<String>,
    pub producer: Option<String>,
    pub creation_date: Option<i64>,
    pub modification_date: Option<i64>,
}

pub struct Document {
    ptr: *mut PopplerDocument,
}

impl Document {
    /// Open a PDF file with an optional password. `None` tries the
    /// empty password (the old behaviour — unprotected files and
    /// files with an empty user password open as before). A wrong or
    /// missing password on an encrypted file returns
    /// `OpenError::PasswordRequired`, never a generic failure, so the
    /// caller can prompt and retry.
    pub fn open_with_password(path: &Path, password: Option<&str>) -> Result<Document, OpenError> {
        let canonical = path
            .canonicalize()
            .map_err(|e| OpenError::Other(format!("cannot open {}: {e}", path.display())))?;
        let uri = path_to_file_uri(&canonical);
        let uri_c =
            CString::new(uri).map_err(|_| OpenError::Other("path contains NUL".to_string()))?;
        let pw_c = CString::new(password.unwrap_or(""))
            .map_err(|_| OpenError::Other("password contains NUL".to_string()))?;
        let mut err: *mut GError = std::ptr::null_mut();
        let ptr =
            unsafe { poppler_document_new_from_file(uri_c.as_ptr(), pw_c.as_ptr(), &mut err) };
        if ptr.is_null() {
            let (domain, code, msg) = if !err.is_null() {
                let m = unsafe {
                    let d = (*err).domain;
                    let c = (*err).code;
                    let msg = CStr::from_ptr((*err).message)
                        .to_string_lossy()
                        .into_owned();
                    (d, c, msg)
                };
                unsafe { g_error_free(err) };
                m
            } else {
                (0, 0, "unknown Poppler error".to_string())
            };
            if domain == unsafe { poppler_error_quark() } && code == POPPLER_ERROR_ENCRYPTED {
                return Err(OpenError::PasswordRequired(msg));
            }
            return Err(OpenError::Other(format!(
                "cannot open {}: {msg}",
                path.display()
            )));
        }
        Ok(Document { ptr })
    }

    /// Open a PDF file (no password). Kept for the headless tools and
    /// the render probes; the app's open path uses
    /// `open_with_password` so it can tell "encrypted" apart from
    /// "corrupt" and prompt.
    pub fn open(path: &Path) -> Result<Document, String> {
        Self::open_with_password(path, None).map_err(|e| match e {
            OpenError::PasswordRequired(m) => {
                format!("cannot open {}: {m}", path.display())
            }
            OpenError::Other(m) => m,
        })
    }

    pub fn n_pages(&self) -> usize {
        let n = unsafe { poppler_document_get_n_pages(self.ptr) };
        if n < 0 {
            0
        } else {
            n as usize
        }
    }

    pub fn title(&self) -> Option<String> {
        self.doc_string(|ptr| unsafe { poppler_document_get_title(ptr) })
    }

    /// One transfer-full `gchar*` getter (title, author, subject,
    /// keywords, creator, producer): NULL or an empty string means
    /// the field is unset. The returned string is freed with
    /// `g_free`, like `title()` has always done.
    fn doc_string(&self, get: unsafe fn(*mut PopplerDocument) -> *mut c_char) -> Option<String> {
        let ptr = unsafe { get(self.ptr) };
        if ptr.is_null() {
            return None;
        }
        let s = unsafe { CStr::from_ptr(ptr).to_string_lossy().into_owned() };
        unsafe { g_free(ptr as *mut std::ffi::c_void) };
        if s.is_empty() {
            None
        } else {
            Some(s)
        }
    }

    /// The document information dictionary (ADR-033): title,
    /// author, subject, keywords, creator, producer, creation and
    /// modification dates — one cheap getter per field, no
    /// rendering, read once per tab at open (the outline walk's
    /// pattern). A field Poppler reports as unset (NULL, empty, or
    /// a -1 date) is `None`; the display layer decides the
    /// fallbacks ("Unknown author", the file stem for a missing
    /// title), never this function. Dates are Unix seconds
    /// (`time_t`); `<= 0` is unset — no real PDF predates 1970.
    pub fn metadata(&self) -> DocumentMetadata {
        let date = |get: unsafe fn(*mut PopplerDocument) -> i64| -> Option<i64> {
            let t = unsafe { get(self.ptr) };
            if t <= 0 {
                None
            } else {
                Some(t)
            }
        };
        DocumentMetadata {
            title: self.doc_string(|ptr| unsafe { poppler_document_get_title(ptr) }),
            author: self.doc_string(|ptr| unsafe { poppler_document_get_author(ptr) }),
            subject: self.doc_string(|ptr| unsafe { poppler_document_get_subject(ptr) }),
            keywords: self.doc_string(|ptr| unsafe { poppler_document_get_keywords(ptr) }),
            creator: self.doc_string(|ptr| unsafe { poppler_document_get_creator(ptr) }),
            producer: self.doc_string(|ptr| unsafe { poppler_document_get_producer(ptr) }),
            creation_date: date(|ptr| unsafe { poppler_document_get_creation_date(ptr) }),
            modification_date: date(|ptr| unsafe { poppler_document_get_modification_date(ptr) }),
        }
    }

    /// Fetch a page. Each call returns a new reference; drop unrefs it.
    pub fn page(&self, index: usize) -> Option<Page> {
        let ptr = unsafe { poppler_document_get_page(self.ptr, index as c_int) };
        if ptr.is_null() {
            None
        } else {
            Some(Page { ptr })
        }
    }

    /// The document outline (table of contents) as a tree of
    /// (title, 0-based page, children). Walked with
    /// `poppler_index_iter_new` / `get_action` / `get_child` /
    /// `next`; the iterator and every action are freed as the walk
    /// goes. Returns an EMPTY vec — never an error — when the
    /// document has no outline (`poppler_index_iter_new` returns
    /// NULL) or no outline entries resolve to a page.
    /// Destinations: explicit dests carry a 1-based `page_num`
    /// (converted here); named dests (`POPPLER_DEST_NAMED`) are
    /// resolved with `poppler_document_find_dest`. An entry whose
    /// destination cannot be resolved is skipped, but its children
    /// are still kept (promoted to this level) — a grouping header
    /// with no dest of its own must not swallow its subtree.
    pub fn outline(&self) -> Vec<OutlineEntry> {
        let iter = unsafe { poppler_index_iter_new(self.ptr) };
        if iter.is_null() {
            return Vec::new();
        }
        let n_pages = self.n_pages();
        let entries = self.walk_index_iter(iter, n_pages, 0);
        unsafe { poppler_index_iter_free(iter) };
        entries
    }

    /// Walk one level of the outline iterator, converting each
    /// sibling (and its children, recursively) to `OutlineEntry`s.
    /// The caller owns `iter` and frees it; child iterators are
    /// freed here.
    fn walk_index_iter(
        &self,
        iter: *mut PopplerIndexIter,
        n_pages: usize,
        depth: usize,
    ) -> Vec<OutlineEntry> {
        let mut out = Vec::new();
        loop {
            let action = unsafe { poppler_index_iter_get_action(iter) };
            let mut entry: Option<OutlineEntry> = None;
            if !action.is_null() {
                let type_ = unsafe { (*action).type_ };
                let title = unsafe {
                    if (*action).title.is_null() {
                        String::new()
                    } else {
                        CStr::from_ptr((*action).title)
                            .to_string_lossy()
                            .into_owned()
                    }
                };
                // Resolve the destination to a 0-based page BEFORE
                // freeing the action: the dest (and its named_dest
                // string) belong to the action.
                let page = if type_ == POPPLER_ACTION_GOTO_DEST {
                    let goto = action as *mut PopplerActionGotoDest;
                    let dest = unsafe { (*goto).dest };
                    self.dest_page(dest, n_pages)
                } else {
                    None
                };
                unsafe { poppler_action_free(action) };
                if let Some(page) = page {
                    entry = Some(OutlineEntry {
                        title,
                        page,
                        children: Vec::new(),
                    });
                }
            }
            // L19: cap recursion depth — a deliberately deep
            // outline must not stack-overflow the UI thread at open.
            // Entries past the cap are flattened away (their parents
            // remain, childless); real outlines are nowhere near 64.
            const MAX_OUTLINE_DEPTH: usize = 64;
            let child = unsafe { poppler_index_iter_get_child(iter) };
            let children = if child.is_null() || depth >= MAX_OUTLINE_DEPTH {
                Vec::new()
            } else {
                let c = self.walk_index_iter(child, n_pages, depth + 1);
                unsafe { poppler_index_iter_free(child) };
                c
            };
            if !child.is_null() && depth >= MAX_OUTLINE_DEPTH {
                unsafe { poppler_index_iter_free(child) };
            }
            match entry {
                Some(mut e) => {
                    e.children = children;
                    out.push(e);
                }
                // Unresolvable entry: keep its children, promoted.
                None => out.extend(children),
            }
            if unsafe { poppler_index_iter_next(iter) } == 0 {
                break;
            }
        }
        out
    }

    /// Resolve a `PopplerDest` to (0-based page, dest type, top),
    /// or `None` when it cannot be resolved. Explicit dests carry a
    /// 1-based `page_num`; named dests are resolved with
    /// `poppler_document_find_dest` (the returned dest is freed
    /// here — it is transfer-full, unlike the dest inside an
    /// action, which `poppler_action_free` owns). `top` is the
    /// dest's vertical position in PDF points (bottom-left origin);
    /// only meaningful for XYZ / FITH / FITR dests — other types
    /// still report a `top` value, but callers must ignore it.
    fn dest_resolved(&self, dest: *mut PopplerDest, n_pages: usize) -> Option<(usize, c_int, f64)> {
        if dest.is_null() || n_pages == 0 {
            return None;
        }
        let (type_, page_num, named) =
            unsafe { ((*dest).type_, (*dest).page_num, (*dest).named_dest) };
        if type_ == POPPLER_DEST_NAMED {
            if named.is_null() {
                return None;
            }
            let resolved = unsafe { poppler_document_find_dest(self.ptr, named) };
            if resolved.is_null() {
                return None;
            }
            let (rtype, rpage, rtop) =
                unsafe { ((*resolved).type_, (*resolved).page_num, (*resolved).top) };
            unsafe { poppler_dest_free(resolved) };
            let page = Self::dest_page_num(rpage, n_pages)?;
            Some((page, rtype, rtop))
        } else {
            let page = Self::dest_page_num(page_num, n_pages)?;
            let top = unsafe { (*dest).top };
            Some((page, type_, top))
        }
    }

    /// Resolve a `PopplerDest` to a 0-based page index, or `None`
    /// when it cannot be resolved. The outline walk's view of
    /// `dest_resolved` — it needs the page only, never the position.
    fn dest_page(&self, dest: *mut PopplerDest, n_pages: usize) -> Option<usize> {
        self.dest_resolved(dest, n_pages).map(|(p, _, _)| p)
    }

    /// Links on `page` (ADR-028): one `Link` per link annotation,
    /// from `poppler_page_get_link_mapping`. Only GOTO_DEST
    /// (in-document, including named dests) and URI actions are
    /// kept; every other action kind is skipped, and a link whose
    /// rect is empty or whose dest cannot be resolved is skipped
    /// too. The mapping list is freed after the walk (its actions
    /// with it — see the FFI note), so every field is read before
    /// freeing. Returns an empty vec for a page with no links —
    /// never an error.
    pub fn page_links(&self, page: usize) -> Vec<Link> {
        let n_pages = self.n_pages();
        let Some(pg) = self.page(page) else {
            return Vec::new();
        };
        let list = unsafe { poppler_page_get_link_mapping(pg.ptr) };
        let mut out = Vec::new();
        let mut node = list;
        while !node.is_null() {
            let mapping = unsafe { (*node).data as *mut PopplerLinkMapping };
            if !mapping.is_null() {
                let (area, action) = unsafe { ((*mapping).area, (*mapping).action) };
                if area.width() > 0.0 && area.height() > 0.0 && !action.is_null() {
                    if let Some(target) = self.link_target(action, n_pages) {
                        out.push(Link { rect: area, target });
                    }
                }
            }
            node = unsafe { (*node).next };
        }
        if !list.is_null() {
            unsafe { poppler_page_free_link_mapping(list) };
        }
        out
    }

    /// The `LinkTarget` for one link-mapping action, or `None` when
    /// the action kind is not one the viewer acts on, or its dest
    /// cannot be resolved. Reads the action's fields only — the
    /// caller owns freeing.
    fn link_target(&self, action: *mut PopplerActionAny, n_pages: usize) -> Option<LinkTarget> {
        let type_ = unsafe { (*action).type_ };
        if type_ == POPPLER_ACTION_GOTO_DEST {
            let goto = action as *mut PopplerActionGotoDest;
            let dest = unsafe { (*goto).dest };
            let (page, dtype, top) = self.dest_resolved(dest, n_pages)?;
            let frac = if dtype == POPPLER_DEST_XYZ
                || dtype == POPPLER_DEST_FITH
                || dtype == POPPLER_DEST_FITR
            {
                let h = self.page(page).map(|p| p.size().1).unwrap_or(0.0);
                Some(dest_top_frac(top, h))
            } else {
                None
            };
            Some(LinkTarget::Internal { page, frac })
        } else if type_ == POPPLER_ACTION_URI {
            let uri = action as *mut PopplerActionUri;
            let ptr = unsafe { (*uri).uri };
            if ptr.is_null() {
                return None;
            }
            let s = unsafe { CStr::from_ptr(ptr).to_string_lossy().into_owned() };
            if s.is_empty() {
                None
            } else {
                Some(LinkTarget::External(s))
            }
        } else {
            None
        }
    }

    /// 1-based Poppler page number → 0-based index, clamped to the
    /// document. `None` for out-of-range numbers (<= 0).
    fn dest_page_num(page_num: c_int, n_pages: usize) -> Option<usize> {
        if page_num < 1 {
            None
        } else {
            Some((page_num as usize - 1).min(n_pages - 1))
        }
    }
}

impl Drop for Document {
    fn drop(&mut self) {
        unsafe { g_object_unref(self.ptr as *mut std::ffi::c_void) };
    }
}

/// One page of a document.
pub struct Page {
    ptr: *mut PopplerPage,
}

impl Page {
    /// Page size in PDF points (1/72 inch).
    pub fn size(&self) -> (f64, f64) {
        let mut w: c_double = 0.0;
        let mut h: c_double = 0.0;
        unsafe { poppler_page_get_size(self.ptr, &mut w, &mut h) };
        (w, h)
    }

    /// Full text of the page (layout order, no positions).
    pub fn text(&self) -> String {
        let ptr = unsafe { poppler_page_get_text(self.ptr) };
        if ptr.is_null() {
            return String::new();
        }
        let s = unsafe { CStr::from_ptr(ptr).to_string_lossy().into_owned() };
        unsafe { g_free(ptr as *mut std::ffi::c_void) };
        s
    }

    /// Per-character layout rects for this page, in PDF points (origin
    /// bottom-left), one rect per character of `text()` in the same order.
    /// Returns `None` if Poppler fails or hands back no rectangles.
    /// Callers must NOT assume `len == text().chars().count()` — check
    /// before zipping; the counts can differ (see ADR-011).
    pub fn text_layout(&self) -> Option<Vec<Rect>> {
        let mut rects: *mut Rect = std::ptr::null_mut();
        let mut n: c_uint = 0;
        let ok = unsafe { poppler_page_get_text_layout(self.ptr, &mut rects, &mut n) };
        if ok == 0 || rects.is_null() || n == 0 {
            return None;
        }
        let mut v = unsafe { std::slice::from_raw_parts(rects, n as usize) }.to_vec();
        unsafe { g_free(rects as *mut std::ffi::c_void) };
        // Poppler hands layout rects back with origin TOP-left (y grows
        // downward); find_text and everything else in this crate uses PDF
        // points with origin BOTTOM-left. Flip y here, at the FFI
        // boundary, so all callers see one consistent frame — otherwise
        // a drag near the top of the page selects text near the bottom
        // (step-18 failure, 2026-12-10: "Compiler" rect selected
        // "mismatch)\n"). See ADR-011.
        let (_, h) = self.size();
        for r in &mut v {
            let (y1, y2) = (h - r.y2, h - r.y1);
            r.y1 = y1;
            r.y2 = y2;
        }
        Some(v)
    }

    /// Find `query` on this page, honouring match-case (ADR-057). Returns one rect per match, in PDF points
    /// (origin bottom-left). Case-insensitive (Poppler's default for
    /// `poppler_page_find_text`).
    pub fn find(&self, query: &str) -> Vec<Rect> {
        self.find_with_options(query, false)
    }

    pub fn find_with_options(&self, query: &str, match_case: bool) -> Vec<Rect> {
        let Ok(q) = CString::new(query) else {
            return Vec::new();
        };
        let list = unsafe {
            poppler_page_find_text_with_options(self.ptr, q.as_ptr(), find_flags(match_case))
        };
        let mut out = Vec::new();
        let mut node = list;
        while !node.is_null() {
            let rect_ptr = unsafe { (*node).data as *mut Rect };
            if !rect_ptr.is_null() {
                out.push(unsafe { *rect_ptr });
                unsafe { poppler_rectangle_free(rect_ptr) };
            }
            node = unsafe { (*node).next };
        }
        if !list.is_null() {
            unsafe { g_list_free(list) };
        }
        out
    }

    /// Render the page to an RGBA image. `scale` is pixels per PDF point
    /// (e.g. 200 DPI => 200/72 = 2.78). `rotation` is quarter-turns
    /// clockwise (0..=3, normalised); the returned image is the ROTATED
    /// page — dimensions swapped at 90/270 — so callers map
    /// coordinates in the rotated frame (`rotate_point`,
    /// `rotated_page_size`). The page is painted on white first, so the
    /// result is opaque.
    ///
    /// Failure is NOT silent (ADR-016): `poppler_page_render` returns
    /// void in the C API, so there is no return value to check — the
    /// Cairo status is checked after the render instead
    /// (`Context::status` + `Surface::status`). A failed render returns
    /// `Err`, and the canvas shows "Could not render page" rather
    /// than a blank white page. A genuinely blank page still renders
    /// `Ok` (white pixels, status OK) — blankness is NOT treated as
    /// failure, because real documents contain blank pages.
    ///
    /// This returns pixels only — the caller uploads them to a texture
    /// on the main thread (`RenderedImage::to_color_image`). It runs
    /// both on the main thread (synchronous fallback) and on the
    /// render worker thread (ADR-013), each time on a `Page` from
    /// that thread's own `Document`; the `Page` is created and
    /// dropped on the calling thread and never shared.
    pub fn render(&self, scale: f64, rotation: u8) -> Result<RenderedImage, String> {
        let raw = self.render_raw(scale)?;
        // L15: rotation + BGRA->RGBA conversion fused into one pass
        // over one output buffer (was: surface copy -> rotation
        // buffer -> RGBA buffer, three full-size copies; at 400%
        // ~90 MB of transient allocations per page). Byte-identical
        // to the two-step path — pinned by unit test.
        let (width, height, rgba) =
            bgra_to_rgba_rotated(&raw.bgra, raw.stride, raw.width, raw.height, rotation);
        Ok(RenderedImage {
            width,
            height,
            rgba,
        })
    }

    /// Render the page to raw Cairo bytes (unrotated): BGRA,
    /// premultiplied alpha, row-major, `stride` bytes per row (which
    /// may exceed `width * 4` — Cairo pads rows). The white paint +
    /// Poppler render happen here, and the Cairo status is checked
    /// after the render (see `render()`): a failure surfaces as `Err`.
    fn render_raw(&self, scale: f64) -> Result<RawSurface, String> {
        let (w_pt, h_pt) = self.size();
        let w_px = (w_pt * scale).round().max(1.0) as i32;
        let h_px = (h_pt * scale).round().max(1.0) as i32;
        let mut surface = cairo::ImageSurface::create(cairo::Format::ARgb32, w_px, h_px)
            .map_err(|e| format!("cairo surface: {e:?}"))?;
        {
            // The Context borrows the surface; it must be dropped before
            // surface.data() (cairo-rs refuses non-exclusive access).
            let ctx = cairo::Context::new(&surface).map_err(|e| format!("cairo context: {e:?}"))?;
            ctx.set_source_rgb(1.0, 1.0, 1.0);
            ctx.paint().map_err(|e| format!("cairo paint: {e:?}"))?;
            ctx.scale(scale, scale);
            unsafe { poppler_page_render(self.ptr, ctx.to_raw_none()) };
            // poppler_page_render returns void — this status check is
            // the only render-failure signal (ADR-016). Without it a
            // failed render would come back as a silent white page.
            ctx.status()
                .map_err(|e| format!("cairo render failed: {e:?}"))?;
        }
        surface.flush();
        surface
            .status()
            .map_err(|e| format!("cairo surface failed: {e:?}"))?;
        let stride = surface.stride() as usize;
        let data = surface
            .data()
            .map_err(|e| format!("cairo surface data: {e:?}"))?;
        Ok(RawSurface {
            width: w_px as usize,
            height: h_px as usize,
            stride,
            bgra: data.to_vec(),
        })
    }

    /// Render the page straight to a PNG file (used by `--dump-page`).
    /// Unrotated; the Cairo status is checked after the render, like
    /// `render_raw` (ADR-016).
    pub fn render_to_png(&self, scale: f64, out: &Path) -> Result<(), String> {
        let (w_pt, h_pt) = self.size();
        let w_px = (w_pt * scale).round().max(1.0) as i32;
        let h_px = (h_pt * scale).round().max(1.0) as i32;
        let surface = cairo::ImageSurface::create(cairo::Format::ARgb32, w_px, h_px)
            .map_err(|e| format!("cairo surface: {e:?}"))?;
        {
            let ctx = cairo::Context::new(&surface).map_err(|e| format!("cairo context: {e:?}"))?;
            ctx.set_source_rgb(1.0, 1.0, 1.0);
            ctx.paint().map_err(|e| format!("cairo paint: {e:?}"))?;
            ctx.scale(scale, scale);
            unsafe { poppler_page_render(self.ptr, ctx.to_raw_none()) };
            ctx.status()
                .map_err(|e| format!("cairo render failed: {e:?}"))?;
        }
        let mut file =
            std::fs::File::create(out).map_err(|e| format!("create {}: {e}", out.display()))?;
        surface
            .write_to_png(&mut file)
            .map_err(|e| format!("write PNG: {e:?}"))?;
        Ok(())
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        unsafe { g_object_unref(self.ptr as *mut std::ffi::c_void) };
    }
}

/// Raw Cairo bytes for one rendered page (unrotated): BGRA,
/// premultiplied alpha, row-major. `stride` may exceed `width * 4`
/// (Cairo pads rows); `bgra.len() == stride * height`.
struct RawSurface {
    width: usize,
    height: usize,
    stride: usize,
    bgra: Vec<u8>,
}

/// Cairo ARgb32 on little-endian is BGRA, premultiplied alpha.
/// Convert to unpremultiplied RGBA. After the white paint the alpha
/// is 255 everywhere, so the common case is opaque — but unpremultiply
/// defensively anyway (a page can paint translucent content).
///
/// Fast row path (ADR-016): when a whole row is opaque (alpha 255
/// throughout), the per-pixel branches and float math are skipped
/// entirely — a tight channel-swap copy instead. Rows with any
/// partial alpha take the old per-pixel path. The output is
/// byte-identical to the old path: the unit test in this file compares
/// this function against a verbatim copy of the old loop on synthetic
/// and random buffers, and the render probe compares both on a real
/// page's bytes.
fn bgra_to_rgba(data: &[u8], stride: usize, width: usize, height: usize) -> Vec<u8> {
    let mut rgba = vec![0u8; width * height * 4];
    for y in 0..height {
        let row = &data[y * stride..y * stride + width * 4];
        let out_row = &mut rgba[y * width * 4..(y + 1) * width * 4];
        // Opaque row? (alpha is every 4th byte, starting at offset 3.)
        if row.iter().skip(3).step_by(4).all(|&a| a == 255) {
            for x in 0..width {
                out_row[x * 4] = row[x * 4 + 2];
                out_row[x * 4 + 1] = row[x * 4 + 1];
                out_row[x * 4 + 2] = row[x * 4];
                out_row[x * 4 + 3] = 255;
            }
        } else {
            for x in 0..width {
                let (b, g, r, a) = (row[x * 4], row[x * 4 + 1], row[x * 4 + 2], row[x * 4 + 3]);
                let o = x * 4;
                if a == 0 {
                    out_row[o] = 255;
                    out_row[o + 1] = 255;
                    out_row[o + 2] = 255;
                    out_row[o + 3] = 0;
                } else if a == 255 {
                    out_row[o] = r;
                    out_row[o + 1] = g;
                    out_row[o + 2] = b;
                    out_row[o + 3] = 255;
                } else {
                    let inv = 255.0 / a as f32;
                    out_row[o] = ((r as f32 * inv).round() as u32).min(255) as u8;
                    out_row[o + 1] = ((g as f32 * inv).round() as u32).min(255) as u8;
                    out_row[o + 2] = ((b as f32 * inv).round() as u32).min(255) as u8;
                    out_row[o + 3] = a;
                }
            }
        }
    }
    rgba
}

/// Fused rotation + BGRA->RGBA conversion (L15): one pass, one
/// output buffer. Rotation 0 delegates to `bgra_to_rgba` (keeping
/// its opaque-row fast path); rotated output writes each converted
/// pixel straight to its rotated position, with the same
/// unpremultiply semantics. Returns (width, height, rgba).
fn bgra_to_rgba_rotated(
    data: &[u8],
    stride: usize,
    width: usize,
    height: usize,
    rotation: u8,
) -> (usize, usize, Vec<u8>) {
    let rot = normalise_rotation(rotation);
    if rot == 0 {
        return (width, height, bgra_to_rgba(data, stride, width, height));
    }
    let (nw, nh) = if rot % 2 == 1 {
        (height, width)
    } else {
        (width, height)
    };
    let mut rgba = vec![0u8; nw * nh * 4];
    for v2 in 0..nh {
        for u2 in 0..nw {
            // Same source mapping as rotate_4byte.
            let (u, v) = match rot {
                1 => (v2, height - 1 - u2),
                2 => (width - 1 - u2, height - 1 - v2),
                _ => (width - 1 - v2, u2),
            };
            let src = &data[v * stride + u * 4..v * stride + u * 4 + 4];
            let (b, g, r, a) = (src[0], src[1], src[2], src[3]);
            let o = (v2 * nw + u2) * 4;
            if a == 0 {
                rgba[o] = 255;
                rgba[o + 1] = 255;
                rgba[o + 2] = 255;
                rgba[o + 3] = 0;
            } else if a == 255 {
                rgba[o] = r;
                rgba[o + 1] = g;
                rgba[o + 2] = b;
                rgba[o + 3] = 255;
            } else {
                let inv = 255.0 / a as f32;
                rgba[o] = ((r as f32 * inv).round() as u32).min(255) as u8;
                rgba[o + 1] = ((g as f32 * inv).round() as u32).min(255) as u8;
                rgba[o + 2] = ((b as f32 * inv).round() as u32).min(255) as u8;
                rgba[o + 3] = a;
            }
        }
    }
    (nw, nh, rgba)
}

/// Rotate a 4-bytes-per-pixel image (BGRA or RGBA — the permutation
/// does not care about channel order) by quarter-turns clockwise.
/// Returns (new width, new height, new stride, new bytes); the output
/// is tightly packed (`stride == width * 4`). Rotation 0 returns the
/// input unchanged. Pixel mapping (u right, v down, 0-based): 90 CW
/// dest(u', v') = src(v', h-1-u'); 180 dest = src(w-1-u', h-1-v');
/// 270 CW dest(u', v') = src(w-1-v', u'). Pure, unit-tested —
/// including the 4x round-trip identity.
fn rotate_4byte(
    data: &[u8],
    width: usize,
    height: usize,
    stride: usize,
    rotation: u8,
) -> (usize, usize, usize, Vec<u8>) {
    match normalise_rotation(rotation) {
        0 => (width, height, stride, data.to_vec()),
        rot => {
            let (nw, nh) = if rot % 2 == 1 {
                (height, width)
            } else {
                (width, height)
            };
            let mut out = vec![0u8; nw * nh * 4];
            for v2 in 0..nh {
                for u2 in 0..nw {
                    let (u, v) = match rot {
                        1 => (v2, height - 1 - u2),
                        2 => (width - 1 - u2, height - 1 - v2),
                        _ => (width - 1 - v2, u2),
                    };
                    let src = &data[v * stride + u * 4..v * stride + u * 4 + 4];
                    let dst = &mut out[(v2 * nw + u2) * 4..(v2 * nw + u2) * 4 + 4];
                    dst.copy_from_slice(src);
                }
            }
            (nw, nh, nw * 4, out)
        }
    }
}

/// Rotate tightly-packed RGBA bytes by quarter-turns clockwise.
/// Returns (new width, new height, new bytes). The probe in
/// tests/render_test.rs uses this to check `Page::render`'s rotation
/// against an independent rotation of the unrotated render.
pub fn rotate_rgba(
    rgba: &[u8],
    width: usize,
    height: usize,
    rotation: u8,
) -> (usize, usize, Vec<u8>) {
    let (w, h, _, bytes) = rotate_4byte(rgba, width, height, width * 4, rotation);
    (w, h, bytes)
}

/// A rendered page: unpremultiplied RGBA bytes, row-major.
pub struct RenderedImage {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

/// Dark-PDF remap endpoints (ADR-064, sampled 2026-12-12 from
/// Urbish's Folio dark-theme reference; supersedes the
/// ADR-059 grey-84 / white-255 endpoints): page white maps to
/// the sampled page background #262626, black text maps to the
/// sampled page heading text #e4e7ec, mid-tones interpolate
/// linearly between the endpoints, saturated figures keep hue
/// at 0.85 saturation so they stop glowing. #e4e7ec on
/// #262626 is ~7.8:1 contrast — comfortable for long reading,
/// well past AA (unit-tested in app.rs token test).
pub const DARK_PDF_PAGE_BG: [u8; 3] = [0x26, 0x26, 0x26];
pub const DARK_PDF_TEXT: [u8; 3] = [0xe4, 0xe7, 0xec];
/// Lightness band of the endpoints: 38/255 ..= 232/255 (the
/// HSL lightness of #e4e7ec is (180+198)/2 = 189).
pub const DARK_PDF_L_MIN: f32 = 38.0 / 255.0;
pub const DARK_PDF_L_MAX: f32 = 232.0 / 255.0;
const DARK_PDF_SATURATION: f32 = 0.85;

/// Endpoint interpolation for a grey/tinted pixel: `t` is the
/// inverted lightness (0 = original white -> page background,
/// 1 = original black -> text colour). Pure.
fn dark_pdf_endpoint_lerp(t: f32) -> (u8, u8, u8) {
    let t = t.clamp(0.0, 1.0);
    let mix = |bg: u8, fg: u8| (bg as f32 + (fg as f32 - bg as f32) * t).round() as u8;
    (
        mix(DARK_PDF_PAGE_BG[0], DARK_PDF_TEXT[0]),
        mix(DARK_PDF_PAGE_BG[1], DARK_PDF_TEXT[1]),
        mix(DARK_PDF_PAGE_BG[2], DARK_PDF_TEXT[2]),
    )
}

/// Map an inverted lightness into the soft dark band. Pure.
pub fn dark_pdf_lightness(inverted_l: f32) -> f32 {
    DARK_PDF_L_MIN + inverted_l.clamp(0.0, 1.0) * (DARK_PDF_L_MAX - DARK_PDF_L_MIN)
}

/// Invert a rendered page's luminance only, preserving hue
/// (ADR-026, endpoints re-sampled by ADR-064): black text on
/// white becomes #e4e7ec text on a #262626 page, and a red
/// diagram stays reddish instead of turning cyan (the naive
/// per-channel `255 - v` invert flips the hue — red becomes
/// cyan — which is exactly what "radioactive figures" means).
///
/// Per pixel: grey pixels (`r == g == b`, the overwhelming
/// majority of a text page) interpolate directly between the
/// endpoint colours. Coloured pixels go RGB -> HSL,
/// `L' = dark_pdf_lightness(1 - L)`, saturation scaled by
/// 0.85, back to RGB, then blend toward the endpoint
/// interpolation by chroma: HSL saturation is normalised, so
/// a near-white tint (tiny chroma, saturation ~1) would
/// otherwise land as a strongly saturated dark colour and
/// fight the endpoints. Chroma >= 0.5 keeps the full HSL
/// result; near-grey tints fade to the endpoint ramp. Alpha
/// is untouched. The buffer length must be a multiple of 4
/// (RGBA). Note the compression means double inversion no
/// longer returns the original — it is a one-way softening.
pub fn invert_luminance_rgba(rgba: &mut [u8]) {
    debug_assert_eq!(rgba.len() % 4, 0);
    for px in rgba.as_chunks_mut::<4>().0 {
        let (r, g, b) = (px[0], px[1], px[2]);
        if r == g && g == b {
            // Grey fast path: endpoint interpolation, exact at
            // white -> #262626 and black -> #e4e7ec.
            let (r2, g2, b2) = dark_pdf_endpoint_lerp(1.0 - r as f32 / 255.0);
            px[0] = r2;
            px[1] = g2;
            px[2] = b2;
        } else {
            let (h, s, l) = rgb_to_hsl(r, g, b);
            let (hr, hg, hb) = hsl_to_rgb(h, s * DARK_PDF_SATURATION, dark_pdf_lightness(1.0 - l));
            let chroma = (r.max(g).max(b) - r.min(g).min(b)) as f32 / 255.0;
            let w = (chroma * 2.0).min(1.0);
            let (er, eg, eb) = dark_pdf_endpoint_lerp(1.0 - l);
            let blend = |e: u8, c: u8| (e as f32 * (1.0 - w) + c as f32 * w).round() as u8;
            px[0] = blend(er, hr);
            px[1] = blend(eg, hg);
            px[2] = blend(eb, hb);
        }
        // Alpha untouched.
    }
}

/// RGB (0..=255 each) -> HSL: hue in degrees [0, 360), saturation
/// and lightness in [0, 1]. Standard conversion; grey (max == min)
/// reports hue 0, saturation 0.
fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let c = max - min;
    let l = (max + min) / 2.0;
    if c == 0.0 {
        return (0.0, 0.0, l);
    }
    let s = c / (1.0 - (2.0 * l - 1.0).abs());
    let h = if max == r {
        60.0 * ((g - b) / c).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / c + 2.0)
    } else {
        60.0 * ((r - g) / c + 4.0)
    };
    (h, s, l)
}

/// HSL (hue in degrees [0, 360), saturation/lightness in [0, 1]) ->
/// RGB (0..=255 each). Standard conversion.
fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match ((h / 60.0).floor() as u32) % 6 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let to_u8 = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    (to_u8(r), to_u8(g), to_u8(b))
}

impl RenderedImage {
    pub fn to_color_image(&self) -> egui::ColorImage {
        egui::ColorImage::from_rgba_unmultiplied([self.width, self.height], &self.rgba)
    }
}

/// Normalise a Windows path into the part of a `file://` URI that
/// follows the scheme, before percent-encoding:
///
/// - `C:\Users\a b.pdf`      -> `/C:/Users/a b.pdf`
///   (so the URI is `file:///C:/Users/a%20b.pdf`)
/// - `\\?\C:\Users\a.pdf`    -> `/C:/Users/a.pdf`
///   (the verbatim prefix `canonicalize` returns is stripped)
/// - `\\server\share\a.pdf`  -> `server/share/a.pdf`
///   (so the URI is `file://server/share/a.pdf`)
/// - `\\?\UNC\server\share`  -> `server/share`
///
/// Pure string work, unit-tested on every platform; only called on
/// non-Unix (hence the `test` arm of the cfg).
#[cfg(any(not(unix), test))]
fn windows_path_for_uri(path: &str) -> String {
    let slashed = path.replace('\\', "/");
    // Verbatim UNC: //?/UNC/server/share/... is the UNC path
    // //server/share/... in disguise.
    if let Some(rest) = slashed.strip_prefix("//?/UNC/") {
        return rest.to_string();
    }
    // Verbatim drive path: //?/C:/... is just C:/... .
    let stripped = slashed.strip_prefix("//?/").unwrap_or(&slashed);
    // UNC: //server/share/... — the authority goes straight after
    // "file://", so drop the leading slashes.
    if let Some(rest) = stripped.strip_prefix("//") {
        return rest.to_string();
    }
    // Drive letter: C:/... needs a leading slash in a file URI.
    let bytes = stripped.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return format!("/{stripped}");
    }
    stripped.to_string()
}

/// Build a `file://` URI, percent-encoding everything except the safe set.
/// (Poppler takes a URI, not a bare path — spaces and non-ASCII must be encoded.)
fn path_to_file_uri(path: &Path) -> String {
    // F12: percent-encode the RAW path bytes. The old lossy string
    // turned every invalid byte into U+FFFD before encoding, so a
    // non-UTF-8 filename reached Poppler as a different (nonexistent)
    // file. Unix paths are bytes; the URI must carry those bytes.
    #[cfg(unix)]
    let bytes: Vec<u8> = {
        use std::os::unix::ffi::OsStrExt;
        path.as_os_str().as_bytes().to_vec()
    };
    // Windows paths are UTF-16; the lossy UTF-8 form is what
    // Poppler/GLib expect in a URI, once backslashes, the drive
    // letter and any verbatim/UNC prefix are normalised.
    #[cfg(not(unix))]
    let bytes: Vec<u8> = windows_path_for_uri(&path.to_string_lossy()).into_bytes();
    let mut out = String::with_capacity(bytes.len() + 7);
    out.push_str("file://");
    for &b in &bytes {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'.' | b'-' | b'_' | b'~' | b':' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// PopplerFindFlags for a search (ADR-057): POPPLER_FIND_DEFAULT
/// (0) or POPPLER_FIND_CASE_SENSITIVE (1<<0) — values from
/// poppler.h. Pure, unit-tested.
fn find_flags(match_case: bool) -> c_int {
    if match_case {
        1
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_flags_match_case_mapping() {
        // POPPLER_FIND_DEFAULT=0, CASE_SENSITIVE=1<<0 (poppler.h).
        assert_eq!(find_flags(false), 0);
        assert_eq!(find_flags(true), 1);
    }

    /// Synthetic nested tree: A(2 children, B has 1 child) + C (leaf).
    fn fake_tree() -> Vec<OutlineEntry> {
        vec![
            OutlineEntry {
                title: "A".to_string(),
                page: 0,
                children: vec![
                    OutlineEntry {
                        title: "A1".to_string(),
                        page: 1,
                        children: vec![],
                    },
                    OutlineEntry {
                        title: "B".to_string(),
                        page: 2,
                        children: vec![OutlineEntry {
                            title: "B1".to_string(),
                            page: 3,
                            children: vec![],
                        }],
                    },
                ],
            },
            OutlineEntry {
                title: "C".to_string(),
                page: 4,
                children: vec![],
            },
        ]
    }

    #[test]
    fn dest_top_frac_maps_top_to_fraction() {
        // Letter page (792pt): a dest top at the page top lands
        // frac 0.0, mid-page lands ~0.5, the bottom lands 1.0.
        assert!((dest_top_frac(792.0, 792.0) - 0.0).abs() < 1e-6);
        assert!((dest_top_frac(500.0, 792.0) - (292.0 / 792.0)).abs() < 1e-6);
        assert!((dest_top_frac(396.0, 792.0) - 0.5).abs() < 1e-6);
        assert!((dest_top_frac(0.0, 792.0) - 1.0).abs() < 1e-6);
        // Out-of-range tops clamp onto the page, never past it.
        assert!((dest_top_frac(900.0, 792.0) - 0.0).abs() < 1e-6);
        assert!((dest_top_frac(-50.0, 792.0) - 1.0).abs() < 1e-6);
        // Degenerate page height: no position, land on the top.
        assert!((dest_top_frac(500.0, 0.0) - 0.0).abs() < 1e-6);
    }

    #[test]
    fn outline_count_counts_subtree() {
        let tree = fake_tree();
        assert_eq!(outline_count(&tree), 5);
        assert_eq!(tree[0].count(), 4);
        assert_eq!(tree[1].count(), 1);
        assert_eq!(outline_count(&[]), 0);
    }

    #[test]
    fn outline_first_leaf_is_depth_first() {
        let tree = fake_tree();
        assert_eq!(outline_first_leaf(&tree).unwrap().title, "A1");
        assert_eq!(tree[0].first_leaf().unwrap().title, "A1");
        assert_eq!(tree[1].first_leaf().unwrap().title, "C");
        assert!(outline_first_leaf(&[]).is_none());
    }

    #[test]
    fn outline_entry_at_paths() {
        let tree = fake_tree();
        assert_eq!(outline_entry_at(&tree, &[0]).unwrap().title, "A");
        assert_eq!(outline_entry_at(&tree, &[0, 1, 0]).unwrap().title, "B1");
        assert_eq!(outline_entry_at(&tree, &[0, 1, 0]).unwrap().page, 3);
        assert_eq!(outline_entry_at(&tree, &[1]).unwrap().title, "C");
        assert!(outline_entry_at(&tree, &[]).is_none());
        assert!(outline_entry_at(&tree, &[2]).is_none());
        assert!(outline_entry_at(&tree, &[0, 5]).is_none());
        assert!(outline_entry_at(&tree, &[0, 0, 0]).is_none());
    }

    // --- TOC sync page map + deepest-entry oracle (ADR-022) --------
    // fake_tree(): A p.0 [A1 p.1, B p.2 [B1 p.3]], C p.4 — 6 pages.

    #[test]
    fn outline_page_map_nested() {
        let map = outline_page_map(&fake_tree(), 6);
        assert_eq!(map.len(), 6);
        assert_eq!(map[0].as_deref(), Some([0].as_slice()));
        assert_eq!(map[1].as_deref(), Some([0, 0].as_slice()));
        assert_eq!(map[2].as_deref(), Some([0, 1].as_slice()));
        assert_eq!(map[3].as_deref(), Some([0, 1, 0].as_slice()));
        assert_eq!(map[4].as_deref(), Some([1].as_slice()));
        // Past the last entry the last entry stays current.
        assert_eq!(map[5].as_deref(), Some([1].as_slice()));
    }

    #[test]
    fn outline_page_map_empty() {
        assert_eq!(outline_page_map(&[], 5), vec![None; 5]);
        assert!(outline_page_map(&fake_tree(), 0).is_empty());
    }

    #[test]
    fn outline_page_map_skips_out_of_range() {
        let tree = vec![
            OutlineEntry {
                title: "A".to_string(),
                page: 0,
                children: vec![],
            },
            OutlineEntry {
                title: "Beyond".to_string(),
                page: 99,
                children: vec![],
            },
        ];
        let map = outline_page_map(&tree, 3);
        assert_eq!(map, vec![Some(vec![0]), Some(vec![0]), Some(vec![0])]);
    }

    #[test]
    fn outline_page_map_equal_pages_deepest_wins() {
        // Parent and child starting on the same page: the child is
        // the more specific entry for that page.
        let tree = vec![OutlineEntry {
            title: "A".to_string(),
            page: 2,
            children: vec![OutlineEntry {
                title: "A1".to_string(),
                page: 2,
                children: vec![],
            }],
        }];
        let map = outline_page_map(&tree, 5);
        assert_eq!(map[0], None);
        assert_eq!(map[1], None);
        assert_eq!(map[2].as_deref(), Some([0, 0].as_slice()));
        assert_eq!(map[4].as_deref(), Some([0, 0].as_slice()));
    }

    #[test]
    fn deepest_outline_path_none_before_first() {
        let tree = vec![OutlineEntry {
            title: "Late".to_string(),
            page: 2,
            children: vec![],
        }];
        assert_eq!(deepest_outline_path(&tree, 0), None);
        assert_eq!(deepest_outline_path(&tree, 1), None);
        assert_eq!(deepest_outline_path(&tree, 2), Some(vec![0]));
        assert_eq!(deepest_outline_path(&[], 0), None);
    }

    #[test]
    fn deepest_outline_path_matches_map() {
        // The precomputed map and the independent tree-walk oracle
        // must agree on every page of every well-formed tree — the
        // self-test checks the app's map against this oracle.
        for (tree, n_pages) in [
            (fake_tree(), 6),
            (
                vec![
                    OutlineEntry {
                        title: "Ch1".to_string(),
                        page: 0,
                        children: vec![
                            OutlineEntry {
                                title: "S1".to_string(),
                                page: 0,
                                children: vec![],
                            },
                            OutlineEntry {
                                title: "S2".to_string(),
                                page: 5,
                                children: vec![OutlineEntry {
                                    title: "S2a".to_string(),
                                    page: 7,
                                    children: vec![],
                                }],
                            },
                        ],
                    },
                    OutlineEntry {
                        title: "Ch2".to_string(),
                        page: 10,
                        children: vec![],
                    },
                ],
                12,
            ),
        ] {
            let map = outline_page_map(&tree, n_pages);
            for (p, entry) in map.iter().enumerate() {
                assert_eq!(entry, &deepest_outline_path(&tree, p), "page {p} disagrees");
            }
        }
    }

    // --- rotation (ADR-016) -------------------------------------------
    // Page 100 wide x 200 tall. Corners: bottom-left (0,0),
    // bottom-right (100,0), top-left (0,200), top-right (100,200).

    #[test]
    fn rotate_point_moves_corners() {
        // 90 CW: bottom-left -> top-left, top-right -> bottom-right.
        assert_eq!(rotate_point(0.0, 0.0, 100.0, 200.0, 1), (0.0, 100.0));
        assert_eq!(rotate_point(100.0, 200.0, 100.0, 200.0, 1), (200.0, 0.0));
        assert_eq!(rotate_point(100.0, 0.0, 100.0, 200.0, 1), (0.0, 0.0));
        assert_eq!(rotate_point(0.0, 200.0, 100.0, 200.0, 1), (200.0, 100.0));
        // 180: opposite corners swap.
        assert_eq!(rotate_point(0.0, 0.0, 100.0, 200.0, 2), (100.0, 200.0));
        assert_eq!(rotate_point(100.0, 200.0, 100.0, 200.0, 2), (0.0, 0.0));
        // 270 CW (= 90 CCW): bottom-left -> bottom-right.
        assert_eq!(rotate_point(0.0, 0.0, 100.0, 200.0, 3), (200.0, 0.0));
        assert_eq!(rotate_point(100.0, 200.0, 100.0, 200.0, 3), (0.0, 100.0));
        // 0 and 4+ normalise to identity.
        assert_eq!(rotate_point(37.5, 123.25, 100.0, 200.0, 0), (37.5, 123.25));
        assert_eq!(rotate_point(37.5, 123.25, 100.0, 200.0, 4), (37.5, 123.25));
        assert_eq!(rotate_point(37.5, 123.25, 100.0, 200.0, 5), (123.25, 62.5));
        // Rotated sizes: 90/270 swap, 0/180 keep.
        assert_eq!(rotated_page_size(100.0, 200.0, 1), (200.0, 100.0));
        assert_eq!(rotated_page_size(100.0, 200.0, 2), (100.0, 200.0));
        assert_eq!(rotated_page_size(100.0, 200.0, 3), (200.0, 100.0));
    }

    #[test]
    fn rotate_point_round_trips() {
        let pts = [
            (0.0, 0.0),
            (100.0, 200.0),
            (37.5, 123.25),
            (100.0, 0.0),
            (0.0, 200.0),
            (50.0, 100.0),
        ];
        for rot in 0..4u8 {
            for &(x, y) in &pts {
                let (rx, ry) = rotate_point(x, y, 100.0, 200.0, rot);
                // The rotated point must lie inside the rotated page.
                let (rw, rh) = rotated_page_size(100.0, 200.0, rot);
                assert!(
                    rx >= 0.0 && rx <= rw && ry >= 0.0 && ry <= rh,
                    "rot {rot} moved ({x},{y}) outside the rotated page: ({rx},{ry})"
                );
                let (ux, uy) = unrotate_point(rx, ry, 100.0, 200.0, rot);
                assert!(
                    (ux - x).abs() < 1e-9 && (uy - y).abs() < 1e-9,
                    "rot {rot} round-trip failed: ({x},{y}) -> ({rx},{ry}) -> ({ux},{uy})"
                );
            }
        }
    }

    #[test]
    fn rotate_rect_stays_inside_rotated_page() {
        let r = Rect {
            x1: 10.0,
            y1: 20.0,
            x2: 30.0,
            y2: 40.0,
        };
        // rot 1: corners (10,20)->(20,90), (30,40)->(40,70).
        let rr = rotate_rect(r, 100.0, 200.0, 1);
        assert_eq!(
            rr,
            Rect {
                x1: 20.0,
                y1: 70.0,
                x2: 40.0,
                y2: 90.0,
            }
        );
        assert!(
            rr.x2 <= 200.0 && rr.y2 <= 100.0,
            "rotated rect escapes the page: {rr:?}"
        );
        // rot 0 is the identity.
        assert_eq!(rotate_rect(r, 100.0, 200.0, 0), r);
        // rot 2 flips both axes.
        assert_eq!(
            rotate_rect(r, 100.0, 200.0, 2),
            Rect {
                x1: 70.0,
                y1: 160.0,
                x2: 90.0,
                y2: 180.0,
            }
        );
    }

    /// 2 wide x 3 tall image; pixel (u, v) holds [u, v, 0, 255] so
    /// every pixel's origin is readable after rotation.
    fn fake_pixels_2x3() -> Vec<u8> {
        let mut v = Vec::new();
        for y in 0..3 {
            for x in 0..2 {
                v.extend_from_slice(&[x as u8, y as u8, 0, 255]);
            }
        }
        v
    }

    #[test]
    fn rotate_4byte_moves_pixels_and_round_trips() {
        let src = fake_pixels_2x3();
        // 90 CW: 3 wide x 2 tall; dest(0,0) = src(0,2) = [0,2,0,255].
        let (w, h, _, r1) = rotate_4byte(&src, 2, 3, 8, 1);
        assert_eq!((w, h), (3, 2));
        assert_eq!(&r1[0..4], &[0, 2, 0, 255]);
        // dest(2,1) = src(1,0) = [1,0,0,255] (pixel 5 of a 3-wide row).
        assert_eq!(&r1[20..24], &[1, 0, 0, 255]);
        // 180: 2x3; dest(0,0) = src(1,2).
        let (_, _, _, r2) = rotate_4byte(&src, 2, 3, 8, 2);
        assert_eq!(&r2[0..4], &[1, 2, 0, 255]);
        // 270 CW: 3x2; dest(0,0) = src(1,0).
        let (_, _, _, r3) = rotate_4byte(&src, 2, 3, 8, 3);
        assert_eq!(&r3[0..4], &[1, 0, 0, 255]);
        // Four quarter-turns return the original bytes exactly
        // (r1 is already turn 1; three more complete the circle).
        let (_, _, _, r4) = rotate_4byte(&r1, 3, 2, 12, 1);
        let (_, _, _, r5) = rotate_4byte(&r4, 2, 3, 8, 1);
        let (_, _, _, back) = rotate_4byte(&r5, 3, 2, 12, 1);
        assert_eq!(back, src, "4x 90-degree rotation must be the identity");
        // Rotation 0 returns the input unchanged.
        let (_, _, _, same) = rotate_4byte(&src, 2, 3, 8, 0);
        assert_eq!(same, src);
    }

    /// Verbatim copy of the pre-ADR-016 per-pixel unpremultiply loop
    /// (the code `bgra_to_rgba` replaced). The fast row path must
    /// produce byte-identical output to this on every input — that is
    /// the identity proof, not an eyeball check.
    fn bgra_to_rgba_reference(data: &[u8], stride: usize, width: usize, height: usize) -> Vec<u8> {
        let mut rgba = vec![0u8; width * height * 4];
        for y in 0..height {
            let row = &data[y * stride..y * stride + width * 4];
            for x in 0..width {
                let (b, g, r, a) = (row[x * 4], row[x * 4 + 1], row[x * 4 + 2], row[x * 4 + 3]);
                let o = (y * width + x) * 4;
                if a == 0 {
                    rgba[o] = 255;
                    rgba[o + 1] = 255;
                    rgba[o + 2] = 255;
                    rgba[o + 3] = 0;
                } else if a == 255 {
                    rgba[o] = r;
                    rgba[o + 1] = g;
                    rgba[o + 2] = b;
                    rgba[o + 3] = 255;
                } else {
                    let inv = 255.0 / a as f32;
                    rgba[o] = ((r as f32 * inv).round() as u32).min(255) as u8;
                    rgba[o + 1] = ((g as f32 * inv).round() as u32).min(255) as u8;
                    rgba[o + 2] = ((b as f32 * inv).round() as u32).min(255) as u8;
                    rgba[o + 3] = a;
                }
            }
        }
        rgba
    }

    /// Deterministic pseudo-random bytes (xorshift) — no rand crate
    /// for one test.
    fn pseudo_random(n: usize, seed: u32) -> Vec<u8> {
        let mut out = Vec::with_capacity(n);
        let mut s = seed;
        for _ in 0..n {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            out.push((s & 0xff) as u8);
        }
        out
    }

    #[test]
    fn fused_rotate_convert_matches_two_step() {
        // L15 identity proof: the fused pass must be byte-identical
        // to rotate_4byte + bgra_to_rgba for every rotation, on
        // random bytes (mixed alpha) with a padded stride.
        let (w, h) = (7usize, 5usize);
        let stride = w * 4 + 8;
        let data = pseudo_random(stride * h, 0x1234_5678);
        for rot in 0..4u8 {
            let (fw, fh, fused) = bgra_to_rgba_rotated(&data, stride, w, h, rot);
            let (rw, rh, rstride, bgra) = rotate_4byte(&data, w, h, stride, rot);
            let two_step = bgra_to_rgba(&bgra, rstride, rw, rh);
            assert_eq!((fw, fh), (rw, rh), "rotation {rot} dims");
            assert_eq!(fused, two_step, "rotation {rot} bytes");
        }
    }

    #[cfg(unix)]
    #[test]
    fn file_uri_encodes_raw_path_bytes() {
        // F12: invalid bytes percent-encode as themselves, never as
        // the U+FFFD replacement character's UTF-8 bytes.
        use std::os::unix::ffi::OsStrExt;
        let p = Path::new(std::ffi::OsStr::from_bytes(b"/tmp/bad-\xff name.pdf"));
        assert_eq!(path_to_file_uri(p), "file:///tmp/bad-%FF%20name.pdf");
        assert_eq!(
            path_to_file_uri(Path::new("/tmp/plain.pdf")),
            "file:///tmp/plain.pdf"
        );
    }

    #[test]
    fn windows_path_for_uri_normalises_drive_unc_and_verbatim() {
        // Drive letter gains the leading slash a file URI needs;
        // backslashes become slashes (spaces are percent-encoded
        // later, by path_to_file_uri).
        assert_eq!(
            windows_path_for_uri(r"C:\Users\a b\notes.pdf"),
            "/C:/Users/a b/notes.pdf"
        );
        // The verbatim prefix canonicalize() returns on Windows
        // must not leak into the URI.
        assert_eq!(
            windows_path_for_uri(r"\\?\C:\Users\notes.pdf"),
            "/C:/Users/notes.pdf"
        );
        // UNC: the server becomes the URI authority.
        assert_eq!(
            windows_path_for_uri(r"\\server\share\notes.pdf"),
            "server/share/notes.pdf"
        );
        assert_eq!(
            windows_path_for_uri(r"\\?\UNC\server\share\notes.pdf"),
            "server/share/notes.pdf"
        );
    }

    #[test]
    fn bgra_to_rgba_fast_row_matches_old_loop() {
        // Case 1: every row fully opaque (the fast path's target).
        let opaque: Vec<u8> = (0..(3 * 2 * 4)).map(|i| (i * 37 % 256) as u8).collect();
        let mut opaque = opaque;
        for px in opaque.as_chunks_mut::<4>().0 {
            px[3] = 255;
        }
        assert_eq!(
            bgra_to_rgba(&opaque, 3 * 4, 3, 2),
            bgra_to_rgba_reference(&opaque, 3 * 4, 3, 2),
            "opaque rows differ"
        );
        // Case 2: mixed rows — opaque, partial alpha, zero alpha —
        // with a padded stride (stride > width * 4).
        let width = 3;
        let stride = width * 4 + 8;
        let mut mixed = vec![0u8; stride * 3];
        // Row 0: opaque.
        for x in 0..width {
            mixed[x * 4..x * 4 + 4].copy_from_slice(&[10, 20, 30, 255]);
        }
        // Row 1: a = 0, 128, 255.
        mixed[stride] = 200;
        mixed[stride + 1] = 100;
        mixed[stride + 2] = 50;
        mixed[stride + 3] = 0;
        mixed[stride + 4..stride + 8].copy_from_slice(&[64, 128, 192, 128]);
        mixed[stride + 8..stride + 12].copy_from_slice(&[1, 2, 3, 255]);
        // Row 2: every pixel a = 1 (near-zero alpha, maximal float
        // scaling — the unpremultiply's sharpest corner).
        for x in 0..width {
            mixed[2 * stride + x * 4..2 * stride + x * 4 + 4].copy_from_slice(&[255, 255, 255, 1]);
        }
        assert_eq!(
            bgra_to_rgba(&mixed, stride, width, 3),
            bgra_to_rgba_reference(&mixed, stride, width, 3),
            "mixed rows differ"
        );
        // Case 3: random bytes, 64x48 — partial alphas everywhere.
        let random = pseudo_random(64 * 48 * 4, 0x1234_5678);
        assert_eq!(
            bgra_to_rgba(&random, 64 * 4, 64, 48),
            bgra_to_rgba_reference(&random, 64 * 4, 64, 48),
            "random buffer differs"
        );
    }

    /// File-backed: needs a real PDF — point PDFVIEWER_TEST_PDF at
    /// one (the Dell test run does). Skips gracefully when unset.
    #[test]
    fn render_status_ok_and_rotation_swaps_dimensions() {
        let Some(path) = std::env::var_os("PDFVIEWER_TEST_PDF").map(std::path::PathBuf::from)
        else {
            eprintln!("skipped: set PDFVIEWER_TEST_PDF");
            return;
        };
        let doc = Document::open(&path).expect("open test PDF");
        let page = doc.page(0).expect("page 1");
        let (w_pt, h_pt) = page.size();
        // The Cairo status check (ADR-016) must pass on a good page:
        // render() returns Ok, not a silent white page.
        let img = page.render(150.0 / 72.0, 0).expect("render page 1");
        assert_eq!(img.width, (w_pt * 150.0 / 72.0).round() as usize);
        assert_eq!(img.height, (h_pt * 150.0 / 72.0).round() as usize);
        // Rotated: dimensions swap, still non-blank.
        let rot = page.render(150.0 / 72.0, 1).expect("render page 1 rotated");
        assert_eq!(
            rot.width, img.height,
            "rotated width must be the unrotated height"
        );
        assert_eq!(
            rot.height, img.width,
            "rotated height must be the unrotated width"
        );
        let mean: f64 = rot
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|px| px[0] as f64)
            .sum::<f64>()
            / (rot.width * rot.height) as f64;
        assert!(mean < 250.0, "rotated page renders blank (mean red {mean})");
    }

    /// File-backed: the row-path identity proof on REAL page bytes
    /// (ADR-016 1b) — the same page rendered once, converted both
    /// ways, compared byte for byte. The synthetic cases above prove
    /// the conversion on crafted inputs; this proves it on the bytes
    /// Poppler actually produces (white paint + real glyphs).
    #[test]
    fn row_path_identity_on_real_page_bytes() {
        let Some(path) = std::env::var_os("PDFVIEWER_TEST_PDF").map(std::path::PathBuf::from)
        else {
            eprintln!("skipped: set PDFVIEWER_TEST_PDF");
            return;
        };
        let doc = Document::open(&path).expect("open test PDF");
        let page = doc.page(0).expect("page 1");
        let raw = page.render_raw(150.0 / 72.0).expect("raw render");
        let fast = bgra_to_rgba(&raw.bgra, raw.stride, raw.width, raw.height);
        let slow = bgra_to_rgba_reference(&raw.bgra, raw.stride, raw.width, raw.height);
        assert_eq!(
            fast, slow,
            "fast row path differs from the old loop on real page bytes"
        );
        eprintln!(
            "[probe] row-path identity on real page: {}x{} stride={} bytes identical",
            raw.width, raw.height, raw.stride
        );
    }

    /// File-backed: needs the password-protected test PDF
    /// (PDFVIEWER_TEST_PROTECTED_PDF, made with Ghostscript on the
    /// Dell; password in PDFVIEWER_TEST_PROTECTED_PASSWORD, default
    /// "test123"). Skips gracefully when unset.
    #[test]
    fn open_with_password_classifies_encrypted() {
        let Some(path) =
            std::env::var_os("PDFVIEWER_TEST_PROTECTED_PDF").map(std::path::PathBuf::from)
        else {
            eprintln!("skipped: set PDFVIEWER_TEST_PROTECTED_PDF");
            return;
        };
        let pw = std::env::var("PDFVIEWER_TEST_PROTECTED_PASSWORD")
            .unwrap_or_else(|_| "test123".to_string());
        // No password: classified as encrypted, not a generic failure.
        assert!(
            matches!(
                Document::open_with_password(&path, None),
                Err(OpenError::PasswordRequired(_))
            ),
            "missing password must classify as PasswordRequired"
        );
        // Wrong password: the SAME classification (Poppler reports
        // both as ENCRYPTED) — the prompt retries either way.
        assert!(
            matches!(
                Document::open_with_password(&path, Some("definitely-wrong")),
                Err(OpenError::PasswordRequired(_))
            ),
            "wrong password must classify as PasswordRequired"
        );
        // The no-password wrapper keeps the old String error shape,
        // and its message still says encrypted.
        let e = match Document::open(&path) {
            Ok(_) => panic!("unprotected open of a protected file must fail"),
            Err(e) => e,
        };
        assert!(
            e.to_lowercase().contains("encrypted"),
            "wrapper error should mention encryption, got: {e}"
        );
        // Right password: opens, pages readable.
        let doc = Document::open_with_password(&path, Some(&pw)).expect("right password opens");
        assert!(doc.n_pages() > 0, "protected doc has no pages");
        let page = doc.page(0).expect("page 1 of protected doc");
        assert!(!page.text().is_empty(), "protected doc page 1 has no text");
    }

    /// Sampled-endpoint dark inversion (ADR-026/064): black
    /// text -> #e4e7ec exactly, white page -> #262626 exactly;
    /// alpha untouched; order flips monotonically; near-grey
    /// tints fade to the endpoint ramp instead of saturating.
    #[test]
    fn invert_luminance_flips_grey_and_keeps_alpha() {
        let mut px = vec![
            0u8, 0, 0, 255, // black text -> #e4e7ec
            255, 255, 255, 255, // white page -> #262626
            200, 200, 200, 128, // light grey -> interpolated, alpha kept
            0, 0, 0, 0, // transparent black -> transparent text colour
            255, 255, 254, 255, // near-white tint -> stays near page bg
            1, 0, 0, 255, // near-black tint -> stays near text colour
        ];
        invert_luminance_rgba(&mut px);
        assert_eq!(&px[0..4], &[228, 231, 236, 255]);
        assert_eq!(&px[4..8], &[38, 38, 38, 255]);
        assert!(px[8] > 38 && px[8] < 180 && px[8] < px[9] && px[9] < px[10]);
        assert_eq!(px[11], 128, "alpha kept");
        assert_eq!(&px[12..16], &[228, 231, 236, 0]);
        assert!(
            px[16..19].iter().all(|&v| (36..=44).contains(&v)),
            "near-white tint must stay near #262626, got {:?}",
            &px[16..19]
        );
        assert!(
            (218..=230).contains(&px[20]) && (221..=233).contains(&px[21]),
            "near-black tint must stay near #e4e7ec, got {:?}",
            &px[20..23]
        );
        // Monotonic: a grey ramp inverts to a descending ramp
        // in every channel, endpoint to endpoint.
        let mut ramp: Vec<u8> = (0..=255u8).flat_map(|v| [v, v, v, 255]).collect();
        invert_luminance_rgba(&mut ramp);
        for ch in 0..3 {
            let vals: Vec<u8> = ramp.iter().skip(ch).step_by(4).copied().collect();
            assert!(vals.windows(2).all(|w| w[0] >= w[1]), "channel {ch}");
            assert_eq!(vals[0], DARK_PDF_TEXT[ch]);
            assert_eq!(vals[255], DARK_PDF_PAGE_BG[ch]);
        }
    }

    /// Luminance-only inversion (ADR-026/064): hue preservation
    /// — the whole point of the feature. A naive per-channel
    /// `255 - v` invert turns red into cyan (and blue into
    /// yellow); the soft invert must keep red reddish, blue
    /// blueish and green greenish, inside the lightness band
    /// (no channel pinned at 0 or 255 — not garish).
    #[test]
    fn invert_luminance_preserves_hue() {
        let mut red = vec![255u8, 0, 0, 255];
        invert_luminance_rgba(&mut red);
        assert!(
            red[0] > 200 && red[1] == red[2] && red[0] - red[1] > 100,
            "pure red must stay soft red, not cyan/garish: {red:?}"
        );
        let mut blue = vec![0u8, 0, 255, 255];
        invert_luminance_rgba(&mut blue);
        assert!(
            blue[2] > 200 && blue[0] == blue[1] && blue[2] - blue[0] > 100,
            "pure blue must stay soft blue, not yellow: {blue:?}"
        );
        let mut green = vec![0u8, 255, 0, 255];
        invert_luminance_rgba(&mut green);
        assert!(
            green[1] > 200 && green[0] == green[2] && green[1] - green[0] > 100,
            "pure green must stay soft green, not magenta: {green:?}"
        );
        // Dark red (128,0,0): must lighten to a light red/pink —
        // still hue 0 (r clearly dominant, g == b), never cyan-ish.
        let mut dark_red = vec![128u8, 0, 0, 255];
        invert_luminance_rgba(&mut dark_red);
        assert!(
            dark_red[0] > 200 && dark_red[1] == dark_red[2] && dark_red[1] < 200,
            "dark red must lighten to a light red, got {dark_red:?}"
        );
        // Dark teal (0,100,110): must keep its hue (g/b dominant,
        // r lowest) while lightening.
        let mut teal = vec![0u8, 100, 110, 255];
        invert_luminance_rgba(&mut teal);
        assert!(
            teal[0] < teal[1] && teal[0] < teal[2],
            "dark teal must keep blue-green dominance, got {teal:?}"
        );
        assert!(
            teal[1] > 150 && teal[2] > 150,
            "dark teal must lighten, got {teal:?}"
        );
    }

    /// Soft inversion (ADR-064) is one-way: the band compression
    /// means inverting twice does NOT return the original — but
    /// every output stays inside the soft band (lightness
    /// between the band ends, so no near-black/pure-white pixel
    /// and no fully saturated channel pair).
    #[test]
    fn invert_luminance_output_stays_in_soft_band() {
        let mut px = vec![
            200u8, 30, 90, 255, 10, 200, 60, 255, 128, 128, 0, 255, 45, 67, 210, 255, 0, 0, 0, 255,
            255, 255, 255, 255,
        ];
        invert_luminance_rgba(&mut px);
        for p in px.as_chunks::<4>().0 {
            let (_, _, l) = rgb_to_hsl(p[0], p[1], p[2]);
            assert!(
                (DARK_PDF_L_MIN - 0.01..=DARK_PDF_L_MAX + 0.01).contains(&l),
                "lightness {l} outside soft band for {p:?}"
            );
        }
        // Band mapping itself: ends + midpoint + clamping.
        assert_eq!(dark_pdf_lightness(0.0), DARK_PDF_L_MIN);
        assert_eq!(dark_pdf_lightness(1.0), DARK_PDF_L_MAX);
        assert!((dark_pdf_lightness(0.5) - (38.0 + 232.0) / 510.0).abs() < 0.001);
        assert_eq!(dark_pdf_lightness(-1.0), DARK_PDF_L_MIN);
        assert_eq!(dark_pdf_lightness(2.0), DARK_PDF_L_MAX);
    }

    /// File-backed (ADR-033): the metadata fixture PDF carries a
    /// full info dict (set with Ghostscript pdfmarks by the v25
    /// script), so every getter must return it — and `title()`
    /// must agree with `metadata().title` (the refactor shares one
    /// helper, so a drift here would mean the helper is wrong).
    /// Skips gracefully when PDFVIEWER_METADATA_TEST_PDF is unset.
    #[test]
    fn metadata_reads_the_full_info_dict() {
        let Some(path) =
            std::env::var_os("PDFVIEWER_METADATA_TEST_PDF").map(std::path::PathBuf::from)
        else {
            eprintln!("skipped: set PDFVIEWER_METADATA_TEST_PDF");
            return;
        };
        let doc = Document::open(&path).expect("open metadata fixture");
        let meta = doc.metadata();
        assert_eq!(
            meta.title.as_deref(),
            Some("Metadata Test Document"),
            "title: {meta:?}"
        );
        assert_eq!(
            meta.author.as_deref(),
            Some("Test Author"),
            "author: {meta:?}"
        );
        assert_eq!(
            meta.subject.as_deref(),
            Some("A test subject for the document info view"),
            "subject: {meta:?}"
        );
        assert_eq!(
            meta.keywords.as_deref(),
            Some("test, metadata, pdfviewer"),
            "keywords: {meta:?}"
        );
        assert_eq!(
            meta.creator.as_deref(),
            Some("pdfviewer self-test"),
            "creator: {meta:?}"
        );
        assert!(
            meta.producer.as_deref().is_some_and(|p| !p.is_empty()),
            "producer must be set (Ghostscript sets it): {meta:?}"
        );
        // The fixture is created by the test run itself, so both
        // dates must exist and be recent (after 2026-01-01).
        let recent = 1_767_225_600; // 2026-01-01T00:00:00Z
        assert!(
            meta.creation_date.is_some_and(|t| t > recent),
            "creation date must be recent: {meta:?}"
        );
        assert!(
            meta.modification_date.is_some_and(|t| t > recent),
            "modification date must be recent: {meta:?}"
        );
        assert_eq!(
            doc.title(),
            meta.title,
            "title() must agree with metadata()"
        );
    }
}
