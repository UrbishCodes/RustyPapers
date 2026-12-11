//! Single-instance handoff over a Unix socket.
//!
//! The first instance binds `$XDG_RUNTIME_DIR/pdfviewer.sock` (fallback:
//! the XDG data dir) and listens. Later invocations connect, send the
//! absolute PDF path (one line), and exit — the running window opens it
//! as a new tab. A stale socket (previous instance gone) is unlinked.

use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

pub fn socket_path() -> PathBuf {
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            directories::ProjectDirs::from("", "", "pdfviewer").map(|d| d.data_dir().to_path_buf())
        })
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    base.join("pdfviewer.sock")
}

pub enum PrimaryError {
    AlreadyRunning,
    BindFailed(String),
}

/// Try to become the primary instance. On success the caller owns the
/// listener thread and receives handed-off paths on `rx`.
pub fn try_become_primary() -> Result<(Receiver<PathBuf>, PathBuf), PrimaryError> {
    let path = socket_path();
    if path.exists() {
        // A live primary answers a connect; a stale socket refuses it.
        if UnixStream::connect(&path).is_ok() {
            return Err(PrimaryError::AlreadyRunning);
        }
        let _ = std::fs::remove_file(&path);
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let listener =
        UnixListener::bind(&path).map_err(|e| PrimaryError::BindFailed(e.to_string()))?;
    let (tx, rx): (Sender<PathBuf>, Receiver<PathBuf>) = channel();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            match stream {
                Ok(mut s) => {
                    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
                    let mut buf = String::new();
                    if s.read_to_string(&mut buf).is_ok() {
                        for line in buf.lines() {
                            let line = line.trim();
                            if !line.is_empty() {
                                let _ = tx.send(PathBuf::from(line));
                            }
                        }
                    }
                }
                Err(_) => break,
            }
        }
    });
    Ok((rx, path))
}

/// Send a path to the running primary instance. Returns false if no
/// primary is listening.
pub fn send_to_primary(path: &Path) -> bool {
    let sock = socket_path();
    let abs = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    match UnixStream::connect(&sock) {
        Ok(mut s) => {
            let _ = s.set_write_timeout(Some(Duration::from_secs(2)));
            s.write_all(abs.to_string_lossy().as_bytes()).is_ok() && s.write_all(b"\n").is_ok()
        }
        Err(_) => false,
    }
}
