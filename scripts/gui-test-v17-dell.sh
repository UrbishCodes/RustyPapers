#!/bin/bash
# v17 GUI test on jarvish (Dell): progress bar + click-to-edit page indicator (Tier 2 item, ADR-025).
# Same flow as v14, plus step 108 after step 106 (before the split steps):
# the rail auto-follow + stronger current-page border are already shipped
# (ADR-015) — step 108 pins them headlessly: jump CDC to p.20 and assert
# the rail followed (rail_follow_page == target, rail_scroll_y moved
# > 1000pt, target row visible in the panel), 5 settled frames with no
# drift (one-way: main view → rail, never rail scroll → main view), then
# a thumbnail click on row 1 (via the click path's goto_page) lands
# exactly on p.1 (offset ~0) with the rail following back to the top.
# Hover-to-preview is explicitly OPTIONAL in Mistral's list and is NOT
# built (see TASKS.md). Thumbnail crispness is measured by the
# thumbnail_upscale_sharpness_probe render test (cargo test), not here.
# Launch 1: THREE PDFs + self-test (steps 0-35 as v6, then 46-58 as v7,
# then 63-67 as v8, then 68-72: highlight "compiler" on the rotated CDC
# page 1 (yellow, Ctrl+H path), attach a note, second highlight (red)
# + delete it, click-to-jump, sidecar file check; then 87-92: per-match
# snippets, current-match emphasis, cross-doc stepping, group headers,
# panel stays open after a jump, emphasis clearing (close find /
# scroll away); then 93-99: keyboard coverage — PgDn/PgUp, Space/
# Shift+Space, Home/End, ArrowLeft/Right page keys, ArrowUp/Down line
# scroll (+/- zoom, w fit-width), / opens find + Esc closes, g prompt
# (type 42 + Enter jumps to p.42, Esc cancels), Ctrl+Tab /
# Ctrl+Shift+Tab cycling, Ctrl+1/2/3 rail tabs, Ctrl+Shift+N, split-aware
# cycling (Ctrl+Tab skips the other pane's tab), Ctrl+W closes the active
# tab (reopened right after), and the back-to-back far-jump race (jump 2
# fired one frame after jump 1, must land exactly on p.1); then 100-101:
# the v13 tab-switch audit (step 100 drives each tab to distinctive
# state — match-derived page, zoom, rotation, rail tab, find cursor,
# text selection — switches away and back and asserts nothing moved,
# then a split phase drives the left pane and asserts the right pane
# is untouched) and the v13 save-state drive (step 101 sets per-tab
# scroll fraction, find, selection, rail tab, section states, outline
# expansion on CDC + CSC365, leaves Exam Strategy as the control, and
# drives the rail to 260pt); then 103-106: the v14 TOC sync checks —
# 103 jumps CSC365 to a nested entry's page and asserts the highlight
# is that deepest entry (map == oracle, path length >= 2), 104 jumps
# to a different region and asserts the highlight moved, 105 jumps CDC
# between two entries and asserts the earlier (greatest ≤ page, depth
# 1) entry is current, 106 opens Contents on the no-outline Exam
# Strategy PDF and asserts the empty state rendered, then switches back
# to CSC365 (highlight intact) and to Exam again (empty state intact);
# then 75-79: split (left CDC p.1, right CSC365 middle page), both panes
# render, seam check + divider drive, scroll-one-pane-only,
# zoom-one-pane-only, unsplit with state intact; then 56-58 close-all,
# then 36-37: reopen from recent, drive tabs to known pages/zooms; then
# 80: split again so 38 saves WHILE split, save + verify the session
# file on disk — step 38 now also verifies the v13 fields in the file
# (scroll_frac, find, selection, rail tab, section states, outline
# expansion, rail_width 260)).
# Step 38 then EXITS the process itself (see v6 header: idling lets live
# input on the Dell screen overwrite the driven state).
# Launch 2: relaunch with NO args + PDFVIEWER_SELFTEST_RESTORE=1 (steps
# 41-45: verify the restored tabs — CDC restores with rotation 1 AND the
# step-68 highlight with its note — AND that the restore is single-pane
# (split is never persisted) — step 41 now also checks the restored
# per-tab state against the session file (scroll offset from scroll_frac,
# rail tab, find cursor, selection, section states, outline expansion),
# the restored rail width, and the step-2 bookmark; close them, verify
# the recent list in the empty state + reopen from it; then 107: the
# restore-run sync check (the reopened tab's map == oracle for its
# page); then 60-62: restore-run global default-off checks; then 73-74:
# reopen CDC, delete the restored highlight, verify the sidecar is
# empty; then 83-86: close down to one tab, split (duplicate at page+1),
# unsplit (duplicate closes); then 102: the duplicate-tab scroll audit
# (split, focus the duplicate, drive it far, unsplit with focus right
# so it stays as a normal tab, switch back and forth asserting each tab
# keeps its own page + offset); then step 99 stops the driver.
# Launch 3: SIGTERM survival — kill launch 2, relaunch with NO args and
# NO self-test; its log must show the restore of the 1 remaining tab
# (the session file holds 2 same-path Exam Strategy tabs after step 102;
# restore dedups to 1 tab per ADR-018).
# Then a handoff check. Leaves the app OPEN at the end for a manual check
# (keyboard shortcuts, go-to-page prompt, split-aware tab cycling,
# search-result snippets + current-match highlight, split view, Notes
# panel, highlight colours, note editing, click-to-jump, rotate,
# fullscreen, password dialog, rail sections, scrub, Ctrl+wheel,
# Fit page, snippet, resize).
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
  "$BIN" "$PDF1" "$PDF2" "$PDF3" > /tmp/pdfviewer-gui-v17.log 2>&1 &
