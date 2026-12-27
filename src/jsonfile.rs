//! Atomic JSON persistence with one backup generation (GLM F1 / C1).
//!
//! Every store in this app (annotation sidecars, `session.json`,
//! `bookmarks.json`) used to end in a bare `fs::write` with the result
//! discarded, and every load swallowed parse failures into an empty
//! default — so a crash mid-write truncated a file, the next load
//! silently yielded "nothing", and the next save overwrote the last
//! good copy. Permanent, invisible data loss from ordinary use.
//!
//! The rules here instead:
//! - Writes go to a unique sibling temp file, are fsynced, then
//!   renamed over the target (atomic on Linux). The previous primary
//!   is first rotated to `<file>.bak`, so one good generation always
//!   survives a crash at any point in the sequence.
//! - A missing file is NOT corruption: it loads as the default.
//! - A corrupt primary falls back to the `.bak`; the corrupt primary
//!   is quarantined (renamed to `<file>.corrupt`, never overwritten)
//!   so the next save cannot rotate it over the good backup.
//! - If both generations are corrupt, the load returns `Err` and both
//!   files are quarantined — the caller starts empty, but the damaged
//!   bytes stay on disk for manual recovery instead of being silently
//!   overwritten by the next save.
//! - Recovery is detectable: `load_or_backup` reports a
//!   [`LoadOutcome`] so the UI can toast it once instead of hiding it.

use serde::de::DeserializeOwned;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// How a load resolved — surfaced to the UI so a recovery is never
/// silent (one toast: "backup restored" / "corrupt file quarantined").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LoadOutcome {
    /// No file (and no backup): a fresh start, not an error.
    #[default]
    Missing,
    /// The primary file parsed cleanly.
    Primary,
    /// The primary was missing/corrupt; the `.bak` generation loaded.
    /// A corrupt primary was quarantined before this was returned.
    RecoveredFromBackup,
    /// Both generations were unreadable and have been quarantined;
    /// the caller starts from the default. Only produced by callers
    /// handling the `Err` from [`load_or_backup`].
    Quarantined,
}

impl LoadOutcome {
    /// True when the user should be told something happened.
    pub fn needs_notice(self) -> bool {
        matches!(
            self,
            LoadOutcome::RecoveredFromBackup | LoadOutcome::Quarantined
        )
    }
}

/// `<path><suffix>` as a sibling path (appended to the full file
/// name, so `bookmarks.json` backs up to `bookmarks.json.bak`, never
/// colliding with some other `bookmarks.*` file).
fn sibling_with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

pub fn backup_path(path: &Path) -> PathBuf {
    sibling_with_suffix(path, ".bak")
}

/// Atomically replace `path` with `json`, keeping one `.bak`
/// generation of the previous contents. The temp file is a unique
/// sibling (same filesystem, so the rename is atomic; unique name, so
/// two saves can never share a temp file).
pub fn write_atomic(path: &Path, json: &str) -> io::Result<()> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp = sibling_with_suffix(path, &format!(".tmp.{}.{}", std::process::id(), n));
    let write_tmp = (|| -> io::Result<()> {
        let mut f = File::create(&tmp)?;
        f.write_all(json.as_bytes())?;
        let t0 = std::time::Instant::now();
        f.sync_all()?; // bytes reach the platter before the rename
        crate::perf::log_stall("fsync", t0.elapsed());
        Ok(())
    })();
    if let Err(e) = write_tmp {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    // Rotate the previous primary to .bak, then rename the temp over
    // the target. A crash between the two renames leaves no primary
    // but a good .bak, which load_or_backup recovers from.
    let bak = backup_path(path);
    let rotated = if path.exists() {
        fs::rename(path, &bak).map(|()| true)
    } else {
        Ok(false)
    };
    match rotated {
        Ok(had_primary) => match fs::rename(&tmp, path) {
            Ok(()) => {
                sync_parent_dir(path);
                Ok(())
            }
            Err(e) => {
                // Best effort: put the previous primary back so the
                // store is exactly as it was before the failed save.
                if had_primary {
                    let _ = fs::rename(&bak, path);
                }
                let _ = fs::remove_file(&tmp);
                Err(e)
            }
        },
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            Err(e)
        }
    }
}

