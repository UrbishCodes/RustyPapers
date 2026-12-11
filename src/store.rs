//! Bookmarks, persisted as JSON in the XDG data dir.
//! Keyed by canonical file path so renames/moves don't silently attach
//! bookmarks to the wrong file (they just stop matching).
//!
//! A bookmark is one page, or a page RANGE (ADR-031): `end` is the
//! 0-based last page of the range, `None` for a single page. The
//! identity of a bookmark is its START page — Ctrl+D toggles only
//! the bookmark starting on the current page, and the × button
//! deletes by start page. A bookmark carries a user-editable label
//! (ADR-031); the auto-label is the page's first text line, or
//! "Page N" when the page has no text.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// How long an auto-label may run before it is cut with an ellipsis
/// (ADR-031) — long enough to read as a heading, short enough for
/// the narrow rail.
pub const AUTO_LABEL_MAX_CHARS: usize = 40;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Bookmark {
    /// 0-based start page index.
    pub page: usize,
    /// User-editable label (ADR-031). Defaults to empty on old files
    /// that predate labels — `normalize` fills "Page N" in.
    #[serde(default)]
    pub label: String,
    /// 0-based end page of a range (ADR-031), `None` for a single
    /// page. Absent on old files — `#[serde(default)]` keeps those
    /// loading — and never written for single bookmarks
    /// (`skip_serializing_if`), so a file with no ranges keeps
    /// exactly the old shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<usize>,
}

impl Bookmark {
    /// Row text in the Bookmarks list (ADR-031): the label plus the
    /// page it covers, so a renamed bookmark still says where it
    /// goes — `label — p. N` for a single page, `label — p. A–B`
    /// for a range. A click jumps to the start page either way.
    pub fn display_label(&self) -> String {
        match self.end {
            Some(e) if e > self.page => {
                format!("{} — p. {}–{}", self.label, self.page + 1, e + 1)
            }
            _ => format!("{} — p. {}", self.label, self.page + 1),
        }
    }

    /// True when this bookmark covers a range (more than one page).
    pub fn is_range(&self) -> bool {
        self.end.map(|e| e > self.page).unwrap_or(false)
    }
}

/// Auto-label for a bookmark on `page` (ADR-031): the page's first
/// non-empty text line, whitespace-collapsed, cut to
/// `AUTO_LABEL_MAX_CHARS` with an ellipsis when longer. Falls back
/// to "Page N" when the page has no text (a scanned page) — the
/// label never comes out empty. Pure, so the unit tests pin it.
pub fn auto_label(page_text: &str, page: usize) -> String {
    let fallback = format!("Page {}", page + 1);
    let Some(line) = page_text
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .find(|l| !l.is_empty())
    else {
        return fallback;
    };
    if line.chars().count() > AUTO_LABEL_MAX_CHARS {
        let cut: String = line.chars().take(AUTO_LABEL_MAX_CHARS).collect();
        format!("{cut}…")
    } else {
        line
    }
}

/// Repair one loaded list in place (ADR-031): a label that came out
/// empty (an old file without the field) becomes "Page N", and an
/// end that does not extend past the start (a hand-edited file, or
/// a stale range) is dropped back to a single page. Old files load;
/// they just never carry a broken bookmark into the UI.
fn normalize(list: &mut [Bookmark]) {
    for b in list.iter_mut() {
        if b.label.trim().is_empty() {
            b.label = format!("Page {}", b.page + 1);
        }
        if b.end.map(|e| e <= b.page).unwrap_or(false) {
            b.end = None;
        }
    }
}

pub struct BookmarkStore {
    path: PathBuf,
    map: HashMap<String, Vec<Bookmark>>,
}

impl BookmarkStore {
    pub fn load() -> BookmarkStore {
        let path = data_file_path();
        let mut map: HashMap<String, Vec<Bookmark>> = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        // Back-compat (ADR-031): an old file without `label` /
        // `end` parses through the serde defaults above, and
        // normalize fills the "Page N" label — the restore never
        // drops a bookmark for missing new fields.
        for list in map.values_mut() {
            normalize(list);
        }
        BookmarkStore { path, map }
    }

