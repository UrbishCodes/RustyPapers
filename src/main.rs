//! rustypapers (RustyPapers) — minimal single-window tabbed PDF,
//! Markdown and plain-text viewer.
//!
//! Usage:
//!   rustypapers [file ...]            open PDFs (.pdf), Markdown (.md) and
//!                                   text (.txt) files as tabs (second launch hands
//!                                   paths to the running window instead)
//!   rustypapers --dump-page <pdf> <page-1based> <dpi> <out.png>
//!                                   headless render (dev/test tool)
//!   rustypapers --pages <pdf>         print page count and exit
//!   rustypapers -- -weird.pdf         `--` ends flag parsing

use rustypapers::app;
use rustypapers::pdf;
use rustypapers::pins;
use rustypapers::single;

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Parsed command line (L20): flags are recognised anywhere in argv
/// (not just args[0]), unknown flags are an error (never silently
/// ignored — a typo'd flag used to vanish and the file it belonged
/// to never opened), and `--` ends flag parsing so a file named
/// `-weird.pdf` is openable. File operands keep their raw bytes, so
/// a non-UTF-8 filename works from the CLI too.
#[derive(Debug, PartialEq)]
enum Cli {
    Open(Vec<PathBuf>),
    Pages(PathBuf),
    DumpPage {
        pdf: PathBuf,
        page: String,
        dpi: String,
        out: PathBuf,
    },
    Help,
    BenchScroll(PathBuf),
}

fn parse_cli(args: &[OsString]) -> Result<Cli, String> {
    let mut files: Vec<PathBuf> = Vec::new();
    let mut action: Option<Cli> = None;
    let mut only_files = false;
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        let text = arg.to_str();
        if only_files {
            files.push(PathBuf::from(arg));
            i += 1;
            continue;
        }
        match text {
            Some("--") => only_files = true,
            Some("--help") | Some("-h") => {
                if action.is_some() {
                    return Err("only one action flag may be given".to_string());
                }
                action = Some(Cli::Help);
            }
            Some("--bench-scroll") => {
                if action.is_some() {
                    return Err("only one action flag may be given".to_string());
                }
                let pdf = args
                    .get(i + 1)
                    .ok_or_else(|| "usage: rustypapers --bench-scroll <file.pdf>".to_string())?;
                action = Some(Cli::BenchScroll(PathBuf::from(pdf)));
                i += 1;
            }
            Some("--pages") => {
                if action.is_some() {
                    return Err("only one action flag may be given".to_string());
                }
                let pdf = args
                    .get(i + 1)
                    .ok_or_else(|| "usage: rustypapers --pages <file.pdf>".to_string())?;
                action = Some(Cli::Pages(PathBuf::from(pdf)));
                i += 1;
            }
            Some("--dump-page") => {
                if action.is_some() {
                    return Err("only one action flag may be given".to_string());
                }
                let rest = args.get(i + 1..i + 5).filter(|r| r.len() == 4);
                let Some(rest) = rest else {
                    return Err(
                        "usage: rustypapers --dump-page <file.pdf> <page-1based> <dpi> <out.png>"
                            .to_string(),
                    );
                };
                action = Some(Cli::DumpPage {
                    pdf: PathBuf::from(&rest[0]),
                    page: rest[1].to_string_lossy().into_owned(),
                    dpi: rest[2].to_string_lossy().into_owned(),
                    out: PathBuf::from(&rest[3]),
                });
                i += 4;
            }
            Some(s) if s.starts_with('-') && s.len() > 1 => {
                return Err(format!(
                    "unknown flag {s:?} (use -- before a filename that starts with '-')"
                ));
            }
            _ => files.push(PathBuf::from(arg)),
        }
        i += 1;
    }
    match action {
        Some(a) => {
            if files.is_empty() {
                Ok(a)
            } else {
                Err("action flags cannot be combined with file arguments".to_string())
            }
        }
        None => Ok(Cli::Open(files)),
    }
}

