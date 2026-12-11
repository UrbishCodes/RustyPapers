#!/bin/bash
# v8 GUI test on jarvish (Dell): pdf.rs hardening + password prompt +
# rotate view + fullscreen (ADR-016 / TASK-026).
# Launch 1: THREE PDFs + self-test (steps 0-35 as v6, then 46-58 as v7,
# then 63-67: rotate CDC tab to 90 CW (log rotation + size swap),
# rotated search-highlight landing check ("compiler" on p.1),
# fullscreen on/off with canvas_left logged, password dialog
# (wrong password re-prompts, right password opens, tab + recent
# restored), render-health + text-cache counters; then 36-38: reopen
# from recent, drive tabs to known pages/zooms, save + verify the
# session file on disk).
# Step 38 then EXITS the process itself (see v6 header: idling lets live
# input on the Dell screen overwrite the driven state).
# Launch 2: relaunch with NO args + PDFVIEWER_SELFTEST_RESTORE=1 (steps
# 41-45: verify the restored tabs — CDC restores with rotation 1 — close
# them, verify the recent list in the empty state + reopen from it; then
# 60-62: restore-run global default-off checks).
# Launch 3: SIGTERM survival — kill launch 2, relaunch with NO args and
# NO self-test; its log must show the restore of the 1 remaining tab.
# Then a handoff check. Leaves the app OPEN at the end for a manual check
# (rotate, fullscreen, password dialog, rail sections, scrub,
# Ctrl+wheel, Fit page, snippet, resize).
set -u
BIN="$HOME/Projects/pdf-viewer/target/release/pdfviewer"
PDF1="/home/urbish/Documents/Study/6th-sem/CDC/CDC-complete notes.pdf"
PDF2="/home/urbish/Documents/Study/6th-sem/CDC/Compiler Design – Exam Strategy & Predictions.pdf"
PDF3="/home/urbish/Documents/Study/6th-sem/CDC/CSC365_Study_Book.pdf"
PROTECTED="/tmp/pdfviewer-protected-test.pdf"
SESSION="$HOME/.local/share/pdfviewer/session.json"

# Password-protected test PDF (created once with Ghostscript; user
# password test123, owner password owner123). The self-test's step 66
# drives the password dialog against it.
if [ ! -f "$PROTECTED" ]; then
  echo "creating protected test PDF at $PROTECTED"
  gs -sDEVICE=pdfwrite -dCompatibilityLevel=1.4 -dBATCH -dNOPAUSE \
    -sUserPassword=test123 -sOwnerPassword=owner123 \
    -dEncryptionR=3 -dKeyLength=128 \
    -sOutputFile="$PROTECTED" "$PDF2" >/tmp/pdfviewer-gs.log 2>&1 \
    || { echo "gs failed to create $PROTECTED"; cat /tmp/pdfviewer-gs.log; exit 1; }
fi
echo "protected test PDF: $PROTECTED ($(stat -c%s "$PROTECTED") bytes)"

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
  PDFVIEWER_SELFTEST_PROTECTED_PDF="$PROTECTED" \
  PDFVIEWER_SELFTEST_PROTECTED_PASSWORD=test123 \
  "$BIN" "$PDF1" "$PDF2" "$PDF3" > /tmp/pdfviewer-gui-v8.log 2>&1 &
APP_PID=$!
# Poll for step 38 (the app exits by itself right after it) instead of a
# fixed sleep: v6 needed ~90s for steps 0-35 on slow headless frames, v7
# adds steps 46-58, v8 adds steps 63-67. Cap ~400s.
for _ in $(seq 1 80); do
  sleep 5
  if ! kill -0 "$APP_PID" 2>/dev/null; then break; fi
  grep -q "step38 session saved" /tmp/pdfviewer-gui-v8.log && sleep 2 && break
done
if kill -0 "$APP_PID" 2>/dev/null; then
  echo "launch 1 still running after step 38 window — killing it (session file check below will catch staleness)"
  pkill -f "target/release/pdfviewer" 2>/dev/null || true
  sleep 2
fi
echo "--- launch 1 log (v7 steps) ---"
grep -E "step4[6-9]|step5[0-8]" /tmp/pdfviewer-gui-v8.log || echo "(no v7 lines yet)"
echo "--- launch 1 log (v8 steps 63-67) ---"
grep -E "step6[3-7]" /tmp/pdfviewer-gui-v8.log || echo "(no v8 lines yet)"
echo "--- launch 1 log (session steps) ---"
grep -E "step3[6-8]" /tmp/pdfviewer-gui-v8.log || echo "(no session lines yet)"
echo "--- launch 1 FAIL lines ---"
grep -i "FAIL" /tmp/pdfviewer-gui-v8.log || echo "(no FAIL lines)"
echo "--- session file after launch 1 ---"
cat "$SESSION" 2>/dev/null || echo "(no session file)"

echo "== launch 2: relaunch with NO args (restore + v7 restore checks) =="
rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pdfviewer.sock"
sleep 1
PDFVIEWER_SELFTEST=1 PDFVIEWER_SELFTEST_RESTORE=1 \
  "$BIN" > /tmp/pdfviewer-gui-v8-restore.log 2>&1 &
APP_PID=$!
# 90s: the restore run does steps 41-45 + 60-62, but frames arrive slowly
# when the window is not visible (headless GNOME).
sleep 90
echo "--- launch 2 log (restore + v7 steps) ---"
grep -E "step4[1-5]|step6[0-2]|session" /tmp/pdfviewer-gui-v8-restore.log || echo "(no restore lines yet)"
echo "--- launch 2 FAIL lines ---"
grep -i "FAIL" /tmp/pdfviewer-gui-v8-restore.log || echo "(no FAIL lines)"
echo "--- session file after launch 2 ---"
cat "$SESSION" 2>/dev/null || echo "(no session file)"

echo "== launch 3: SIGTERM survival — kill launch 2, relaunch with NO args, NO self-test =="
pkill -f "target/release/pdfviewer" 2>/dev/null || true
sleep 2
rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pdfviewer.sock"
sleep 1
echo "session file after SIGTERM kill (expect 1 tab: the Exam Strategy PDF step 45 reopened; page may differ if the user clicked it):"
python3 -c "import json; d=json.load(open('$SESSION')); print([(t['path'].split('/')[-1], t['page']+1, t['zoom'], t.get('rotation', 0)) for t in d['tabs']])" 2>/dev/null || echo "(session file unreadable)"
"$BIN" > /tmp/pdfviewer-gui-v8-sigterm.log 2>&1 &
APP_PID=$!
sleep 15
grep -E "session" /tmp/pdfviewer-gui-v8-sigterm.log || echo "(no restore line yet — check manually)"
echo "processes: $(pgrep -f 'target/release/pdfviewer' | wc -l) (expect 1)"

echo "== handoff check: relaunch PDF2 (must hand off, still 1 process) =="
"$BIN" "$PDF2" > /tmp/pdfviewer-gui-v8-handoff.log 2>&1 &
sleep 3
echo "processes: $(pgrep -f 'target/release/pdfviewer' | wc -l) (expect 1)"
pgrep -af "target/release/pdfviewer" || echo "none running"
echo "done. app left running for manual check (PID $APP_PID)"
