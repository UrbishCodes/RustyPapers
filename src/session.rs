//! Session restore + recent files (ADR-014).
//!
//! One file, `~/.local/share/rustypapers/session.json` — the same XDG data
//! dir as `bookmarks.json` (ADR-005), one JSON file per concern, same
//! serde_json pretty-print pattern as `BookmarkStore` (`src/store.rs`).
//!
//! ```json
//! {
//!   "tabs": [
//!     { "path": "/home/urbish/.../notes.pdf", "page": 9, "zoom": { "Fixed": 150.0 } },
//!     { "path": "/home/urbish/.../book.pdf", "page": 4, "zoom": "FitWidth" }
//!   ],
//!   "active": 0,
//!   "recent": ["/home/urbish/.../book.pdf", "..."],
//!   "rail_width": 260.0,
//!   "zoom_memory": [
//!     { "path": "/home/urbish/.../notes.pdf",
//!       "single": { "Fixed": 200.0 }, "split": { "Fixed": 90.0 } }
//!   ]
//! }
//! ```
//!
//! `page` is 0-based; `zoom` is exactly what the tab stores
//! (`ZoomMode::FitWidth` or `ZoomMode::Fixed(pct)`) so a fixed zoom
//! restores to the same percentage and FitWidth restores as FitWidth
//! (its effective percent is recomputed per frame anyway). Since
//! ADR-021 a tab also stores its scroll fraction within the page,
//! its left-rail view + section states + expanded outline entries,
//! its find state (query + stepping cursor) and its text selection —
//! every field has a serde default, so a file written before any of
//! them existed still restores with the pre-v13 behaviour (page top,
//! Thumbnails, sections expanded, outline collapsed, no find, no
//! selection, 170.0 rail width). Since ADR-106 the file also
//! carries `zoom_memory`: the zoom the user last chose for each
//! PDF in single view and in split view, remembered separately
//! per document (most-recent-first, capped). A session written
//! before ADR-106 has no `zoom_memory`; its per-tab `zoom`
//! migrates as that document's single-view value on first
//! restore, and split view starts from the 110% default.
//!
//! Failure handling (never crash, never block launch):
//! - missing or corrupt file → empty session (empty state);
//! - a saved path that no longer exists → skipped, logged;
//! - a saved file that fails to open (corrupt, password-protected) →
//!   skipped by the caller (`open_pdf` error path), logged, never a crash;
//! - an out-of-range page or a non-finite/out-of-range fixed zoom →
//!   clamped / treated as FitWidth at restore time.

use crate::jsonfile::{self, LoadOutcome};
use crate::pathkey;
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

/// Maximum recent files kept (most-recent-first).
pub const MAX_RECENT_FILES: usize = 10;

/// Where Rusty the crab mascot lives, as stored. Mirrors
/// `mascot::Placement` (kept separate so this module stays
/// UI-free and unit-testable). Default/start position is the
/// bottom-centre dock; old session files migrate to it once
/// (see `mascot_bottom_migrated`).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub enum SavedMascotPlacement {
    #[default]
    Bottom,
    Sidebar,
    Free {
        x: f32,
        y: f32,
    },
}

impl SavedMascotPlacement {
    /// A stored free position is only usable with finite
    /// coordinates; anything else restores to the bottom dock.
    pub fn sanitised(self) -> SavedMascotPlacement {
        match self {
            SavedMascotPlacement::Free { x, y } if x.is_finite() && y.is_finite() => {
                SavedMascotPlacement::Free { x, y }
            }
            SavedMascotPlacement::Sidebar => SavedMascotPlacement::Sidebar,
            _ => SavedMascotPlacement::Bottom,
        }
    }
}

/// The zoom a tab had, as stored. Mirrors `app::ZoomMode` (kept
/// separate so this module stays UI-free and unit-testable).
/// `FitPage` (ADR-015) fits the whole page height in the canvas, like
/// `FitWidth` fits the width; its effective percent is recomputed per
/// frame, so nothing is lost by storing the mode instead of a number.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub enum SavedZoom {
    #[default]
    FitWidth,
    FitPage,
    Fixed(f32),
}

impl SavedZoom {
    /// A stored zoom is only usable if it is a sane fixed percentage;
    /// anything else (NaN, infinite, outside the 25–800% ladder —
    /// the zoom ladder's and custom entry's ends, ADR-106 widened
    /// this from 400% so a chosen 600% survives a restart instead
    /// of silently becoming FitWidth) restores as FitWidth instead
    /// of a broken zoom.
    pub fn sanitised(self) -> SavedZoom {
        match self {
            SavedZoom::FitWidth | SavedZoom::FitPage => self,
            SavedZoom::Fixed(p) if p.is_finite() && (25.0..=800.0).contains(&p) => {
                SavedZoom::Fixed(p)
            }
            SavedZoom::Fixed(_) => SavedZoom::FitWidth,
        }
    }
}

/// The zoom the user last chose for one PDF, remembered
/// separately for single view and split view (ADR-106).
/// `None` = the user has not set a zoom in that mode for this
/// document, so the mode default applies (150% single, 110%
/// split — the defaults live in `app`, this module only stores).
/// FitWidth / FitPage are remembered as their KIND, never as the
/// resolved percentage: a fit percent depends on the pane width
/// it was resolved in, so replaying the number in the other mode
/// (or a resized window) would land at the wrong size, while the
/// kind re-resolves correctly every frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SavedZoomMemory {
    pub single: Option<SavedZoom>,
    pub split: Option<SavedZoom>,
}

impl SavedZoomMemory {
    /// The remembered zoom for a mode (`split` = split view).
    pub fn get(&self, split: bool) -> Option<SavedZoom> {
        if split {
            self.split
        } else {
            self.single
        }
    }

    /// Record a user-chosen zoom for one mode; the other mode's
    /// memory is untouched.
    pub fn set(&mut self, split: bool, zoom: SavedZoom) {
        if split {
            self.split = Some(zoom.sanitised());
        } else {
            self.single = Some(zoom.sanitised());
        }
    }

    pub fn is_empty(&self) -> bool {
        self.single.is_none() && self.split.is_none()
    }

    fn sanitised(self) -> SavedZoomMemory {
        SavedZoomMemory {
            single: self.single.map(|z| z.sanitised()),
            split: self.split.map(|z| z.sanitised()),
        }
    }
}

/// One document's zoom memory, as stored in `zoom_memory`.
/// `path` is the same stored identity a tab carries
/// (`pathkey::identity` of the canonical path), so a document's
/// memory is found however it was reopened — session restore,
/// recents, dialog, drag-drop, closed-tab reopen.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SavedZoomMemoryEntry {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub single: Option<SavedZoom>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split: Option<SavedZoom>,
}

impl SavedZoomMemoryEntry {
    pub fn memory(&self) -> SavedZoomMemory {
        SavedZoomMemory {
            single: self.single,
            split: self.split,
        }
        .sanitised()
    }
}

/// Maximum documents whose zoom is remembered (most-recently
/// zoomed first, like the recent-files list). Bounded so the
/// session file cannot grow without limit over years of PDFs;
/// 100 documents is far past one study season's working set.
pub const MAX_ZOOM_MEMORY: usize = 100;

/// The remembered zoom for `path`, or empty (both modes unset)
/// when the document has none.
pub fn zoom_memory_get(entries: &[SavedZoomMemoryEntry], path: &str) -> SavedZoomMemory {
    entries
        .iter()
        .find(|e| e.path == path)
        .map(|e| e.memory())
        .unwrap_or_default()
}

