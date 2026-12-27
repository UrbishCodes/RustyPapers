//! Headless tests. They need a real PDF — point PDFVIEWER_TEST_PDF at one
//! (e.g. a course-notes PDF on the ASUS). Tests skip gracefully when unset.

use rustypapers::pdf::{
    invert_luminance_rgba, outline_count, outline_first_leaf, Document, OutlineEntry,
};
use std::path::PathBuf;

/// Log an outline tree (depth-first), one line per entry.
fn dump_outline(entries: &[OutlineEntry], depth: usize) {
    for e in entries {
        eprintln!(
            "[probe] outline {:>depth$}title={:?} page={}",
            "",
            e.title,
            e.page + 1,
            depth = depth * 2
        );
        dump_outline(&e.children, depth + 1);
    }
}

/// Recursively check every entry's page is inside the document.
fn check_outline_pages(entries: &[OutlineEntry], n_pages: usize) {
    for e in entries {
        assert!(
            e.page < n_pages,
            "outline entry {:?} points at page {}, document has {} pages",
            e.title,
            e.page + 1,
            n_pages
        );
        check_outline_pages(&e.children, n_pages);
    }
}

#[test]
fn outline_probe() {
    let Some(path) = test_pdf() else {
        eprintln!("skipped: set PDFVIEWER_TEST_PDF");
        return;
    };
    let doc = Document::open(&path).expect("open test PDF");
    let n_pages = doc.n_pages();
    let outline = doc.outline();
    eprintln!(
        "[probe] outline top_level={} total={} pages={}",
        outline.len(),
        outline_count(&outline),
        n_pages
    );
    dump_outline(&outline, 0);
    check_outline_pages(&outline, n_pages);
    // 1-based check (ADR-012): log whether the first entry's title
    // word appears on the resolved page / neighbours. This is
    // LOG-ONLY, not an assertion: bookmark titles are section labels
    // ("CDC-1"), not literal headings, so the word often matches
    // nothing. The mapping itself was verified by hand against
    // pdftotext for the CDC notes: "CDC-2-complete" -> p.5, whose
    // text starts "CDC 2 ... Unit 2 – Lexical Analyzer"; "CDC-3" ->
    // p.77 "Symbol Table Design..."; "CDC 4" -> p.84 "Intermediate
    // Code Generation (ICG)". A hit one page off here would mean the
    // page_num conversion is wrong.
    if let Some(leaf) = outline_first_leaf(&outline) {
        let word = leaf
            .title
            .split_whitespace()
            .find(|w| w.chars().count() >= 4)
            .unwrap_or("");
        if !word.is_empty() {
            let word_l = word.to_lowercase();
            for (label, p) in [
                ("resolved", leaf.page),
                ("prev", leaf.page.saturating_sub(1)),
                ("next", (leaf.page + 1).min(n_pages - 1)),
            ] {
                let hit = doc
                    .page(p)
                    .map(|pg| pg.text().to_lowercase().contains(&word_l))
                    .unwrap_or(false);
                eprintln!(
                    "[probe] outline first-leaf word {word:?} on {label} page {}: {hit}",
                    p + 1
                );
            }
        }
    }
}

/// Scan a directory tree for PDFs with outlines — for finding a test
/// document with a real TOC. Set PDFVIEWER_TEST_PDF_DIR; skips when
/// unset. Logs one line per PDF: outline top-level/total counts.
#[test]
fn outline_scan_probe() {
    let Some(dir) = std::env::var_os("PDFVIEWER_TEST_PDF_DIR").map(PathBuf::from) else {
        eprintln!("skipped: set PDFVIEWER_TEST_PDF_DIR");
        return;
    };
    fn visit(dir: &std::path::Path, found: &mut usize) {
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        let mut paths: Vec<_> = rd.flatten().map(|e| e.path()).collect();
        paths.sort();
        for p in paths {
            if p.is_dir() {
                visit(&p, found);
            } else if p.extension().map(|e| e == "pdf").unwrap_or(false) {
                *found += 1;
                match Document::open(&p) {
                    Ok(doc) => {
                        let outline = doc.outline();
                        eprintln!(
                            "[scan] {} pages={} outline_top={} outline_total={}",
                            p.display(),
                            doc.n_pages(),
                            outline.len(),
                            outline_count(&outline)
                        );
                    }
                    Err(e) => eprintln!("[scan] {} open failed: {e}", p.display()),
                }
            }
        }
    }
    let mut found = 0;
    visit(&dir, &mut found);
    eprintln!("[scan] {found} PDFs scanned under {}", dir.display());
}

fn test_pdf() -> Option<PathBuf> {
    std::env::var_os("PDFVIEWER_TEST_PDF").map(PathBuf::from)
}

fn test_links_pdf() -> Option<PathBuf> {
    std::env::var_os("PDFVIEWER_TEST_LINKS_PDF").map(PathBuf::from)
}

