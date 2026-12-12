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

use crate::jsonfile::{self, LoadOutcome};
use crate::pathkey;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io;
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
    /// How the on-disk file loaded (F1) — the app toasts a recovery
    /// once instead of hiding it.
    load_outcome: LoadOutcome,
}

impl BookmarkStore {
    pub fn load() -> BookmarkStore {
        Self::load_at(data_file_path())
    }

    /// Load from an explicit path (the unit tests' entry point).
    /// A corrupt file recovers from its `.bak` generation or is
    /// quarantined (F1) — never silently empty-then-overwritten.
    pub fn load_at(path: PathBuf) -> BookmarkStore {
        let (mut map, load_outcome): (HashMap<String, Vec<Bookmark>>, LoadOutcome) =
            match jsonfile::load_or_backup(&path) {
                Ok(pair) => pair,
                Err(e) => {
                    eprintln!(
                        "[bookmarks] {} unreadable ({e}) — quarantined, starting empty",
                        path.display()
                    );
                    (HashMap::new(), LoadOutcome::Quarantined)
                }
            };
        // Back-compat (ADR-031): an old file without `label` /
        // `end` parses through the serde defaults above, and
        // normalize fills the "Page N" label — the restore never
        // drops a bookmark for missing new fields.
        for list in map.values_mut() {
            normalize(list);
        }
        BookmarkStore {
            path,
            map,
            load_outcome,
        }
    }

    /// How `bookmarks.json` loaded at startup (F1 recovery notice).
    pub fn load_outcome(&self) -> LoadOutcome {
        self.load_outcome
    }

    /// Persist atomically with one `.bak` generation (F1). Errors
    /// are returned, never swallowed.
    fn save(&self) -> io::Result<()> {
        let json = serde_json::to_string_pretty(&self.map)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
        jsonfile::write_atomic(&self.path, &json)
    }