/// Record a user-chosen zoom for `path` in one mode: the entry
/// moves to the front (most-recently zoomed first) and the list
/// is capped at `MAX_ZOOM_MEMORY`, oldest falling off the end.
pub fn zoom_memory_set(
    entries: &mut Vec<SavedZoomMemoryEntry>,
    path: &str,
    split: bool,
    zoom: SavedZoom,
) {
    if path.is_empty() {
        return;
    }
    let mut memory = zoom_memory_get(entries, path);
    memory.set(split, zoom);
    entries.retain(|e| e.path != path);
    entries.insert(
        0,
        SavedZoomMemoryEntry {
            path: path.to_string(),
            single: memory.single,
            split: memory.split,
        },
    );
    entries.truncate(MAX_ZOOM_MEMORY);
}

/// Clean a loaded `zoom_memory` list: drop empty paths and
/// entries with no zoom in either mode, dedupe by path (first —
/// most recent — wins), sanitise every zoom, cap the length.
/// A hand-edited or future file can therefore never resurrect a
/// broken zoom or an unbounded list.
pub fn clean_zoom_memory(entries: Vec<SavedZoomMemoryEntry>) -> Vec<SavedZoomMemoryEntry> {
    let mut out: Vec<SavedZoomMemoryEntry> = Vec::new();
    for entry in entries {
        if entry.path.is_empty() || out.iter().any(|e| e.path == entry.path) {
            continue;
        }
        let memory = entry.memory();
        if memory.is_empty() {
            continue;
        }
        out.push(SavedZoomMemoryEntry {
            path: entry.path,
            single: memory.single,
            split: memory.split,
        });
        if out.len() >= MAX_ZOOM_MEMORY {
            break;
        }
    }
    out
}

/// Which left-rail view a tab shows (ADR-021): Thumbnails, Contents or
/// Notes. Stored per tab so a relaunch reopens the same rail view the
/// user was reading in — before this, every tab reset to Thumbnails.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub enum SavedLeftTab {
    #[default]
    Thumbnails,
    Contents,
    Notes,
    Bookmarks,
}

/// Theme choice (GLM redesign, ADR-048): Light / Dark / Auto.
/// Auto follows the system preference where egui can read it.
/// Sessions written before v28 carry only `dark_mode`; that field
/// migrates to Dark/Light on load (see `SessionStore::theme`).
/// The pre-v28 `chrome_mode` key is simply ignored on load
/// (serde skips unknown fields) — one chrome now, nothing to pick.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum SavedTheme {
    #[default]
    Light,
    Dark,
    Auto,
    /// ADR-082: dark-based high-contrast theme. Older builds do not
    /// know this variant; the mirrored `dark_mode` flag keeps them
    /// opening dark.
    HighContrast,
}

fn default_autoscroll_speed() -> f32 {
    1.0
}

fn default_highlight_color() -> String {
    // ADR-097: new highlights default to Rust.
    "Rust".to_string()
}

/// A tab's find state, as stored (ADR-021): the committed query and the
/// stepping cursor. Restoring it re-runs the per-document search and
/// puts the cursor back — the find bar reopens with its query, match
/// count and F3 position — but does NOT jump: the saved scroll position
/// is the user's place, and a jump would fight it. `None` means no
/// find was open (the common case, and every session written before
/// this field existed).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct SavedFind {
    pub query: String,
    pub current: usize,
}

/// A tab's text selection, as stored (ADR-021): the page and the
/// half-open char range into that page's text — the same range the
/// selection overlay draws from. Restoring it re-selects the same
/// chars (clamped to the page text; a layout mismatch means no
/// selection rather than a wrong one). `None` means no selection.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct SavedSelection {
    pub page: usize,
    pub start: usize,
    pub end: usize,
}

fn default_true() -> bool {
    true
}

/// Default side-panel width (points) when the session file has
/// none — GLM zone geometry: panel 240 beside the 44 icon rail,
/// resizable 180-320.
pub fn default_rail_width() -> f32 {
    240.0
}

/// One open tab, as saved.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SavedTab {
    /// Canonical absolute path, as stored by `open_pdf`.
    pub path: String,
    /// 0-based page index.
    pub page: usize,
    /// Total pages when last saved (ADR-117 progress p.x/y).
    #[serde(default)]
    pub n_pages: usize,
    pub zoom: SavedZoom,
    /// View rotation, quarter-turns clockwise (ADR-016). Defaults to
    /// 0 for session files written before TASK-026 (serde default),
    /// so old files still restore.
    #[serde(default)]
    pub rotation: u8,
    /// Scroll position WITHIN the current page (ADR-021): the fraction
    /// of the page's height that the viewport top sits past the page
    /// top, in content points at the saved zoom — 0.0 is the page top,
    /// 0.5 is halfway down the page. Negative when the viewport top is
    /// above the page top (previous page still visible); clamped to
    /// [-1, 1]. Before this field, a restart always landed on the page
    /// top — the user's place within the page was lost.
    #[serde(default)]
    pub scroll_frac: f32,
    /// Which left-rail view this tab showed (ADR-021).
    #[serde(default)]
    pub left_tab: SavedLeftTab,
    /// Left-rail collapsible sections (ADR-021): the Thumbnails view's
    /// Bookmarks / Pages sections, per tab. Default expanded, as a
    /// freshly opened tab shows them.
    #[serde(default = "default_true")]
    pub bookmarks_open: bool,
    #[serde(default = "default_true")]
    pub pages_open: bool,
    /// Index paths of outline entries the user expanded (ADR-021),
    /// per tab. A file written before this field existed restores
    /// with everything collapsed.
    #[serde(default)]
    pub outline_expanded: Vec<Vec<usize>>,
    /// The tab's find state, if find was open (ADR-021).
    #[serde(default)]
    pub find: Option<SavedFind>,
    /// The tab's text selection, if any (ADR-021).
    #[serde(default)]
    pub selection: Option<SavedSelection>,
    /// A fresh open (dialog / recents / CLI / drag-drop), not a
    /// restored tab (ADR-106): its `zoom` field is the struct
    /// default, NOT a user choice, so restore must apply the
    /// document's remembered zoom (or the mode default) instead
    /// of treating the default as a saved zoom. Never persisted
    /// — a tab read back from the session file is by definition
    /// a restored tab.
    #[serde(skip)]
    pub fresh_open: bool,
}

impl Default for SavedTab {
    fn default() -> SavedTab {
        SavedTab {
            path: String::new(),
            page: 0,
            n_pages: 0,
            zoom: SavedZoom::default(),
            rotation: 0,
            scroll_frac: 0.0,
            left_tab: SavedLeftTab::default(),
            bookmarks_open: true,
            pages_open: true,
            outline_expanded: Vec::new(),
            find: None,
            selection: None,
            fresh_open: false,
        }
    }
}