/// Link mapping (ADR-028): the fixture PDF
/// (scripts/make-links-test-pdf.py) has 3 links at known rects, so
/// this probe pins the FFI mapping end to end — rect frame
/// (bottom-left origin, like `find`), action kinds, dest pages and
/// XYZ tops. If the rects came back top-left (the ADR-011 trap),
/// the p.1 internal link's y would read ~70–92 instead of 700–722
/// and this fails loudly instead of silently mis-hitting clicks.
#[test]
fn links_probe() {
    use rustypapers::pdf::LinkTarget;
    let Some(path) = test_links_pdf() else {
        eprintln!("skipped: set PDFVIEWER_TEST_LINKS_PDF");
        return;
    };
    let doc = Document::open(&path).expect("open links test PDF");
    assert_eq!(doc.n_pages(), 3, "fixture has 3 pages");
    let p1 = doc.page_links(0);
    let p2 = doc.page_links(1);
    let p3 = doc.page_links(2);
    eprintln!(
        "[probe] links p1={} p2={} p3={}",
        p1.len(),
        p2.len(),
        p3.len()
    );
    for l in p1.iter().chain(p2.iter()).chain(p3.iter()) {
        eprintln!(
            "[probe] link rect=({:.0},{:.0})-({:.0},{:.0}) target={:?}",
            l.rect.x1, l.rect.y1, l.rect.x2, l.rect.y2, l.target
        );
    }
    assert_eq!(p1.len(), 2, "page 1 has the internal + external link");
    assert_eq!(p2.len(), 0, "page 2 has no links");
    assert_eq!(p3.len(), 1, "page 3 has the back link");
    // Poppler does NOT return the mapping in annot order — the
    // external link (y 650) came first in the run — so find each
    // link by rect/target instead of indexing.
    // Page 1, internal link: to page 3 at top=500
    // (frac (792-500)/792), rect exactly as written in the fixture.
    let internal = p1
        .iter()
        .find(|l| (l.rect.y1 - 700.0).abs() < 0.01)
        .expect("p.1 internal link at y 700-722");
    assert_eq!(
        internal.rect,
        rustypapers::pdf::Rect {
            x1: 72.0,
            y1: 700.0,
            x2: 300.0,
            y2: 722.0
        },
        "internal link rect is bottom-left (y 700-722), not top-left"
    );
    assert!(
        matches!(internal.target, LinkTarget::Internal { page: 2, frac: Some(f) } if (f - 292.0 / 792.0).abs() < 0.001),
        "internal link targets page 3 at frac ~0.369, got {:?}",
        internal.target
    );
    // Page 1, external link: the URL, verbatim.
    let external = p1
        .iter()
        .find(|l| matches!(l.target, LinkTarget::External(_)))
        .expect("p.1 external link");
    assert_eq!(
        external.target,
        LinkTarget::External("https://example.com".to_string()),
        "external link URI"
    );
    assert!(
        (external.rect.y1 - 650.0).abs() < 0.01 && (external.rect.y2 - 672.0).abs() < 0.01,
        "external link rect y 650-672, got {:?}",
        external.rect
    );
    // Page 3: the back link to page 1 at top=700.
    assert!(
        matches!(p3[0].target, LinkTarget::Internal { page: 0, frac: Some(f) } if (f - 92.0 / 792.0).abs() < 0.001),
        "back link targets page 1 at frac ~0.116, got {:?}",
        p3[0].target
    );
    // Every link rect sits inside its page.
    for (page, links) in [(0, &p1), (1, &p2), (2, &p3)] {
        let (w, h) = doc.page(page).expect("page").size();
        for l in links.iter() {
            assert!(
                l.rect.x1 >= 0.0 && l.rect.y1 >= 0.0 && l.rect.x2 <= w && l.rect.y2 <= h,
                "link rect {:?} outside page {} ({}x{})",
                l.rect,
                page + 1,
                w,
                h
            );
        }
    }
    // A real study PDF has no links at all (checked 2026-12-10:
    // zero /URI /Link /GoTo in all three) — the mapping must
    // return empty, never an error, on a link-less page.
    if let Some(study) = test_pdf() {
        let sdoc = Document::open(&study).expect("open study PDF");
        let none = sdoc.page_links(0);
        eprintln!("[probe] study PDF p.1 links={}", none.len());
        assert!(none.is_empty(), "study PDF p.1 must have no links");
    }
    eprintln!("[probe] links mapping verified (rects, kinds, dests)");
}