/// fsync the containing directory so the rename itself is durable.
/// Best effort: the rename already happened, so a failure here must
/// not misreport the save as failed.
fn sync_parent_dir(path: &Path) {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            if let Ok(dir) = File::open(parent) {
                let _ = dir.sync_all();
            }
        }
    }
}

fn read_json<T: DeserializeOwned>(path: &Path) -> io::Result<T> {
    let bytes = fs::read(path)?;
    serde_json::from_slice(&bytes)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))
}

/// Move `path` aside to `<path>.corrupt` (or `.corrupt.1`, `.2`, …
/// when earlier quarantines exist) — a quarantined file is NEVER
/// overwritten, so repeated corruption keeps every damaged copy.
/// Returns the quarantine destination, or `None` when there was no
/// file to move.
pub fn quarantine(path: &Path) -> io::Result<Option<PathBuf>> {
    if !path.exists() {
        return Ok(None);
    }
    for n in 0.. {
        let dest = if n == 0 {
            sibling_with_suffix(path, ".corrupt")
        } else {
            sibling_with_suffix(path, &format!(".corrupt.{n}"))
        };
        if !dest.exists() {
            fs::rename(path, &dest)?;
            return Ok(Some(dest));
        }
    }
    unreachable!("the quarantine counter always finds a free name")
}