/// The whole session file. `#[serde(default)]` on every field so a
/// file written by an older (or hand-edited) version with missing keys
/// still parses instead of failing the whole restore.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Session {
    #[serde(default)]
    pub tabs: Vec<SavedTab>,
    #[serde(default)]
    pub active: usize,
    #[serde(default)]
    pub recent: Vec<String>,
    /// Left side-panel width (pt) in points (ADR-021). eframe's own persistence
    /// is OFF in this build (the `persistence` feature is not in
    /// eframe 0.38's default features, and no storage file exists),
    /// so the rail reset to `default_size(170.0)` on every launch
    /// before this field — a resized rail never survived a restart.
    /// 0.0 (or an old file without the key) means "never saved":
    /// the accessor reports the 240.0 pt default instead.
    #[serde(default)]
    pub rail_width: f32,
    /// Dark mode (ADR-026): the whole app — chrome + inverted pages
    /// — in one per-app flag, not per tab. A file written before
    /// this field existed restores light (the default), so old
    /// sessions never surprise the user with an inverted page.
    /// Legacy dark-mode flag (ADR-026), kept for downgrade
    /// compatibility and migrated into `theme` when that key is
    /// absent. New writes mirror the resolved theme here.
    #[serde(default)]
    pub dark_mode: bool,
    /// Theme choice (v28). `None` = pre-v28 file: migrate from
    /// `dark_mode`.
    #[serde(default)]
    pub theme: Option<SavedTheme>,
    /// Whether the side panel is collapsed to the 44pt icon rail.
    /// The expanded width remains in `rail_width` while collapsed.
    #[serde(default)]
    pub sidebar_collapsed: bool,
    // ADR-056: the thumbnail density setting is deleted
    // (single-column fixed-size thumbnails). Old session files
    // carrying `thumbnail_density` / `rail_density` keys still
    // load — serde ignores unknown fields — and the keys are
    // gone from the next save. Nothing migrates; there is no
    // setting left to migrate into.
    /// Reading: wheel scroll acceleration on/off (kept per GLM
    /// mouse map; Settings toggle).
    #[serde(default = "default_true")]
    pub scroll_acceleration: bool,
    /// Reading: middle-click autoscroll speed multiplier.
    #[serde(default = "default_autoscroll_speed")]
    pub autoscroll_speed: f32,
    /// Advanced: honour PDFVIEWER_SELFTEST on the next launch.
    #[serde(default = "default_true")]
    pub selftest_enabled: bool,
    /// Last-used annotation colour name. Stored as a string so an
    /// unknown future value can fall back in the UI layer.
    #[serde(default = "default_highlight_color")]
    pub highlight_color: String,
    /// Rusty the crab mascot (ADR-096): lifetime pet count.
    /// Old session files default to 0.
    #[serde(default)]
    pub pets: u32,
    /// Rusty the crab mascot (ADR-096): shown unless the user
    /// turns him off in Settings. Old files default to shown.
    #[serde(default = "default_true")]
    pub show_mascot: bool,
    /// Rusty placement: bottom-centre dock (default/start),
    /// sidebar dock, or floating at the stored window position.
    #[serde(default)]
    pub mascot_placement: SavedMascotPlacement,
    /// One-time migration: sessions stored before the bottom dock
    /// existed move Rusty there once; later explicit choices
    /// (sidebar/free) are preserved.
    #[serde(default)]
    pub mascot_bottom_migrated: bool,
    /// Rusty peeks from a strip while idle. Old files default on.
    #[serde(default = "default_true")]
    pub mascot_peek: bool,
    /// Per-document zoom memory (ADR-106): the zoom last chosen
    /// for each PDF in single and in split view,
    /// most-recently-zoomed first. Old files have no key and
    /// restore empty; their per-tab zoom migrates on restore
    /// (see the module docs). Skipped when empty so a session
    /// that never zoomed stays byte-identical to the old format.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zoom_memory: Vec<SavedZoomMemoryEntry>,
    /// Canvas mode (ADR-113): "scroll" (touch/mouse drag pans the
    /// page, no text selection) or "highlighter" (the original
    /// selection/highlight drag). Stored as a string like
    /// `highlight_color` so an unknown future value falls back in
    /// the UI layer; old files default to "highlighter", the
    /// behaviour they were written under.
    #[serde(default = "default_canvas_mode")]
    pub canvas_mode: String,
    /// ADR-116: open new files in a background tab.
    #[serde(default)]
    pub open_in_background: bool,
    /// ADR-116: inactive tabs drop text/layout caches too
    /// (textures always release; Poppler docs stay open).
    #[serde(default)]
    pub lazy_reopen: bool,
    /// ADR-117: pinned recents (identity strings), shown first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pinned_recents: Vec<String>,
}

fn default_canvas_mode() -> String {
    "highlighter".to_string()
}

impl Default for Session {
    fn default() -> Session {
        Session {
            tabs: Vec::new(),
            active: 0,
            recent: Vec::new(),
            rail_width: 0.0,
            dark_mode: false,
            theme: None,
            sidebar_collapsed: false,
            scroll_acceleration: true,
            autoscroll_speed: default_autoscroll_speed(),
            selftest_enabled: true,
            highlight_color: default_highlight_color(),
            pets: 0,
            show_mascot: true,
            mascot_placement: SavedMascotPlacement::Bottom,
            mascot_bottom_migrated: true,
            mascot_peek: true,
            zoom_memory: Vec::new(),
            canvas_mode: default_canvas_mode(),
            open_in_background: false,
            lazy_reopen: false,
            pinned_recents: Vec::new(),
        }
    }
}

fn default_session_path() -> PathBuf {
    crate::store::data_dir().join("session.json")
}

pub struct SessionStore {
    path: PathBuf,
    session: Session,
    /// How the on-disk file loaded (F1) — the app toasts a recovery
    /// once instead of hiding it.
    load_outcome: LoadOutcome,
}

impl SessionStore {
    /// Load from the default location; any failure (missing file,
    /// unreadable, corrupt JSON) yields an empty session.
    pub fn load() -> SessionStore {
        Self::load_at(default_session_path())
    }

    /// Load from an explicit path (the unit tests' entry point).
    /// A corrupt file recovers from its `.bak` generation or is
    /// quarantined (F1) — never silently empty-then-overwritten by
    /// the first scroll's save, which was the C1 data-loss chain.
    pub fn load_at(path: PathBuf) -> SessionStore {
        let (mut session, load_outcome) = match jsonfile::load_or_backup(&path) {
            Ok(pair) => pair,
            Err(e) => {
                eprintln!(
                    "[session] {} unreadable ({e}) — quarantined, starting empty",
                    path.display()
                );
                (Session::default(), LoadOutcome::Quarantined)
            }
        };
        // One-time migration to the bottom-centre dock (his
        // requested default/start position). Explicit later
        // choices persist because the flag saves with the session.
        if !session.mascot_bottom_migrated {
            // Whatever the old start position was (sidebar dock or
            // a manual drag to bottom centre), start at the new
            // bottom dock once.
            session.mascot_placement = SavedMascotPlacement::Bottom;
            session.mascot_bottom_migrated = true;
        }
        // Zoom memory (ADR-106): a hand-edited file must not
        // resurrect a broken zoom or an unbounded list.
        session.zoom_memory = clean_zoom_memory(session.zoom_memory);
        SessionStore {
            path,
            session,
            load_outcome,
        }
    }

    /// How `session.json` loaded at startup (F1 recovery notice).
    pub fn load_outcome(&self) -> LoadOutcome {
        self.load_outcome
    }

    /// Path of the session file (the self-test reads it back to verify
    /// a save really landed on disk).
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn session(&self) -> &Session {
        &self.session
    }

    /// Tabs worth trying to restore: entries whose path still exists
    /// on disk. A path that no longer exists is skipped here (and
    /// logged by the caller); a file that exists but fails to open is
    /// skipped later, by the caller's open path.
    pub fn restorable_tabs(&self) -> Vec<SavedTab> {
        self.session
            .tabs
            .iter()
            .filter(|t| pathkey::decode_stored(&t.path).exists())
            .cloned()
            .collect()
    }

    /// Most-recent-first canonical paths (already capped + deduped).
    pub fn recent(&self) -> &[String] {
        &self.session.recent
    }