/// Pixel-equality (ADR-013): the worker thread — its own Document,
/// its own thread — must render byte-identical pixels to the main
/// thread. This is the load-bearing proof of the thread design: if
/// the pixels differ (or the worker crashes), the design is wrong —
/// do not ship it. Two pages at two scales: page 1 at 150 DPI and a
/// middle page at 200 DPI.
#[test]
fn worker_render_matches_main_thread() {
    use rustypapers::render::{RenderResult, RenderWorker, RequestOutcome};
    let Some(path) = test_pdf() else {
        eprintln!("skipped: set PDFVIEWER_TEST_PDF");
        return;
    };
    let main_doc = Document::open(&path).expect("open test PDF");
    let n = main_doc.n_pages();
    let cases = [
        (0usize, 150.0 / 72.0),
        ((n / 2).max(1).min(n - 1), 200.0 / 72.0),
    ];
    let mut worker = RenderWorker::spawn(path.clone(), 999, None);
    for (page, scale) in cases {
        let main_img = main_doc
            .page(page)
            .expect("page")
            .render(scale, 0)
            .expect("main-thread render");
        let key = (scale * 32.0).round() as u32;
        let outcome = worker.request(page, scale, key, 0, false, false, 0);
        assert!(
            matches!(outcome, RequestOutcome::Sent),
            "worker request not sent: {outcome:?}"
        );
        // Poll the results channel (the worker renders async).
        let mut got = None;
        for _ in 0..500 {
            for r in worker.drain_results() {
                if let RenderResult::Ready { image, .. } = r {
                    got = Some(image);
                }
            }
            if got.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let wimg = got.expect("worker produced no result in 5s");
        assert_eq!(
            wimg.width(),
            main_img.width,
            "width differs on page {}",
            page + 1
        );
        assert_eq!(
            wimg.height(),
            main_img.height,
            "height differs on page {}",
            page + 1
        );
        let worker_rgba: Vec<u8> = wimg
            .pixels()
            .iter()
            .flat_map(|px| px.to_srgba_unmultiplied())
            .collect();
        assert_eq!(
            worker_rgba,
            main_img.rgba,
            "worker pixels differ from main-thread pixels on page {}",
            page + 1
        );
        eprintln!(
            "[probe] worker pixels == main-thread pixels page={} scale={scale:.2} {}x{}",
            page + 1,
            wimg.width(),
            wimg.height()
        );
    }
    // Dropping the worker joins its thread: if this returns, no
    // thread leaked.
    drop(worker);
    eprintln!("[probe] worker dropped cleanly (thread joined)");
}

#[test]
fn opens_and_counts_pages() {
    let Some(path) = test_pdf() else {
        eprintln!("skipped: set PDFVIEWER_TEST_PDF");
        return;
    };
    let doc = Document::open(&path).expect("open test PDF");
    assert!(doc.n_pages() > 0, "test PDF has no pages");
}

/// Rotation, end to end (ADR-016): `Page::render` at 90/180/270 must
/// produce exactly the pixels of the unrotated render rotated by the
/// same amount — the render path and the coordinate helpers agree, so
/// a highlight mapped through `rotate_rect` lands on the same words
/// the rotated picture shows. Rotation is a pure pixel permutation
/// applied after the (shared) unrotated render, so byte equality must
/// hold exactly; any difference means the render path rotates
/// differently from the mapping helpers.
#[test]
fn rotated_render_matches_manual_rotation() {
    use rustypapers::pdf::rotate_rgba;
    let Some(path) = test_pdf() else {
        eprintln!("skipped: set PDFVIEWER_TEST_PDF");
        return;
    };
    let doc = Document::open(&path).expect("open test PDF");
    let page = doc.page(0).expect("page 1");
    let scale = 150.0 / 72.0;
    let base = page.render(scale, 0).expect("render page 1");
    for rot in [1u8, 2, 3] {
        let got = page.render(scale, rot).expect("render rotated");
        let (w, h, rgba) = rotate_rgba(&base.rgba, base.width, base.height, rot);
        assert_eq!(got.width, w, "rot {rot}: width differs");
        assert_eq!(got.height, h, "rot {rot}: height differs");
        assert_eq!(
            got.rgba, rgba,
            "rot {rot}: rotated pixels differ from manual rotation"
        );
        eprintln!(
            "[probe] rotated render == manual rotation rot={rot} {}x{}",
            got.width, got.height
        );
    }
}

/// The worker carries rotation (ADR-016): a rotated request must come
/// back with the rotated page's pixels, byte-identical to the
/// main-thread render at the same rotation — the same pixel-equality
/// proof as `worker_render_matches_main_thread`, now through the
/// rotation path.
#[test]
fn worker_rotated_render_matches_main_thread() {
    use rustypapers::render::{RenderResult, RenderWorker, RequestOutcome};
    let Some(path) = test_pdf() else {
        eprintln!("skipped: set PDFVIEWER_TEST_PDF");
        return;
    };
    let main_doc = Document::open(&path).expect("open test PDF");
    let scale = 150.0 / 72.0;
    let main_img = main_doc
        .page(0)
        .expect("page 1")
        .render(scale, 1)
        .expect("main-thread rotated render");
    let mut worker = RenderWorker::spawn(path.clone(), 1001, None);
    let key = (scale * 32.0).round() as u32;
    let outcome = worker.request(0, scale, key, 1, false, false, 0);
    assert!(
        matches!(outcome, RequestOutcome::Sent),
        "worker rotated request not sent: {outcome:?}"
    );
    let mut got = None;
    for _ in 0..500 {
        for r in worker.drain_results() {
            if let RenderResult::Ready { image, .. } = r {
                got = Some(image);
            }
        }
        if got.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let wimg = got.expect("worker produced no rotated result in 5s");
    assert_eq!(wimg.width(), main_img.width, "rotated width differs");
    assert_eq!(wimg.height(), main_img.height, "rotated height differs");
    assert_eq!(
        wimg.pixels()
            .iter()
            .flat_map(|px| px.to_srgba_unmultiplied())
            .collect::<Vec<u8>>(),
        main_img.rgba,
        "worker rotated pixels differ from main-thread rotated pixels"
    );
    eprintln!(
        "[probe] worker rotated pixels == main-thread rotated pixels 90 CW {}x{}",
        wimg.width(),
        wimg.height()
    );
    drop(worker);
}

/// Dark mode (ADR-026): the worker's dark render must be byte-identical
/// to a main-thread render + `invert_luminance_rgba` — the worker is
/// the only place dark pixels are produced for the canvas, so this is
/// the proof the inversion actually runs on the background path (not
/// just in a unit test). Same two pages/scales as the light probe.
#[test]
fn worker_dark_render_matches_inverted_main_thread() {
    use rustypapers::render::{RenderResult, RenderWorker, RequestOutcome};
    let Some(path) = test_pdf() else {
        eprintln!("skipped: set PDFVIEWER_TEST_PDF");
        return;
    };
    let main_doc = Document::open(&path).expect("open test PDF");
    let n = main_doc.n_pages();
    let cases = [
        (0usize, 150.0 / 72.0),
        ((n / 2).max(1).min(n - 1), 200.0 / 72.0),
    ];
    let mut worker = RenderWorker::spawn(path.clone(), 1002, None);
    for (page, scale) in cases {
        let mut main_img = main_doc
            .page(page)
            .expect("page")
            .render(scale, 0)
            .expect("main-thread render");
        invert_luminance_rgba(&mut main_img.rgba);
        let key = (scale * 32.0).round() as u32;
        let outcome = worker.request(page, scale, key, 0, true, false, 0);
        assert!(
            matches!(outcome, RequestOutcome::Sent),
            "worker dark request not sent: {outcome:?}"
        );
        let mut got = None;
        for _ in 0..500 {
            for r in worker.drain_results() {
                if let RenderResult::Ready { image, .. } = r {
                    got = Some(image);
                }
            }
            if got.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let wimg = got.expect("worker produced no dark result in 5s");
        assert_eq!(
            wimg.width(),
            main_img.width,
            "dark width differs on page {}",
            page + 1
        );
        assert_eq!(
            wimg.height(),
            main_img.height,
            "dark height differs on page {}",
            page + 1
        );
        let worker_rgba: Vec<u8> = wimg
            .pixels()
            .iter()
            .flat_map(|px| px.to_srgba_unmultiplied())
            .collect();
        assert_eq!(
            worker_rgba,
            main_img.rgba,
            "worker dark pixels differ from inverted main-thread pixels on page {}",
            page + 1
        );
        eprintln!(
            "[probe] worker dark pixels == inverted main-thread pixels page={} scale={scale:.2} {}x{}",
            page + 1,
            wimg.width(),
            wimg.height()
        );
    }
    drop(worker);
}

/// Dark mode (ADR-026): the inversion on REAL page bytes — mean
/// luminance flips light -> dark, saturated pixels keep their hue,
/// and the cost is measured (the ADR's numbers come from here).
/// Scans the first 5 pages for a saturated pixel; the CDC notes are
/// mostly black-on-white, so the hue half may legitimately find
/// nothing on a given document — the unit tests pin hue on synthetic
/// pixels, this probe pins it on real ones when they exist.
#[test]
fn dark_inversion_on_real_page_flips_luminance_and_keeps_hue() {
    let Some(path) = test_pdf() else {
        eprintln!("skipped: set PDFVIEWER_TEST_PDF");
        return;
    };
    let doc = Document::open(&path).expect("open test PDF");
    let n = doc.n_pages();
    let scale = 150.0 / 72.0;
    let mut hue_checked = 0usize;
    for page in 0..n.min(5) {
        let img = doc
            .page(page)
            .expect("page")
            .render(scale, 0)
            .expect("render");
        let px = img.rgba.as_chunks::<4>().0;
        let light_mean: f64 = px
            .iter()
            .map(|p| (p[0] as u64 + p[1] as u64 + p[2] as u64) as f64)
            .sum::<f64>()
            / (px.len() as f64 * 3.0);
        let t0 = std::time::Instant::now();
        let mut dark = img.rgba.clone();
        invert_luminance_rgba(&mut dark);
        let invert_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let dark_px = dark.as_chunks::<4>().0;
        let dark_mean: f64 = dark_px
            .iter()
            .map(|p| (p[0] as u64 + p[1] as u64 + p[2] as u64) as f64)
            .sum::<f64>()
            / (dark_px.len() as f64 * 3.0);
        eprintln!(
            "[probe] dark inversion page={} {}x{} light_mean={light_mean:.1} dark_mean={dark_mean:.1} invert={invert_ms:.1}ms",
            page + 1,
            img.width,
            img.height
        );
        // L18: bands derived from the page itself — a light page
        // (the usual case) must invert to a dark one; any page must
        // at least darken. No fixed lightness assumed of the doc.
        assert!(
            dark_mean < light_mean,
            "page {} did not darken (light {light_mean:.1} -> dark {dark_mean:.1})",
            page + 1
        );
        if light_mean > 180.0 {
            assert!(
                dark_mean < 100.0,
                "light page {} did not invert dark (mean {dark_mean:.1})",
                page + 1
            );
        }
        // Hue: the first saturated pixel on this page, before/after.
        let hue_of = |p: &[u8]| -> f32 {
            let (r, g, b) = (p[0] as f32, p[1] as f32, p[2] as f32);
            let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
            let c = mx - mn;
            if c == 0.0 {
                return 0.0;
            }
            if mx == r {
                60.0 * ((g - b) / c).rem_euclid(6.0)
            } else if mx == g {
                60.0 * ((b - r) / c + 2.0)
            } else {
                60.0 * ((r - g) / c + 4.0)
            }
        };
        if let Some(ix) = px.iter().position(|p| {
            let (mx, mn) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
            mx - mn > 80
        }) {
            let (hb, ha) = (hue_of(&px[ix]), hue_of(&dark_px[ix]));
            let mut d = (ha - hb).abs();
            if d > 180.0 {
                d = 360.0 - d;
            }
            eprintln!(
                "[probe] dark inversion page={} saturated px hue {hb:.1} -> {ha:.1} (Δ{d:.1}°)",
                page + 1
            );
            assert!(d < 5.0, "hue moved {hb:.1} -> {ha:.1} on page {}", page + 1);
            hue_checked += 1;
        }
        // Cost bound: inversion must stay well under the render
        // itself (~50–100ms/page) — it runs on the worker, but a
        // slow invert would still serialize the queue.
        assert!(
            invert_ms < 50.0,
            "inversion took {invert_ms:.1}ms on page {} — too slow for the worker path",
            page + 1
        );
    }
    eprintln!("[probe] dark inversion hue checked on {hue_checked} page(s)");
}
/// (ADR-016) and fails without it. Needs the protected test PDF
/// (PDFVIEWER_TEST_PROTECTED_PDF + PDFVIEWER_TEST_PROTECTED_PASSWORD);
/// skips gracefully when unset.
#[test]
fn worker_opens_protected_pdf_with_password() {
    use rustypapers::pdf::Document as PdfDoc;
    use rustypapers::render::{RenderResult, RenderWorker, RequestOutcome};
    let Some(path) = std::env::var_os("PDFVIEWER_TEST_PROTECTED_PDF").map(PathBuf::from) else {
        eprintln!("skipped: set PDFVIEWER_TEST_PROTECTED_PDF");
        return;
    };
    let pw = std::env::var("PDFVIEWER_TEST_PROTECTED_PASSWORD")
        .unwrap_or_else(|_| "test123".to_string());
    let scale = 150.0 / 72.0;
    // Without the password the worker must report WorkerError (it
    // cannot prompt — the main thread falls back to sync rendering).
    let mut no_pw = RenderWorker::spawn(path.clone(), 1002, None);
    let mut err = None;
    for _ in 0..200 {
        for r in no_pw.drain_results() {
            if let RenderResult::WorkerError { message } = r {
                err = Some(message);
            }
        }
        if err.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(
        err.is_some(),
        "worker without password did not report its open failure"
    );
    eprintln!("[probe] worker without password: WorkerError as expected ({err:?})");
    drop(no_pw);
    // With the password it renders, byte-identical to the main thread.
    let main_doc = PdfDoc::open_with_password(&path, Some(&pw)).expect("open protected test PDF");
    let main_img = main_doc
        .page(0)
        .expect("page 1")
        .render(scale, 0)
        .expect("main-thread render of protected page");
    let mut worker = RenderWorker::spawn(path.clone(), 1003, Some(pw));
    let key = (scale * 32.0).round() as u32;
    assert_eq!(
        worker.request(0, scale, key, 0, false, false, 0),
        RequestOutcome::Sent,
        "worker (with password) request not sent"
    );
    let mut got = None;
    for _ in 0..500 {
        for r in worker.drain_results() {
            if let RenderResult::Ready { image, .. } = r {
                got = Some(image);
            }
        }
        if got.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let wimg = got.expect("worker (with password) produced no result in 5s");
    assert_eq!(
        wimg.pixels()
            .iter()
            .flat_map(|px| px.to_srgba_unmultiplied())
            .collect::<Vec<u8>>(),
        main_img.rgba,
        "worker protected-doc pixels differ from main-thread pixels"
    );
    eprintln!("[probe] worker with password rendered the protected page byte-identical");
    drop(worker);
}

#[test]
fn renders_nonblank_page() {
    let Some(path) = test_pdf() else {
        eprintln!("skipped: set PDFVIEWER_TEST_PDF");
        return;
    };
    let doc = Document::open(&path).expect("open test PDF");
    let page = doc.page(0).expect("page 1");
    let (w_pt, h_pt) = page.size();
    assert!(w_pt > 0.0 && h_pt > 0.0);
    let img = page.render(150.0 / 72.0, 0).expect("render page 1");
    assert_eq!(img.width, (w_pt * 150.0 / 72.0).round() as usize);
    assert_eq!(img.height, (h_pt * 150.0 / 72.0).round() as usize);
    // Non-blank: pixel variance must be well above a blank white page.
    let mean: f64 = img
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|px| px[0] as f64)
        .sum::<f64>()
        / (img.width * img.height) as f64;
    assert!(mean < 250.0, "page renders blank (mean red {mean})");
    let var: f64 = img
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|px| (px[0] as f64 - mean).powi(2))
        .sum::<f64>()
        / (img.width * img.height) as f64;
    assert!(var > 50.0, "page has suspiciously low variance ({var})");
}

#[test]
fn text_layout_matches_text_probe() {
    let Some(path) = test_pdf() else {
        eprintln!("skipped: set PDFVIEWER_TEST_PDF");
        return;
    };
    let doc = Document::open(&path).expect("open test PDF");
    // Probe: does poppler_page_get_text_layout return exactly one rect
    // per char of poppler_page_get_text? Log the counts for the first
    // pages with text, then assert — the selection mapping depends on it.
    let mut checked = 0;
    for i in 0..doc.n_pages() {
        let Some(page) = doc.page(i) else { continue };
        let text = page.text();
        let n_chars = text.chars().count();
        if n_chars == 0 {
            continue;
        }
        let layout = page.text_layout();
        let n_rects = layout.as_ref().map(|v| v.len()).unwrap_or(0);
        eprintln!(
            "[probe] page {} chars={} layout_rects={} match={}",
            i + 1,
            n_chars,
            n_rects,
            n_chars == n_rects
        );
        assert_eq!(
            n_rects,
            n_chars,
            "layout rect count != text char count on page {}",
            i + 1
        );
        checked += 1;
        if checked >= 5 {
            break;
        }
    }
    assert!(checked > 0, "no page with text found in test PDF");
}

/// L18: derive the probe word from the document itself (the first
/// alphabetic word of 5+ letters on the page that find_text actually
/// locates) instead of hardcoding one personal PDF's "Compiler" —
/// any PDFVIEWER_TEST_PDF with text now works.
fn derive_probe_word(page: &rustypapers::pdf::Page, text: &str) -> String {
    let mut seen = std::collections::HashSet::new();
    for word in text.split(|c: char| !c.is_alphabetic()) {
        if word.len() >= 5 && seen.insert(word.to_lowercase()) && !page.find(word).is_empty() {
            return word.to_string();
        }
    }
    panic!("no findable 5+ letter word on the probe page");
}

#[test]
fn text_layout_order_probe() {
    let Some(path) = test_pdf() else {
        eprintln!("skipped: set PDFVIEWER_TEST_PDF");
        return;
    };
    let doc = Document::open(&path).expect("open test PDF");
    let page = doc.page(0).expect("page 1");
    let text = page.text();
    let layout = page.text_layout().expect("layout");
    // Where does the TEXT say the probe word is, and what rects do
    // those char indices carry? (L18: word derived from the doc.)
    let word = derive_probe_word(&page, &text);
    let idx = text.find(&word).expect("word in text");
    eprintln!("[probe] text.find {word:?} at char {idx}");
    for (i, r) in layout.iter().enumerate().skip(idx).take(8) {
        eprintln!("[probe] text char {i} {:?} rect {r:?}", text.chars().nth(i));
    }
    // Where does find_text say the probe word is?
    let hits = page.find(&word);
    eprintln!("[probe] find() hits: {hits:?}");
    // What do the layout rects at the first hit rect spell?
    if let Some(h) = hits.first() {
        let mut inside: Vec<usize> = layout
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                let cx = (r.x1 + r.x2) / 2.0;
                let cy = (r.y1 + r.y2) / 2.0;
                cx >= h.x1 && cx <= h.x2 && cy >= h.y1 && cy <= h.y2
            })
            .map(|(i, _)| i)
            .collect();
        inside.sort_unstable();
        eprintln!("[probe] layout indices inside find rect: {inside:?}");
        if let (Some(&lo), Some(&hi)) = (inside.first(), inside.last()) {
            let s: String = text.chars().skip(lo).take(hi - lo + 1).collect();
            eprintln!("[probe] text[{lo}..={hi}] = {s:?}");
            // Regression (ADR-011): find_text (bottom-left) and
            // text_layout (flipped to bottom-left in pdf.rs) must agree.
            // Pre-flip this spelled "mismatch)\n" — the layout rects came
            // back top-left, so the find rect enclosed the wrong line.
            // Case-insensitive: find() is case-insensitive.
            assert!(
                s.to_lowercase().contains(&word.to_lowercase()),
                "first find rect encloses {s:?}, expected it to spell {word:?}"
            );
        }
        // Is the layout in reading order? Sort indices by (top first,
        // then left) and check whether that permutation is the identity.
        let mut order: Vec<usize> = (0..layout.len()).collect();
        order.sort_by(|&a, &b| {
            layout[b]
                .y2
                .partial_cmp(&layout[a].y2)
                .unwrap()
                .then(layout[a].x1.partial_cmp(&layout[b].x1).unwrap())
        });
        let identity = order.iter().enumerate().all(|(i, &o)| i == o);
        eprintln!("[probe] layout is reading-order (top,left) identity: {identity}");
        if !identity {
            let first_diff = order.iter().enumerate().find(|(i, &o)| *i != o);
            eprintln!("[probe] first order diff: {first_diff:?}");
        }
    }
}

#[test]
fn find_text_returns_rects_in_bounds() {
    let Some(path) = test_pdf() else {
        eprintln!("skipped: set PDFVIEWER_TEST_PDF");
        return;
    };
    let doc = Document::open(&path).expect("open test PDF");
    // Find a word that is actually on some page: take the first word of
    // the first page with text and search for it.
    for i in 0..doc.n_pages() {
        let Some(page) = doc.page(i) else { continue };
        let text = page.text();
        let Some(word) = text.split_whitespace().find(|w| w.len() >= 4) else {
            continue;
        };
        let hits = page.find(word);
        assert!(
            !hits.is_empty(),
            "find_text missed word {word:?} on page {}",
            i + 1
        );
        let (w_pt, h_pt) = page.size();
        for r in &hits {
            assert!(r.x1 >= 0.0 && r.y1 >= 0.0, "rect out of bounds: {r:?}");
            assert!(
                r.x2 <= w_pt + 0.5 && r.y2 <= h_pt + 0.5,
                "rect out of bounds: {r:?}"
            );
        }
        return;
    }
    panic!("no page with a 4+ letter word found in test PDF");
}

/// Annotations (ADR-017): a highlight stores a char range, and the
/// canvas re-derives rects from the layout — so the range for a word
/// must produce exactly the rects `find` returns for that word, and
/// the rotated rects must stay inside the rotated page (the
/// rotation-aware render path). This is the probe for the store →
/// rect derivation the canvas and the self-test both rely on.
#[test]
fn annotation_highlight_rects_match_find() {
    use rustypapers::annotations::rects_for_range;
    use rustypapers::pdf::{rotate_rect, rotated_page_size};
    let Some(path) = test_pdf() else {
        eprintln!("skipped: set PDFVIEWER_TEST_PDF");
        return;
    };
    let doc = Document::open(&path).expect("open test PDF");
    let page = doc.page(0).expect("page 1");
    let text = page.text();
    let layout = page.text_layout().expect("layout");
    assert_eq!(
        layout.len(),
        text.chars().count(),
        "layout/text count mismatch — the highlight path refuses to render then"
    );
    // Anchor on the FIND rect, not on `text.find` (which returns a
    // BYTE index — using it as a char index into the layout lands on
    // the wrong chars whenever multi-byte text precedes the word;
    // that was the first version of this probe, and it failed
    // exactly that way). The layout chars whose centres fall inside
    // the first find hit must spell the word, and `rects_for_range`
    // over their span must reproduce exactly those rects.
    let word = derive_probe_word(&page, &text);
    let hit = page.find(&word).into_iter().next().expect("find hit");
    let mut inside: Vec<usize> = layout
        .iter()
        .enumerate()
        .filter(|(_, r)| {
            let cx = (r.x1 + r.x2) / 2.0;
            let cy = (r.y1 + r.y2) / 2.0;
            cx >= hit.x1 && cx <= hit.x2 && cy >= hit.y1 && cy <= hit.y2
        })
        .map(|(i, _)| i)
        .collect();
    inside.sort_unstable();
    assert!(
        !inside.is_empty(),
        "no layout chars inside the first find rect {hit:?}"
    );
    let (lo, hi) = (*inside.first().unwrap(), *inside.last().unwrap());
    let spelled: String = text.chars().skip(lo).take(hi - lo + 1).collect();
    assert!(
        spelled.to_lowercase().contains(&word.to_lowercase()),
        "find rect encloses {spelled:?}, expected it to spell {word:?}"
    );
    let rects = rects_for_range(&layout, lo, hi + 1);
    assert_eq!(
        rects.len(),
        inside.len(),
        "range derivation must reproduce exactly the enclosed chars"
    );
    for (i, r) in rects.iter().enumerate() {
        assert_eq!(
            *r, layout[inside[i]],
            "rect {i} is not the enclosed char's rect"
        );
    }
    // Rotation-aware: the same rects rotated 90 CW must stay inside
    // the rotated page — the canvas draws `rotated_rect` of these.
    let (w_pt, h_pt) = page.size();
    let (rw, rh) = rotated_page_size(w_pt, h_pt, 1);
    for r in &rects {
        let rr = rotate_rect(*r, w_pt, h_pt, 1);
        assert!(
            rr.x1 >= -0.5 && rr.y1 >= -0.5 && rr.x2 <= rw + 0.5 && rr.y2 <= rh + 0.5,
            "rotated rect {rr:?} outside rotated page {rw:.1}x{rh:.1}"
        );
    }
    eprintln!(
        "[probe] annotation rects: {} chars spelling {spelled:?} inside find rect {hit:?}, rotated rects inside {rw:.1}x{rh:.1}",
        rects.len()
    );
}

/// Laplacian variance of the luminance channel — the sharpness proxy
/// (same idea as the crispness check in TEST_PLAN): a blurred image
/// has lower high-frequency energy. Interior pixels only.
fn laplacian_variance(rgba: &[u8], w: usize, h: usize) -> f64 {
    let lum = |x: usize, y: usize| -> f64 {
        let px = &rgba[(y * w + x) * 4..];
        0.299 * px[0] as f64 + 0.587 * px[1] as f64 + 0.114 * px[2] as f64
    };
    let mut sum = 0.0;
    let mut sum_sq = 0.0;
    let mut n = 0usize;
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let lap =
                lum(x, y - 1) + lum(x - 1, y) + lum(x + 1, y) + lum(x, y + 1) - 4.0 * lum(x, y);
            sum += lap;
            sum_sq += lap * lap;
            n += 1;
        }
    }
    let mean = sum / n as f64;
    (sum_sq / n as f64 - mean * mean).max(0.0)
}

