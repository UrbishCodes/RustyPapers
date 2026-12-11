#!/bin/bash
# v6 GUI test on jarvish (Dell): session restore + recent files (ADR-014).
# Launch 1: THREE PDFs + self-test (steps 0-35 as v5, then 36-38: reopen
# from recent, drive tabs to known pages/zooms, save + verify the session
# file on disk). Step 38 then EXITS the process itself — the driven state
# is already on disk, and idling until a fixed sleep ends lets live input
# on the Dell screen (the user clicking thumbnails/toolbar mid-test)
# overwrite it; the first two v6 runs proved exactly that (saved tab
# drifted to p.6 @100%, then p.3 FitWidth, after step 38).
# Launch 2: relaunch with NO args + PDFVIEWER_SELFTEST_RESTORE=1 (steps
# 41-45: verify the restored tabs, close them, verify the recent list in
# the empty state + reopen from it).
# Launch 3: SIGTERM survival — kill launch 2, relaunch with NO args and
# NO self-test; its log must show the restore of the 1 remaining tab.
# Then a handoff check. Leaves the app OPEN at the end for a manual check
# (relaunch restores the tabs; empty state lists recent files).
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
  "$BIN" "$PDF1" "$PDF2" "$PDF3" > /tmp/pdfviewer-gui-v6.log 2>&1 &
APP_PID=$!
# Poll for step 38 (the app exits by itself right after it) instead of a
# fixed sleep: v5 needed ~90s for steps 0-35 on slow headless frames, v6
# adds steps 36-38. Cap ~200s.
for _ in $(seq 1 40); do
  sleep 5
  if ! kill -0 "$APP_PID" 2>/dev/null; then break; fi
  grep -q "step38 session saved" /tmp/pdfviewer-gui-v6.log && sleep 2 && break
done
if kill -0 "$APP_PID" 2>/dev/null; then
  echo "launch 1 still running after step 38 window — killing it (session file check below will catch staleness)"
  pkill -f "target/release/pdfviewer" 2>/dev/null || true
  sleep 2
fi
echo "--- launch 1 log (session steps) ---"
grep -E "step3[6-8]" /tmp/pdfviewer-gui-v6.log || echo "(no session lines yet)"
echo "--- launch 1 FAIL lines ---"
grep -i "FAIL" /tmp/pdfviewer-gui-v6.log || echo "(no FAIL lines)"
echo "--- session file after launch 1 ---"
cat "$SESSION" 2>/dev/null || echo "(no session file)"

echo "== launch 2: relaunch with NO args (restore check) =="
rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pdfviewer.sock"
sleep 1
PDFVIEWER_SELFTEST=1 PDFVIEWER_SELFTEST_RESTORE=1 \
  "$BIN" > /tmp/pdfviewer-gui-v6-restore.log 2>&1 &
APP_PID=$!
# 60s: the restore run only does steps 41-45, but frames arrive slowly
# when the window is not visible (headless GNOME).
sleep 60
echo "--- launch 2 log (restore steps) ---"
grep -E "step4[1-5]|session" /tmp/pdfviewer-gui-v6-restore.log || echo "(no restore lines yet)"
echo "--- launch 2 FAIL lines ---"
grep -i "FAIL" /tmp/pdfviewer-gui-v6-restore.log || echo "(no FAIL lines)"
echo "--- session file after launch 2 ---"
cat "$SESSION" 2>/dev/null || echo "(no session file)"

echo "== launch 3: SIGTERM survival — kill launch 2, relaunch with NO args, NO self-test =="
pkill -f "target/release/pdfviewer" 2>/dev/null || true
sleep 2
rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pdfviewer.sock"
sleep 1
echo "session file after SIGTERM kill (expect 1 tab: the Exam Strategy PDF step 45 reopened; page may differ if the user clicked it):"
python3 -c "import json; d=json.load(open('$SESSION')); print([(t['path'].split('/')[-1], t['page']+1, t['zoom']) for t in d['tabs']])" 2>/dev/null || echo "(session file unreadable)"
"$BIN" > /tmp/pdfviewer-gui-v6-sigterm.log 2>&1 &
APP_PID=$!
sleep 15
grep -E "session" /tmp/pdfviewer-gui-v6-sigterm.log || echo "(no restore line yet — check manually)"
echo "processes: $(pgrep -f 'target/release/pdfviewer' | wc -l) (expect 1)"

echo "== handoff check: relaunch PDF2 (must hand off, still 1 process) =="
"$BIN" "$PDF2" > /tmp/pdfviewer-gui-v6-handoff.log 2>&1 &
sleep 3
echo "processes: $(pgrep -f 'target/release/pdfviewer' | wc -l) (expect 1)"
pgrep -af "target/release/pdfviewer" || echo "none running"
echo "done. app left running for manual check (PID $APP_PID)"