    fn save(&self) {
        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&self.map) {
            let _ = std::fs::write(&self.path, json);
        }
    }

    fn key(path: &Path) -> String {
        path.canonicalize()
            .unwrap_or_else(|_| path.to_path_buf())
            .to_string_lossy()
            .into_owned()
    }

    pub fn get(&self, path: &Path) -> Vec<Bookmark> {
        let mut v = self.map.get(&Self::key(path)).cloned().unwrap_or_default();
        v.sort_by_key(|b| b.page);
        v
    }

    pub fn has(&self, path: &Path, page: usize) -> bool {
        self.map
            .get(&Self::key(path))
            .map(|v| v.iter().any(|b| b.page == page))
            .unwrap_or(false)
    }

    pub fn add(&mut self, path: &Path, page: usize, label: String) {
        let k = Self::key(path);
        let list = self.map.entry(k).or_default();
        if !list.iter().any(|b| b.page == page) {
            list.push(Bookmark {
                page,
                label,
                end: None,
            });
            list.sort_by_key(|b| b.page);
            self.save();
        }
    }

    /// Rename a bookmark in place (ADR-031): the inline edit in the
    /// Bookmarks list commits through here on every change, so a
    /// half-typed label is never lost to a kill. A missing bookmark
    /// (or an empty new label — the row keeps the old one) is a
    /// no-op, not an error.
    pub fn rename(&mut self, path: &Path, page: usize, label: String) {
        if label.trim().is_empty() {
            return;
        }
        let k = Self::key(path);
        if let Some(list) = self.map.get_mut(&k) {
            if let Some(b) = list.iter_mut().find(|b| b.page == page) {
                b.label = label;
                self.save();
            }
        }
    }

    /// Set (or clear, with `None`) the end page of a range bookmark
    /// (ADR-031) — the "End here" button in the Bookmarks list sets
    /// the end to the current page. Returns false and changes
    /// nothing when there is no bookmark starting on `page`, or
    /// when the end does not extend past the start (a range must
    /// cover at least two pages); the caller leaves the button
    /// disabled in that case, so false is the guard, not an error.
    pub fn set_end(&mut self, path: &Path, page: usize, end: Option<usize>) -> bool {
        if let Some(e) = end {
            if e <= page {
                return false;
            }
        }
        let k = Self::key(path);
        let Some(list) = self.map.get_mut(&k) else {
            return false;
        };
        let Some(b) = list.iter_mut().find(|b| b.page == page) else {
            return false;
        };
        b.end = end;
        self.save();
        true
    }

    /// Replace one document's whole bookmark list (undo/redo).
    /// An empty list removes the document entry, matching `remove`.
    pub fn replace_all(&mut self, path: &Path, mut bookmarks: Vec<Bookmark>) {
        let k = Self::key(path);
        bookmarks.sort_by_key(|b| b.page);
        normalize(&mut bookmarks);
        if bookmarks.is_empty() {
            self.map.remove(&k);
        } else {
            self.map.insert(k, bookmarks);
        }
        self.save();
    }

    pub fn remove(&mut self, path: &Path, page: usize) {
        let k = Self::key(path);
        if let Some(list) = self.map.get_mut(&k) {
            list.retain(|b| b.page != page);
            if list.is_empty() {
                self.map.remove(&k);
            }
            self.save();
        }
    }
}

fn data_file_path() -> PathBuf {
    data_dir().join("bookmarks.json")
}