/// Metadata probe (ADR-033): the info dict end to end. The fixture
/// (PDFVIEWER_METADATA_TEST_PDF, made by the v25 script with
/// Ghostscript pdfmarks) carries every field, so all eight getters
/// must return it. The general test PDF half (L18: no longer pinned
/// to one document's PDF24 creator/producer or missing title/author)
/// only checks the getters' contract: present fields are non-empty,
/// absent fields are `None` — "unset", never garbage.
#[test]
fn metadata_probe() {
    let Some(fixture) = std::env::var_os("PDFVIEWER_METADATA_TEST_PDF").map(PathBuf::from) else {
        eprintln!("skipped: set PDFVIEWER_METADATA_TEST_PDF");
        return;
    };
    let doc = Document::open(&fixture).expect("open metadata fixture");
    let meta = doc.metadata();
    eprintln!("[probe] metadata fixture: {meta:?}");
    assert_eq!(meta.title.as_deref(), Some("Metadata Test Document"));
    assert_eq!(meta.author.as_deref(), Some("Test Author"));
    assert_eq!(
        meta.subject.as_deref(),
        Some("A test subject for the document info view")
    );
    assert_eq!(meta.keywords.as_deref(), Some("test, metadata, pdfviewer"));
    assert_eq!(meta.creator.as_deref(), Some("pdfviewer self-test"));
    assert!(meta.producer.as_deref().is_some_and(|p| !p.is_empty()));
    assert!(meta.creation_date.is_some(), "fixture has a creation date");
    assert!(
        meta.modification_date.is_some(),
        "fixture has a modification date"
    );
    let Some(path) = test_pdf() else {
        eprintln!("skipped: set PDFVIEWER_TEST_PDF (CDC fallback half)");
        return;
    };
    let notes = Document::open(&path).expect("open test PDF");
    let nmeta = notes.metadata();
    eprintln!("[probe] metadata test PDF: {nmeta:?}");
    for (name, field) in [
        ("title", &nmeta.title),
        ("author", &nmeta.author),
        ("subject", &nmeta.subject),
        ("keywords", &nmeta.keywords),
        ("creator", &nmeta.creator),
        ("producer", &nmeta.producer),
    ] {
        if let Some(v) = field {
            assert!(!v.trim().is_empty(), "{name} present but empty: {v:?}");
        }
    }
}

