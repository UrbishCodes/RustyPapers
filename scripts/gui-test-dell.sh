#!/bin/bash
# GUI smoke test on jarvish (Dell) — adapted from gui-test.sh (ASUS).
# Usage: ff-gui-test-dell.sh <pdf1> [pdf2]
# Leaves the app OPEN at the end for a manual visual check.
set -u
BIN="$HOME/Projects/pdf-viewer/target/release/pdfviewer"
SHOT_DIR=/tmp/pdfviewer-shots
mkdir -p "$SHOT_DIR"
PDF1="${1:?usage: ff-gui-test-dell.sh <pdf1> [pdf2]}"
PDF2="${2:-}"

PID=$(pgrep -f "gnome-shell --mode=user" | head -n 1)
if [ -z "$PID" ]; then echo "no gnome-shell found"; exit 1; fi
export $(tr '\0' '\n' < /proc/$PID/environ | grep -E "^(DISPLAY|WAYLAND_DISPLAY|XAUTHORITY|XDG_RUNTIME_DIR|DBUS_SESSION_BUS_ADDRESS)=" | xargs)
export WAYLAND_DISPLAY="${WAYLAND_DISPLAY:-wayland-0}"
export DISPLAY="${DISPLAY:-:0}"
echo "session: WAYLAND_DISPLAY=$WAYLAND_DISPLAY DISPLAY=$DISPLAY"

shot() {
  local out="$1"
  local res rc
  res=$(gdbus call --session --dest org.gnome.Shell \
    --object-path /org/gnome/Shell/Screenshot \
    --method org.gnome.Shell.Screenshot.Screenshot false false "$out" 2>&1)
  rc=$?
  if [ "$rc" -eq 0 ] && [ -s "$out" ]; then
    echo "shot OK: $out"
  else
    echo "SHOT FAILED rc=$rc: $res"
  fi
}

pkill -f "target/release/pdfviewer" 2>/dev/null || true
rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pdfviewer.sock"
sleep 1

echo "== launch 1: $PDF1 (self-test) =="
PDFVIEWER_SELFTEST=1 PDFVIEWER_SELFTEST_QUERY="compiler" \
  "$BIN" "$PDF1" > /tmp/pdfviewer-gui1.log 2>&1 &
APP_PID=$!
sleep 5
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
echo "bookmarks file:"
cat ~/.local/share/pdfviewer/bookmarks.json 2>/dev/null || echo "(none)"
echo "done. shots in $SHOT_DIR (app left running for visual check)"
