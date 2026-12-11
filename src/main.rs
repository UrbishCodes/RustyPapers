//! pdfviewer — minimal single-window tabbed PDF viewer.
//!
//! Usage:
//!   pdfviewer [file.pdf ...]        open PDFs as tabs (second launch hands
//!                                   paths to the running window instead)
//!   pdfviewer --dump-page <pdf> <page-1based> <dpi> <out.png>
//!                                   headless render (dev/test tool)
//!   pdfviewer --pages <pdf>         print page count and exit

use pdfviewer::app;
use pdfviewer::pdf;
use pdfviewer::single;

use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    // --- headless dev tools (run before single-instance handling) --------
    if args.first().map(|s| s.as_str()) == Some("--dump-page") {
        std::process::exit(dump_page(&args[1..]));
    }
    if args.first().map(|s| s.as_str()) == Some("--pages") {
        match args.get(1) {
            Some(p) => match pdf::Document::open(&PathBuf::from(p)) {
                Ok(d) => {
                    println!("{}", d.n_pages());
                    std::process::exit(0);
                }
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            },
            None => {
                eprintln!("usage: pdfviewer --pages <file.pdf>");
                std::process::exit(2);
            }
        }
    }
    if args.first().map(|s| s.as_str()) == Some("--help") {
        println!("pdfviewer — minimal tabbed PDF viewer");
        println!("  pdfviewer [file.pdf ...]   open PDFs as tabs");
        println!("  pdfviewer --dump-page <pdf> <page> <dpi> <out.png>");
        println!("  pdfviewer --pages <pdf>");
        return;
    }

    let pdf_args: Vec<PathBuf> = args
        .iter()
        .filter(|a| !a.starts_with('-'))
        .map(PathBuf::from)
        .collect();

    // --- single instance --------------------------------------------------
    let handoff_rx = match single::try_become_primary() {
        Ok((rx, _)) => Some(rx),
        Err(single::PrimaryError::AlreadyRunning) => {
            for p in &pdf_args {
                single::send_to_primary(p);
            }
            return;
        }
        Err(single::PrimaryError::BindFailed(_)) => None, // run anyway, no handoff
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1150.0, 780.0])
            .with_min_inner_size([700.0, 450.0])
            .with_title("PDF Viewer"),
        ..Default::default()
    };
    let result = eframe::run_native(
        "PDF Viewer",
        options,
        Box::new(move |cc| {
            Ok(Box::new(app::PdfViewerApp::new(cc, pdf_args, handoff_rx)) as Box<dyn eframe::App>)
        }),
    );
    if let Err(e) = result {
        eprintln!("pdfviewer failed to start: {e}");
        std::process::exit(1);
    }
}

/// Render one page to a PNG file. Returns a process exit code.
fn dump_page(args: &[String]) -> i32 {
    if args.len() != 4 {
        eprintln!("usage: pdfviewer --dump-page <file.pdf> <page-1based> <dpi> <out.png>");
        return 2;
    }
    let (path, page, dpi, out) = (&args[0], &args[1], &args[2], &args[3]);
    let page: usize = match page.parse::<usize>() {
        Ok(v) if v >= 1 => v - 1,
        _ => {
            eprintln!("page must be a positive integer");
            return 2;
        }
    };
    let dpi: f64 = match dpi.parse() {
        Ok(v) if v > 0.0 => v,
        _ => {
            eprintln!("dpi must be a positive number");
            return 2;
        }
    };
    let doc = match pdf::Document::open(&PathBuf::from(path)) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    match doc.page(page) {
        Some(p) => match p.render_to_png(dpi / 72.0, &PathBuf::from(out)) {
            Ok(()) => {
                println!("wrote {out}");
                0
            }
            Err(e) => {
                eprintln!("{e}");
                1
            }
        },
        None => {
            eprintln!("no page {}", page + 1);
            1
        }
    }
}