/// Thumbnail crispness probe (v15 / Mistral Tier 2): thumbnails must
/// render at (approximately) the width they are displayed at. The old
/// fixed 132pt render upscaled 1.25× at the default rail kept only 0.26
/// of native Laplacian sharpness (measured 2026-12-10: native 1838.1
/// vs upscaled 485.4), and 2.33× at the 320pt rail. After the fix the
/// render width comes from `thumb_render_width_px` (16px buckets), so
/// this renders at that width and checks it matches the helper's width
/// and keeps ≥ 0.85 of a native same-width render's sharpness.
#[test]
fn thumbnail_upscale_sharpness_probe() {
    let Some(path) = test_pdf() else {
        eprintln!("skipped: set PDFVIEWER_TEST_PDF");
        return;
    };
    let doc = Document::open(&path).expect("open test PDF");
    let page = doc.page(0).expect("page 1");
    let (w_pt, _) = page.size();
    for (label, iw) in [
        ("default rail (177pt)", 165.0),
        ("wide rail (320pt)", 308.0),
    ] {
        // The width the app renders this thumbnail at (ppp = 1.0
        // headlessly), via the same helper `thumb_texture` uses.
        let width_px = rustypapers::app::thumb_render_width_px(iw, 1.0);
        let thumb = page
            .render(width_px as f64 / w_pt, 0)
            .expect("thumb-scale render");
        let native = page
            .render(iw as f64 / w_pt, 0)
            .expect("display-width render");
        let v_thumb = laplacian_variance(&thumb.rgba, thumb.width, thumb.height);
        let v_nat = laplacian_variance(&native.rgba, native.width, native.height);
        let ratio = if v_nat > 0.0 { v_thumb / v_nat } else { 1.0 };
        eprintln!(
            "[probe] thumb crispness {label}: display_w={iw} render_w={width_px} thumb_px={} native_lap_var={v_nat:.1} thumb_lap_var={v_thumb:.1} ratio={ratio:.2}",
            thumb.width
        );
        assert!(
            (thumb.width as i64 - width_px as i64).abs() <= 1,
            "thumb rendered at {}px wide, expected the helper width {width_px}px",
            thumb.width
        );
        assert!(
            ratio > 0.85,
            "thumbnail at {label} keeps only {ratio:.2} of native sharpness — the display-width render is not landing"
        );
    }
}
