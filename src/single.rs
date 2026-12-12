//! Single-instance handoff over a Unix socket.
//!
//! The first instance binds `$XDG_RUNTIME_DIR/rustypapers.sock` (fallback:
//! the XDG data dir) and listens. Later invocations connect, send the
//! absolute PDF path (one line of raw path bytes), and exit — the
//! running window opens it as a new tab. A stale socket (previous
//! instance gone) is unlinked and rebound.
//!
//! L16 hardening: there is NO `/tmp` fallback (a predictable,
//! world-writable socket path is a squatting/hijack target — when no
//! runtime/data dir exists, single-instance is disabled with a
//! message instead); the socket file is chmod 0600; handoff paths
//! travel as raw bytes so a non-UTF-8 filename survives (the old
//! `read_to_string` silently dropped such handoffs); and a failed
//! send is an error the caller reports with a non-zero exit, never a
//! silent "file just never opens".
//!
//! On non-Unix platforms (Windows) there is no handoff yet: every
//! launch runs standalone. `try_become_primary` reports that as a
//! `BindFailed`, which `main` already handles by running without a
//! handoff channel — so a second launch simply opens a second
//! window instead of handing its files to the first.

#[cfg(unix)]
use std::io::{Read, Write};
#[cfg(unix)]
use std::os::unix::ffi::OsStrExt;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
#[cfg(unix)]
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
#[cfg(not(unix))]
use std::sync::mpsc::Receiver;
#[cfg(unix)]
use std::sync::mpsc::{channel, Receiver, Sender};
#[cfg(unix)]
use std::time::Duration;

/// Socket location, or `None` when neither XDG_RUNTIME_DIR nor a
/// data dir is available (never a predictable /tmp path). Always
/// `None` on non-Unix platforms, where there is no socket handoff.
#[cfg(unix)]
pub fn socket_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            directories::ProjectDirs::from("", "", "rustypapers")
                .map(|d| d.data_dir().to_path_buf())
        })?;
    Some(base.join("rustypapers.sock"))
}

#[cfg(not(unix))]
pub fn socket_path() -> Option<PathBuf> {
    None
}

pub enum PrimaryError {
    AlreadyRunning,
    BindFailed(String),
}

/// Try to become the primary instance. On success the caller owns the
/// listener thread and receives handed-off paths on `rx`.
#[cfg(unix)]
pub fn try_become_primary() -> Result<(Receiver<PathBuf>, PathBuf), PrimaryError> {
    let Some(path) = socket_path() else {
        return Err(PrimaryError::BindFailed(
            "no XDG_RUNTIME_DIR or data dir for the single-instance socket \
             (refusing a predictable /tmp fallback)"
                .to_string(),
        ));
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    // Bind, resolving the stale-socket race: if the address is in
    // use, probe it — a live primary answers the connect
    // (AlreadyRunning); a stale socket refuses, so unlink and retry
    // the bind once. Two simultaneous launches can no longer both
    // unlink-and-bind past each other into duplicate windows: the
    // loser's bind fails AddrInUse and its probe finds the winner.
    let listener = match UnixListener::bind(&path) {
        Ok(l) => l,
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
            if UnixStream::connect(&path).is_ok() {
                return Err(PrimaryError::AlreadyRunning);
            }
            let _ = std::fs::remove_file(&path);
            match UnixListener::bind(&path) {
                Ok(l) => l,
                Err(e2) if e2.kind() == std::io::ErrorKind::AddrInUse => {
                    // Lost the race to another launch that bound
                    // first; it is the primary now.
                    return Err(PrimaryError::AlreadyRunning);
                }
                Err(e2) => return Err(PrimaryError::BindFailed(e2.to_string())),
            }
        }
        Err(e) => return Err(PrimaryError::BindFailed(e.to_string())),
    };
    // Owner-only: the socket accepts file paths to open, so no other
    // local user gets to drive this window.
    let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    let (tx, rx): (Sender<PathBuf>, Receiver<PathBuf>) = channel();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            match stream {
                Ok(mut s) => {
                    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
                    // Raw bytes, one path per line: a non-UTF-8
                    // filename must survive the handoff (L16).
                    let mut buf = Vec::new();
                    if s.read_to_end(&mut buf).is_ok() {
                        for line in buf.split(|&b| b == b'\n') {
                            if !line.is_empty() {
                                let p = PathBuf::from(std::ffi::OsStr::from_bytes(line));
                                let _ = tx.send(p);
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

#[cfg(not(unix))]
pub fn try_become_primary() -> Result<(Receiver<PathBuf>, PathBuf), PrimaryError> {
    Err(PrimaryError::BindFailed(
        "single-instance handoff is not implemented on this platform yet".to_string(),
    ))
}

/// Send a path to the running primary instance. `Err` (with a
/// human-readable message) when no primary is listening or the send
/// fails — the caller warns and exits non-zero (L16).
#[cfg(unix)]
pub fn send_to_primary(path: &Path) -> Result<(), String> {
    let sock = socket_path().ok_or_else(|| {
        "no single-instance socket location (no XDG_RUNTIME_DIR or data dir)".to_string()
    })?;
    let abs = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let mut s = UnixStream::connect(&sock)
        .map_err(|e| format!("cannot reach the running window at {}: {e}", sock.display()))?;
    let _ = s.set_write_timeout(Some(Duration::from_secs(2)));
    s.write_all(abs.as_os_str().as_bytes())
        .and_then(|()| s.write_all(b"\n"))
        .map_err(|e| format!("handoff of {} failed: {e}", abs.display()))
}

#[cfg(not(unix))]
pub fn send_to_primary(_path: &Path) -> Result<(), String> {
    Err("single-instance handoff is not implemented on this platform yet".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn socket_path_never_falls_back_to_tmp() {
        // With a runtime dir set it is used; the /tmp literal must
        // never appear as the base. (Env is process-global, so only
        // assert the invariant that holds either way.)
        if let Some(p) = socket_path() {
            assert_ne!(p, PathBuf::from("/tmp/rustypapers.sock"));
            assert_eq!(p.file_name().unwrap(), "rustypapers.sock");
        }
    }
}
