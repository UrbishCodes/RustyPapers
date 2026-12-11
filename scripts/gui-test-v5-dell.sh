#!/bin/bash
# v5 GUI test on jarvish (Dell): launch with THREE PDFs + self-test
# (steps 8-11 need 2+ tabs from frame 0; steps 14-17 are the wheel-gain
# drive + autoscroll; steps 18-20 are text selection + copy + clear;
# steps 23-26 are the outline/Contents tab — inventory, expand,
# leaf click, jump settle, no-outline state; steps 30-32 are the
# background render thread — far jump landing, fast-scroll landing
# with stale drops; steps 33-35 close the tabs), then a handoff check.
# Third PDF is the CSC365 study book (27 top-level / 335 total outline
# entries, 3 levels deep) so the expand/collapse tree is exercised on
# a real nested outline; the Exam Strategy PDF has NO outline, so the
# "No outline in this document" state is covered too. The CSC365 book
# is also the far-jump target (335 pages).
# Leaves the app OPEN at the end for a manual check (Contents tab,
# expand/collapse, click an entry to jump, scroll feel with the
# background renderer).
set -u
BIN="$HOME/Projects/pdf-viewer/target/release/pdfviewer"
PDF1="/home/urbish/Documents/Study/6th-sem/CDC/CDC-complete notes.pdf"
PDF2="/home/urbish/Documents/Study/6th-sem/CDC/Compiler Design – Exam Strategy & Predictions.pdf"
PDF3="/home/urbish/Documents/Study/6th-sem/CDC/CSC365_Study_Book.pdf"

PID=$(pgrep -f "gnome-shell --mode=user" | head -n 1)
if [ -z "$PID" ]; then echo "no gnome-shell found"; exit 1; fi
export $(tr '\0' '\n' < /proc/$PID/environ | grep -E "^(DISPLAY|WAYLAND_DISPLAY|XAUTHORITY|XDG_RUNTIME_DIR|DBUS_SESSION_BUS_ADDRESS)=" | xargs)
export WAYLAND_DISPLAY="${WAYLAND_DISPLAY:-wayland-0}"
export DISPLAY="${DISPLAY:-:0}"
echo "session: WAYLAND_DISPLAY=$WAYLAND_DISPLAY DISPLAY=$DISPLAY"

pkill -f "target/release/pdfviewer" 2>/dev/null || true
rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pdfviewer.sock"
sleep 1

echo "== launch: three PDFs + self-test (query=compiler) =="
PDFVIEWER_SELFTEST=1 PDFVIEWER_SELFTEST_QUERY="compiler" \
  "$BIN" "$PDF1" "$PDF2" "$PDF3" > /tmp/pdfviewer-gui-v5.log 2>&1 &
APP_PID=$!
# 90s: the self-test advances one step per frame, and frames arrive
# slowly when the window is not visible (headless GNOME) — the first
# v5 re-run needed ~100s for all steps. The handoff check must wait
# until the self-test is done: it activates the PDF2 tab, which would
# switch the active tab mid-test (step 32 computes its targets from
# the active tab's page count).
sleep 90
echo "--- app log ---"
cat /tmp/pdfviewer-gui-v5.log
echo "--- selftest lines ---"
grep selftest /tmp/pdfviewer-gui-v5.log || echo "(no selftest lines yet)"
echo "--- outline lines ---"
grep -E "step2[3-6]" /tmp/pdfviewer-gui-v5.log || echo "(no outline lines yet)"
echo "--- render lines ---"
grep -E "step3[0-2]" /tmp/pdfviewer-gui-v5.log || echo "(no render lines yet)"
echo "--- FAIL lines ---"
grep -i "FAIL" /tmp/pdfviewer-gui-v5.log || echo "(no FAIL lines)"

echo "== handoff check: relaunch PDF2 (must hand off, still 1 process) =="
"$BIN" "$PDF2" > /tmp/pdfviewer-gui-v5-handoff.log 2>&1 &
sleep 3
echo "processes: $(pgrep -f 'target/release/pdfviewer' | wc -l) (expect 1)"
pgrep -af "target/release/pdfviewer" || echo "none running"
echo "bookmarks file:"
cat ~/.local/share/pdfviewer/bookmarks.json 2>/dev/null || echo "(none)"
echo "done. app left running for manual check (PID $APP_PID)"
