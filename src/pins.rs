//! Figure pins (ADR-086): a cropped figure from one PDF, kept as a
//! PNG under the XDG data dir and listed in `pins/index.json`, so it
//! can be shown beside another document. Pure helpers (crop, colour
//! order) are unit-tested; PNG I/O goes through cairo, already a
//! dependency, so no new crate.

use crate::store::data_dir;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

/// One pinned figure as stored in `index.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PinRecord {
    pub id: u64,
    /// PDF file name (for the caption), not a path.
    pub source: String,
    /// Canonical document path (ADR-121). Empty in legacy
    /// filename-only records; those still match by `source`.
    #[serde(default)]
    pub source_path: String,
    /// 0-based page the crop came from.
    pub page: usize,
    /// Crop rect in page points [x, y, w, h]; None in legacy records.
    #[serde(default)]
    pub rect: Option<[f64; 4]>,
    /// Unix seconds when pinned; 0 in legacy records.
    #[serde(default)]
    pub created_at: u64,
    pub w: u32,
    pub h: u32,
    /// PNG file name inside `pins_dir()`.
    pub png: String,
}

/// Pins belonging to one document: exact canonical-path match,
/// plus legacy filename-only records matching the file name.
pub fn pins_for_doc<'a>(
    records: &'a [PinRecord],
    canonical_path: &str,
    file_name: &str,
) -> Vec<&'a PinRecord> {
    records
        .iter()
        .filter(|r| {
            r.source_path == canonical_path || (r.source_path.is_empty() && r.source == file_name)
        })
        .collect()
}

pub fn pins_dir() -> PathBuf {
    data_dir().join("pins")
}

fn index_path(dir: &Path) -> PathBuf {
    dir.join("index.json")
}

/// Load the pin list from `dir`. A missing or unreadable index is an
/// empty list: pins are a convenience, never a reason to fail startup.
pub fn load_records(dir: &Path) -> Vec<PinRecord> {
    std::fs::read(index_path(dir))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn save_records(dir: &Path, records: &[PinRecord]) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let json = serde_json::to_vec_pretty(records).map_err(|e| io::Error::other(e.to_string()))?;
    let tmp = dir.join("index.json.tmp");
    std::fs::write(&tmp, json)?;
    std::fs::rename(tmp, index_path(dir))
}

/// Copy a `w x h` RGBA rectangle at `(x, y)` out of a `sw x sh` RGBA
/// buffer. The rectangle is clamped to the source; an empty result is
/// returned when nothing overlaps.
pub fn crop_rgba(
    src: &[u8],
    sw: usize,
    sh: usize,
    x: usize,
    y: usize,
    w: usize,
    h: usize,
) -> (usize, usize, Vec<u8>) {
    let x = x.min(sw);
    let y = y.min(sh);
    let w = w.min(sw - x);
    let h = h.min(sh - y);
    let mut out = Vec::with_capacity(w * h * 4);
    for row in y..y + h {
        let start = (row * sw + x) * 4;
        out.extend_from_slice(&src[start..start + w * 4]);
    }
    (w, h, out)
}

/// Write an RGBA buffer as PNG via cairo (premultiplied ARGB32 in
/// memory; pins are opaque, so premultiplication is a no-op).
pub fn write_png(path: &Path, w: usize, h: usize, rgba: &[u8]) -> Result<(), String> {
    let mut surf = cairo::ImageSurface::create(cairo::Format::ARgb32, w as i32, h as i32)
        .map_err(|e| format!("cairo surface: {e:?}"))?;
    let stride = surf.stride() as usize;
    {
        let mut data = surf.data().map_err(|e| format!("cairo data: {e:?}"))?;
        for row in 0..h {
            for col in 0..w {
                let s = (row * w + col) * 4;
                let d = row * stride + col * 4;
                // ARGB32 is native-endian BGRA on little-endian hosts.
                data[d] = rgba[s + 2];
                data[d + 1] = rgba[s + 1];
                data[d + 2] = rgba[s];
                data[d + 3] = rgba[s + 3];
            }
        }
    }
    let bytes = png_bytes_from_surface(&surf)?;
    std::fs::write(path, bytes).map_err(|e| format!("create {}: {e}", path.display()))
}

/// ADR-122 C1b: encode an RGBA buffer to PNG bytes in memory
/// (clip export + tests), same cairo path as `write_png`.
pub fn png_bytes(w: usize, h: usize, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let mut surf = cairo::ImageSurface::create(cairo::Format::ARgb32, w as i32, h as i32)
        .map_err(|e| format!("cairo surface: {e:?}"))?;
    let stride = surf.stride() as usize;
    {
        let mut data = surf.data().map_err(|e| format!("cairo data: {e:?}"))?;
        for row in 0..h {
            for col in 0..w {
                let s = (row * w + col) * 4;
                let d = row * stride + col * 4;
                data[d] = rgba[s + 2];
                data[d + 1] = rgba[s + 1];
                data[d + 2] = rgba[s];
                data[d + 3] = rgba[s + 3];
            }
        }
    }
    png_bytes_from_surface(&surf)
}