/// Load JSON from `path`, falling back to the `.bak` generation.
///
/// - Primary parses → `(value, Primary)`.
/// - Primary missing, backup parses → `(value, RecoveredFromBackup)`
///   (the crash-between-renames case).
/// - Primary corrupt, backup parses → the corrupt primary is
///   quarantined, then `(value, RecoveredFromBackup)`.
/// - Both missing → `(T::default(), Missing)` — NotFound is a fresh
///   start, not corruption.
/// - Anything else unreadable → both files are quarantined (when
///   they exist) and `Err` is returned; the caller starts empty and
///   records [`LoadOutcome::Quarantined`]. A non-NotFound I/O error
///   on the primary (e.g. permissions) is NOT quarantined — it may
///   be transient — but still returns `Err` rather than a silent
///   empty default.
pub fn load_or_backup<T: DeserializeOwned + Default>(path: &Path) -> io::Result<(T, LoadOutcome)> {
    match read_json::<T>(path) {
        Ok(v) => Ok((v, LoadOutcome::Primary)),
        Err(primary_err) => {
            let bak = backup_path(path);
            match read_json::<T>(&bak) {
                Ok(v) => {
                    if primary_err.kind() != io::ErrorKind::NotFound {
                        // Quarantine the corrupt primary now, or the
                        // next save would rotate it over this backup.
                        quarantine(path)?;
                    }
                    Ok((v, LoadOutcome::RecoveredFromBackup))
                }
                Err(bak_err) => {
                    if primary_err.kind() == io::ErrorKind::NotFound
                        && bak_err.kind() == io::ErrorKind::NotFound
                    {
                        return Ok((T::default(), LoadOutcome::Missing));
                    }
                    if primary_err.kind() == io::ErrorKind::InvalidData {
                        quarantine(path)?;
                    }
                    if bak_err.kind() == io::ErrorKind::InvalidData {
                        quarantine(&bak)?;
                    }
                    Err(primary_err)
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};
    use std::sync::atomic::AtomicU64;

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    struct Sample {
        #[serde(default)]
        n: u32,
        #[serde(default)]
        label: String,
    }

    fn tmp_file(name: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "pdfviewer-jsonfile-test-{name}-{}-{n}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::create_dir_all(&dir);
        dir.join("store.json")
    }

    fn cleanup(path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = fs::remove_dir_all(parent);
        }
    }

    #[test]
    fn atomic_write_replaces_and_keeps_one_bak() {
        let path = tmp_file("replace");
        write_atomic(&path, r#"{"n":1,"label":"first"}"#).unwrap();
        assert!(!backup_path(&path).exists(), "no bak before a second write");
        write_atomic(&path, r#"{"n":2,"label":"second"}"#).unwrap();
        let (v, outcome) = load_or_backup::<Sample>(&path).unwrap();
        assert_eq!(outcome, LoadOutcome::Primary);
        assert_eq!(v.n, 2);
        let bak: Sample =
            serde_json::from_str(&fs::read_to_string(backup_path(&path)).unwrap()).unwrap();
        assert_eq!(bak.n, 1, "the previous generation is the .bak");
        // A third write rotates again: still exactly one generation.
        write_atomic(&path, r#"{"n":3,"label":"third"}"#).unwrap();
        let bak: Sample =
            serde_json::from_str(&fs::read_to_string(backup_path(&path)).unwrap()).unwrap();
        assert_eq!(bak.n, 2);
        cleanup(&path);
    }

    #[test]
    fn missing_file_is_default_not_corruption() {
        let path = tmp_file("missing");
        let (v, outcome) = load_or_backup::<Sample>(&path).unwrap();
        assert_eq!(v, Sample::default());
        assert_eq!(outcome, LoadOutcome::Missing);
        assert!(!outcome.needs_notice());
        cleanup(&path);
    }

    #[test]
    fn corrupt_primary_recovers_from_bak_and_quarantines() {
        let path = tmp_file("recover");
        write_atomic(&path, r#"{"n":1,"label":"good"}"#).unwrap();
        write_atomic(&path, r#"{"n":2,"label":"newer"}"#).unwrap();
        // Crash mid-write simulation: primary truncated.
        fs::write(&path, "{\"n\":2,\"lab").unwrap();
        let (v, outcome) = load_or_backup::<Sample>(&path).unwrap();
        assert_eq!(outcome, LoadOutcome::RecoveredFromBackup);
        assert!(outcome.needs_notice());
        assert_eq!(v.n, 1, "the backup generation loads");
        assert!(!path.exists(), "corrupt primary was quarantined away");
        let quarantined = sibling_with_suffix(&path, ".corrupt");
        assert_eq!(
            fs::read_to_string(&quarantined).unwrap(),
            "{\"n\":2,\"lab",
            "damaged bytes preserved for manual recovery"
        );
        // The next save must not rotate anything over the good .bak:
        // primary is absent, so the backup survives the save.
        write_atomic(&path, r#"{"n":3,"label":"after"}"#).unwrap();
        let bak: Sample =
            serde_json::from_str(&fs::read_to_string(backup_path(&path)).unwrap()).unwrap();
        assert_eq!(bak.n, 1);
        cleanup(&path);
    }

    #[test]
    fn missing_primary_recovers_from_bak() {
        // Crash between the rotate-to-bak and rename-temp steps.
        let path = tmp_file("missing-primary");
        write_atomic(&path, r#"{"n":7,"label":"kept"}"#).unwrap();
        fs::rename(&path, backup_path(&path)).unwrap();
        let (v, outcome) = load_or_backup::<Sample>(&path).unwrap();
        assert_eq!(outcome, LoadOutcome::RecoveredFromBackup);
        assert_eq!(v.n, 7);
        cleanup(&path);
    }

    #[test]
    fn corrupt_both_is_err_and_quarantines_both() {
        let path = tmp_file("both-corrupt");
        fs::write(&path, "{ nope").unwrap();
        fs::write(backup_path(&path), "{ also nope").unwrap();
        let err = load_or_backup::<Sample>(&path).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        assert!(!path.exists(), "primary quarantined");
        assert!(!backup_path(&path).exists(), "backup quarantined");
        assert!(sibling_with_suffix(&path, ".corrupt").exists());
        assert!(sibling_with_suffix(&backup_path(&path), ".corrupt").exists());
        // A second corruption never overwrites the first quarantine.
        fs::write(&path, "{ nope again").unwrap();
        assert!(load_or_backup::<Sample>(&path).is_err());
        assert_eq!(
            fs::read_to_string(sibling_with_suffix(&path, ".corrupt")).unwrap(),
            "{ nope",
            "first quarantine untouched"
        );
        assert_eq!(
            fs::read_to_string(sibling_with_suffix(&path, ".corrupt.1")).unwrap(),
            "{ nope again"
        );
        cleanup(&path);
    }

    #[test]
    fn corrupt_primary_without_bak_is_err_not_empty_default() {
        // The C1 chain's first link: this must never read as "empty".
        let path = tmp_file("no-bak");
        fs::write(&path, "").unwrap();
        assert!(load_or_backup::<Sample>(&path).is_err());
        assert!(!path.exists(), "quarantined, so a save cannot bury it");
        cleanup(&path);
    }
}
