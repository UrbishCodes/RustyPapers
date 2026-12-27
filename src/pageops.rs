//! Page operations (ADR-123, C2): rotate / delete / reorder /
//! extract / merge / split, always writing a NEW file — the
//! original is never mutated. Built on `lopdf` (pure Rust,
//! object-preserving) rather than shelling out to qpdf/gs:
//! qpdf is absent on the Dell and gs re-distils (annotations and
//! links do not survive a pdfwrite round-trip).

use std::path::{Path, PathBuf};

/// One page operation on a single document. Page indices are
/// 0-based.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PageOp {
    /// Add `degrees` (multiple of 90) to each listed page's
    /// `/Rotate`.
    Rotate { pages: Vec<usize>, degrees: i32 },
    /// Remove the listed pages.
    Delete { pages: Vec<usize> },
    /// Keep exactly these pages, in this order (extract and
    /// reorder are the same shape).
    Keep { pages: Vec<usize> },
}

/// Parse a 1-based page spec ("1-3,5") into 0-based indices,
/// preserving spec order, duplicates collapsed. Errors are
/// user-facing strings.
pub fn parse_page_range(spec: &str, total: usize) -> Result<Vec<usize>, String> {
    let mut out: Vec<usize> = Vec::new();
    for part in spec.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let (lo, hi) = match part.split_once('-') {
            Some((a, b)) => (a.trim(), b.trim()),
            None => (part, part),
        };
        let lo: usize = lo
            .parse()
            .map_err(|_| format!("Not a page number: {part}"))?;
        let hi: usize = hi
            .parse()
            .map_err(|_| format!("Not a page number: {part}"))?;
        if lo == 0 || hi == 0 || lo > total || hi > total {
            return Err(format!("Pages must be between 1 and {total}: {part}"));
        }
        if lo > hi {
            return Err(format!("Range start after end: {part}"));
        }
        for p in lo..=hi {
            if !out.contains(&(p - 1)) {
                out.push(p - 1);
            }
        }
    }
    if out.is_empty() {
        return Err("Enter at least one page, e.g. 1-3,5".into());
    }
    Ok(out)
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

/// Save via a `.partial` sibling + rename; a failure never leaves
/// a file that looks complete.
fn save_new(doc: &mut lopdf::Document, output: &Path) -> Result<(), String> {
    // Merged-in objects raise the id ceiling; lopdf's xref writer
    // trusts max_id, so recompute or high objects vanish from xref.
    doc.max_id = doc.objects.keys().map(|(n, _)| *n).max().unwrap_or(0);
    let partial = output.with_extension("pdf.partial");
    let res = doc
        .save(&partial)
        .map_err(|e| format!("Could not write {}: {e}", output.display()))
        .and_then(|_| {
            std::fs::rename(&partial, output)
                .map_err(|e| format!("Could not write {}: {e}", output.display()))
        });
    if res.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    res
}

fn load(input: &Path) -> Result<lopdf::Document, String> {
    lopdf::Document::load(input).map_err(|e| format!("Could not open {}: {e}", input.display()))
}

/// Apply `op` to `input`, writing `output` (must differ from
/// `input`). Returns the output page count.
pub fn apply_op(input: &Path, output: &Path, op: &PageOp) -> Result<usize, String> {
    if same_file(input, output) {
        return Err("Output must be a new file — the original is never modified".into());
    }
    let mut doc = load(input)?;
    let page_ids: Vec<lopdf::ObjectId> = doc.get_pages().values().copied().collect();
    let total = page_ids.len();
    let check = |pages: &[usize]| -> Result<(), String> {
        if pages.is_empty() {
            return Err("No pages selected".into());
        }
        if let Some(p) = pages.iter().find(|p| **p >= total) {
            return Err(format!("Page {} is out of range (1-{total})", p + 1));
        }
        Ok(())
    };
    match op {
        PageOp::Rotate { pages, degrees } => {
            check(pages)?;
            if degrees % 90 != 0 {
                return Err("Rotation must be a multiple of 90 degrees".into());
            }
            for &p in pages {
                let dict = doc
                    .get_object_mut(page_ids[p])
                    .and_then(|o| o.as_dict_mut())
                    .map_err(|e| e.to_string())?;
                let cur = dict
                    .get(b"Rotate")
                    .ok()
                    .and_then(|o| o.as_i64().ok())
                    .unwrap_or(0);
                let next = (cur + i64::from(*degrees)).rem_euclid(360);
                dict.set("Rotate", next);
            }
        }
        PageOp::Delete { pages } => {
            check(pages)?;
            if pages.len() >= total {
                return Err("Cannot delete every page".into());
            }
            let nums: Vec<u32> = pages.iter().map(|p| *p as u32 + 1).collect();
            doc.delete_pages(&nums);
        }
        PageOp::Keep { pages } => {
            check(pages)?;
            set_kids(
                &mut doc,
                &pages.iter().map(|p| page_ids[*p]).collect::<Vec<_>>(),
            )?;
        }
    }
    let count = doc.get_pages().len();
    save_new(&mut doc, output)?;
    Ok(count)
}

