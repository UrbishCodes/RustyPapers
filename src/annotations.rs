//! Annotations: persistent highlights + free-text notes (ADR-017).
//!
//! One highlight is a char range into one page's text, in a fixed
//! colour, with an optional note. Ranges — not rects — are stored:
//! the rects are re-derived from the page's text layout on every
//! frame, so rotation (ADR-016) just works — the canvas rotates the
//! derived rects exactly like it rotates search highlights and the
//! selection overlay — and a layout-count mismatch skips rendering
//! that highlight gracefully instead of drawing garbage (ADR-011
//! defence, reused here).
//!
//! Persistence is one sidecar file per document, never the source
//! PDF: `~/.local/share/rustypapers/annotations/<hash>.json`, where
//! `<hash>` is a 64-bit FNV-1a hex of the document's canonical path
//! (no new crate for one hash; FNV-1a is ample for a filename key,
//! and the file also stores the canonical path inside — a load whose
//! stored path does not match the requested document yields no
//! highlights, so even a hash collision degrades to "no notes" instead
//! of attaching one document's notes to another). One file per
//! document (not one big file keyed by path, as bookmarks do): a
//! corrupt sidecar loses one document's notes, not all of them, and
//! deleting a document's notes is deleting one file. Same
//! serde_json pretty-print pattern as `BookmarkStore` (`src/store.rs`).

use crate::jsonfile::{self, LoadOutcome};
use crate::pathkey;
use crate::pdf::Rect;
use crate::pins::PinRecord;
use crate::store::data_dir;
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};
use std::str::FromStr;

/// The fixed annotation colour set. ADR-097 offers six brand
/// swatches in the UI (Rust default, Amber, Moss, Sky, Plum,
/// Slate); the legacy colours remain parseable so annotations
/// made by earlier builds keep loading with their colours
/// untouched. Serialised as `"Rust"` etc.; an unknown string on
/// load skips that entry instead of failing the whole file (see
/// `StoredHighlight`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HighlightColor {
    Rust,
    Amber,
    Moss,
    Sky,
    Plum,
    Slate,
    Yellow,
    Red,
    Green,
    Blue,
    Pink,
    Orange,
    Purple,
}

/// Whether an annotation paints a translucent fill or an underline.
/// Stored as a string in the sidecar; missing/unknown values load as
/// Highlight for backward compatibility.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnnotationKind {
    #[default]
    Highlight,
    Underline,
    FreeText,
}

impl AnnotationKind {
    pub fn label(self) -> &'static str {
        match self {
            AnnotationKind::Highlight => "Highlight",
            AnnotationKind::Underline => "Underline",
            AnnotationKind::FreeText => "Free-text note",
        }
    }
}

impl FromStr for AnnotationKind {
    type Err = ();
    fn from_str(s: &str) -> Result<AnnotationKind, ()> {
        match s {
            "Highlight" => Ok(AnnotationKind::Highlight),
            "Underline" => Ok(AnnotationKind::Underline),
            "FreeText" => Ok(AnnotationKind::FreeText),
            _ => Err(()),
        }
    }
}

impl HighlightColor {
    /// Translucent fill, distinct from the search-highlight yellows
    /// and the selection blue: the canvas draws highlights under the
    /// selection overlay, so a selected highlight still reads as
    /// selected.
    pub fn fill(&self) -> egui::Color32 {
        match self {
            HighlightColor::Rust => egui::Color32::from_rgba_unmultiplied(244, 81, 30, 110),
            HighlightColor::Amber => egui::Color32::from_rgba_unmultiplied(255, 215, 94, 125),
            HighlightColor::Moss => egui::Color32::from_rgba_unmultiplied(124, 179, 66, 110),
            HighlightColor::Sky => egui::Color32::from_rgba_unmultiplied(79, 195, 247, 110),
            HighlightColor::Plum => egui::Color32::from_rgba_unmultiplied(186, 104, 200, 110),
            HighlightColor::Slate => egui::Color32::from_rgba_unmultiplied(144, 164, 174, 120),
            HighlightColor::Yellow => egui::Color32::from_rgba_unmultiplied(255, 235, 59, 120),
            HighlightColor::Red => egui::Color32::from_rgba_unmultiplied(244, 67, 54, 110),
            HighlightColor::Green => egui::Color32::from_rgba_unmultiplied(76, 175, 80, 110),
            HighlightColor::Blue => egui::Color32::from_rgba_unmultiplied(66, 133, 244, 110),
            HighlightColor::Pink => egui::Color32::from_rgba_unmultiplied(249, 168, 212, 125),
            HighlightColor::Orange => egui::Color32::from_rgba_unmultiplied(253, 186, 116, 125),
            HighlightColor::Purple => egui::Color32::from_rgba_unmultiplied(216, 180, 254, 125),
        }
    }

    /// Opaque colour for swatches and underline strokes.
    pub fn stroke_color(&self) -> egui::Color32 {
        match self {
            HighlightColor::Rust => egui::Color32::from_rgb(244, 81, 30),
            HighlightColor::Amber => egui::Color32::from_rgb(255, 215, 94),
            HighlightColor::Moss => egui::Color32::from_rgb(124, 179, 66),
            HighlightColor::Sky => egui::Color32::from_rgb(79, 195, 247),
            HighlightColor::Plum => egui::Color32::from_rgb(186, 104, 200),
            HighlightColor::Slate => egui::Color32::from_rgb(144, 164, 174),
            HighlightColor::Yellow => egui::Color32::from_rgb(202, 138, 4),
            HighlightColor::Red => egui::Color32::from_rgb(220, 38, 38),
            HighlightColor::Green => egui::Color32::from_rgb(22, 163, 74),
            HighlightColor::Blue => egui::Color32::from_rgb(37, 99, 235),
            HighlightColor::Pink => egui::Color32::from_rgb(219, 39, 119),
            HighlightColor::Orange => egui::Color32::from_rgb(234, 88, 12),
            HighlightColor::Purple => egui::Color32::from_rgb(147, 51, 234),
        }
    }