APP_PID=$!
# Poll for step 38 (the app exits by itself right after it) instead of a
# fixed sleep: v6 needed ~90s for steps 0-35 on slow headless frames, v7
# adds steps 46-58, v8 adds steps 63-67, v9 adds steps 68-72, v10 adds steps 75-80, v11 adds
# steps 87-92, v12 adds steps 93-99, v13 adds steps 100-101, v14 adds
# steps 103-106 (after step 100, before the split steps), v15 adds
# step 108 (after step 106, before the split steps), v16 adds steps
# 109-111 (after step 108, before the split steps): 109 drives a
# Ctrl+wheel zoom-in/out on the ROTATED CDC tab (rotation 1) through
# the real canvas Ctrl+wheel branch with a synthetic cursor at the
# canvas centre, asserting the same document point stays under the
# cursor within 2.0 PDF points; 110 repeats it unrotated on the Exam
# Strategy tab, then asserts fit-width is the default on a freshly
# reopened tab, the zoom clamps (25% floor / 400% cap), FitPage, and
# no horizontal scrollbar in FitWidth (content vs viewport width,
# unrotated + rotated); 111 splits and Ctrl+wheel-zooms over the
# RIGHT pane, asserting the right pane anchors while the left pane
# does not move, then unsplits.
# v17 adds steps 112-114 (after step 111, before the split steps):
# 112 drives the progress bar — CDC p.1 reads ~0.0, p.50 reads ~50/96,
# last page reads ~1.0, the drawn value matches the computed fraction at
# every stop, the Exam Strategy tab shows its own fraction, and the CDC
# position survives the switch away and back; 113 asserts the status-bar
# page indicator is drawn, opens the go-to-page prompt through the same
# helper the indicator button calls, types 42 + Enter (lands p.42), then
# reopens, types 9, Esc (cancels without moving); 114 clicks the bar at
# 50% (lands p.49) and 25% (lands p.25) through the exact function the
# bar's click handler calls, asserting the page + the bar reading.
# Cap ~900s (the extra steps add frames; the poll below waits for step 38).
for _ in $(seq 1 180); do
  sleep 5
  if ! kill -0 "$APP_PID" 2>/dev/null; then break; fi
  grep -q "step38 session saved" /tmp/pdfviewer-gui-v17.log && sleep 2 && break
done
if kill -0 "$APP_PID" 2>/dev/null; then
  echo "launch 1 still running after step 38 window — killing it (session file check below will catch staleness)"
  pkill -f "target/release/pdfviewer" 2>/dev/null || true
  sleep 2