/// Point the root Pages node at exactly `kids`, in order, and
/// reparent each kid to it (nested page trees flatten safely).
fn set_kids(doc: &mut lopdf::Document, kids: &[lopdf::ObjectId]) -> Result<(), String> {
    let pages_id = doc
        .catalog()
        .and_then(|c| c.get(b"Pages").and_then(|o| o.as_reference()))
        .map_err(|e| format!("No page tree: {e}"))?;
    for kid in kids {
        if let Ok(dict) = doc.get_object_mut(*kid).and_then(|o| o.as_dict_mut()) {
            dict.set("Parent", pages_id);
        }
    }
    let dict = doc
        .get_object_mut(pages_id)
        .and_then(|o| o.as_dict_mut())
        .map_err(|e| e.to_string())?;
    dict.set(
        "Kids",
        kids.iter()
            .map(|id| lopdf::Object::Reference(*id))
            .collect::<Vec<_>>(),
    );
    dict.set("Count", kids.len() as i64);
    Ok(())
}

/// Merge `inputs` (at least two) in order into `output`.
pub fn merge_pdfs(inputs: &[PathBuf], output: &Path) -> Result<usize, String> {
    if inputs.len() < 2 {
        return Err("Pick at least two PDFs to merge".into());
    }
    if inputs.iter().any(|i| same_file(i, output)) {
        return Err("Output must be a new file — originals are never modified".into());
    }
    let mut doc = load(&inputs[0])?;
    let mut kids: Vec<lopdf::ObjectId> = doc.get_pages().values().copied().collect();
    for input in &inputs[1..] {
        let mut other = load(input)?;
        let max_id = doc.objects.keys().map(|(n, _)| *n).max().unwrap_or(0);
        other.renumber_objects_with(max_id + 1);
        kids.extend(other.get_pages().values().copied());
        doc.objects.extend(other.objects);
    }
    set_kids(&mut doc, &kids)?;
    let count = doc.get_pages().len();
    save_new(&mut doc, output)?;
    Ok(count)
}

