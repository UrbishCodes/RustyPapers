//! Single-instance handoff (TEST_PLAN): bind the socket in a temp
//! runtime dir, a second client sends a path, the primary receives
//! it; a second primary attempt is refused while the first lives.

#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::Duration;

use rustypapers::single::{send_to_primary, socket_path, try_become_primary, PrimaryError};

#[test]
fn single_instance_handoff_round_trips() {
    let dir = std::env::temp_dir().join(format!("rustypapers-single-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // The socket location derives from XDG_RUNTIME_DIR; point it at
    // the temp dir so the test never touches the real window.
    std::env::set_var("XDG_RUNTIME_DIR", &dir);
    let sock = socket_path().expect("socket path under temp runtime dir");
    assert_eq!(sock, dir.join("rustypapers.sock"));
    let _ = std::fs::remove_file(&sock);

    let (rx, bound) = match try_become_primary() {
        Ok(pair) => pair,
        Err(_) => panic!("first instance must become primary"),
    };
    assert_eq!(bound, sock);
    let mode = std::fs::metadata(&sock).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "socket must be owner-only");

    // A second launch finds the live primary instead of binding.
    match try_become_primary() {
        Err(PrimaryError::AlreadyRunning) => {}
        Err(PrimaryError::BindFailed(e)) => panic!("unexpected bind failure: {e}"),
        Ok(_) => panic!("second instance must not become primary"),
    }

    // The handoff: client sends a path, primary receives it.
    let pdf: PathBuf = dir.join("handed-off.pdf");
    std::fs::write(&pdf, b"%PDF-1.4 test").unwrap();
    send_to_primary(&pdf).expect("handoff to primary");
    let received = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("primary receives the handed-off path");
    assert_eq!(received, pdf.canonicalize().unwrap());

    let _ = std::fs::remove_file(&sock);
    let _ = std::fs::remove_dir_all(&dir);
}
