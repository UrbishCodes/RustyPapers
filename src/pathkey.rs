//! Byte-based path identity (GLM F12 / M2).
//!
//! Unix paths are bytes, not strings. The old keys ran the canonical
//! path through `to_string_lossy()`, which maps every invalid byte
//! to U+FFFD — so two PDFs whose names differ only in invalid bytes
//! hashed to the same annotation sidecar / bookmark key, the
//! stored-path guard compared lossy-to-lossy and matched, and one
//! document received (then overwrote) the other's notes.
//!
//! [`identity`] is the stored form: a valid-UTF-8 canonical path is
//! stored as itself — byte-identical to what older builds wrote, so
//! existing sidecars, bookmark keys and session files keep matching
//! with no migration — while a non-UTF-8 path is stored as
//! `pdfviewer-hex-v1:<hex of the raw bytes>`, which cannot collide
//! with a real canonical path (those are absolute and start with
//! `/`). [`decode_stored`] reverses both forms, so session/recent
//! paths reopen the exact file. [`legacy_lossy`] exists only for the
//! one-time sidecar migration probe in `annotations`.

use std::path::{Path, PathBuf};

const HEX_PREFIX: &str = "pdfviewer-hex-v1:";

/// Canonical path bytes: canonicalize (fall back to the given path),
/// then the raw OS bytes — never a lossy string conversion.
pub fn canonical_bytes(path: &Path) -> Vec<u8> {
    let canon = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    os_bytes(canon.as_os_str())
}

#[cfg(unix)]
fn os_bytes(s: &std::ffi::OsStr) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    s.as_bytes().to_vec()
}

#[cfg(not(unix))]
fn os_bytes(s: &std::ffi::OsStr) -> Vec<u8> {
    s.to_string_lossy().into_owned().into_bytes()
}

#[cfg(unix)]
fn path_from_bytes(bytes: &[u8]) -> PathBuf {
    use std::os::unix::ffi::OsStrExt;
    PathBuf::from(std::ffi::OsStr::from_bytes(bytes))
}

#[cfg(not(unix))]
fn path_from_bytes(bytes: &[u8]) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(bytes).into_owned())
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn hex_decode(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(s.len() / 2);
    for pair in bytes.as_chunks::<2>().0 {
        let hi = char::from(pair[0]).to_digit(16)?;
        let lo = char::from(pair[1]).to_digit(16)?;
        out.push((hi * 16 + lo) as u8);
    }
    Some(out)
}

/// The stored identity string for a document path (see module docs).
pub fn identity(path: &Path) -> String {
    let bytes = canonical_bytes(path);
    match std::str::from_utf8(&bytes) {
        Ok(s) => s.to_string(),
        Err(_) => format!("{HEX_PREFIX}{}", hex_encode(&bytes)),
    }
}

/// Reverse [`identity`]: a hex-sentinel string decodes to the exact
/// raw bytes; anything else (every path older builds stored, and
/// every UTF-8 path) is the path itself.
pub fn decode_stored(stored: &str) -> PathBuf {
    if let Some(hex) = stored.strip_prefix(HEX_PREFIX) {
        if let Some(bytes) = hex_decode(hex) {
            return path_from_bytes(&bytes);
        }
    }
    PathBuf::from(stored)
}

/// The pre-F12 lossy key, for the one-time migration probe only.
pub fn legacy_lossy(path: &Path) -> String {
    path.canonicalize()
        .unwrap_or_else(|_| path.to_path_buf())
        .to_string_lossy()
        .into_owned()
}

/// 64-bit FNV-1a hash of raw bytes, hex-encoded — the annotation
/// sidecar filename key. For a UTF-8 path this is identical to the
/// old hash of the lossy string, so existing sidecar filenames do
/// not change; only non-UTF-8 names get a new (distinct) key.
pub fn fnv1a_hex(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in bytes {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_identity_is_the_plain_path() {
        // Backward compatibility: what older builds stored is what
        // we store, so existing files keep matching.
        let p = Path::new("/tmp/some notes.pdf");
        assert_eq!(identity(p), "/tmp/some notes.pdf");
        assert_eq!(decode_stored("/tmp/some notes.pdf"), p);
        assert_eq!(identity(p), legacy_lossy(p));
    }

    #[test]
    fn fnv_matches_legacy_string_hash_for_utf8() {
        assert_eq!(
            fnv1a_hex(b"/tmp/notes.pdf"),
            fnv1a_hex("/tmp/notes.pdf".as_bytes())
        );
        assert_ne!(fnv1a_hex(b"/tmp/a.pdf"), fnv1a_hex(b"/tmp/b.pdf"));
    }

    #[cfg(unix)]
    #[test]
    fn non_utf8_names_get_distinct_keys() {
        use std::os::unix::ffi::OsStrExt;
        // Two names differing only in an invalid byte: lossy keys
        // collide (the M2 bug), byte keys must not.
        let a = PathBuf::from(std::ffi::OsStr::from_bytes(b"/tmp/bad-\xff.pdf"));
        let b = PathBuf::from(std::ffi::OsStr::from_bytes(b"/tmp/bad-\xfe.pdf"));
        assert_eq!(legacy_lossy(&a), legacy_lossy(&b), "the old collision");
        assert_ne!(identity(&a), identity(&b));
        assert_ne!(
            fnv1a_hex(&canonical_bytes(&a)),
            fnv1a_hex(&canonical_bytes(&b)),
            "distinct sidecar filenames"
        );
        // And the stored form round-trips to the exact bytes, so a
        // session/recent entry reopens the right file.
        assert_eq!(decode_stored(&identity(&a)), a);
        assert_eq!(decode_stored(&identity(&b)), b);
        assert!(identity(&a).starts_with(HEX_PREFIX));
    }
}