    /// Short label for the Notes panel's colour buttons.
    pub fn label(&self) -> &'static str {
        match self {
            HighlightColor::Rust => "Rust",
            HighlightColor::Amber => "Amber",
            HighlightColor::Moss => "Moss",
            HighlightColor::Sky => "Sky",
            HighlightColor::Plum => "Plum",
            HighlightColor::Slate => "Slate",
            HighlightColor::Yellow => "Yellow",
            HighlightColor::Red => "Red",
            HighlightColor::Green => "Green",
            HighlightColor::Blue => "Blue",
            HighlightColor::Pink => "Pink",
            HighlightColor::Orange => "Orange",
            HighlightColor::Purple => "Purple",
        }
    }
}

/// Parse a stored colour name; anything outside the fixed set is an
/// error and the load path skips that entry. `FromStr` (not an
/// inherent `from_str`) so clippy's `should_implement_trait` stays
/// quiet; callers write `HighlightColor::from_str(s)` as usual.
impl FromStr for HighlightColor {
    type Err = ();

    fn from_str(s: &str) -> Result<HighlightColor, ()> {
        match s {
            "Rust" => Ok(HighlightColor::Rust),
            "Amber" => Ok(HighlightColor::Amber),
            "Moss" => Ok(HighlightColor::Moss),
            "Sky" => Ok(HighlightColor::Sky),
            "Plum" => Ok(HighlightColor::Plum),
            "Slate" => Ok(HighlightColor::Slate),
            "Yellow" => Ok(HighlightColor::Yellow),
            "Red" => Ok(HighlightColor::Red),
            "Green" => Ok(HighlightColor::Green),
            "Blue" => Ok(HighlightColor::Blue),
            "Pink" => Ok(HighlightColor::Pink),
            "Orange" => Ok(HighlightColor::Orange),
            "Purple" => Ok(HighlightColor::Purple),
            _ => Err(()),
        }
    }
}

/// The six colours offered by the selection popover / Notes panel,
/// in ADR-097 order, Rust first (the default for new highlights).
/// Legacy colours are not offered for new marks but remain
/// loadable for old sidecars.
pub const HIGHLIGHT_COLORS: [HighlightColor; 6] = [
    HighlightColor::Rust,
    HighlightColor::Amber,
    HighlightColor::Moss,
    HighlightColor::Sky,
    HighlightColor::Plum,
    HighlightColor::Slate,
];

/// One persistent highlight: a half-open char range into one page's
/// text (`start..end`, same convention as the text selection), a
/// fixed colour, an editable free-text note, and the snippet shown in
/// the summary panel (whitespace-collapsed selected text, capped at
/// creation so a long selection cannot bloat the sidecar).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Highlight {
    /// Per-document id, `max(existing) + 1` (see `next_id`) — stable
    /// across restarts, never reused after a delete.
    pub id: u64,
    /// 0-based page index.
    pub page: usize,
    /// Half-open char range into the page text; `start < end`.
    pub start: usize,
    pub end: usize,
    pub color: HighlightColor,
    #[serde(default)]
    pub kind: AnnotationKind,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub snippet: String,
}

/// Next id for a highlight list: one past the largest existing id
/// (1 when the list is empty). No clock involved, so ids are
/// deterministic and testable.
pub fn next_id(highlights: &[Highlight]) -> u64 {
    // Saturating add (L14, GLM's checked_add): a hand-edited
    // sidecar carrying u64::MAX must not overflow (debug panic /
    // release wrap breaking the never-reused invariant). The load
    // path filters u64::MAX ids out, so this is belt-and-braces.
    highlights
        .iter()
        .map(|h| h.id)
        .max()
        .unwrap_or(0)
        .saturating_add(1)
}

/// Sort order for the summary panel: page first, then position on
/// the page (then id, so the order is total even for identical
/// ranges). Pure — the panel and its unit test share it.
pub fn sort_highlights(highlights: &mut [Highlight]) {
    highlights.sort_by_key(|h| (h.page, h.start, h.id));
}

/// Per-char layout rects for a char range, clamped to the layout.
/// Empty when the range is empty or starts past the end of the text
/// — a highlight whose stored range no longer fits the page (the PDF
/// changed under the same path, or a layout mismatch) renders
/// nothing but stays in the list. Pure, unit-tested.
pub fn rects_for_range(layout: &[Rect], start: usize, end: usize) -> Vec<Rect> {
    if start >= end || start >= layout.len() {
        return Vec::new();
    }
    layout[start..end.min(layout.len())].to_vec()
}

/// Snippet for a highlight: the selected text, whitespace-collapsed,
/// capped at `max_chars` characters (with an ellipsis when cut).
/// Pure, unit-tested.
pub fn snippet_from_text(text: &str, max_chars: usize) -> String {
    let compact: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let chars: Vec<char> = compact.chars().collect();
    if chars.len() <= max_chars {
        compact
    } else {
        let mut s: String = chars.iter().take(max_chars).collect();
        s.push('…');
        s
    }
}

/// Maximum snippet characters stored per highlight.
pub const MAX_SNIPPET_CHARS: usize = 120;

/// The sidecar file for one document: the FNV-1a hash of its
/// canonical path BYTES under the `annotations/` directory (F12 —
/// byte-based, so non-UTF-8 names that differ only in invalid bytes
/// get distinct sidecars; for UTF-8 paths the hash is identical to
/// the old lossy-string hash, so existing sidecar filenames do not
/// change). Public so the self-test can read the file back from disk
/// and verify a save really landed.
pub fn path_for(path: &Path) -> PathBuf {
    data_dir().join("annotations").join(format!(
        "{}.json",
        pathkey::fnv1a_hex(&pathkey::canonical_bytes(path))
    ))
}