    /// Record a successful open in the recent list: most-recent-first,
    /// deduped by canonical path, capped at `MAX_RECENT_FILES`.
    /// Persists immediately — the recent list must survive a kill
    /// (SIGTERM), not just a clean exit.
    pub fn touch_recent(&mut self, path: &Path) -> io::Result<()> {
        // Byte-based identity (F12): UTF-8 paths store as themselves
        // (identical to older builds); non-UTF-8 names store their
        // raw bytes hex-encoded, so distinct files stay distinct
        // and decode_stored reopens the exact file.
        let canon = pathkey::identity(path);
        self.session.recent.retain(|p| p != &canon);
        self.session.recent.insert(0, canon);
        self.session.recent.truncate(MAX_RECENT_FILES);
        self.save()
    }

    pub fn pinned_recents(&self) -> &[String] {
        &self.session.pinned_recents
    }

    pub fn toggle_pin_recent(&mut self, path: &Path) -> io::Result<()> {
        let canon = pathkey::identity(path);
        if let Some(i) = self.session.pinned_recents.iter().position(|p| p == &canon) {
            self.session.pinned_recents.remove(i);
        } else {
            self.session.pinned_recents.push(canon);
        }
        self.save()
    }

    /// Remove a path from the recent list (if present) and persist.
    /// The password self-test uses this to undo opening its throwaway
    /// protected test PDF, so the recent list still holds exactly the
    /// three study PDFs afterwards.
    pub fn remove_recent(&mut self, path: &Path) -> io::Result<()> {
        let canon = pathkey::identity(path);
        let before = self.session.recent.len();
        self.session.recent.retain(|p| p != &canon);
        if self.session.recent.len() != before {
            return self.save();
        }
        Ok(())
    }

    /// Replace the saved tab list + active index, keeping the recent
    /// list as-is, and persist. The app calls this whenever the tab
    /// state changes (snapshot-diffed, at most once per frame) and on
    /// clean exit — so a kill after any visible state change still
    /// restores that state.
    pub fn snapshot(&mut self, tabs: Vec<SavedTab>, active: usize) -> io::Result<()> {
        self.session.tabs = tabs;
        self.session.active = active;
        self.save()
    }

    /// Current saved tabs + active index, for the app's snapshot diff.
    pub fn saved_tabs(&self) -> (&[SavedTab], usize) {
        (&self.session.tabs, self.session.active)
    }

    /// Per-document zoom memory as loaded (ADR-106), cleaned.
    /// The app owns the live list from here and hands it back
    /// through `replace_zoom_memory` before each snapshot save,
    /// so zoom changes ride the same debounced session write as
    /// every other tab change instead of fsyncing per Ctrl+wheel
    /// step.
    pub fn zoom_memory(&self) -> Vec<SavedZoomMemoryEntry> {
        self.session.zoom_memory.clone()
    }

    /// Replace the stored zoom memory without saving yet; the
    /// caller's snapshot (or the next debounced save) persists
    /// it. Cleaned on the way in, like the load path.
    pub fn replace_zoom_memory(&mut self, entries: Vec<SavedZoomMemoryEntry>) {
        self.session.zoom_memory = clean_zoom_memory(entries);
    }

    /// Left side-panel width (pt) to lay the panel out at (ADR-021): the saved
    /// width, or the 240.0 pt default when nothing was ever saved (0.0)
    /// or the file predates the field.
    pub fn rail_width(&self) -> f32 {
        if self.session.rail_width > 0.0 {
            // Pre-v28 files stored the whole rail incl. what is now
            // the separate icon rail; clamp into the panel range.
            self.session.rail_width.clamp(180.0, 320.0)
        } else {
            default_rail_width()
        }
    }

    /// Record a new rail width and persist it when it changed
    /// (ADR-021) — the snapshot-diffed save point, so a resized rail
    /// survives a SIGTERM kill exactly like a tab change does.
    pub fn set_rail_width(&mut self, width: f32) -> io::Result<()> {
        let width = width.clamp(180.0, 320.0);
        if (width - self.session.rail_width).abs() > 0.5 {
            self.session.rail_width = width;
            return self.save();
        }
        Ok(())
    }

    /// Saved dark mode (ADR-026), resolved from the theme choice.
    pub fn dark_mode(&self) -> bool {
        self.session.dark_mode
    }

    /// Theme choice, migrating a pre-v28 `dark_mode` flag.
    pub fn theme(&self) -> SavedTheme {
        self.session.theme.unwrap_or(if self.session.dark_mode {
            SavedTheme::Dark
        } else {
            SavedTheme::Light
        })
    }

    /// Record a theme change; `resolved_dark` mirrors into the
    /// legacy flag so an older build still opens in the same mode.
    pub fn set_theme(&mut self, theme: SavedTheme, resolved_dark: bool) -> io::Result<()> {
        if self.theme() != theme || self.session.dark_mode != resolved_dark {
            self.session.theme = Some(theme);
            self.session.dark_mode = resolved_dark;
            return self.save();
        }
        Ok(())
    }

    /// Record a dark-mode change (toolbar Dark toggle): an explicit
    /// Light/Dark choice, persisted like any theme change.
    pub fn set_dark_mode(&mut self, dark: bool) -> io::Result<()> {
        self.set_theme(
            if dark {
                SavedTheme::Dark
            } else {
                SavedTheme::Light
            },
            dark,
        )
    }

    pub fn sidebar_collapsed(&self) -> bool {
        self.session.sidebar_collapsed
    }

    pub fn set_sidebar_collapsed(&mut self, collapsed: bool) -> io::Result<()> {
        if self.session.sidebar_collapsed != collapsed {
            self.session.sidebar_collapsed = collapsed;
            return self.save();
        }
        Ok(())
    }

    /// Saved canvas mode name (ADR-113): "scroll" or
    /// "highlighter" (anything else falls back in the UI layer).
    pub fn canvas_mode(&self) -> &str {
        &self.session.canvas_mode
    }

    /// Record a canvas-mode change, persisted on change like the
    /// other session toggles, so a relaunch restores the mode.
    pub fn set_canvas_mode(&mut self, mode: &str) -> io::Result<()> {
        if self.session.canvas_mode != mode {
            self.session.canvas_mode = mode.to_string();
            return self.save();
        }
        Ok(())
    }

    pub fn scroll_acceleration(&self) -> bool {
        self.session.scroll_acceleration
    }

    pub fn set_scroll_acceleration(&mut self, on: bool) -> io::Result<()> {
        if self.session.scroll_acceleration != on {
            self.session.scroll_acceleration = on;
            return self.save();
        }
        Ok(())
    }

    pub fn autoscroll_speed(&self) -> f32 {
        if self.session.autoscroll_speed.is_finite() {
            self.session.autoscroll_speed.clamp(0.25, 3.0)
        } else {
            1.0
        }
    }

    pub fn set_autoscroll_speed(&mut self, speed: f32) -> io::Result<()> {
        let speed = if speed.is_finite() {
            speed.clamp(0.25, 3.0)
        } else {
            1.0
        };
        if (self.autoscroll_speed() - speed).abs() > 0.001 {
            self.session.autoscroll_speed = speed;
            return self.save();
        }
        Ok(())
    }

    pub fn selftest_enabled(&self) -> bool {
        self.session.selftest_enabled
    }

    pub fn set_selftest_enabled(&mut self, on: bool) -> io::Result<()> {
        if self.session.selftest_enabled != on {
            self.session.selftest_enabled = on;
            return self.save();
        }
        Ok(())
    }

