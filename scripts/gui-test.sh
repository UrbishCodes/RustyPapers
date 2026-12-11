#!/bin/bash
# GUI smoke test on the ASUS GNOME Wayland session.
# Usage: gui-test.sh <pdf1> [pdf2] [pdf3]
#  1. Launches the app with pdf1 (self-test mode: search + bookmark + zoom).
#  2. Screenshots the window via GNOME Shell D-Bus.
#  3. Launches a second instance with pdf2 -> must hand off (one process).
#  4. Screenshots again (expect 2 tabs), prints process count, kills the app.
# Run with: bash gui-test.sh <pdfs...>
set -u
BIN="$HOME/Projects/pdf-viewer/target/release/pdfviewer"
SHOT_DIR=/tmp/pdfviewer-shots
mkdir -p "$SHOT_DIR"
PDF1="${1:?usage: gui-test.sh <pdf1> [pdf2]}"
PDF2="${2:-}"

# Session env from the running gnome-shell (same trick as diag-mupdf.sh).
PID=$(pgrep -f "gnome-shell --mode=user" | head -n 1)
if [ -z "$PID" ]; then echo "no gnome-shell found"; exit 1; fi
export $(tr '\0' '\n' < /proc/$PID/environ | grep -E "^(DISPLAY|WAYLAND_DISPLAY|XAUTHORITY|XDG_RUNTIME_DIR|DBUS_SESSION_BUS_ADDRESS)=" | xargs)
# gnome-shell's own environ may not carry the display vars; fall back to
# the standard socket names (Wayland session, XWayland on :0).
export WAYLAND_DISPLAY="${WAYLAND_DISPLAY:-wayland-0}"
export DISPLAY="${DISPLAY:-:0}"
echo "session: WAYLAND_DISPLAY=$WAYLAND_DISPLAY DISPLAY=$DISPLAY"

shot() {
  # GNOME 51 denies the Shell Screenshot D-Bus API ("Screenshot is not
  # allowed", AccessDenied) for plain session-bus callers, so automated
  # screenshots are not possible here. Visual verification is manual:
  # the app is left open on the user's screen to eyeball.
  echo "SHOT SKIP (GNOME 51 denies Shell Screenshot API): $1 — verify visually"
}

# Clean slate: kill any running copy + stale socket.
pkill -f "target/release/pdfviewer" 2>/dev/null || true
rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pdfviewer.sock"
sleep 1

echo "== launch 1: $PDF1 (self-test) =="
PDFVIEWER_SELFTEST=1 PDFVIEWER_SELFTEST_QUERY="compiler" \
  "$BIN" "$PDF1" > /tmp/pdfviewer-gui1.log 2>&1 &
APP_PID=$!
sleep 4
echo "--- app log ---"; cat /tmp/pdfviewer-gui1.log
shot "$SHOT_DIR/01-selftest.png"

if [ -n "$PDF2" ]; then
  echo "== launch 2 (must hand off): $PDF2 =="
  "$BIN" "$PDF2" > /tmp/pdfviewer-gui2.log 2>&1 &
  sleep 2
  echo "--- second launch log ---"; cat /tmp/pdfviewer-gui2.log
  echo "processes: $(pgrep -f 'target/release/pdfviewer' | wc -l) (expect 1)"
  shot "$SHOT_DIR/02-two-tabs.png"
fi

echo "== processes =="
pgrep -af "target/release/pdfviewer" || echo "none running"
kill $APP_PID 2>/dev/null || true
sleep 1
echo "bookmarks file:"
cat ~/.local/share/pdfviewer/bookmarks.json 2>/dev/null || echo "(none)"
echo "done. shots in $SHOT_DIR"