/// The pre-F12 sidecar location (hash of the lossy path string),
/// probed once on load so annotations written by older builds for a
/// non-UTF-8 filename are migrated, not orphaned.
fn legacy_path_for(path: &Path) -> PathBuf {
    data_dir().join("annotations").join(format!(
        "{}.json",
        pathkey::fnv1a_hex(pathkey::legacy_lossy(path).as_bytes())
    ))
}

/// One-time migration shim (F12): if the byte-keyed sidecar (and its
/// backup) is absent but the legacy lossy-keyed file exists, rename
/// it (and its backup) to the new key. A no-op for UTF-8 paths,
/// where both keys are the same file.
fn migrate_legacy_sidecar(path: &Path) {
    let new = path_for(path);
    let legacy = legacy_path_for(path);
    if new == legacy || new.exists() || jsonfile::backup_path(&new).exists() {
        return;
    }
    if legacy.exists() {
        match std::fs::rename(&legacy, &new) {
            Ok(()) => eprintln!(
                "[annotations] migrated legacy sidecar {} -> {}",
                legacy.display(),
                new.display()
            ),
            Err(e) => eprintln!("[annotations] legacy sidecar migration failed: {e}"),
        }
    }
    let legacy_bak = jsonfile::backup_path(&legacy);
    if legacy_bak.exists() && !jsonfile::backup_path(&new).exists() {
        let _ = std::fs::rename(&legacy_bak, jsonfile::backup_path(&new));
    }
}

fn default_color() -> String {
    // F11: a missing colour loads as yellow (the struct doc-comment
    // always promised every field a default; five fields lacked one,
    // so a single damaged entry failed the whole file).
    "Yellow".to_string()
}

/// The sidecar file, as stored. `color` is a plain string here — not
/// the enum — so one entry with an unknown colour can be skipped
/// without failing the whole file's parse (a derived enum would
/// reject the entire document on one bad value). Every field has a
/// serde default, so a partial/hand-edited file still parses.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct StoredHighlight {
    #[serde(default)]
    id: u64,
    #[serde(default)]
    page: usize,
    #[serde(default)]
    start: usize,
    #[serde(default)]
    end: usize,
    #[serde(default = "default_color")]
    color: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    note: String,
    #[serde(default)]
    snippet: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct StoredAnnotations {
    #[serde(default)]
    path: String,
    #[serde(default)]
    highlights: Vec<StoredHighlight>,
}

impl TryFrom<StoredHighlight> for Highlight {
    type Error = ();

    fn try_from(s: StoredHighlight) -> Result<Highlight, ()> {
        let color = HighlightColor::from_str(&s.color)?;
        if s.id == u64::MAX {
            // L14: never let the overflow sentinel into the live
            // list, where next_id could not advance past it.
            return Err(());
        }
        let kind = AnnotationKind::from_str(&s.kind).unwrap_or_default();
        if s.end < s.start || (s.end == s.start && kind != AnnotationKind::FreeText) {
            return Err(());
        }
        Ok(Highlight {
            id: s.id,
            page: s.page,
            start: s.start,
            end: s.end,
            color,
            kind,
            note: s.note,
            snippet: s.snippet,
        })
    }
}

/// Load a document's highlights from its sidecar, reporting how the
/// load resolved (F1) so the caller can toast a one-time recovery
/// instead of hiding it. A missing sidecar is an empty list
/// (`Missing`); a corrupt one recovers from the `.bak` generation
/// (`RecoveredFromBackup`) or, when both generations are corrupt,
/// is quarantined and yields an empty list (`Quarantined`) — never
/// a silent empty that the next save would bury. A stored path that
/// does not match this document (hash collision) yields no
/// highlights: another document's notes never attach here. Invalid
/// entries are skipped individually.
pub fn load_for_with_status(path: &Path) -> (Vec<Highlight>, LoadOutcome) {
    migrate_legacy_sidecar(path);
    let sidecar = path_for(path);
    let (stored, outcome): (StoredAnnotations, LoadOutcome) =
        match jsonfile::load_or_backup(&sidecar) {
            Ok(pair) => pair,
            Err(e) => {
                eprintln!(
                    "[annotations] {} unreadable ({e}) — quarantined, starting empty",
                    sidecar.display()
                );
                return (Vec::new(), LoadOutcome::Quarantined);
            }
        };
    // Accept the current byte identity and (for a just-migrated
    // legacy sidecar) the old lossy string; anything else is another
    // document's file.
    if stored.path != pathkey::identity(path) && stored.path != pathkey::legacy_lossy(path) {
        if outcome != LoadOutcome::Missing {
            eprintln!(
                "[annotations] {} belongs to another document — ignored",
                sidecar.display()
            );
        }
        return (Vec::new(), outcome);
    }
    let mut out: Vec<Highlight> = stored
        .highlights
        .into_iter()
        .filter_map(|h| Highlight::try_from(h).ok())
        .collect();
    sort_highlights(&mut out);
    (out, outcome)
}

/// Load a document's highlights (see `load_for_with_status`).
pub fn load_for(path: &Path) -> Vec<Highlight> {
    load_for_with_status(path).0
}

/// Save a document's highlights to its sidecar (pretty JSON, like
/// bookmarks/session), atomically with one `.bak` generation (F1).
/// Called on every mutation — add, delete, note edit — so a kill
/// (SIGTERM) never loses a note. Errors are returned, never
/// swallowed: the caller surfaces them (toast) so a failed save is
/// never mistaken for a saved one.
pub fn save_for(path: &Path, highlights: &[Highlight]) -> io::Result<()> {
    let sidecar = path_for(path);
    let mut sorted = highlights.to_vec();
    sort_highlights(&mut sorted);
    let stored = StoredAnnotations {
        path: pathkey::identity(path),
        highlights: sorted
            .into_iter()
            .map(|h| StoredHighlight {
                id: h.id,
                page: h.page,
                start: h.start,
                end: h.end,
                color: format!("{:?}", h.color),
                kind: format!("{:?}", h.kind),
                note: h.note,
                snippet: h.snippet,
            })
            .collect(),
    };
    let json = serde_json::to_string_pretty(&stored)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
    jsonfile::write_atomic(&sidecar, &json)
}