    pub fn highlight_color(&self) -> &str {
        &self.session.highlight_color
    }

    pub fn set_highlight_color(&mut self, color: &str) -> io::Result<()> {
        if self.session.highlight_color != color {
            self.session.highlight_color = color.to_string();
            return self.save();
        }
        Ok(())
    }

    /// Rusty mascot pet count (ADR-096).
    pub fn pets(&self) -> u32 {
        self.session.pets
    }

    pub fn set_pets(&mut self, pets: u32) -> io::Result<()> {
        if self.session.pets != pets {
            self.session.pets = pets;
            return self.save();
        }
        Ok(())
    }

    /// Rusty mascot visibility (ADR-096), default shown.
    pub fn show_mascot(&self) -> bool {
        self.session.show_mascot
    }

    pub fn set_show_mascot(&mut self, on: bool) -> io::Result<()> {
        if self.session.show_mascot != on {
            self.session.show_mascot = on;
            return self.save();
        }
        Ok(())
    }

    pub fn open_in_background(&self) -> bool {
        self.session.open_in_background
    }

    pub fn set_open_in_background(&mut self, on: bool) -> io::Result<()> {
        if self.session.open_in_background != on {
            self.session.open_in_background = on;
            return self.save();
        }
        Ok(())
    }

    pub fn lazy_reopen(&self) -> bool {
        self.session.lazy_reopen
    }

    pub fn set_lazy_reopen(&mut self, on: bool) -> io::Result<()> {
        if self.session.lazy_reopen != on {
            self.session.lazy_reopen = on;
            return self.save();
        }
        Ok(())
    }

    /// Rusty placement, sanitised (non-finite free coordinates
    /// restore docked to the sidebar).
    pub fn mascot_placement(&self) -> SavedMascotPlacement {
        self.session.mascot_placement.sanitised()
    }

    pub fn set_mascot_placement(&mut self, placement: SavedMascotPlacement) -> io::Result<()> {
        let placement = placement.sanitised();
        if self.session.mascot_placement != placement {
            self.session.mascot_placement = placement;
            return self.save();
        }
        Ok(())
    }

    /// Rusty peek-when-idle, default on.
    pub fn mascot_peek(&self) -> bool {
        self.session.mascot_peek
    }

    pub fn set_mascot_peek(&mut self, on: bool) -> io::Result<()> {
        if self.session.mascot_peek != on {
            self.session.mascot_peek = on;
            return self.save();
        }
        Ok(())
    }