fn png_bytes_from_surface(surf: &cairo::ImageSurface) -> Result<Vec<u8>, String> {
    let mut out: Vec<u8> = Vec::new();
    surf.write_to_png(&mut out)
        .map_err(|e| format!("png write: {e:?}"))?;
    Ok(out)
}

/// Read a PNG written by `write_png` back to `(w, h, RGBA)`.
pub fn read_png(path: &Path) -> Result<(usize, usize, Vec<u8>), String> {
    let mut f = File::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
    read_png_stream(&mut f)
}

/// Decode PNG bytes (ADR-096: the embedded empty-state logo)
/// to `(w, h, RGBA)` — same cairo path as `read_png`, no new
/// image-decoding dependency.
pub fn read_png_bytes(bytes: &[u8]) -> Result<(usize, usize, Vec<u8>), String> {
    read_png_stream(&mut std::io::Cursor::new(bytes))
}

fn read_png_stream<R: std::io::Read>(src: &mut R) -> Result<(usize, usize, Vec<u8>), String> {
    let mut surf =
        cairo::ImageSurface::create_from_png(src).map_err(|e| format!("png read: {e:?}"))?;
    let (w, h) = (surf.width() as usize, surf.height() as usize);
    let stride = surf.stride() as usize;
    let data = surf.data().map_err(|e| format!("cairo data: {e:?}"))?;
    let mut rgba = Vec::with_capacity(w * h * 4);
    for row in 0..h {
        for col in 0..w {
            let s = row * stride + col * 4;
            let (b, g, r, a) = (data[s], data[s + 1], data[s + 2], data[s + 3]);
            // Un-premultiply so semi-transparent edges keep their colour.
            let un = |c: u8| {
                if a == 0 {
                    0
                } else {
                    ((c as u32 * 255) / a as u32).min(255) as u8
                }
            };
            rgba.extend_from_slice(&[un(r), un(g), un(b), a]);
        }
    }
    Ok((w, h, rgba))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_rgba_copies_the_rectangle() {
        // 4x3 image, pixel value = its index in the first channel.
        let src: Vec<u8> = (0..12u8).flat_map(|i| [i, 0, 0, 255]).collect();
        let (w, h, out) = crop_rgba(&src, 4, 3, 1, 1, 2, 2);
        assert_eq!((w, h), (2, 2));
        let reds: Vec<u8> = out.chunks(4).map(|p| p[0]).collect();
        assert_eq!(reds, vec![5, 6, 9, 10]);
    }

    #[test]
    fn crop_rgba_clamps_to_source() {
        let src = vec![255u8; 4 * 2 * 2];
        let (w, h, out) = crop_rgba(&src, 2, 2, 1, 1, 10, 10);
        assert_eq!((w, h), (1, 1));
        assert_eq!(out.len(), 4);
        let (w0, h0, _) = crop_rgba(&src, 2, 2, 5, 5, 3, 3);
        assert_eq!((w0, h0), (0, 0));
    }

    #[test]
    fn index_round_trips_and_missing_is_empty() {
        let dir = std::env::temp_dir().join(format!("pv-pins-{}", std::process::id()));
        assert!(load_records(&dir).is_empty());
        let recs = vec![PinRecord {
            id: 7,
            source: "a.pdf".into(),
            source_path: "/docs/a.pdf".into(),
            page: 3,
            rect: Some([1.0, 2.0, 30.0, 40.0]),
            created_at: 1_700_000_000,
            w: 10,
            h: 20,
            png: "7.png".into(),
        }];
        save_records(&dir, &recs).unwrap();
        assert_eq!(load_records(&dir), recs);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn batch_b2_old_filename_only_index_migrates() {
        let dir = std::env::temp_dir().join(format!("pv-pins-old-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("index.json"),
            br#"[{"id":1,"source":"a.pdf","page":0,"w":5,"h":6,"png":"1.png"}]"#,
        )
        .unwrap();
        let recs = load_records(&dir);
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].source_path, "");
        assert_eq!(recs[0].rect, None);
        assert_eq!(recs[0].created_at, 0);
        // Filename-only legacy pin still belongs to its document.
        assert_eq!(pins_for_doc(&recs, "/docs/a.pdf", "a.pdf").len(), 1);
        assert_eq!(pins_for_doc(&recs, "/docs/b.pdf", "b.pdf").len(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn png_round_trip_keeps_pixels() {
        let dir = std::env::temp_dir().join(format!("pv-png-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.png");
        let rgba: Vec<u8> = vec![
            10, 20, 30, 255, 200, 100, 50, 255, 0, 0, 0, 255, 255, 255, 255, 255,
        ];
        write_png(&path, 2, 2, &rgba).unwrap();
        let (w, h, back) = read_png(&path).unwrap();
        assert_eq!((w, h), (2, 2));
        assert_eq!(back, rgba);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