/// Split into one PDF per page: `<stem>-p<N>.pdf` in `out_dir`.
/// Refuses to overwrite any existing part.
pub fn split_pdf(input: &Path, out_dir: &Path, stem: &str) -> Result<Vec<PathBuf>, String> {
    let total = load(input)?.get_pages().len();
    let parts: Vec<PathBuf> = (1..=total)
        .map(|n| out_dir.join(format!("{stem}-p{n}.pdf")))
        .collect();
    if let Some(p) = parts.iter().find(|p| p.exists()) {
        return Err(format!("{} already exists — not overwriting", p.display()));
    }
    for (i, part) in parts.iter().enumerate() {
        apply_op(input, part, &PageOp::Keep { pages: vec![i] })?;
    }
    Ok(parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hand-written classic-xref PDF fixture: one text string per
    /// page ("PageOne", "PageTwo", ...), so ops can be verified
    /// by extracted text, not just page counts.
    fn fixture_pdf(labels: &[&str]) -> Vec<u8> {
        let n = labels.len();
        // Objects: 1=Catalog 2=Pages 3=Font, then per page
        // (Page, Contents) pairs starting at 4.
        let mut objs: Vec<String> = Vec::new();
        objs.push("<< /Type /Catalog /Pages 2 0 R >>".into());
        let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 4 + i * 2)).collect();
        objs.push(format!(
            "<< /Type /Pages /Kids [{}] /Count {n} >>",
            kids.join(" ")
        ));
        objs.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into());
        for (i, label) in labels.iter().enumerate() {
            let content_id = 5 + i * 2;
            objs.push(format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
                 /Resources << /Font << /F1 3 0 R >> >> /Contents {content_id} 0 R >>"
            ));
            let stream = format!("BT /F1 24 Tf 72 720 Td ({label}) Tj ET");
            objs.push(format!(
                "<< /Length {} >>\nstream\n{stream}\nendstream",
                stream.len()
            ));
        }
        let mut out = String::from("%PDF-1.4\n");
        let mut offsets = Vec::new();
        for (i, body) in objs.iter().enumerate() {
            offsets.push(out.len());
            out.push_str(&format!("{} 0 obj\n{body}\nendobj\n", i + 1));
        }
        let xref = out.len();
        out.push_str(&format!("xref\n0 {}\n", objs.len() + 1));
        out.push_str("0000000000 65535 f \n");
        for off in &offsets {
            out.push_str(&format!("{off:010} 00000 n \n"));
        }
        out.push_str(&format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objs.len() + 1
        ));
        out.into_bytes()
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("rustypapers-pageops-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn page_texts(path: &Path) -> Vec<String> {
        let doc = lopdf::Document::load(path).unwrap();
        let pages: Vec<u32> = doc.get_pages().keys().copied().collect();
        pages
            .iter()
            .map(|p| doc.extract_text(&[*p]).unwrap().trim().to_string())
            .collect()
    }

    fn page_rotations(path: &Path) -> Vec<i64> {
        let doc = lopdf::Document::load(path).unwrap();
        doc.get_pages()
            .values()
            .map(|id| {
                doc.get_object(*id)
                    .unwrap()
                    .as_dict()
                    .unwrap()
                    .get(b"Rotate")
                    .ok()
                    .and_then(|o| o.as_i64().ok())
                    .unwrap_or(0)
            })
            .collect()
    }

    #[test]
    fn c2_page_range_parsing() {
        assert_eq!(parse_page_range("1-3,5", 6).unwrap(), vec![0, 1, 2, 4]);
        assert_eq!(parse_page_range(" 3 , 1 ", 6).unwrap(), vec![2, 0]);
        assert_eq!(parse_page_range("2-2", 6).unwrap(), vec![1]);
        assert!(parse_page_range("", 6).is_err());
        assert!(parse_page_range("0", 6).is_err());
        assert!(parse_page_range("7", 6).is_err());
        assert!(parse_page_range("3-1", 6).is_err());
        assert!(parse_page_range("a", 6).is_err());
        // Duplicates collapse, first occurrence wins.
        assert_eq!(parse_page_range("2,2,1-2", 6).unwrap(), vec![1, 0]);
    }

    #[test]
    fn c2_ops_write_new_file_original_unchanged() {
        let dir = temp_dir("ops");
        let src = dir.join("doc.pdf");
        std::fs::write(&src, fixture_pdf(&["PageOne", "PageTwo", "PageThree"])).unwrap();
        let before = std::fs::read(&src).unwrap();

        // Rotate page 2 only.
        let out = dir.join("rot.pdf");
        let n = apply_op(
            &src,
            &out,
            &PageOp::Rotate {
                pages: vec![1],
                degrees: 90,
            },
        )
        .unwrap();
        assert_eq!(n, 3);
        assert_eq!(page_rotations(&out), vec![0, 90, 0]);
        assert_eq!(page_texts(&out), vec!["PageOne", "PageTwo", "PageThree"]);

        // Delete page 1.
        let out = dir.join("del.pdf");
        assert_eq!(
            apply_op(&src, &out, &PageOp::Delete { pages: vec![0] }).unwrap(),
            2
        );
        assert_eq!(page_texts(&out), vec!["PageTwo", "PageThree"]);

        // Reorder 3,1,2.
        let out = dir.join("reorder.pdf");
        assert_eq!(
            apply_op(
                &src,
                &out,
                &PageOp::Keep {
                    pages: vec![2, 0, 1]
                }
            )
            .unwrap(),
            3
        );
        assert_eq!(page_texts(&out), vec!["PageThree", "PageOne", "PageTwo"]);

        // Extract page 2 alone.
        let out = dir.join("extract.pdf");
        assert_eq!(
            apply_op(&src, &out, &PageOp::Keep { pages: vec![1] }).unwrap(),
            1
        );
        assert_eq!(page_texts(&out), vec!["PageTwo"]);

        // Original byte-identical, no .partial litter.
        assert_eq!(std::fs::read(&src).unwrap(), before);
        assert!(!dir.join("rot.pdf.partial").exists());

        // Refusals: same file, delete everything, out of range.
        assert!(apply_op(&src, &src, &PageOp::Delete { pages: vec![0] }).is_err());
        assert!(apply_op(
            &src,
            &dir.join("x.pdf"),
            &PageOp::Delete {
                pages: vec![0, 1, 2]
            }
        )
        .is_err());
        assert!(apply_op(&src, &dir.join("x.pdf"), &PageOp::Keep { pages: vec![9] }).is_err());
        assert_eq!(std::fs::read(&src).unwrap(), before);
    }

    #[test]
    fn c2_merge_and_split() {
        let dir = temp_dir("merge");
        let a = dir.join("a.pdf");
        let b = dir.join("b.pdf");
        std::fs::write(&a, fixture_pdf(&["AlphaOne", "AlphaTwo"])).unwrap();
        std::fs::write(&b, fixture_pdf(&["BetaOne"])).unwrap();
        let a_before = std::fs::read(&a).unwrap();

        let out = dir.join("merged.pdf");
        let inputs = [a.clone(), b.clone()];
        assert_eq!(merge_pdfs(&inputs, &out).unwrap(), 3);
        assert_eq!(page_texts(&out), vec!["AlphaOne", "AlphaTwo", "BetaOne"]);
        assert_eq!(std::fs::read(&a).unwrap(), a_before);
        assert!(merge_pdfs(&inputs[..1], &dir.join("m2.pdf")).is_err());
        assert!(merge_pdfs(&inputs, &a).is_err());

        let parts = split_pdf(&out, &dir, "merged").unwrap();
        assert_eq!(parts.len(), 3);
        assert_eq!(page_texts(&parts[0]), vec!["AlphaOne"]);
        assert_eq!(page_texts(&parts[2]), vec!["BetaOne"]);
        // Second split refuses to overwrite.
        assert!(split_pdf(&out, &dir, "merged").is_err());
    }
}