    /// Byte-based identity key (F12): a UTF-8 canonical path keys as
    /// itself — identical to the old lossy key, so existing
    /// bookmarks.json entries keep matching — while a non-UTF-8
    /// name keys by its raw bytes and can no longer collide with a
    /// different file that lossy-converts to the same string.
    fn key(path: &Path) -> String {
        pathkey::identity(path)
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

    pub fn add(&mut self, path: &Path, page: usize, label: String) -> io::Result<()> {
        let k = Self::key(path);
        let list = self.map.entry(k).or_default();
        if !list.iter().any(|b| b.page == page) {
            list.push(Bookmark {
                page,
                label,
                end: None,
            });
            list.sort_by_key(|b| b.page);
            return self.save();
        }
        Ok(())
    }

    /// Rename a bookmark in place (ADR-031): the inline edit in the
    /// Bookmarks list commits through here on every change, so a
    /// half-typed label is never lost to a kill. A missing bookmark
    /// (or an empty new label — the row keeps the old one) is a
    /// no-op, not an error.
    pub fn rename(&mut self, path: &Path, page: usize, label: String) -> io::Result<()> {
        if label.trim().is_empty() {
            return Ok(());
        }
        let k = Self::key(path);
        if let Some(list) = self.map.get_mut(&k) {
            if let Some(b) = list.iter_mut().find(|b| b.page == page) {
                b.label = label;
                return self.save();
            }
        }
        Ok(())
    }

    /// Set (or clear, with `None`) the end page of a range bookmark
    /// (ADR-031) — the "End here" button in the Bookmarks list sets
    /// the end to the current page. Returns false and changes
    /// nothing when there is no bookmark starting on `page`, or
    /// when the end does not extend past the start (a range must
    /// cover at least two pages); the caller leaves the button
    /// disabled in that case, so false is the guard, not an error.
    pub fn set_end(&mut self, path: &Path, page: usize, end: Option<usize>) -> io::Result<bool> {
        if let Some(e) = end {
            if e <= page {
                return Ok(false);
            }
        }
        let k = Self::key(path);
        let Some(list) = self.map.get_mut(&k) else {
            return Ok(false);
        };
        let Some(b) = list.iter_mut().find(|b| b.page == page) else {
            return Ok(false);
        };
        b.end = end;
        self.save()?;
        Ok(true)
    }

    /// Replace one document's whole bookmark list (undo/redo).
    /// An empty list removes the document entry, matching `remove`.
    pub fn replace_all(&mut self, path: &Path, mut bookmarks: Vec<Bookmark>) -> io::Result<()> {
        let k = Self::key(path);
        bookmarks.sort_by_key(|b| b.page);
        normalize(&mut bookmarks);
        if bookmarks.is_empty() {
            self.map.remove(&k);
        } else {
            self.map.insert(k, bookmarks);
        }
        self.save()
    }

    pub fn remove(&mut self, path: &Path, page: usize) -> io::Result<()> {
        let k = Self::key(path);
        if let Some(list) = self.map.get_mut(&k) {
            list.retain(|b| b.page != page);
            if list.is_empty() {
                self.map.remove(&k);
            }
            return self.save();
        }
        Ok(())
    }
}

fn data_file_path() -> PathBuf {
    data_dir().join("bookmarks.json")
}

/// The XDG data dir shared by bookmarks (`bookmarks.json`) and the
/// session (`session.json`, ADR-014). Renamed with the RustyPapers
/// rebrand (ADR-095): `~/.local/share/rustypapers/`. On first use,
/// data from the pre-rebrand `~/.local/share/pdfviewer/` is copied
/// across (the old dir is left in place as a backup, never deleted).
pub(crate) fn data_dir() -> PathBuf {
    let dir = if let Some(dirs) = directories::ProjectDirs::from("", "", "rustypapers") {
        dirs.data_dir().to_path_buf()
    } else if let Some(home) = std::env::var_os("HOME").filter(|h| !h.is_empty()) {
        // L12: never fall back to a RELATIVE path — with HOME unset a
        // relative ".local/share/..." would write under the current
        // working directory, where the data then "vanishes" on the
        // next launch from elsewhere.
        PathBuf::from(home).join(".local/share/rustypapers")
    } else {
        eprintln!("[store] no XDG data dir and no HOME — using a temp data dir");
        std::env::temp_dir().join("rustypapers-data")
    };
    migrate_legacy_data_dir(&dir);
    dir
}

/// ADR-095 migration: if `new_dir` has no session/bookmarks yet and
/// the legacy sibling `pdfviewer/` dir exists, copy its contents
/// (session, bookmarks, annotations, pins) into `new_dir`. Copy,
/// never move — the legacy dir stays as a backup. Best-effort: a
/// failure logs and the app starts with whatever is in `new_dir`.
fn migrate_legacy_data_dir(new_dir: &Path) {
    let Some(parent) = new_dir.parent() else {
        return;
    };
    let legacy = parent.join("pdfviewer");
    if legacy == new_dir || !legacy.is_dir() {
        return;
    }
    let already = new_dir.join("session.json").exists()
        || new_dir.join("bookmarks.json").exists()
        || new_dir.join("annotations").is_dir();
    if already {
        return;
    }
    match copy_dir_recursive(&legacy, new_dir) {
        Ok(n) => eprintln!(
            "[store] migrated {n} file(s) from {} to {} (legacy dir kept as backup)",
            legacy.display(),
            new_dir.display()
        ),
        Err(e) => eprintln!("[store] legacy data migration failed: {e}"),
    }
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> io::Result<usize> {
    std::fs::create_dir_all(dst)?;
    let mut copied = 0;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copied += copy_dir_recursive(&from, &to)?;
        } else if !to.exists() {
            std::fs::copy(&from, &to)?;
            copied += 1;
        }
    }
    Ok(copied)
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
    fn corrupt_bookmarks_recover_from_bak() {
        // F1/C1: corrupt primary + good .bak recovers detectably;
        // corrupt both quarantines instead of silent-empty.
        let dir = std::env::temp_dir().join(format!("pdfviewer-store-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("bookmarks.json");
        let doc = Path::new("/tmp/store-test-doc.pdf");
        let mut store = BookmarkStore::load_at(path.clone());
        assert_eq!(store.load_outcome(), LoadOutcome::Missing);
        store.add(doc, 1, "one".to_string()).unwrap();
        store.add(doc, 2, "two".to_string()).unwrap();
        std::fs::write(&path, "{ truncated").unwrap();
        let recovered = BookmarkStore::load_at(path.clone());
        assert_eq!(recovered.load_outcome(), LoadOutcome::RecoveredFromBackup);
        assert_eq!(recovered.get(doc).len(), 1, "the .bak generation");
        std::fs::write(jsonfile::backup_path(&path), "{ nope").unwrap();
        let quarantined = BookmarkStore::load_at(path.clone());
        assert_eq!(quarantined.load_outcome(), LoadOutcome::Quarantined);
        assert!(quarantined.get(doc).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn data_dir_is_always_absolute() {
        // L12.
        assert!(data_dir().is_absolute(), "{:?}", data_dir());
    }

    #[test]
    fn legacy_data_dir_migrates_without_deleting_backup() {
        // ADR-095: pre-rebrand pdfviewer/ data copies into
        // rustypapers/ on first use; the legacy dir stays intact,
        // and a second run does not overwrite migrated files.
        let base =
            std::env::temp_dir().join(format!("rustypapers-migrate-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let legacy = base.join("pdfviewer");
        std::fs::create_dir_all(legacy.join("annotations")).unwrap();
        std::fs::write(legacy.join("session.json"), b"{\"tabs\":[]}").unwrap();
        std::fs::write(legacy.join("annotations/a.json"), b"[]").unwrap();
        let new_dir = base.join("rustypapers");
        migrate_legacy_data_dir(&new_dir);
        assert_eq!(
            std::fs::read(new_dir.join("session.json")).unwrap(),
            b"{\"tabs\":[]}"
        );
        assert!(new_dir.join("annotations/a.json").exists());
        assert!(legacy.join("session.json").exists(), "backup kept");
        // Second run: existing data wins, nothing clobbered.
        std::fs::write(new_dir.join("session.json"), b"newer").unwrap();
        migrate_legacy_data_dir(&new_dir);
        assert_eq!(
            std::fs::read(new_dir.join("session.json")).unwrap(),
            b"newer"
        );
        let _ = std::fs::remove_dir_all(&base);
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

    #[test]
    fn list_model_sorts_deletes_renames_and_isolates_documents() {
        // ADR-105 panel model: get() is page-sorted regardless of
        // insertion order, delete/rename hit only the named start
        // page, and one document's bookmarks never leak into
        // another's list.
        let dir =
            std::env::temp_dir().join(format!("rustypapers-store-list-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("bookmarks.json");
        let a = Path::new("/tmp/list-test-a.pdf");
        let b = Path::new("/tmp/list-test-b.pdf");
        let mut store = BookmarkStore::load_at(path.clone());
        store.add(a, 9, "later".to_string()).unwrap();
        store.add(a, 2, "earlier".to_string()).unwrap();
        store.add(a, 5, "middle".to_string()).unwrap();
        store.add(b, 2, "other doc".to_string()).unwrap();
        let pages: Vec<usize> = store.get(a).iter().map(|x| x.page).collect();
        assert_eq!(pages, vec![2, 5, 9], "sorted by page");
        assert_eq!(store.get(b).len(), 1, "per-document isolation");
        assert_eq!(store.get(b)[0].label, "other doc");
        // Rename touches only its bookmark; empty label is a no-op.
        store.rename(a, 5, "renamed".to_string()).unwrap();
        store.rename(a, 5, "   ".to_string()).unwrap();
        let list = store.get(a);
        assert_eq!(list[1].label, "renamed");
        assert_eq!(list[0].label, "earlier");
        // Delete by start page; the other document is untouched,
        // and the change persists across a reload.
        store.remove(a, 2).unwrap();
        assert_eq!(
            store.get(a).iter().map(|x| x.page).collect::<Vec<_>>(),
            vec![5, 9]
        );
        assert_eq!(store.get(b).len(), 1);
        let reloaded = BookmarkStore::load_at(path);
        assert_eq!(reloaded.get(a), store.get(a));
        assert_eq!(reloaded.get(b), store.get(b));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