fi
echo "--- launch 1 log (v7 steps) ---"
grep -E "step4[6-9]|step5[0-8]" /tmp/pdfviewer-gui-v17.log || echo "(no v7 lines yet)"
echo "--- launch 1 log (v8 steps 63-67) ---"
grep -E "step6[3-7]" /tmp/pdfviewer-gui-v17.log || echo "(no v8 lines yet)"
echo "--- launch 1 log (v9 steps 68-72) ---"
grep -E "step(68|69|70|71|72)" /tmp/pdfviewer-gui-v17.log || echo "(no v9 lines yet)"
echo "--- launch 1 log (v10 steps 75-80) ---"
grep -E "step(75|76|77|78|79|80)" /tmp/pdfviewer-gui-v17.log || echo "(no v10 lines yet)"
echo "--- launch 1 log (v11 steps 87-92) ---"
grep -E "step(87|88|89|90|91|92)" /tmp/pdfviewer-gui-v17.log || echo "(no v11 lines yet)"
echo "--- launch 1 log (v12 steps 93-99) ---"
grep -E "step(93|94|95|96|97|98|99)" /tmp/pdfviewer-gui-v17.log || echo "(no v12 lines yet)"
echo "--- launch 1 log (v13 steps 100-101) ---"
grep -E "step(100|101)" /tmp/pdfviewer-gui-v17.log || echo "(no v13 lines yet)"
echo "--- launch 1 log (v14 steps 103-106) ---"
grep -E "step(103|104|105|106)" /tmp/pdfviewer-gui-v17.log || echo "(no v14 lines yet)"
echo "--- launch 1 log (v15 step 108) ---"
grep -E "step108" /tmp/pdfviewer-gui-v17.log || echo "(no v15 lines yet)"
echo "--- launch 1 log (v16 steps 109-111) ---"
grep -E "step(109|110|111)" /tmp/pdfviewer-gui-v17.log || echo "(no v16 lines yet)"
echo "--- launch 1 log (v17 steps 112-114) ---"
grep -E "step(112|113|114)" /tmp/pdfviewer-gui-v17.log || echo "(no v17 lines yet)"
echo "--- launch 1 log (session steps) ---"
grep -E "step3[6-8]" /tmp/pdfviewer-gui-v17.log || echo "(no session lines yet)"
echo "--- launch 1 FAIL lines ---"
grep -i "FAIL" /tmp/pdfviewer-gui-v17.log || echo "(no FAIL lines)"
echo "--- session file after launch 1 ---"
cat "$SESSION" 2>/dev/null || echo "(no session file)"

echo "== launch 2: relaunch with NO args (restore + v7 restore checks) =="
rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pdfviewer.sock"
sleep 1
PDFVIEWER_SELFTEST=1 PDFVIEWER_SELFTEST_RESTORE=1 \
  "$BIN" > /tmp/pdfviewer-gui-v17-restore.log 2>&1 &
APP_PID=$!
# Poll for step 99 (the restore run's terminal — it stops the driver)
# instead of a fixed sleep: the restore run does steps 41-45 + 60-62 +
# 73-74 + 83-86 + 102, and frames arrive slowly when the window is not
# visible (headless GNOME). Cap ~240s.
for _ in $(seq 1 48); do
  sleep 5
  grep -q "step99 skipped" /tmp/pdfviewer-gui-v17-restore.log && break
done
echo "--- launch 2 log (restore + v7 steps) ---"
grep -E "step4[1-5]|step6[0-2]|step7[3-4]|step8[3-6]|step102|step107|session" /tmp/pdfviewer-gui-v17-restore.log || echo "(no restore lines yet)"
echo "--- launch 2 FAIL lines ---"
grep -i "FAIL" /tmp/pdfviewer-gui-v17-restore.log || echo "(no FAIL lines)"
echo "--- session file after launch 2 ---"
cat "$SESSION" 2>/dev/null || echo "(no session file)"

echo "== launch 3: SIGTERM survival — kill launch 2, relaunch with NO args, NO self-test =="
pkill -f "target/release/pdfviewer" 2>/dev/null || true
sleep 2
rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pdfviewer.sock"
sleep 1
echo "session file after SIGTERM kill (expect 2 same-path Exam Strategy tabs — step 102's duplicate — which restore dedups to 1 tab per ADR-018):"
python3 -c "import json; d=json.load(open('$SESSION')); print([(t['path'].split('/')[-1], t['page']+1, t['zoom'], t.get('rotation', 0), round(t.get('scroll_frac', 0), 2)) for t in d['tabs']])" 2>/dev/null || echo "(session file unreadable)"
"$BIN" > /tmp/pdfviewer-gui-v17-sigterm.log 2>&1 &
APP_PID=$!
sleep 15
grep -E "session" /tmp/pdfviewer-gui-v17-sigterm.log || echo "(no restore line yet — check manually)"
echo "processes: $(pgrep -f 'target/release/pdfviewer' | wc -l) (expect 1)"

echo "== handoff check: relaunch PDF2 (must hand off, still 1 process) =="
"$BIN" "$PDF2" > /tmp/pdfviewer-gui-v17-handoff.log 2>&1 &
sleep 3
echo "processes: $(pgrep -f 'target/release/pdfviewer' | wc -l) (expect 1)"
pgrep -af "target/release/pdfviewer" || echo "none running"
echo "done. app left running for manual check (PID $APP_PID)"