// --- Export annotations as Markdown (ADR-030) -------------------------
// One section per highlight, sorted by page (the Notes panel's order,
// ADR-017), each with the highlighted text as a quote, its note (if
// any), its colour, and a page reference in the ADR-027 citation
// format `(Document, p. N)`. Current document only — export-all is
// out of scope (a follow-up). The source PDF is never touched: the
// export reads the in-memory highlights (the sidecar's content) and
// writes a new `.md` file.

/// Collapse all whitespace to single spaces (the ADR-027 citation
/// helper's operation, for notes: a hand-edited sidecar could hold a
/// multi-line note, and a raw newline would break the Markdown
/// layout — one line per note, always).
fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Days since 1970-01-01 → (year, month, day) — Howard Hinnant's
/// civil-from-days algorithm. Pure, unit-tested against `date -u`.
pub fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    (if m <= 2 { y + 1 } else { y } as i32, m, d)
}

/// Today's local date as `YYYY-MM-DD`, for the export header. GLib
/// already knows the local timezone (it reads /etc/localtime), so no
/// new crate and no unsafe FFI — `glib` is already a direct
/// dependency. Falls back to the UTC date from the system clock if
/// GLib cannot produce one.
pub fn export_date_string() -> String {
    if let Ok(dt) = glib::DateTime::now_local() {
        if let Ok(s) = dt.format("%Y-%m-%d") {
            return s.to_string();
        }
    }
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (y, m, d) = civil_from_days(secs.div_euclid(86_400));
    format!("{y:04}-{m:02}-{d:02}")
}

/// Default filename for the save dialog: `<stem>-notes.md` (the
/// ADR-027 stem, not the tab title's ".pdf").
pub fn export_filename(doc_name: &str) -> String {
    format!("{doc_name}-notes.md")
}

/// Render a document's highlights as Markdown (ADR-030). Pure — the
/// format is pinned by the golden-string unit test below, and the
/// GUI self-test asserts the same shape against the file on disk.
/// The quote is the stored snippet (whitespace-collapsed, capped at
/// 120 chars at creation, ADR-017) — the export does not re-extract
/// page text, so it cannot misquote a changed PDF; the stored char
/// range is the highlight, the snippet is its text as saved.
pub fn export_markdown(doc_name: &str, date: &str, highlights: &[Highlight]) -> String {
    let mut sorted = highlights.to_vec();
    sort_highlights(&mut sorted);
    let mut out = String::new();
    out.push_str(&format!("# Notes — {doc_name}\n\n"));
    let n = sorted.len();
    out.push_str(&format!(
        "Exported {date} · {n} annotation{}\n",
        if n == 1 { "" } else { "s" }
    ));
    if sorted.is_empty() {
        out.push_str("\n_No annotations in this document._\n");
        return out;
    }
    for h in &sorted {
        if h.kind == AnnotationKind::FreeText {
            out.push_str(&format!(
                "\n## p. {} \u{2014} Free-text note \u{b7} {}\n",
                h.page + 1,
                h.color.label()
            ));
        } else if h.kind == AnnotationKind::Underline {
            out.push_str(&format!(
                "\n## p. {} — Underline · {}\n",
                h.page + 1,
                h.color.label()
            ));
        } else {
            out.push_str(&format!("\n## p. {} — {}\n", h.page + 1, h.color.label()));
        }
        // L13: collapse the snippet to one line and escape a
        // leading #/> so a hand-edited sidecar cannot break out of
        // the blockquote or inject a heading into the export.
        let snippet = collapse_whitespace(&h.snippet);
        if !snippet.is_empty() {
            let snippet = if snippet.starts_with('#') || snippet.starts_with('>') {
                format!("\\{snippet}")
            } else {
                snippet
            };
            out.push_str(&format!("\n> {snippet}\n"));
        }
        if !h.note.trim().is_empty() {
            out.push_str(&format!("\nNote: {}\n", collapse_whitespace(&h.note)));
        }
        out.push_str(&format!(
            "\n{}\n",
            crate::app::format_page_reference(doc_name, h.page + 1)
        ));
    }
    out
}