    /// Persist atomically with one `.bak` generation (F1). Errors
    /// are returned, never swallowed. (Phase 2 debounces how often
    /// the app calls the mutators that land here — H4/F5.)
    fn save(&self) -> io::Result<()> {
        let json = serde_json::to_string_pretty(&self.session)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
        jsonfile::write_atomic(&self.path, &json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_path(name: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("pdfviewer-session-test-{name}.json"));
        // Remove the .bak/.corrupt generations too (F1): a leftover
        // backup from a previous run would (correctly) be recovered
        // and poison this run's fresh-start assertions.
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(jsonfile::backup_path(&p));
        let _ = std::fs::remove_file(format!("{}.corrupt", p.display()));
        p
    }

    fn sample_session() -> Session {
        Session {
            tabs: vec![
                SavedTab {
                    path: "/tmp/a.pdf".to_string(),
                    page: 9,
                    n_pages: 42,
                    zoom: SavedZoom::Fixed(150.0),
                    rotation: 0,
                    scroll_frac: 0.5,
                    left_tab: SavedLeftTab::Contents,
                    bookmarks_open: false,
                    pages_open: true,
                    outline_expanded: vec![vec![0], vec![0, 2]],
                    find: Some(SavedFind {
                        query: "compiler".to_string(),
                        current: 3,
                    }),
                    selection: Some(SavedSelection {
                        page: 9,
                        start: 12,
                        end: 20,
                    }),
                    fresh_open: false,
                },
                SavedTab {
                    path: "/tmp/b.pdf".to_string(),
                    page: 4,
                    zoom: SavedZoom::FitWidth,
                    rotation: 1,
                    ..Default::default()
                },
            ],
            active: 1,
            recent: vec!["/tmp/b.pdf".to_string(), "/tmp/a.pdf".to_string()],
            rail_width: 260.0,
            dark_mode: true,
            theme: Some(SavedTheme::Dark),
            sidebar_collapsed: true,
            scroll_acceleration: true,
            autoscroll_speed: 1.0,
            selftest_enabled: true,
            highlight_color: "Pink".to_string(),
            pets: 7,
            show_mascot: false,
            mascot_placement: SavedMascotPlacement::Free { x: 120.0, y: 240.0 },
            mascot_bottom_migrated: true,
            mascot_peek: false,
            zoom_memory: vec![SavedZoomMemoryEntry {
                path: "/tmp/a.pdf".to_string(),
                single: Some(SavedZoom::Fixed(200.0)),
                split: Some(SavedZoom::Fixed(90.0)),
            }],
            canvas_mode: "scroll".to_string(),
            open_in_background: true,
            lazy_reopen: true,
            pinned_recents: Vec::new(),
        }
    }

    #[test]
    fn session_round_trip_preserves_tabs_active_zoom() {
        let path = tmp_path("roundtrip");
        let mut store = SessionStore::load_at(path.clone());
        let want = sample_session();
        store.snapshot(want.tabs.clone(), want.active).unwrap();
        // Recent is not part of snapshot(); set it via touch_recent
        // order instead — here just check the tab/active half round-trips.
        let reloaded = SessionStore::load_at(path.clone());
        assert_eq!(reloaded.session.tabs, want.tabs);
        assert_eq!(reloaded.session.active, want.active);
        assert_eq!(
            reloaded.session.tabs[0].zoom,
            SavedZoom::Fixed(150.0),
            "fixed zoom must restore to the same percentage"
        );
        assert_eq!(
            reloaded.session.tabs[1].zoom,
            SavedZoom::FitWidth,
            "fit-width must restore as fit-width, not a percentage"
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn recent_list_most_recent_first_deduped() {
        let path = tmp_path("recent-order");
        let mut store = SessionStore::load_at(path.clone());
        store.touch_recent(Path::new("/tmp/a.pdf")).unwrap();
        store.touch_recent(Path::new("/tmp/b.pdf")).unwrap();
        store.touch_recent(Path::new("/tmp/a.pdf")).unwrap();
        assert_eq!(
            store.recent(),
            &["/tmp/a.pdf".to_string(), "/tmp/b.pdf".to_string()],
            "re-opening a file moves it to the front, no duplicates"
        );
        // And it survived a reload (touch_recent persists immediately).
        let reloaded = SessionStore::load_at(path.clone());
        assert_eq!(reloaded.recent(), store.recent());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn recent_list_capped_at_ten() {
        let path = tmp_path("recent-cap");
        let mut store = SessionStore::load_at(path.clone());
        for i in 0..12 {
            store
                .touch_recent(Path::new(&format!("/tmp/f{i:02}.pdf")))
                .unwrap();
        }
        assert_eq!(store.recent().len(), MAX_RECENT_FILES);
        assert_eq!(store.recent()[0], "/tmp/f11.pdf");
        assert_eq!(store.recent()[9], "/tmp/f02.pdf");
        assert!(
            !store.recent().contains(&"/tmp/f00.pdf".to_string()),
            "oldest entries fall off the end"
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn corrupt_session_file_means_empty_state_not_panic() {
        let path = tmp_path("corrupt");
        std::fs::write(&path, "{ this is not json at all").unwrap();
        let store = SessionStore::load_at(path.clone());
        assert_eq!(store.session, Session::default());
        assert!(store.restorable_tabs().is_empty());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn corrupt_session_recovers_from_bak() {
        // F1/C1: corrupt primary + good .bak recovers detectably.
        let path = tmp_path("recover");
        let mut store = SessionStore::load_at(path.clone());
        store.touch_recent(Path::new("/tmp/a.pdf")).unwrap();
        store.touch_recent(Path::new("/tmp/b.pdf")).unwrap();
        std::fs::write(&path, "{ truncated").unwrap();
        let recovered = SessionStore::load_at(path.clone());
        assert_eq!(recovered.load_outcome(), LoadOutcome::RecoveredFromBackup);
        assert_eq!(recovered.recent(), &["/tmp/a.pdf".to_string()]);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(jsonfile::backup_path(&path));
    }

    #[test]
    fn missing_session_file_means_empty_state() {
        let path = tmp_path("missing");
        let _ = std::fs::remove_file(&path);
        let store = SessionStore::load_at(path.clone());
        assert_eq!(store.session, Session::default());
        assert!(store.restorable_tabs().is_empty());
    }

    #[test]
    fn missing_paths_are_skipped_existing_kept() {
        let dir = std::env::temp_dir().join("pdfviewer-session-test-missing");
        let _ = std::fs::create_dir_all(&dir);
        let kept = dir.join("kept.pdf");
        std::fs::write(&kept, b"%PDF-1.4 fake").unwrap();
        let path = tmp_path("missing-paths");
        let mut store = SessionStore::load_at(path.clone());
        store
            .snapshot(
                vec![
                    SavedTab {
                        path: kept.to_string_lossy().into_owned(),
                        page: 3,
                        zoom: SavedZoom::FitWidth,
                        rotation: 0,
                        ..Default::default()
                    },
                    SavedTab {
                        path: dir.join("gone.pdf").to_string_lossy().into_owned(),
                        page: 0,
                        zoom: SavedZoom::FitWidth,
                        rotation: 0,
                        ..Default::default()
                    },
                ],
                0,
            )
            .unwrap();
        let restorable = SessionStore::load_at(path.clone()).restorable_tabs();
        assert_eq!(restorable.len(), 1);
        assert_eq!(restorable[0].page, 3);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&kept);
        let _ = std::fs::remove_dir(&dir);
    }

    #[test]
    fn saved_zoom_sanitised() {
        assert_eq!(SavedZoom::Fixed(150.0).sanitised(), SavedZoom::Fixed(150.0));
        assert_eq!(SavedZoom::Fixed(25.0).sanitised(), SavedZoom::Fixed(25.0));
        assert_eq!(SavedZoom::Fixed(50.0).sanitised(), SavedZoom::Fixed(50.0));
        assert_eq!(SavedZoom::Fixed(400.0).sanitised(), SavedZoom::Fixed(400.0));
        // ADR-106: the ladder/custom-entry ceiling is 800%, and a
        // chosen zoom up there must persist, not become FitWidth.
        assert_eq!(SavedZoom::Fixed(600.0).sanitised(), SavedZoom::Fixed(600.0));
        assert_eq!(SavedZoom::Fixed(800.0).sanitised(), SavedZoom::Fixed(800.0));
        assert_eq!(SavedZoom::Fixed(24.9).sanitised(), SavedZoom::FitWidth);
        assert_eq!(SavedZoom::Fixed(800.1).sanitised(), SavedZoom::FitWidth);
        assert_eq!(SavedZoom::Fixed(f32::NAN).sanitised(), SavedZoom::FitWidth);
        assert_eq!(
            SavedZoom::Fixed(f32::INFINITY).sanitised(),
            SavedZoom::FitWidth
        );
        assert_eq!(SavedZoom::FitWidth.sanitised(), SavedZoom::FitWidth);
        assert_eq!(SavedZoom::FitPage.sanitised(), SavedZoom::FitPage);
    }

    #[test]
    fn fit_page_zoom_round_trips() {
        // ADR-015: FitPage restores as FitPage, not as a percentage
        // and not as FitWidth.
        let path = tmp_path("fitpage");
        let mut store = SessionStore::load_at(path.clone());
        store
            .snapshot(
                vec![SavedTab {
                    path: "/tmp/a.pdf".to_string(),
                    page: 2,
                    zoom: SavedZoom::FitPage,
                    rotation: 0,
                    ..Default::default()
                }],
                0,
            )
            .unwrap();
        let reloaded = SessionStore::load_at(path.clone());
        assert_eq!(reloaded.session.tabs[0].zoom, SavedZoom::FitPage);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn rotation_round_trips_and_defaults_to_zero() {
        // ADR-016: rotation persists per document through the session
        // file, and a file written before TASK-026 (no "rotation" key)
        // still parses — it defaults to 0, unrotated.
        let path = tmp_path("rotation");
        let mut store = SessionStore::load_at(path.clone());
        store
            .snapshot(
                vec![SavedTab {
                    path: "/tmp/a.pdf".to_string(),
                    page: 2,
                    zoom: SavedZoom::FitWidth,
                    rotation: 3,
                    ..Default::default()
                }],
                0,
            )
            .unwrap();
        let reloaded = SessionStore::load_at(path.clone());
        assert_eq!(reloaded.session.tabs[0].rotation, 3);
        let _ = std::fs::remove_file(&path);
        // Old-format JSON: no rotation key at all.
        let path2 = tmp_path("rotation-old");
        std::fs::write(
            &path2,
            r#"{"tabs": [{"path": "/tmp/a.pdf", "page": 2, "zoom": "FitWidth"}], "active": 0, "recent": []}"#,
        )
        .unwrap();
        let old = SessionStore::load_at(path2.clone());
        assert_eq!(old.session.tabs[0].rotation, 0);
        let _ = std::fs::remove_file(&path2);
    }

    #[test]
    fn canvas_mode_round_trips_and_defaults_to_highlighter() {
        // ADR-113: the Scroll/Highlighter mode persists across
        // relaunch; a session file from before the field existed
        // defaults to "highlighter" (the behaviour it was
        // written under).
        let path = tmp_path("canvas-mode");
        let mut store = SessionStore::load_at(path.clone());
        assert_eq!(store.canvas_mode(), "highlighter");
        store.set_canvas_mode("scroll").unwrap();
        let reloaded = SessionStore::load_at(path.clone());
        assert_eq!(reloaded.canvas_mode(), "scroll");
        let _ = std::fs::remove_file(&path);
        let path2 = tmp_path("canvas-mode-old");
        std::fs::write(&path2, r#"{"tabs": []}"#).unwrap();
        let old = SessionStore::load_at(path2.clone());
        assert_eq!(old.canvas_mode(), "highlighter");
        let _ = std::fs::remove_file(&path2);
    }

    #[test]
    fn partial_session_json_still_parses() {
        // A file with only some keys (older version / hand edit) must
        // not fail the whole restore — missing keys default.
        let path = tmp_path("partial");
        std::fs::write(&path, r#"{"tabs": []}"#).unwrap();
        let store = SessionStore::load_at(path.clone());
        assert_eq!(store.session.tabs, Vec::<SavedTab>::new());
        assert_eq!(store.session.active, 0);
        assert!(store.session.recent.is_empty());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn v13_fields_round_trip() {
        // ADR-021: scroll fraction, rail view, rail sections, outline
        // expansion, find state and selection all round-trip through
        // the session file — the sample session carries non-default
        // values for every one of them (see sample_session).
        let path = tmp_path("v13-roundtrip");
        let mut store = SessionStore::load_at(path.clone());
        let want = sample_session();
        store.snapshot(want.tabs.clone(), want.active).unwrap();
        store.set_rail_width(want.rail_width).unwrap();
        let reloaded = SessionStore::load_at(path.clone());
        assert_eq!(reloaded.session.tabs, want.tabs);
        assert_eq!(reloaded.rail_width(), 260.0);
        let tab = &reloaded.session.tabs[0];
        assert!((tab.scroll_frac - 0.5).abs() < f32::EPSILON);
        assert_eq!(tab.left_tab, SavedLeftTab::Contents);
        assert!(!tab.bookmarks_open);
        assert!(tab.pages_open);
        assert_eq!(tab.outline_expanded, vec![vec![0], vec![0, 2]]);
        assert_eq!(
            tab.find,
            Some(SavedFind {
                query: "compiler".to_string(),
                current: 3,
            })
        );
        assert_eq!(
            tab.selection,
            Some(SavedSelection {
                page: 9,
                start: 12,
                end: 20,
            })
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn v13_fields_default_on_old_format() {
        // ADR-021 migration: a session file written before this item
        // (no scroll_frac / left_tab / sections / outline_expanded /
        // find / selection / rail_width keys) still parses, and every
        // new field takes its pre-v13 behaviour: page top, Thumbnails,
        // sections expanded, outline collapsed, no find, no selection,
        // 170.0 rail width.
        let path = tmp_path("v13-old");
        std::fs::write(
            &path,
            r#"{"tabs": [{"path": "/tmp/a.pdf", "page": 2, "zoom": "FitWidth"}], "active": 0, "recent": []}"#,
        )
        .unwrap();
        let old = SessionStore::load_at(path.clone());
        let tab = &old.session.tabs[0];
        assert_eq!(tab.scroll_frac, 0.0);
        assert_eq!(tab.left_tab, SavedLeftTab::Thumbnails);
        assert!(tab.bookmarks_open);
        assert!(tab.pages_open);
        assert!(tab.outline_expanded.is_empty());
        assert_eq!(tab.find, None);
        assert_eq!(tab.selection, None);
        assert_eq!(old.rail_width(), 240.0);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn rail_width_set_is_diffed() {
        // set_rail_width persists only on change (the snapshot-diff
        // pattern): setting the same width twice writes once.
        let path = tmp_path("rail-width");
        let mut store = SessionStore::load_at(path.clone());
        assert_eq!(store.rail_width(), 240.0);
        store.set_rail_width(260.0).unwrap();
        assert_eq!(store.rail_width(), 260.0);
        let reloaded = SessionStore::load_at(path.clone());
        assert_eq!(reloaded.rail_width(), 260.0);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn v28_settings_round_trip_and_migrate_old_format() {
        // GLM redesign: theme/reading settings persist; a
        // pre-v28 file (chrome_mode + density slider + dark_mode)
        // loads with chrome_mode ignored and dark migrated to
        // the Dark theme. ADR-056: density is deleted entirely —
        // old density keys load as unknown fields and vanish
        // from the next save (asserted below).
        let path = tmp_path("v28-settings");
        let mut store = SessionStore::load_at(path.clone());
        assert_eq!(store.theme(), SavedTheme::Light);
        assert!(!store.sidebar_collapsed());
        assert!(store.scroll_acceleration());
        assert_eq!(store.autoscroll_speed(), 1.0);
        assert!(store.selftest_enabled());
        assert_eq!(store.highlight_color(), "Rust");
        store.set_theme(SavedTheme::Auto, true).unwrap();
        store.set_sidebar_collapsed(true).unwrap();
        store.set_scroll_acceleration(false).unwrap();
        store.set_autoscroll_speed(1.5).unwrap();
        store.set_highlight_color("Purple").unwrap();
        let reloaded = SessionStore::load_at(path.clone());
        assert_eq!(reloaded.theme(), SavedTheme::Auto);
        assert!(reloaded.dark_mode(), "legacy flag mirrors resolved theme");
        assert!(reloaded.sidebar_collapsed());
        assert!(!reloaded.scroll_acceleration());
        assert_eq!(reloaded.autoscroll_speed(), 1.5);
        assert_eq!(reloaded.highlight_color(), "Purple");
        // Pre-v28 file: chrome_mode must be ignored, not crash.
        std::fs::write(
            &path,
            r#"{"tabs":[],"active":0,"recent":[],"dark_mode":true,"chrome_mode":"Pill","thumbnail_density":0.8,"rail_width":170.0}"#,
        )
        .unwrap();
        let old = SessionStore::load_at(path.clone());
        assert_eq!(old.theme(), SavedTheme::Dark, "dark_mode migrates");
        assert_eq!(
            old.rail_width(),
            180.0,
            "old rail width clamps to panel range"
        );
        assert_eq!(old.highlight_color(), "Rust");
        std::fs::write(&path, r#"{"tabs":[],"active":0,"recent":[]}"#).unwrap();
        let bare = SessionStore::load_at(path.clone());
        assert_eq!(bare.theme(), SavedTheme::Light);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn session_with_deleted_density_keys_still_loads() {
        // ADR-056 backward compatibility: a v28 session file
        // carrying both density keys (and real tabs/settings)
        // must load with everything else intact, and the next
        // save must not write the deleted keys back.
        let path = tmp_path("density-deleted");
        std::fs::write(
            &path,
            r#"{"tabs":[],"active":0,"recent":["/tmp/a.pdf"],"dark_mode":true,"theme":"Dark","sidebar_collapsed":true,"thumbnail_density":1.6,"rail_density":3,"rail_width":260.0,"scroll_acceleration":false}"#,
        )
        .unwrap();
        let mut store = SessionStore::load_at(path.clone());
        assert_eq!(store.theme(), SavedTheme::Dark);
        assert!(store.sidebar_collapsed());
        assert_eq!(store.rail_width(), 260.0);
        assert!(!store.scroll_acceleration());
        assert_eq!(store.recent(), ["/tmp/a.pdf".to_string()].as_slice());
        store.set_sidebar_collapsed(false).unwrap();
        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(
            !saved.contains("rail_density") && !saved.contains("thumbnail_density"),
            "deleted density keys must not be written back: {saved}"
        );
        let reloaded = SessionStore::load_at(path.clone());
        assert_eq!(reloaded.theme(), SavedTheme::Dark);
        assert!(!reloaded.sidebar_collapsed());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn dark_mode_round_trips_and_defaults_to_light() {
        // ADR-026: dark mode persists per app (not per tab) and a
        // session file written before this field existed restores
        // light — never a surprise inverted page.
        let path = tmp_path("dark-mode");
        let mut store = SessionStore::load_at(path.clone());
        assert!(!store.dark_mode());
        store.set_dark_mode(true).unwrap();
        assert!(store.dark_mode());
        let reloaded = SessionStore::load_at(path.clone());
        assert!(reloaded.dark_mode());
        store.set_dark_mode(false).unwrap();
        assert!(!SessionStore::load_at(path.clone()).dark_mode());
        let _ = std::fs::remove_file(&path);
        // Old-format JSON: no dark_mode key at all.
        let path2 = tmp_path("dark-mode-old");
        std::fs::write(&path2, r#"{"tabs": [], "active": 0, "recent": []}"#).unwrap();
        let old = SessionStore::load_at(path2.clone());
        assert!(!old.dark_mode());
        let _ = std::fs::remove_file(&path2);
    }

    #[test]
    fn mascot_pets_and_visibility_round_trip_and_default_on() {
        // ADR-096: Rusty shows by default; old session files
        // (no pets/show_mascot keys) restore shown with 0 pets.
        let path = tmp_path("mascot");
        let mut store = SessionStore::load_at(path.clone());
        assert!(store.show_mascot());
        assert_eq!(store.pets(), 0);
        assert_eq!(store.mascot_placement(), SavedMascotPlacement::Bottom);
        assert!(store.mascot_peek());
        store.set_pets(42).unwrap();
        store.set_show_mascot(false).unwrap();
        store
            .set_mascot_placement(SavedMascotPlacement::Free { x: 120.0, y: 240.0 })
            .unwrap();
        store.set_mascot_peek(false).unwrap();
        let reloaded = SessionStore::load_at(path.clone());
        assert_eq!(reloaded.pets(), 42);
        assert!(!reloaded.show_mascot());
        assert_eq!(
            reloaded.mascot_placement(),
            SavedMascotPlacement::Free { x: 120.0, y: 240.0 }
        );
        assert!(!reloaded.mascot_peek());
        let _ = std::fs::remove_file(&path);
        let path2 = tmp_path("mascot-old");
        std::fs::write(&path2, r#"{"tabs": [], "active": 0, "recent": []}"#).unwrap();
        let old = SessionStore::load_at(path2.clone());
        assert!(old.show_mascot());
        assert_eq!(old.pets(), 0);
        assert_eq!(old.mascot_placement(), SavedMascotPlacement::Bottom);
        assert!(old.mascot_peek());
        let _ = std::fs::remove_file(&path2);
        // Stored sidebar placement from before the bottom dock
        // migrates to Bottom once; an explicit sidebar choice
        // after that persists.
        let path3 = tmp_path("mascot-migrate");
        std::fs::write(
            &path3,
            r#"{"tabs": [], "active": 0, "recent": [], "mascot_placement": "Sidebar"}"#,
        )
        .unwrap();
        let mut migrated = SessionStore::load_at(path3.clone());
        assert_eq!(migrated.mascot_placement(), SavedMascotPlacement::Bottom);
        migrated
            .set_mascot_placement(SavedMascotPlacement::Sidebar)
            .unwrap();
        assert_eq!(
            SessionStore::load_at(path3.clone()).mascot_placement(),
            SavedMascotPlacement::Sidebar
        );
        let _ = std::fs::remove_file(&path3);
    }

    #[test]
    fn zoom_memory_round_trips_per_mode() {
        // ADR-106: single and split zooms for one PDF persist
        // separately; a fit preset persists as its kind, and a
        // document with only one mode set keeps the other unset
        // (so the mode default still applies there).
        let path = tmp_path("zoom-memory");
        let mut store = SessionStore::load_at(path.clone());
        let mut entries = store.zoom_memory();
        assert!(entries.is_empty());
        zoom_memory_set(&mut entries, "/tmp/a.pdf", false, SavedZoom::Fixed(200.0));
        zoom_memory_set(&mut entries, "/tmp/a.pdf", true, SavedZoom::Fixed(90.0));
        zoom_memory_set(&mut entries, "/tmp/b.pdf", true, SavedZoom::FitWidth);
        store.replace_zoom_memory(entries);
        store.snapshot(Vec::new(), 0).unwrap();
        let reloaded = SessionStore::load_at(path.clone());
        let a = zoom_memory_get(&reloaded.zoom_memory(), "/tmp/a.pdf");
        assert_eq!(a.single, Some(SavedZoom::Fixed(200.0)));
        assert_eq!(a.split, Some(SavedZoom::Fixed(90.0)));
        let b = zoom_memory_get(&reloaded.zoom_memory(), "/tmp/b.pdf");
        assert_eq!(b.single, None, "unset single mode stays unset");
        assert_eq!(b.split, Some(SavedZoom::FitWidth), "fit kind, not percent");
        assert!(zoom_memory_get(&reloaded.zoom_memory(), "/tmp/never.pdf").is_empty());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn zoom_memory_old_format_and_cleaning() {
        // ADR-106 migration: a pre-ADR-106 session file (no
        // zoom_memory key) loads with empty memory — the per-tab
        // zoom migration itself is pinned in app's tests. A
        // hand-edited list is cleaned: duplicates keep the first
        // (most recent), empty paths/entries drop, and an
        // out-of-range fixed zoom sanitises like a tab zoom.
        let path = tmp_path("zoom-memory-old");
        std::fs::write(
            &path,
            r#"{"tabs": [{"path": "/tmp/a.pdf", "page": 2, "zoom": {"Fixed": 175.0}}], "active": 0, "recent": []}"#,
        )
        .unwrap();
        let old = SessionStore::load_at(path.clone());
        assert!(old.zoom_memory().is_empty());
        assert_eq!(old.session.tabs[0].zoom, SavedZoom::Fixed(175.0));
        assert!(!old.session.tabs[0].fresh_open);
        std::fs::write(
            &path,
            r#"{"tabs":[],"active":0,"recent":[],"zoom_memory":[
                {"path":"/tmp/a.pdf","single":{"Fixed":200.0}},
                {"path":"/tmp/a.pdf","single":{"Fixed":150.0},"split":{"Fixed":110.0}},
                {"path":"","single":{"Fixed":150.0}},
                {"path":"/tmp/empty.pdf"},
                {"path":"/tmp/bad.pdf","split":{"Fixed":9999.0}}
            ]}"#,
        )
        .unwrap();
        let cleaned = SessionStore::load_at(path.clone()).zoom_memory();
        assert_eq!(cleaned.len(), 2);
        let a = zoom_memory_get(&cleaned, "/tmp/a.pdf");
        assert_eq!(a.single, Some(SavedZoom::Fixed(200.0)), "first entry wins");
        assert_eq!(a.split, None);
        let bad = zoom_memory_get(&cleaned, "/tmp/bad.pdf");
        assert_eq!(bad.split, Some(SavedZoom::FitWidth), "sanitised on load");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn zoom_memory_most_recent_first_and_capped() {
        // ADR-106: re-zooming a document moves it to the front
        // without losing the other mode, and the list caps at
        // MAX_ZOOM_MEMORY with the oldest falling off.
        let mut entries: Vec<SavedZoomMemoryEntry> = Vec::new();
        for i in 0..(MAX_ZOOM_MEMORY + 5) {
            zoom_memory_set(
                &mut entries,
                &format!("/tmp/f{i:03}.pdf"),
                false,
                SavedZoom::Fixed(150.0),
            );
        }
        assert_eq!(entries.len(), MAX_ZOOM_MEMORY);
        assert_eq!(
            entries[0].path,
            format!("/tmp/f{:03}.pdf", MAX_ZOOM_MEMORY + 4)
        );
        assert!(
            !entries.iter().any(|e| e.path == "/tmp/f000.pdf"),
            "oldest entries fall off the end"
        );
        // A split zoom on an existing entry keeps its single zoom
        // and moves the entry back to the front.
        let target = entries[10].path.clone();
        zoom_memory_set(&mut entries, &target, true, SavedZoom::FitPage);
        assert_eq!(entries[0].path, target);
        let memory = zoom_memory_get(&entries, &target);
        assert_eq!(memory.single, Some(SavedZoom::Fixed(150.0)));
        assert_eq!(memory.split, Some(SavedZoom::FitPage));
        assert_eq!(entries.len(), MAX_ZOOM_MEMORY);
    }
}