/// The XDG data dir shared by bookmarks (`bookmarks.json`) and the
/// session (`session.json`, ADR-014).
pub(crate) fn data_dir() -> PathBuf {
    directories::ProjectDirs::from("", "", "pdfviewer")
        .map(|d| d.data_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from(".local/share/pdfviewer"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_format_without_label_and_end_still_loads() {
        // ADR-031: a bookmarks.json written before labels/ranges
        // has neither new field — it must parse, with the label
        // defaulting (normalize fills "Page N") and no range.
        let json = r#"[{"page": 4}]"#;
        let mut list: Vec<Bookmark> = serde_json::from_str(json).unwrap();
        normalize(&mut list);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].page, 4);
        assert_eq!(list[0].label, "Page 5");
        assert_eq!(list[0].end, None);
        assert!(!list[0].is_range());
    }

    #[test]
    fn old_format_with_label_but_no_end_still_loads() {
        let json = r#"[{"page": 0, "label": "Page 1"}]"#;
        let mut list: Vec<Bookmark> = serde_json::from_str(json).unwrap();
        normalize(&mut list);
        assert_eq!(list[0].label, "Page 1");
        assert_eq!(list[0].end, None);
    }

    #[test]
    fn new_format_round_trips_and_singles_omit_end() {
        let b = Bookmark {
            page: 0,
            label: "exam material".to_string(),
            end: Some(2),
        };
        let json = serde_json::to_string(&b).unwrap();
        assert_eq!(
            serde_json::from_str::<Bookmark>(&json).unwrap(),
            b,
            "range round trip"
        );
        // A single bookmark writes no `end` key at all, so a file
        // with no ranges keeps exactly the old shape.
        let single = Bookmark {
            page: 4,
            label: "Page 5".to_string(),
            end: None,
        };
        assert_eq!(
            serde_json::to_string(&single).unwrap(),
            r#"{"page":4,"label":"Page 5"}"#
        );
    }

    #[test]
    fn display_label_single_and_range() {
        let single = Bookmark {
            page: 0,
            label: "Introduction to compiler".to_string(),
            end: None,
        };
        assert_eq!(single.display_label(), "Introduction to compiler — p. 1");
        let range = Bookmark {
            page: 0,
            label: "exam material".to_string(),
            end: Some(2),
        };
        assert_eq!(range.display_label(), "exam material — p. 1–3");
        // A degenerate end (== start) displays as a single page —
        // normalize drops it on load, so the UI can never show
        // "p. 1–1".
        let degenerate = Bookmark {
            page: 0,
            label: "x".to_string(),
            end: Some(0),
        };
        assert_eq!(degenerate.display_label(), "x — p. 1");
        assert!(!degenerate.is_range());
    }

    #[test]
    fn auto_label_first_line_collapsed_and_truncated() {
        assert_eq!(
            auto_label("Introduction to compiler\nWednesday, July 30, 2025\n", 0),
            "Introduction to compiler"
        );
        // Blank leading lines are skipped, inner whitespace collapses.
        assert_eq!(
            auto_label("\n\n  Chapter   3:   Trees  \nmore text\n", 2),
            "Chapter 3: Trees"
        );
        // Longer than 40 chars: cut at the char boundary + ellipsis.
        let long = "A compiler is a translator software program that takes its input";
        let got = auto_label(long, 0);
        assert_eq!(got.chars().count(), AUTO_LABEL_MAX_CHARS + 1);
        assert!(got.ends_with('…'));
        assert!(got.starts_with("A compiler is a translator software"));
        // Exactly 40 chars: no ellipsis.
        let exact = "0123456789012345678901234567890123456789";
        assert_eq!(auto_label(exact, 0), exact);
    }

    #[test]
    fn auto_label_falls_back_to_page_n_without_text() {
        assert_eq!(auto_label("", 0), "Page 1");
        assert_eq!(auto_label("\n  \n\t\n", 4), "Page 5");
    }

    #[test]
    fn normalize_repairs_empty_label_and_degenerate_end() {
        let mut list = vec![
            Bookmark {
                page: 1,
                label: "   ".to_string(),
                end: Some(1),
            },
            Bookmark {
                page: 5,
                label: "kept".to_string(),
                end: Some(3),
            },
        ];
        normalize(&mut list);
        assert_eq!(list[0].label, "Page 2");
        assert_eq!(list[0].end, None);
        assert_eq!(list[1].label, "kept");
        assert_eq!(list[1].end, None);
    }
}