/// Unified export (ADR-121): highlights/underlines/notes plus
/// this document's figure pins, one Markdown file. Pins carry
/// page, source identity, crop rect and timestamp; the PNG file
/// name is listed so the image can be found in the pins folder.
pub fn export_markdown_unified(
    doc_name: &str,
    date: &str,
    highlights: &[Highlight],
    pins: &[&PinRecord],
) -> String {
    if pins.is_empty() {
        return export_markdown(doc_name, date, highlights);
    }
    let mut out = export_markdown(doc_name, date, highlights);
    if highlights.is_empty() {
        // Replace the empty-annotations body: pins follow.
        out = format!("# Notes \u{2014} {doc_name}\n\nExported {date} \u{00b7} 0 annotations\n");
    }
    out.push_str(&format!("\n# Figure pins ({})\n", pins.len()));
    let mut sorted: Vec<&&PinRecord> = pins.iter().collect();
    sorted.sort_by_key(|r| (r.page, r.id));
    for r in sorted {
        out.push_str(&format!("\n## p. {} \u{2014} Figure pin\n", r.page + 1));
        let identity = if r.source_path.is_empty() {
            r.source.clone()
        } else {
            r.source_path.clone()
        };
        out.push_str(&format!("\nSource: {identity}\n"));
        if let Some([x, y, w, h]) = r.rect {
            out.push_str(&format!(
                "\nCrop (page pt): x={x:.1} y={y:.1} w={w:.1} h={h:.1}\n"
            ));
        }
        if r.created_at > 0 {
            out.push_str(&format!("\nPinned: {} (unix)\n", r.created_at));
        }
        out.push_str(&format!("\nImage: {}\n", r.png));
        out.push_str(&format!(
            "\n{}\n",
            crate::app::format_page_reference(doc_name, r.page + 1)
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Mutex;

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    /// Serialises the file-backed tests below: they all switch the
    /// process-global `XDG_DATA_HOME`, and cargo runs tests in
    /// parallel — without this lock one test's `save_for` could land
    /// in another test's data dir and its `load_for` would read empty.
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    fn tmp_dir(name: &str) -> PathBuf {
        // Each test gets its own data dir via the XDG_DATA_HOME env
        // override that `directories` honours — but `data_dir()` is
        // already computed per call, so point the process env at a
        // fresh temp dir. Tests run in one process, so serialise on a
        // counter-suffixed dir per test instead of sharing one.
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("pdfviewer-annot-test-{name}-{n}"));
        // Fresh dir even across runs (F1 .bak files must not leak
        // from a previous run into this one's assertions).
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    fn hl(id: u64, page: usize, start: usize, end: usize) -> Highlight {
        Highlight {
            id,
            page,
            start,
            end,
            color: HighlightColor::Yellow,
            kind: AnnotationKind::Highlight,
            note: String::new(),
            snippet: "x".to_string(),
        }
    }

    #[test]
    fn color_validation_fixed_colors_and_legacy_red() {
        assert_eq!(
            HighlightColor::from_str("Yellow").ok(),
            Some(HighlightColor::Yellow)
        );
        assert_eq!(
            HighlightColor::from_str("Red").ok(),
            Some(HighlightColor::Red)
        );
        assert_eq!(
            HighlightColor::from_str("Green").ok(),
            Some(HighlightColor::Green)
        );
        assert_eq!(
            HighlightColor::from_str("Blue").ok(),
            Some(HighlightColor::Blue)
        );
        assert_eq!(HighlightColor::from_str("yellow").ok(), None);
        assert_eq!(
            HighlightColor::from_str("Purple").ok(),
            Some(HighlightColor::Purple)
        );
        assert_eq!(
            HighlightColor::from_str("Pink").ok(),
            Some(HighlightColor::Pink)
        );
        assert_eq!(
            HighlightColor::from_str("Orange").ok(),
            Some(HighlightColor::Orange)
        );
        assert_eq!(HighlightColor::from_str("").ok(), None);
        assert_eq!(HIGHLIGHT_COLORS.len(), 6);
    }

    #[test]
    fn sort_highlights_is_page_then_position() {
        let mut v = vec![
            hl(3, 2, 10, 20),
            hl(1, 0, 50, 60),
            hl(2, 0, 5, 9),
            hl(4, 2, 1, 4),
        ];
        sort_highlights(&mut v);
        let ids: Vec<u64> = v.iter().map(|h| h.id).collect();
        assert_eq!(ids, vec![2, 1, 4, 3], "page first, then start char");
    }

    #[test]
    fn rects_for_range_slices_and_clamps() {
        let layout: Vec<Rect> = (0..5)
            .map(|i| Rect {
                x1: i as f64 * 10.0,
                y1: 0.0,
                x2: i as f64 * 10.0 + 9.0,
                y2: 10.0,
            })
            .collect();
        assert_eq!(rects_for_range(&layout, 1, 4).len(), 3);
        // End past the text clamps instead of panicking.
        assert_eq!(rects_for_range(&layout, 3, 99).len(), 2);
        // Empty range / start past the end: nothing to draw.
        assert!(rects_for_range(&layout, 2, 2).is_empty());
        assert!(rects_for_range(&layout, 9, 12).is_empty());
        assert!(rects_for_range(&[], 0, 3).is_empty());
    }

    #[test]
    fn snippet_collapses_whitespace_and_caps() {
        assert_eq!(
            snippet_from_text("  hello   \n world  ", 120),
            "hello world"
        );
        assert_eq!(snippet_from_text("short", 120), "short");
        let long = "word ".repeat(40);
        let s = snippet_from_text(&long, 10);
        assert_eq!(s.chars().count(), 11, "10 chars + ellipsis");
        assert!(s.ends_with('…'));
    }

    #[test]
    fn next_id_is_max_plus_one() {
        assert_eq!(next_id(&[]), 1);
        assert_eq!(next_id(&[hl(1, 0, 0, 1), hl(5, 0, 0, 1)]), 6);
        // A delete must not reuse the id: max stays max.
        assert_eq!(next_id(&[hl(5, 0, 0, 1)]), 6);
    }

    #[test]
    fn sidecar_path_is_deterministic_and_per_document() {
        // The filename depends only on the canonical path: same path
        // twice → same file; a different path → a different file.
        // Hold ENV_LOCK for both calls: `path_for` reads the
        // process-global XDG_DATA_HOME, and the file-backed tests
        // below mutate it in parallel — without the lock the two
        // calls can resolve under different data dirs and the
        // equality assert flakes (seen 2026-12-10: one call resolved
        // under $HOME, the other under a sibling test's temp dir).
        let _guard = ENV_LOCK.lock().unwrap();
        let a = Path::new("/tmp/notes-a.pdf");
        let b = Path::new("/tmp/notes-b.pdf");
        assert_eq!(path_for(a), path_for(a));
        assert_ne!(path_for(a), path_for(b));
        assert!(path_for(a)
            .extension()
            .map(|e| e == "json")
            .unwrap_or(false));
    }

    // File-backed round-trip tests. `data_dir()` reads the process
    // XDG_DATA_HOME once per call through `directories`, so these
    // tests set it to a fresh temp dir per test. (The crate's other
    // store tests use temp paths directly; this module's path is
    // derived from the path, so the env override is the lever.)
    fn with_data_dir<T>(dir: &Path, f: impl FnOnce() -> T) -> T {
        // `directories::ProjectDirs` honours XDG_DATA_HOME on Linux.
        // Hold the lock for the whole save/load sequence: the env var
        // is process-global and tests run in parallel (see ENV_LOCK).
        let _guard = ENV_LOCK.lock().unwrap();
        std::env::set_var("XDG_DATA_HOME", dir);
        let out = f();
        std::env::remove_var("XDG_DATA_HOME");
        out
    }

    fn real_file(path: &str) -> PathBuf {
        // A real file on disk, so canonicalize() resolves it — the
        // sidecar key is the canonical path.
        let p = std::env::temp_dir().join(path);
        std::fs::write(&p, b"%PDF-1.4 fake").unwrap();
        p
    }

    #[test]
    fn store_round_trip_save_load() {
        let dir = tmp_dir("roundtrip");
        let doc = real_file("pdfviewer-annot-rt.pdf");
        let mut list = vec![hl(1, 0, 5, 12), hl(2, 3, 0, 4)];
        list[0].note = "key definition".to_string();
        list[0].color = HighlightColor::Red;
        list[1].snippet = "compiler".to_string();
        with_data_dir(&dir, || {
            save_for(&doc, &list).unwrap();
            let back = load_for(&doc);
            assert_eq!(back.len(), 2);
            assert_eq!(back[0].page, 0, "sorted by page");
            assert_eq!(back[0].note, "key definition");
            assert_eq!(back[0].color, HighlightColor::Red);
            assert_eq!(back[1].page, 3);
            assert_eq!(back[1].snippet, "compiler");
        });
        let _ = std::fs::remove_file(&doc);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn store_per_document_isolation() {
        let dir = tmp_dir("isolation");
        let a = real_file("pdfviewer-annot-iso-a.pdf");
        let b = real_file("pdfviewer-annot-iso-b.pdf");
        with_data_dir(&dir, || {
            save_for(&a, &[hl(1, 0, 0, 5)]).unwrap();
            save_for(&b, &[hl(1, 1, 0, 5), hl(2, 1, 9, 12)]).unwrap();
            assert_eq!(load_for(&a).len(), 1);
            assert_eq!(load_for(&b).len(), 2);
            assert_eq!(load_for(&b)[0].page, 1);
            // A document with no sidecar has no highlights.
            assert!(load_for(Path::new("/tmp/pdfviewer-annot-never.pdf")).is_empty());
        });
        let _ = std::fs::remove_file(&a);
        let _ = std::fs::remove_file(&b);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn store_note_edit_and_delete_round_trip() {
        let dir = tmp_dir("edit-delete");
        let doc = real_file("pdfviewer-annot-ed.pdf");
        with_data_dir(&dir, || {
            let mut list = vec![hl(1, 0, 0, 5), hl(2, 0, 9, 14)];
            save_for(&doc, &list).unwrap();
            // Note edit: rewrite with the edited note.
            list[0].note = "edited note".to_string();
            save_for(&doc, &list).unwrap();
            let back = load_for(&doc);
            assert_eq!(back[0].note, "edited note");
            // Delete: rewrite without the entry.
            list.retain(|h| h.id != 2);
            save_for(&doc, &list).unwrap();
            let back = load_for(&doc);
            assert_eq!(back.len(), 1);
            assert_eq!(back[0].id, 1);
            // Deleting the last one leaves an empty list on disk.
            list.clear();
            save_for(&doc, &list).unwrap();
            assert!(load_for(&doc).is_empty());
        });
        let _ = std::fs::remove_file(&doc);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn store_bad_color_entry_skipped_not_fatal() {
        let dir = tmp_dir("bad-color");
        let doc = real_file("pdfviewer-annot-bad.pdf");
        with_data_dir(&dir, || {
            save_for(&doc, &[hl(1, 0, 0, 5)]).unwrap();
            // Hand-edit the sidecar: a second entry with a colour
            // outside the fixed set, plus a reversed range.
            let sidecar = path_for(&doc);
            let mut text = std::fs::read_to_string(&sidecar).unwrap();
            text = text.replace(
                "\"highlights\": [",
                "\"highlights\": [{\"id\": 9, \"page\": 0, \"start\": 0, \"end\": 3, \"color\": \"Magenta\", \"note\": \"\", \"snippet\": \"\"}, {\"id\": 10, \"page\": 0, \"start\": 8, \"end\": 2, \"color\": \"Yellow\", \"note\": \"\", \"snippet\": \"\"}, ",
            );
            std::fs::write(&sidecar, text).unwrap();
            let back = load_for(&doc);
            assert_eq!(back.len(), 1, "only the valid entry survives");
            assert_eq!(back[0].id, 1);
        });
        let _ = std::fs::remove_file(&doc);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn store_corrupt_file_means_empty_not_panic() {
        let dir = tmp_dir("corrupt");
        let doc = real_file("pdfviewer-annot-corrupt.pdf");
        with_data_dir(&dir, || {
            let sidecar = path_for(&doc);
            if let Some(parent) = sidecar.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            std::fs::write(&sidecar, "{ not json").unwrap();
            assert!(load_for(&doc).is_empty());
        });
        let _ = std::fs::remove_file(&doc);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_markdown_golden_string() {
        // The pinned format (ADR-030): header with the document stem
        // + export date + count, then one section per highlight in
        // Notes-panel order (page, then position) — quote, note, and
        // the ADR-027 page reference. Input is deliberately out of
        // order, and one highlight has no note.
        let mut list = vec![hl(2, 4, 0, 8), hl(1, 0, 5, 13)];
        list[0].color = HighlightColor::Red;
        list[0].snippet = "lexical analysis".to_string();
        list[0].note = "tokenisation step".to_string();
        list[1].snippet = "compiler".to_string();
        list[1].note = "first mention of the word".to_string();
        let md = export_markdown("CDC-complete notes", "2026-12-10", &list);
        let expected = "# Notes — CDC-complete notes\n\
            \n\
            Exported 2026-12-10 · 2 annotations\n\
            \n\
            ## p. 1 — Yellow\n\
            \n\
            > compiler\n\
            \n\
            Note: first mention of the word\n\
            \n\
            (CDC-complete notes, p. 1)\n\
            \n\
            ## p. 5 — Red\n\
            \n\
            > lexical analysis\n\
            \n\
            Note: tokenisation step\n\
            \n\
            (CDC-complete notes, p. 5)\n";
        assert_eq!(md, expected);
    }

    #[test]
    fn export_markdown_empty_list_and_singular() {
        let md = export_markdown("CDC-complete notes", "2026-12-10", &[]);
        assert_eq!(
            md,
            "# Notes — CDC-complete notes\n\nExported 2026-12-10 · 0 annotations\n\n_No annotations in this document._\n"
        );
        let one = hl(1, 2, 0, 4);
        let md = export_markdown("Exam Strategy", "2026-12-10", &[one]);
        assert!(md.contains("· 1 annotation\n"), "singular, no 's'");
        assert!(md.contains("## p. 3 — Yellow\n"));
        assert!(md.contains("> x\n"));
        assert!(!md.contains("Note:"), "no note line without a note");
        assert!(md.contains("(Exam Strategy, p. 3)\n"));
    }

    #[test]
    fn export_markdown_skips_empty_snippet_and_collapses_note() {
        // A highlight with no stored snippet gets no quote line; a
        // note with newlines/spaces collapses to one line (a
        // hand-edited sidecar must not break the Markdown layout).
        let mut h = hl(1, 0, 0, 4);
        h.snippet = String::new();
        h.note = "  first\nline   second  ".to_string();
        let md = export_markdown("Doc", "2026-12-10", &[h]);
        assert!(!md.contains("> "), "no quote line for an empty snippet");
        assert!(md.contains("Note: first line second\n"));
    }

    #[test]
    fn batch_b2_unified_export_includes_pins_and_notes() {
        let mut h = hl(1, 0, 0, 5);
        h.note = "remember".into();
        let pin = PinRecord {
            id: 2,
            source: "a.pdf".into(),
            source_path: "/docs/a.pdf".into(),
            page: 4,
            rect: Some([1.0, 2.0, 30.0, 40.0]),
            created_at: 1_700_000_000,
            w: 10,
            h: 20,
            png: "2.png".into(),
        };
        let md = export_markdown_unified("a", "2026-12-27", &[h], &[&pin]);
        assert!(md.contains("Note: remember"), "{md}");
        assert!(md.contains("# Figure pins (1)"), "{md}");
        assert!(md.contains("Source: /docs/a.pdf"), "{md}");
        assert!(md.contains("Image: 2.png"), "{md}");
        // Pins-only export is not the empty body.
        let md2 = export_markdown_unified("a", "2026-12-27", &[], &[&pin]);
        assert!(md2.contains("# Figure pins (1)"), "{md2}");
        assert!(!md2.contains("No annotations"), "{md2}");
    }

    #[test]
    fn export_filename_is_stem_notes_md() {
        assert_eq!(
            export_filename("CDC-complete notes"),
            "CDC-complete notes-notes.md"
        );
        assert_eq!(export_filename("Exam Strategy"), "Exam Strategy-notes.md");
    }

    #[test]
    fn civil_from_days_known_dates() {
        // Values from `date -u -d <date> +%s` / 86400.
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(10957), (2000, 1, 1));
        assert_eq!(civil_from_days(19782), (2024, 2, 29), "leap day");
        assert_eq!(civil_from_days(20147), (2025, 2, 28));
        assert_eq!(civil_from_days(20797), (2026, 12, 10));
    }

    #[test]
    fn export_date_string_is_a_real_ymd_date() {
        // The actual day varies — pin the shape, not the value: ten
        // chars, dashes at 4 and 7, a plausible month/day. (The
        // golden test above pins the header with a fixed date.)
        let s = export_date_string();
        assert_eq!(s.len(), 10, "YYYY-MM-DD, got {s:?}");
        assert_eq!(&s[4..5], "-");
        assert_eq!(&s[7..8], "-");
        let y: i32 = s[0..4].parse().unwrap();
        let m: u32 = s[5..7].parse().unwrap();
        let d: u32 = s[8..10].parse().unwrap();
        assert!((2026..=2100).contains(&y), "year {y} out of range");
        assert!((1..=12).contains(&m), "month {m} out of range");
        assert!((1..=31).contains(&d), "day {d} out of range");
    }

    #[test]
    fn missing_fields_entry_does_not_kill_the_file() {
        // F11/M1: an entry missing id/page/start/end/color parses
        // through the serde defaults (colour defaults to Yellow)
        // instead of failing the whole sidecar; the valid sibling
        // entry survives either way.
        let dir = tmp_dir("missing-fields");
        let doc = real_file("pdfviewer-annot-mf.pdf");
        with_data_dir(&dir, || {
            save_for(&doc, &[hl(1, 0, 0, 5)]).unwrap();
            let sidecar = path_for(&doc);
            let mut text = std::fs::read_to_string(&sidecar).unwrap();
            text = text.replace(
                "\"highlights\": [",
                "\"highlights\": [{\"start\": 1, \"end\": 4, \"note\": \"no id/page/color\"}, {\"note\": \"empty range\"}, ",
            );
            std::fs::write(&sidecar, text).unwrap();
            let (back, outcome) = load_for_with_status(&doc);
            assert_eq!(outcome, LoadOutcome::Primary);
            assert_eq!(
                back.len(),
                2,
                "valid + defaulted entry; empty range skipped"
            );
            let defaulted = back.iter().find(|h| h.note == "no id/page/color").unwrap();
            assert_eq!(defaulted.color, HighlightColor::Yellow);
            assert_eq!(defaulted.page, 0);
        });
        let _ = std::fs::remove_file(&doc);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_sidecar_recovers_backup_then_quarantines() {
        // F1/C1: corrupt primary + good .bak recovers (detectably);
        // corrupt both quarantines and reports, never silent-empty.
        let dir = tmp_dir("recover");
        let doc = real_file("pdfviewer-annot-rec.pdf");
        with_data_dir(&dir, || {
            save_for(&doc, &[hl(1, 0, 0, 5)]).unwrap();
            save_for(&doc, &[hl(1, 0, 0, 5), hl(2, 1, 0, 5)]).unwrap();
            let sidecar = path_for(&doc);
            std::fs::write(&sidecar, "{ truncated").unwrap();
            let (back, outcome) = load_for_with_status(&doc);
            assert_eq!(outcome, LoadOutcome::RecoveredFromBackup);
            assert_eq!(back.len(), 1, "the .bak generation (one highlight)");
            // Now corrupt the backup too: quarantine + empty + flag.
            std::fs::write(jsonfile::backup_path(&sidecar), "{ nope").unwrap();
            let (back, outcome) = load_for_with_status(&doc);
            assert_eq!(outcome, LoadOutcome::Quarantined);
            assert!(back.is_empty());
        });
        let _ = std::fs::remove_file(&doc);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn next_id_saturates_and_max_id_filtered() {
        // L14.
        assert_eq!(next_id(&[hl(u64::MAX - 1, 0, 0, 1)]), u64::MAX);
        assert_eq!(next_id(&[hl(u64::MAX, 0, 0, 1)]), u64::MAX);
        let stored = StoredHighlight {
            id: u64::MAX,
            page: 0,
            start: 0,
            end: 3,
            color: "Yellow".to_string(),
            kind: String::new(),
            note: String::new(),
            snippet: String::new(),
        };
        assert!(Highlight::try_from(stored).is_err());
    }

    #[test]
    fn export_markdown_escapes_snippet_markers() {
        // L13: embedded newlines collapse; a leading # or > is
        // escaped so the quote cannot inject Markdown structure.
        let mut h = hl(1, 0, 0, 4);
        h.snippet = "# not a heading\nsecond line".to_string();
        let md = export_markdown("Doc", "2026-12-10", &[h]);
        assert!(md.contains("> \\# not a heading second line\n"), "{md}");
        let mut h2 = hl(2, 0, 0, 4);
        h2.snippet = "> nested quote".to_string();
        let md2 = export_markdown("Doc", "2026-12-10", &[h2]);
        assert!(md2.contains("> \\> nested quote\n"), "{md2}");
    }

    #[cfg(unix)]
    #[test]
    fn legacy_lossy_sidecar_migrates_to_byte_key() {
        // F12: a sidecar written under the old lossy hash for a
        // non-UTF-8 filename is renamed to the byte key on load and
        // its highlights attach to the right document.
        use std::os::unix::ffi::OsStrExt;
        let dir = tmp_dir("legacy-migrate");
        let doc = std::env::temp_dir().join(std::ffi::OsStr::from_bytes(
            b"pdfviewer-annot-legacy-\xff.pdf",
        ));
        std::fs::write(&doc, b"%PDF-1.4 fake").unwrap();
        with_data_dir(&dir, || {
            let legacy = legacy_path_for(&doc);
            assert_ne!(legacy, path_for(&doc));
            std::fs::create_dir_all(legacy.parent().unwrap()).unwrap();
            let stored = StoredAnnotations {
                path: pathkey::legacy_lossy(&doc),
                highlights: vec![StoredHighlight {
                    id: 1,
                    page: 0,
                    start: 0,
                    end: 5,
                    color: "Yellow".to_string(),
                    kind: String::new(),
                    note: "legacy note".to_string(),
                    snippet: String::new(),
                }],
            };
            std::fs::write(&legacy, serde_json::to_string_pretty(&stored).unwrap()).unwrap();
            let back = load_for(&doc);
            assert_eq!(back.len(), 1);
            assert_eq!(back[0].note, "legacy note");
            assert!(!legacy.exists(), "renamed away from the legacy key");
            assert!(path_for(&doc).exists(), "now under the byte key");
        });
        let _ = std::fs::remove_file(&doc);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn store_path_mismatch_means_empty() {
        // A sidecar whose stored path is another document's (the
        // hash-collision defence) yields nothing for this document.
        let dir = tmp_dir("mismatch");
        let doc = real_file("pdfviewer-annot-mm.pdf");
        with_data_dir(&dir, || {
            let sidecar = path_for(&doc);
            if let Some(parent) = sidecar.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            std::fs::write(
                &sidecar,
                r#"{"path": "/tmp/some-other-document.pdf", "highlights": [{"id": 1, "page": 0, "start": 0, "end": 5, "color": "Yellow", "note": "not mine", "snippet": ""}]}"#,
            )
            .unwrap();
            assert!(
                load_for(&doc).is_empty(),
                "another document's notes must never attach here"
            );
        });
        let _ = std::fs::remove_file(&doc);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn c3_free_text_roundtrip_export() {
        let dir = tmp_dir("free-text");
        let doc = dir.join("doc.pdf");
        let h = Highlight {
            id: 1,
            page: 2,
            start: 0,
            end: 0,
            color: HighlightColor::Sky,
            kind: AnnotationKind::FreeText,
            note: "remember this".into(),
            snippet: String::new(),
        };
        save_for(&doc, &[h]).unwrap();
        let back = load_for(&doc);
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].kind, AnnotationKind::FreeText);
        assert_eq!(back[0].color, HighlightColor::Sky);
        let md = export_markdown("doc", "2026-12-27", &back);
        assert!(md.contains("Free-text note"), "{md}");
        assert!(md.contains("remember this"));
    }
}
