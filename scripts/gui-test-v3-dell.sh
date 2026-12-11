#!/bin/bash
# v3 GUI test on jarvish (Dell): launch with BOTH PDFs + self-test
# (steps 8-11 need 2 tabs from frame 0; steps 14-17 are the wheel-gain
# drive + autoscroll; steps 18-20 are text selection + copy + clear;
# steps 21-22 close the tabs), then a handoff check.
# Leaves the app OPEN at the end for a manual check (drag to select
# text on a page, Ctrl+C, Esc to clear).
set -u
BIN="$HOME/Projects/pdf-viewer/target/release/pdfviewer"
PDF1="/home/urbish/Documents/Study/6th-sem/CDC/CDC-complete notes.pdf"
PDF2="/home/urbish/Documents/Study/6th-sem/CDC/Compiler Design – Exam Strategy & Predictions.pdf"

PID=$(pgrep -f "gnome-shell --mode=user" | head -n 1)
if [ -z "$PID" ]; then echo "no gnome-shell found"; exit 1; fi
export $(tr '\0' '\n' < /proc/$PID/environ | grep -E "^(DISPLAY|WAYLAND_DISPLAY|XAUTHORITY|XDG_RUNTIME_DIR|DBUS_SESSION_BUS_ADDRESS)=" | xargs)
export WAYLAND_DISPLAY="${WAYLAND_DISPLAY:-wayland-0}"
export DISPLAY="${DISPLAY:-:0}"
echo "session: WAYLAND_DISPLAY=$WAYLAND_DISPLAY DISPLAY=$DISPLAY"

pkill -f "target/release/pdfviewer" 2>/dev/null || true
rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pdfviewer.sock"
sleep 1

echo "== launch: both PDFs + self-test (query=compiler) =="
PDFVIEWER_SELFTEST=1 PDFVIEWER_SELFTEST_QUERY="compiler" \
  "$BIN" "$PDF1" "$PDF2" > /tmp/pdfviewer-gui-v3.log 2>&1 &
APP_PID=$!
sleep 20
echo "--- app log ---"
cat /tmp/pdfviewer-gui-v3.log
echo "--- selftest lines ---"
grep selftest /tmp/pdfviewer-gui-v3.log || echo "(no selftest lines yet)"
echo "--- selection lines ---"
grep -E "step1[89]|step20" /tmp/pdfviewer-gui-v3.log || echo "(no selection lines yet)"
echo "--- FAIL lines ---"
grep -i "FAIL" /tmp/pdfviewer-gui-v3.log || echo "(no FAIL lines)"

echo "== handoff check: relaunch PDF2 (must hand off, still 1 process) =="
"$BIN" "$PDF2" > /tmp/pdfviewer-gui-v3-handoff.log 2>&1 &
sleep 3
echo "processes: $(pgrep -f 'target/release/pdfviewer' | wc -l) (expect 1)"
pgrep -af "target/release/pdfviewer" || echo "none running"
echo "bookmarks file:"
cat ~/.local/share/pdfviewer/bookmarks.json 2>/dev/null || echo "(none)"
echo "done. app left running for manual check (PID $APP_PID)"