fn main() {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let cli = match parse_cli(&args) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("rustypapers: {e}");
            std::process::exit(2);
        }
    };

    // --- headless dev tools (run before single-instance handling) --------
    let pdf_args: Vec<PathBuf> = match cli {
        Cli::Help => {
            println!("RustyPapers — minimal tabbed PDF, Markdown and text viewer");
            println!("  rustypapers [file ...]   open .pdf / .md / .txt files as tabs");
            println!("  rustypapers --dump-page <pdf> <page> <dpi> <out.png>");
            println!("  rustypapers --pages <pdf>");
            println!("  rustypapers -- -weird.pdf    open a file whose name starts with '-'");
            return;
        }
        Cli::Pages(p) => match pdf::Document::open(&p) {
            Ok(d) => {
                println!("{}", d.n_pages());
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        },
        Cli::DumpPage {
            pdf: path,
            page,
            dpi,
            out,
        } => std::process::exit(dump_page(&path, &page, &dpi, &out)),
        Cli::BenchScroll(p) => {
            // ADR-115: bench mode via env (app reads it), CSV
            // path from RUSTYPAPERS_BENCH_OUT or default.
            std::env::set_var("RUSTYPAPERS_BENCH_SCROLL", "1");
            vec![p]
        }
        Cli::Open(files) => files,
    };

    // --- single instance --------------------------------------------------
    let handoff_rx = match single::try_become_primary() {
        Ok((rx, _)) => Some(rx),
        Err(single::PrimaryError::AlreadyRunning) => {
            // L16: a failed handoff warns and exits non-zero — the
            // file must never just silently never open.
            let mut failed = false;
            for p in &pdf_args {
                if let Err(e) = single::send_to_primary(p) {
                    eprintln!("rustypapers: {e}");
                    failed = true;
                }
            }
            std::process::exit(if failed { 1 } else { 0 });
        }
        Err(single::PrimaryError::BindFailed(msg)) => {
            eprintln!("rustypapers: single-instance disabled ({msg}); running standalone");
            None // run anyway, no handoff
        }
    };

    let bench = std::env::var_os("RUSTYPAPERS_BENCH_SCROLL").is_some();
    let mut viewport = egui::ViewportBuilder::default()
        // ADR-069/072: no OS title bar — the tab strip is the
        // title bar. Default window 1280x840 (was 1150x780).
        .with_inner_size(if bench {
            [1536.0, 864.0]
        } else {
            [1280.0, 840.0]
        })
        .with_min_inner_size([700.0, 450.0])
        .with_decorations(false)
        .with_transparent(false)
        .with_title("RustyPapers")
        // Match rustypapers.desktop so GNOME/Wayland associates the
        // window with the installed entry (and its icon) instead of
        // falling back to a cached/generic icon.
        .with_app_id("rustypapers");
    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let result = eframe::run_native(
        "RustyPapers",
        options,
        Box::new(move |cc| {
            Ok(Box::new(app::RustyPapersApp::new(cc, pdf_args, handoff_rx))
                as Box<dyn eframe::App>)
        }),
    );
    if let Err(e) = result {
        eprintln!("rustypapers failed to start: {e}");
        std::process::exit(1);
    }
}

/// Window/taskbar icon: Urbish's crab (assets/rustypapers-icon-256.png,
/// rendered from his rustypapers-icon.svg), embedded so the dock shows
/// his icon even before the desktop-entry association resolves.
fn window_icon() -> Option<egui::IconData> {
    const ICON_PNG: &[u8] = include_bytes!("../assets/rustypapers-icon-256.png");
    let (width, height, rgba) = pins::read_png_bytes(ICON_PNG).ok()?;
    Some(egui::IconData {
        rgba,
        width: width as u32,
        height: height as u32,
    })
}

/// Render one page to a PNG file. Returns a process exit code.
fn dump_page(path: &Path, page: &str, dpi: &str, out: &Path) -> i32 {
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
    let doc = match pdf::Document::open(path) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    match doc.page(page) {
        Some(p) => match p.render_to_png(dpi / 72.0, out) {
            Ok(()) => {
                println!("wrote {}", out.display());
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

#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: &[&str]) -> Vec<OsString> {
        v.iter().map(OsString::from).collect()
    }

    #[test]
    fn flags_anywhere_and_files() {
        // L20: file.pdf --pages other.pdf used to misparse (only
        // args[0] was checked); now the combination is a clear error
        // and a lone action flag works from any position.
        assert_eq!(
            parse_cli(&args(&["--pages", "a.pdf"])).unwrap(),
            Cli::Pages(PathBuf::from("a.pdf"))
        );
        assert!(parse_cli(&args(&["a.pdf", "--pages", "b.pdf"])).is_err());
        assert_eq!(
            parse_cli(&args(&["a.pdf", "b.pdf"])).unwrap(),
            Cli::Open(vec![PathBuf::from("a.pdf"), PathBuf::from("b.pdf")])
        );
        assert_eq!(parse_cli(&args(&[])).unwrap(), Cli::Open(vec![]));
    }

    #[test]
    fn unknown_flag_is_an_error() {
        assert!(parse_cli(&args(&["--bogus", "a.pdf"])).is_err());
        assert!(parse_cli(&args(&["a.pdf", "-x"])).is_err());
    }

    #[test]
    fn dash_dash_opens_dash_files() {
        assert_eq!(
            parse_cli(&args(&["--", "-weird.pdf"])).unwrap(),
            Cli::Open(vec![PathBuf::from("-weird.pdf")])
        );
        // An action operand may itself start with '-'.
        assert_eq!(
            parse_cli(&args(&["--pages", "-weird.pdf"])).unwrap(),
            Cli::Pages(PathBuf::from("-weird.pdf"))
        );
    }

    #[test]
    fn dump_page_needs_four_operands() {
        assert!(parse_cli(&args(&["--dump-page", "a.pdf", "1"])).is_err());
        assert!(matches!(
            parse_cli(&args(&["--dump-page", "a.pdf", "1", "150", "o.png"])).unwrap(),
            Cli::DumpPage { .. }
        ));
    }
}
