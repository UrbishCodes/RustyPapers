#!/bin/bash
# v7 GUI test on jarvish (Dell): UI/UX rework (ADR-015) + user feedback.
# Launch 1: THREE PDFs + self-test (steps 0-35 as v6, then 46-58: global
# default-off, toggle open, per-doc hit counts, keyboard triage, doc
# first-hit, Ctrl+wheel zoom, Fit page, status-bar snippet, rail resize,
# thumbnail scrub, close-last-tab; then 36-38: reopen from recent, drive
# tabs to known pages/zooms, save + verify the session file on disk).
# Step 38 then EXITS the process itself (see v6 header: idling lets live
# input on the Dell screen overwrite the driven state).
# Launch 2: relaunch with NO args + PDFVIEWER_SELFTEST_RESTORE=1 (steps
# 41-45: verify the restored tabs, close them, verify the recent list in
# the empty state + reopen from it; then 60-62: restore-run global
# default-off checks).
# Launch 3: SIGTERM survival — kill launch 2, relaunch with NO args and
# NO self-test; its log must show the restore of the 1 remaining tab.
# Then a handoff check. Leaves the app OPEN at the end for a manual check
# (rail sections, scrub, Ctrl+wheel, Fit page, snippet, resize).
set -u
BIN="$HOME/Projects/pdf-viewer/target/release/pdfviewer"
PDF1="/home/urbish/Documents/Study/6th-sem/CDC/CDC-complete notes.pdf"
PDF2="/home/urbish/Documents/Study/6th-sem/CDC/Compiler Design – Exam Strategy & Predictions.pdf"
PDF3="/home/urbish/Documents/Study/6th-sem/CDC/CSC365_Study_Book.pdf"
SESSION="$HOME/.local/share/pdfviewer/session.json"

PID=$(pgrep -f "gnome-shell --mode=user" | head -n 1)
if [ -z "$PID" ]; then echo "no gnome-shell found"; exit 1; fi
export $(tr '\0' '\n' < /proc/$PID/environ | grep -E "^(DISPLAY|WAYLAND_DISPLAY|XAUTHORITY|XDG_RUNTIME_DIR|DBUS_SESSION_BUS_ADDRESS)=" | xargs)
export WAYLAND_DISPLAY="${WAYLAND_DISPLAY:-wayland-0}"
export DISPLAY="${DISPLAY:-:0}"
echo "session: WAYLAND_DISPLAY=$WAYLAND_DISPLAY DISPLAY=$DISPLAY"

pkill -f "target/release/pdfviewer" 2>/dev/null || true
rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pdfviewer.sock"
rm -f "$SESSION"
sleep 1

echo "== launch 1: three PDFs + self-test (query=compiler) =="
PDFVIEWER_SELFTEST=1 PDFVIEWER_SELFTEST_QUERY="compiler" \
  "$BIN" "$PDF1" "$PDF2" "$PDF3" > /tmp/pdfviewer-gui-v7.log 2>&1 &
APP_PID=$!
# Poll for step 38 (the app exits by itself right after it) instead of a
# fixed sleep: v6 needed ~90s for steps 0-35 on slow headless frames, v7
# adds steps 46-58. Cap ~300s.
for _ in $(seq 1 60); do
  sleep 5
  if ! kill -0 "$APP_PID" 2>/dev/null; then break; fi
  grep -q "step38 session saved" /tmp/pdfviewer-gui-v7.log && sleep 2 && break
done
if kill -0 "$APP_PID" 2>/dev/null; then
  echo "launch 1 still running after step 38 window — killing it (session file check below will catch staleness)"
  pkill -f "target/release/pdfviewer" 2>/dev/null || true
  sleep 2
fi
echo "--- launch 1 log (v7 steps) ---"
grep -E "step4[6-9]|step5[0-8]" /tmp/pdfviewer-gui-v7.log || echo "(no v7 lines yet)"
echo "--- launch 1 log (session steps) ---"
grep -E "step3[6-8]" /tmp/pdfviewer-gui-v7.log || echo "(no session lines yet)"
echo "--- launch 1 FAIL lines ---"
grep -i "FAIL" /tmp/pdfviewer-gui-v7.log || echo "(no FAIL lines)"
echo "--- session file after launch 1 ---"
cat "$SESSION" 2>/dev/null || echo "(no session file)"

echo "== launch 2: relaunch with NO args (restore + v7 restore checks) =="
rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pdfviewer.sock"
sleep 1
PDFVIEWER_SELFTEST=1 PDFVIEWER_SELFTEST_RESTORE=1 \
  "$BIN" > /tmp/pdfviewer-gui-v7-restore.log 2>&1 &
APP_PID=$!
# 90s: the restore run does steps 41-45 + 60-62, but frames arrive slowly
# when the window is not visible (headless GNOME).
sleep 90
echo "--- launch 2 log (restore + v7 steps) ---"
grep -E "step4[1-5]|step6[0-2]|session" /tmp/pdfviewer-gui-v7-restore.log || echo "(no restore lines yet)"
echo "--- launch 2 FAIL lines ---"
grep -i "FAIL" /tmp/pdfviewer-gui-v7-restore.log || echo "(no FAIL lines)"
echo "--- session file after launch 2 ---"
cat "$SESSION" 2>/dev/null || echo "(no session file)"

echo "== launch 3: SIGTERM survival — kill launch 2, relaunch with NO args, NO self-test =="
pkill -f "target/release/pdfviewer" 2>/dev/null || true
sleep 2
rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pdfviewer.sock"
sleep 1
echo "session file after SIGTERM kill (expect 1 tab: the Exam Strategy PDF step 45 reopened; page may differ if the user clicked it):"
python3 -c "import json; d=json.load(open('$SESSION')); print([(t['path'].split('/')[-1], t['page']+1, t['zoom']) for t in d['tabs']])" 2>/dev/null || echo "(session file unreadable)"
"$BIN" > /tmp/pdfviewer-gui-v7-sigterm.log 2>&1 &
APP_PID=$!
sleep 15
grep -E "session" /tmp/pdfviewer-gui-v7-sigterm.log || echo "(no restore line yet — check manually)"
echo "processes: $(pgrep -f 'target/release/pdfviewer' | wc -l) (expect 1)"

echo "== handoff check: relaunch PDF2 (must hand off, still 1 process) =="
"$BIN" "$PDF2" > /tmp/pdfviewer-gui-v7-handoff.log 2>&1 &
sleep 3
echo "processes: $(pgrep -f 'target/release/pdfviewer' | wc -l) (expect 1)"
pgrep -af "target/release/pdfviewer" || echo "none running"
echo "done. app left running for manual check (PID $APP_PID)"
