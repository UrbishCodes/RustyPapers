#!/bin/bash
# v31.1 GUI test on jarvish (Dell): v31 launches 1-13 inherited
# unchanged in structure; step 186 now asserts the ADR-064
# sampled dark palette (canvas #161617, chrome #1d1d1d, page
# #262626, text #b4bbc6) and step 115 the sampled inverted
# mean band. Launch 13 log: /tmp/pdfviewer-gui-v31-1.log.
# v31 GUI test on jarvish (Dell): v30 launches 1-12 inherited
# (steps 0-181), plus launch 13: the three study PDFs with
# PDFVIEWER_SELFTEST_V31=1, starting the driver at step 182.
# Steps 182-187 cover the ADR-059..063 design fix round:
#   182 fit-width fills the pane edge-to-edge, no padding box.
#   183 live find on typing (no Enter/Next), find bar at the
#       window bottom clear of scrub row + status strip,
#       Enter = first/next match, Shift+Enter = previous.
#   184 Options opens upward; All-documents live search is
#       debounced, then scans and finds.
#   185 split focus ring (no title header); expanded-find
#       collapsed strip keeps its filename.
#   186 sampled dark palette + dark-PDF endpoints (ADR-064).
#   187 bottom scrub bar geometry/label, simulated drag jumps
#       pages, split focus swap re-targets the bar.
# Launch 13 deletes session.json AND session.json.bak after
# waiting for process exit (the launch-12 pattern). The final
# relaunch restores Urbish's annotations and leaves the app
# open on the three study PDFs in dark mode.
# PDFVIEWER_SELFTEST_DELAY_MS pacing knob is honoured.
# v30 GUI test on jarvish (Dell): v29 launches 1-11 inherited
# (steps 0-173), plus launch 12: the three study PDFs with
# PDFVIEWER_SELFTEST_V30=1, starting the driver at step 174.
# Steps 174-181 cover the ADR-057 find rework explicitly:
#   174 split + Ctrl+F opens the floating bar (no panel), pane
#       widths unchanged, scope = active PDF only.
#   175 pane focus swap + scroll + zoom: bar stays, query kept,
#       search retargets to the newly active PDF.
#   176 Options -> All documents from the bar (no panel); count
#       names/reflects the active document.
#   177 swap focus: global count switches PDF; swap back:
#       switches again; query preserved, bar never dismissed.
#   178 tab switch re-scopes; All-documents off returns to
#       active-only without losing the query.
#   179 expand in split: active PDF working size left, inactive
#       88pt strip (filename + pages); strip swap exchanges.
#   180 collapse panel: prior split widths restored, bar back.
#   181 Esc closes Options first, then the bar; Match case.
# Launch 12 deletes session.json AND session.json.bak after
# waiting for process exit (the launch-11 pattern).
# PDFVIEWER_SELFTEST_DELAY_MS pacing knob is honoured.
# NOTE: written 2026-12-11 while Urbish tested on the Dell
# (PID 238734); run only on his explicit resume (it
# kills/relaunches the app). Headless verification only so far.
# v29 GUI test on jarvish (Dell): v28 GLM redesign + fix round
# (ADR-054/055/056). Launches 1-10 inherited from v28 (steps
# 0-159), plus launch 11: the three study PDFs with
# PDFVIEWER_SELFTEST_V29=1, starting the driver at step 160.
# Launch 11 deletes session.json AND session.json.bak (atomic
# load resurrects main from .bak) after waiting for process
# exit, so the steps start clean with CDC active.
# Steps 160-173 cover Urbish's three items explicitly:
#   (a) margin/centering zoom-clip (ADR-054): step 170 asserts
#       200%/400% single + split both edges + symmetric margins
#       reachable; step 171 re-asserts at 400% single + split
#       after anchored zooms (interaction).
#   (b) zoom discards reading position (ADR-055): step 171
#       mid-page-5 at 150%, zoom in/out (offset restored), 400%,
#       split, FitWidth - page + centre fraction hold.
#   (c) density/multi-column removal (ADR-056): step 165 asserts
#       single-column fixed-size thumbnails + no density key in
#       the saved session; Settings has no density control.
# Plus: single chrome, fullscreen, H/N keys, drawer both scopes,
# rail collapse, Ctrl+K + focus contract, tab reorder, Settings/
# Help, bracket keys, close-all empty state (step 173).
# The final relaunch leaves the app open on the three study PDFs
# in dark mode, single chrome, for Urbish's manual check.
# PDFVIEWER_SELFTEST_DELAY_MS pacing knob is honoured by the app.
# NOTE: written 2026-12-11 while Urbish tested on the Dell;
# run only on his explicit resume (it kills/relaunches the app).
# v25 GUI test on jarvish (Dell): per-document metadata visible
# (Tier 4 item, ADR-033). Launches 1-9 are identical to v24 (steps
# 0-154: v7-v23 features + restore run + SIGTERM check + handoff
# check + links run + reopen run + export run + bookmarks run +
# bookmarks restore run + find-vs-global run), plus launch 10: the
# three study PDFs + the metadata fixture PDF with
# PDFVIEWER_SELFTEST_METADATA=1, which starts the driver at step
# 155 (the earlier steps run in launch 1 of the same script).
# Launch 10 does NOT delete session.json — the steps assert dark mode
# is ON, and deleting the file would reset the mode to light (the
# v23 lesson); instead it flips dark_mode=true in place with python,
# preserving tabs/recent. Steps 155-159: 155 opens the info view on
# the Exam Strategy tab (Title set, no Author) through the same
# `open_doc_info` the status-bar title button calls and asserts the
# four required fields + the free extras + the button label + no
# empty rows; 156 switches to the CDC tab with the window open and
# asserts the title falls back to the file stem and the author to
# "Unknown author"; 157 switches to the fixture tab (full info dict
# from Ghostscript pdfmarks) and asserts all 10 rows with today's
# creation date; 158 closes with a real injected Esc, reopens with a
# real injected Ctrl+Shift+I, closes with Esc again; 159 reopens on
# the fixture tab, switches to CSC365 and asserts the rows followed
# the tab (its metadata title, WeasyPrint producer, 5 rows), then
# Esc closes and the driver stops. Launch 10 leaves the app OPEN on
# the four tabs in dark mode, for a manual check (click the
# status-bar title, read the info, Esc to close, Ctrl+Shift+I).
# (Tier 3 item, ADR-032). Launches 1-8 are identical to v23 (steps
# 0-144: v7-v23 features + restore run + SIGTERM check + handoff
# check + links run + reopen run + export run + bookmarks run +
# bookmarks restore run), plus launch 9: the three study PDFs with
# PDFVIEWER_SELFTEST_FINDGLOBAL=1, which starts the driver at step
# 145 (the earlier steps run in launch 1 of the same script).
# Launch 9 does NOT delete session.json — the steps assert dark mode
# is ON, and deleting the file would reset the mode to light (the
# v23 lesson); instead it flips dark_mode=true in place with python,
# preserving tabs/recent. Steps 145-154: per-doc find asserts the
# "Find in this document" heading + "Match 1 of 96 in this
# document" counter + the per-doc teal current-match style; 147
# toggles Global through the toggle's own function and asserts the
# "compiler" query carried across and the scan started; 148-149
# assert the global heading + "Match 1 of 172 across 3 documents"
# counter + "Global: Match 1 of 172 across 3 documents" status-bar
# text + the results-panel heading + the global orange style; 150
# asserts "Match 3 of 172 across 3 documents", then types
# "lexical" and toggles OFF, asserting the per-doc search
# recomputed (committed "lexical", matches > 0, current 0) and
# recording the CDC count; 151 asserts the per-doc heading +
# counter for that count, then toggles ON and asserts the query
# carried back and the scan restarted; 152 waits for the scan and
# asserts the global CDC count equals the per-doc count for the
# same query; 153 asserts the global counter for "lexical", then
# toggles OFF and asserts the per-doc state held (no recompute for
# the same query); 154 asserts the per-doc heading + counter again
# and stops the driver. Launch 9 leaves the app OPEN on the three
# study PDFs in dark mode, per-doc find on "lexical", for a manual
# check (toggle Global, watch the heading + current-match colour
# change, step and watch the counter).
# v23 GUI test on jarvish (Dell): labeled/range bookmarks (Tier 3
# item, ADR-031). Launches 1-6 are identical to v22 (steps 0-137 +
# restore run + SIGTERM check + handoff check + links run + reopen
# run + export run), plus launch 7: the three study PDFs with
# PDFVIEWER_SELFTEST_BOOKMARKS=1, which starts the driver at step
# 138 (the earlier steps run in launch 1 of the same script), and
# launch 8: the same three PDFs with
# PDFVIEWER_SELFTEST_BOOKMARKS_RESTORE=1, which starts at step 143.
# Before launch 7 the script backs up bookmarks.json and writes a
# fresh one holding a single OLD-FORMAT entry (CDC p.5, no `label`,
# no `end` key) — the key is the canonical path of PDF1, as the
# store derives it — so step 138 proves an old file still loads,
# and the run is hermetic: the steps create their own bookmarks and
# delete them again in step 144, and the script restores the backup
# afterwards and relaunches plain so the in-memory store matches the
# restored file.
# 138 asserts the old-format entry loaded (label migrated to
# "Page 5", no range, display "Page 5 — p. 5") and its row jump
# lands on p.5; 139 injects the real Ctrl+D on CDC p.1 and asserts
# the auto-label is the page's first text line ("Introduction to
# compiler", captured from the same derivation the handler uses —
# never a literal — and asserted non-vacuous); 140 renames it to
# "exam material" through the inline edit's commit function and
# asserts the label is on disk; 141 goes to p.3 and extends it to a
# range through the "End here" button's function, asserting display
# "exam material — p. 1–3", a jump to the start page, and that an
# end at-or-before the start is refused with the range intact; 142
# reloads a FRESH store from disk, asserts the renamed range AND the
# migrated old-format entry are there, then exits (the step-38
# pattern) so launch 8 can prove it across a real relaunch. 143
# asserts the relaunch restored both entries; 144 deletes both
# through the × button's function, asserts the store and the file
# are clean for this document, and stops the driver. Launch 8 leaves
# the app OPEN on the three study PDFs for a manual check (Ctrl+D a
# page, rename it with ✎, extend it with ⇥ to the current page, click
# it to jump) — the final relaunch below replaces it with a plain
# instance holding the restored bookmarks.json.
# 127 closes the middle tab and Ctrl+Shift+T reopens it at its original
# index with page 5 / Fixed 150% / rotation 1 / scroll fraction / find
# "compiler" (current 0) / a yellow highlight (sidecar survival,
# ADR-017) intact; 128 closes two tabs and reopens twice, asserting
# LIFO order (the last-closed tab comes back first, with its page and
# selection) and the tab order restored; 129 closes the last tab and
# reopens from the empty state (Ctrl+Shift+T, then the button's own
# function directly); 130 proves an empty stack is a no-op (button
# greyed, Ctrl+Shift+T opens nothing, no panic) and rebuilds the three
# study tabs from recents; 131 proves a protected document re-prompts
# on reopen (no silent open, no stored password — wrong password
# re-prompts, right password restores p.5); 132 proves a deleted file
# fails gracefully ("no longer exists", no blank tab, no panic);
# 133 proves reopening a document that is already open makes a
# DUPLICATE (fresh id, same page/zoom/rotation); 134 proves reopening
# while split restores into the focused pane (split survives, other
# pane untouched), then unsplits and stops the driver. Launch 5 leaves
# the app OPEN on the three study PDFs for a manual check (close a tab,
# Ctrl+Shift+T to bring it back) — launch 6 replaces it at the end.
# 119 inventories the fixture's links (2/0/1) + outline (2 entries) and
# proves hovering the p.1 internal link finds it (the hand cursor is
# gated on that lookup); 120 clicks the internal link through the real
# lookup + activation path and asserts the landing (p.3, dest-top
# offset) + back len 1; 121 activates the external link and asserts the
# URL handed to the opener is exactly https://example.com, the page
# does not move and the back stack does not grow (headless never opens
# a real browser); 122 injects Alt+Left and asserts the return to
# p.1 offset ~0 with Back disabled + Forward enabled; 123 injects
# Alt+Right (forward to the p.3 landing) then calls go_back() directly
# (the status-bar Back button's function) and asserts p.1 top; 124
# proves a per-doc search jump is reversible (search "three" to p.3,
# Alt+Left back to the p.1 post-search offset); 125 proves a thumbnail
# jump is reversible the same way; 126 proves an outline jump is
# reversible, then stops the driver. Launch 4 leaves the app OPEN on
# the links PDF p.1 for a manual check (hover a link for the hand
# cursor, click through, Alt+Left / status-bar Back to return).
# Launch 1: THREE PDFs + self-test (steps 0-35 as v6, then 46-58 as v7,
# 115 toggles dark mode ON through the same set_dark_mode the status-bar button calls,
# asserting the render + thumbnail caches clear in the same frame and the epoch bumps,
# then that the mode + dark visuals + every tab are dark, then waits for the dark
# texture to land through the worker, then proves the pixels from the rendered buffer
# (light mean > 180 -> dark mean < 100, gap > 80, a saturated pixel keeps its hue
# within 5 deg) and that search matches + emphasis + a drag-path selection still exist
# in dark mode; 116 toggles dark mode OFF through the REAL keyboard dispatch
# (injected Ctrl+Shift+D) and asserts the mode + visuals go light, the light texture
# re-lands, and the step-2 bookmark on CDC p.1 is still there (the Ctrl+D read must
# exclude Shift); 117 toggles dark ON again so step 38 saves dark_mode=true, and the
# restore run (step 41) proves the mode survives a restart (app flag + dark visuals +
# every tab dark).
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
# expansion, rail_width 260) and the v18 dark_mode=true.
# Step 38 then EXITS the process itself (see v6 header: idling lets live
# input on the Dell screen overwrite the driven state).
# Launch 2: relaunch with NO args + PDFVIEWER_SELFTEST_RESTORE=1 (steps
# 41-45: verify the restored tabs — CDC restores with rotation 1 AND the
# step-68 highlight with its note — AND that the restore is single-pane
# (split is never persisted) — step 41 now also checks the restored
# per-tab state against the session file (scroll offset from scroll_frac,
# rail tab, find cursor, selection, section states, outline expansion),
# the restored rail width, the step-2 bookmark, AND the v18 dark mode
# (app flag + dark visuals + every tab dark); close them, verify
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
# restore preserves both duplicates per GLM M9). The session file holds
# dark_mode=true, so launch 3 also restores in dark mode.
# Then a handoff check. Leaves the app OPEN at the end for a manual check
# (keyboard shortcuts, go-to-page prompt, split-aware tab cycling,
# search-result snippets + current-match highlight, split view, Notes
# panel, highlight colours, note editing, click-to-jump, rotate,
# fullscreen, password dialog, rail sections, scrub, Ctrl+wheel,
# Fit page, snippet, resize, dark-mode toggle in the status bar).
set -u
BIN="$HOME/Projects/pdf-viewer/target/release/pdfviewer"
PDF1="/home/urbish/Documents/Study/6th-sem/CDC/CDC-complete notes.pdf"
PDF2="/home/urbish/Documents/Study/6th-sem/CDC/Compiler Design – Exam Strategy & Predictions.pdf"
PDF3="/home/urbish/Documents/Study/6th-sem/CDC/CSC365_Study_Book.pdf"
PROTECTED="/tmp/pdfviewer-protected-test.pdf"
LINKS="/tmp/pdfviewer-links-test.pdf"
META="/tmp/pdfviewer-metadata-test.pdf"
SESSION="$HOME/.local/share/pdfviewer/session.json"
BM="$HOME/.local/share/pdfviewer/bookmarks.json"
BM_BAK="$HOME/.local/share/pdfviewer/bookmarks.json.v24bak"
ANN="$HOME/.local/share/pdfviewer/annotations"
ANN_BAK="$HOME/.local/share/pdfviewer/annotations.v30bak"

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

# Links fixture PDF (3 pages: p.1 internal link -> p.3 + external link
# -> https://example.com, p.3 back link -> p.1; 2 outline entries).
# The study PDFs have no links at all (checked 2026-12-10), so the
# fixture is the only way to test real link behaviour — never fake it.
if [ ! -f "$LINKS" ]; then
  echo "creating links test PDF at $LINKS"
  python3 "$HOME/Projects/pdf-viewer/scripts/make-links-test-pdf.py" "$LINKS" \
    || { echo "failed to create $LINKS"; exit 1; }
fi
echo "links test PDF: $LINKS ($(stat -c%s "$LINKS") bytes)"

# Metadata fixture PDF (2 pages, full info dict: Title, Author,
# Subject, Keywords, Creator — set with Ghostscript pdfmarks;
# Producer + CreationDate/ModDate are set by Ghostscript itself).
# The study PDFs carry no Author at all (checked 2026-12-10), so
# the fixture is the only way to test a real author + subject +
# keywords — never fake it. v26 recreates it FRESH every run: step 157
# asserts its CreationDate is today, and the v26 full run's only FAIL
# was the stale Dec-10 fixture (the app read the real date correctly;
# the fixture was a day old). Deleting first keeps "today" true.
rm -f "$META"
echo "creating metadata test PDF at $META"
  cat > /tmp/pdfviewer-metadata-test.ps <<'PSEOF'
%!PS
[ /Title (Metadata Test Document)
  /Author (Test Author)
  /Subject (A test subject for the document info view)
  /Keywords (test, metadata, pdfviewer)
  /Creator (pdfviewer self-test)
  /DOCINFO pdfmark
/Times-Roman findfont 24 scalefont setfont
72 700 moveto (Metadata test page one) show
showpage
72 700 moveto (Metadata test page two) show
showpage
PSEOF
  gs -sDEVICE=pdfwrite -dCompatibilityLevel=1.4 -dBATCH -dNOPAUSE \
    -sOutputFile="$META" /tmp/pdfviewer-metadata-test.ps >/tmp/pdfviewer-gs-meta.log 2>&1 \
    || { echo "gs failed to create $META"; cat /tmp/pdfviewer-gs-meta.log; exit 1; }
echo "metadata test PDF: $META ($(stat -c%s "$META") bytes)"
pdfinfo "$META" | head -8

PID=$(pgrep -f "gnome-shell --mode=user" | head -n 1)
if [ -z "$PID" ]; then echo "no gnome-shell found"; exit 1; fi
export $(tr '\0' '\n' < /proc/$PID/environ | grep -E "^(DISPLAY|WAYLAND_DISPLAY|XAUTHORITY|XDG_RUNTIME_DIR|DBUS_SESSION_BUS_ADDRESS)=" | xargs)
export WAYLAND_DISPLAY="${WAYLAND_DISPLAY:-wayland-0}"
export DISPLAY="${DISPLAY:-:0}"
echo "session: WAYLAND_DISPLAY=$WAYLAND_DISPLAY DISPLAY=$DISPLAY"

pkill -f "target/release/pdfviewer" 2>/dev/null || true
# Wait for exit before touching session.json: the app saves on exit
# (F5), and deleting the file mid-exit lets that save resurrect it
# with stale recents/dark-mode for the next launch.
for _ in $(seq 1 20); do pgrep -f "target/release/pdfviewer" >/dev/null || break; sleep 0.5; done
rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pdfviewer.sock"
rm -f "$SESSION" "$SESSION.bak"  # .bak too: atomic-load resurrects main from it
# Annotations isolation (ADR-058): steps 68-73/127/135 assume a
# clean sidecar and delete highlights — a leftover test highlight
# (or Urbish's own) breaks the counts and risks his data. Back
# the whole annotations dir up (recovering an interrupted run's
# backup first) and restore it before the final relaunch.
if [ -d "$ANN_BAK" ]; then
  echo "annotations backup from an interrupted run found — restoring it first"
  rm -rf "$ANN"
  mv "$ANN_BAK" "$ANN"
fi
if [ -d "$ANN" ]; then
  mv "$ANN" "$ANN_BAK"
  echo "annotations backed up to $ANN_BAK"
fi
mkdir -p "$ANN"
sleep 1

echo "== launch 1: three PDFs + self-test (query=compiler) =="
PDFVIEWER_SELFTEST=1 PDFVIEWER_SELFTEST_QUERY="compiler" \
  PDFVIEWER_SELFTEST_PROTECTED_PDF="$PROTECTED" \
  PDFVIEWER_SELFTEST_PROTECTED_PASSWORD=test123 \
  "$BIN" "$PDF1" "$PDF2" "$PDF3" > /tmp/pdfviewer-gui-v24.log 2>&1 &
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
# v18 adds steps 115-117 (after step 114, before the split steps):
# 115 toggles dark mode on and proves the inversion + overlays from the
# rendered buffer; 116 toggles it off through the real Ctrl+Shift+D
# dispatch and pins the bookmark guard; 117 toggles it on again so step
# 38 saves dark_mode=true and step 41 proves it persists across the
# restart.
# v19 adds step 118 (after step 117, before the split steps): copy as
# citation — see the header. Step 117 routes to 118, step 118 routes
# to the split steps (75).
# Cap ~900s (the extra steps add frames; the poll below waits for step 38).
for _ in $(seq 1 180); do
  sleep 5
  if ! kill -0 "$APP_PID" 2>/dev/null; then break; fi
  grep -q "step38 session saved" /tmp/pdfviewer-gui-v24.log && sleep 2 && break
done
if kill -0 "$APP_PID" 2>/dev/null; then
  echo "launch 1 still running after step 38 window — killing it (session file check below will catch staleness)"
  pkill -f "target/release/pdfviewer" 2>/dev/null || true
  sleep 2
fi
echo "--- launch 1 log (v7 steps) ---"
grep -E "step4[6-9]|step5[0-8]" /tmp/pdfviewer-gui-v24.log || echo "(no v7 lines yet)"
echo "--- launch 1 log (v8 steps 63-67) ---"
grep -E "step6[3-7]" /tmp/pdfviewer-gui-v24.log || echo "(no v8 lines yet)"
echo "--- launch 1 log (v9 steps 68-72) ---"
grep -E "step(68|69|70|71|72)" /tmp/pdfviewer-gui-v24.log || echo "(no v9 lines yet)"
echo "--- launch 1 log (v10 steps 75-80) ---"
grep -E "step(75|76|77|78|79|80)" /tmp/pdfviewer-gui-v24.log || echo "(no v10 lines yet)"
echo "--- launch 1 log (v11 steps 87-92) ---"
grep -E "step(87|88|89|90|91|92)" /tmp/pdfviewer-gui-v24.log || echo "(no v11 lines yet)"
echo "--- launch 1 log (v12 steps 93-99) ---"
grep -E "step(93|94|95|96|97|98|99)" /tmp/pdfviewer-gui-v24.log || echo "(no v12 lines yet)"
echo "--- launch 1 log (v13 steps 100-101) ---"
grep -E "step(100|101)" /tmp/pdfviewer-gui-v24.log || echo "(no v13 lines yet)"
echo "--- launch 1 log (v14 steps 103-106) ---"
grep -E "step(103|104|105|106)" /tmp/pdfviewer-gui-v24.log || echo "(no v14 lines yet)"
echo "--- launch 1 log (v15 step 108) ---"
grep -E "step108" /tmp/pdfviewer-gui-v24.log || echo "(no v15 lines yet)"
echo "--- launch 1 log (v16 steps 109-111) ---"
grep -E "step(109|110|111)" /tmp/pdfviewer-gui-v24.log || echo "(no v16 lines yet)"
echo "--- launch 1 log (v17 steps 112-114) ---"
grep -E "step(112|113|114)" /tmp/pdfviewer-gui-v24.log || echo "(no v17 lines yet)"
echo "--- launch 1 log (v18 steps 115-117) ---"
grep -E "step(115|116|117)" /tmp/pdfviewer-gui-v24.log || echo "(no v18 lines yet)"
echo "--- launch 1 log (v19 step 118) ---"
grep -E "step118" /tmp/pdfviewer-gui-v24.log || echo "(no v19 lines yet)"
echo "--- launch 1 log (session steps) ---"
grep -E "step3[6-8]" /tmp/pdfviewer-gui-v24.log || echo "(no session lines yet)"
echo "--- launch 1 FAIL lines ---"
grep "FAIL:" /tmp/pdfviewer-gui-v24.log || echo "(no FAIL lines)"
echo "--- session file after launch 1 ---"
cat "$SESSION" 2>/dev/null || echo "(no session file)"

echo "== launch 2: relaunch with NO args (restore + v7 restore checks) =="
rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pdfviewer.sock"
sleep 1
PDFVIEWER_SELFTEST=1 PDFVIEWER_SELFTEST_RESTORE=1 \
  "$BIN" > /tmp/pdfviewer-gui-v24-restore.log 2>&1 &
APP_PID=$!
# Poll for step 99 (the restore run's terminal — it stops the driver)
# instead of a fixed sleep: the restore run does steps 41-45 + 60-62 +
# 73-74 + 83-86 + 102, and frames arrive slowly when the window is not
# visible (headless GNOME). Cap ~240s.
for _ in $(seq 1 48); do
  sleep 5
  grep -q "step99 skipped" /tmp/pdfviewer-gui-v24-restore.log && break
done
echo "--- launch 2 log (restore + v7 steps) ---"
grep -E "step4[1-5]|step6[0-2]|step7[3-4]|step8[3-6]|step102|step107|session" /tmp/pdfviewer-gui-v24-restore.log || echo "(no restore lines yet)"
echo "--- launch 2 log (v18 dark-mode restore) ---"
grep -E "step41 dark_mode|step38 v18" /tmp/pdfviewer-gui-v24-restore.log /tmp/pdfviewer-gui-v24.log || echo "(no v18 restore lines yet)"
echo "--- launch 2 FAIL lines ---"
grep "FAIL:" /tmp/pdfviewer-gui-v24-restore.log || echo "(no FAIL lines)"
echo "--- session file after launch 2 ---"
cat "$SESSION" 2>/dev/null || echo "(no session file)"

echo "== launch 3: SIGTERM survival — kill launch 2, relaunch with NO args, NO self-test =="
pkill -f "target/release/pdfviewer" 2>/dev/null || true
# Wait for exit before touching session.json: the app saves on exit
# (F5), and deleting the file mid-exit lets that save resurrect it
# with stale recents/dark-mode for the next launch.
for _ in $(seq 1 20); do pgrep -f "target/release/pdfviewer" >/dev/null || break; sleep 0.5; done
rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pdfviewer.sock"
sleep 1
echo "session file after SIGTERM kill (expect 2 same-path Exam Strategy tabs — step 102's duplicate — which restore preserves as 2 tabs per GLM M9; and dark_mode=true from step 117):"
python3 -c "import json; d=json.load(open('$SESSION')); print('dark_mode=', d.get('dark_mode')); print([(t['path'].split('/')[-1], t['page']+1, t['zoom'], t.get('rotation', 0), round(t.get('scroll_frac', 0), 2)) for t in d['tabs']])" 2>/dev/null || echo "(session file unreadable)"
"$BIN" > /tmp/pdfviewer-gui-v24-sigterm.log 2>&1 &
APP_PID=$!
sleep 15
grep -E "session" /tmp/pdfviewer-gui-v24-sigterm.log || echo "(no restore line yet — check manually)"
echo "processes: $(pgrep -f 'target/release/pdfviewer' | wc -l) (expect 1)"

echo "== handoff check: relaunch PDF2 (must hand off, still 1 process) =="
"$BIN" "$PDF2" > /tmp/pdfviewer-gui-v24-handoff.log 2>&1 &
sleep 3
echo "processes: $(pgrep -f 'target/release/pdfviewer' | wc -l) (expect 1)"
pgrep -af "target/release/pdfviewer" || echo "none running"

echo "== launch 4: links fixture PDF + links self-test (steps 119-126) =="
# Fresh instance: the running app would hand the links PDF off to
# itself and never read PDFVIEWER_SELFTEST_LINKS, and the steps assume
# the fixture is the single tab — so kill it, drop the session file,
# and launch with the fixture as the only arg.
pkill -f "target/release/pdfviewer" 2>/dev/null || true
# Wait for exit before touching session.json: the app saves on exit
# (F5), and deleting the file mid-exit lets that save resurrect it
# with stale recents/dark-mode for the next launch.
for _ in $(seq 1 20); do pgrep -f "target/release/pdfviewer" >/dev/null || break; sleep 0.5; done
rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pdfviewer.sock"
rm -f "$SESSION" "$SESSION.bak"  # .bak too: atomic-load resurrects main from it
sleep 1
PDFVIEWER_SELFTEST=1 PDFVIEWER_SELFTEST_LINKS=1 \
  "$BIN" "$LINKS" > /tmp/pdfviewer-gui-v24-links.log 2>&1 &
APP_PID=$!
# Poll for step 126 (the links run's terminal — it stops the driver
# and leaves the app open on the links PDF p.1) instead of a fixed
# sleep: steps 120/124/125/126 each wait 30 frames for the scroll to
# settle, and frames arrive slowly when the window is not visible
# (headless GNOME). Cap ~240s.
for _ in $(seq 1 48); do
  sleep 5
  grep -q "step126 links done" /tmp/pdfviewer-gui-v24-links.log && break
done
echo "--- launch 4 log (links steps 119-126) ---"
grep -E "step12[0-6]" /tmp/pdfviewer-gui-v24-links.log || echo "(no links lines yet)"
echo "--- launch 4 log (step 119 inventory) ---"
grep -E "step119" /tmp/pdfviewer-gui-v24-links.log || echo "(no step119 lines yet)"
echo "--- launch 4 FAIL lines ---"
grep "FAIL:" /tmp/pdfviewer-gui-v24-links.log || echo "(no FAIL lines)"
echo "processes: $(pgrep -f 'target/release/pdfviewer' | wc -l) (expect 1)"
pgrep -af "target/release/pdfviewer" || echo "none running"

echo "== launch 5: three study PDFs + reopen self-test (steps 127-134) =="
# Fresh instance: the running app would hand the study PDFs off to
# itself and never read PDFVIEWER_SELFTEST_REOPEN, and the steps assume
# exactly the three study tabs — so kill it, drop the session file,
# and launch with the three PDFs as args.
pkill -f "target/release/pdfviewer" 2>/dev/null || true
# Wait for exit before touching session.json: the app saves on exit
# (F5), and deleting the file mid-exit lets that save resurrect it
# with stale recents/dark-mode for the next launch.
for _ in $(seq 1 20); do pgrep -f "target/release/pdfviewer" >/dev/null || break; sleep 0.5; done
rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pdfviewer.sock"
rm -f "$SESSION" "$SESSION.bak"  # .bak too: atomic-load resurrects main from it
sleep 1
PDFVIEWER_SELFTEST=1 PDFVIEWER_SELFTEST_REOPEN=1 PDFVIEWER_SELFTEST_QUERY="compiler" \
  PDFVIEWER_SELFTEST_PROTECTED_PDF="$PROTECTED" \
  PDFVIEWER_SELFTEST_PROTECTED_PASSWORD=test123 \
  "$BIN" "$PDF1" "$PDF2" "$PDF3" > /tmp/pdfviewer-gui-v24-reopen.log 2>&1 &
APP_PID=$!
# Poll for step 134 (the reopen run's terminal — it stops the driver
# and leaves the app open on the three study PDFs) instead of a fixed
# sleep: steps 127/128/131/132 each wait for scrolls to settle, and
# frames arrive slowly when the window is not visible (headless
# GNOME). Cap ~300s.
for _ in $(seq 1 60); do
  sleep 5
  grep -q "step134 reopen done" /tmp/pdfviewer-gui-v24-reopen.log && break
done
echo "--- launch 5 log (reopen steps 127-134) ---"
grep -E "step12[7-9]|step13[0-4]" /tmp/pdfviewer-gui-v24-reopen.log || echo "(no reopen lines yet)"
echo "--- launch 5 FAIL lines ---"
grep "FAIL:" /tmp/pdfviewer-gui-v24-reopen.log || echo "(no FAIL lines)"
echo "processes: $(pgrep -f 'target/release/pdfviewer' | wc -l) (expect 1)"
pgrep -af "target/release/pdfviewer" || echo "none running"

echo "== launch 6: three study PDFs + export self-test (steps 135-137) =="
# Fresh instance: the running app would hand the study PDFs off to
# itself and never read PDFVIEWER_SELFTEST_EXPORT, and the steps assume
# exactly the three study tabs — so kill it, drop the session file,
# and launch with the three PDFs as args.
pkill -f "target/release/pdfviewer" 2>/dev/null || true
# Wait for exit before touching session.json: the app saves on exit
# (F5), and deleting the file mid-exit lets that save resurrect it
# with stale recents/dark-mode for the next launch.
for _ in $(seq 1 20); do pgrep -f "target/release/pdfviewer" >/dev/null || break; sleep 0.5; done
rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pdfviewer.sock"
rm -f "$SESSION" "$SESSION.bak"  # .bak too: atomic-load resurrects main from it
sleep 1
PDFVIEWER_SELFTEST=1 PDFVIEWER_SELFTEST_EXPORT=1 PDFVIEWER_SELFTEST_QUERY="compiler" \
  "$BIN" "$PDF1" "$PDF2" "$PDF3" > /tmp/pdfviewer-gui-v24-export.log 2>&1 &
APP_PID=$!
# Poll for step 137 (the export run's terminal — it stops the driver
# and leaves the app open on the three study PDFs) instead of a fixed
# sleep: step 135 waits up to 60 frames for the jump to settle, and
# frames arrive slowly when the window is not visible (headless
# GNOME). Cap ~240s.
for _ in $(seq 1 48); do
  sleep 5
  grep -q "step137 export done" /tmp/pdfviewer-gui-v24-export.log && break
done
echo "--- launch 6 log (export steps 135-137) ---"
grep -E "step13[5-7]" /tmp/pdfviewer-gui-v24-export.log || echo "(no export lines yet)"
echo "--- launch 6 FAIL lines ---"
grep "FAIL:" /tmp/pdfviewer-gui-v24-export.log || echo "(no FAIL lines)"

echo "== launch 7: three study PDFs + bookmarks self-test (steps 138-142) =="
# Fresh instance: the running app would hand the study PDFs off to
# itself and never read PDFVIEWER_SELFTEST_BOOKMARKS, and the steps
# assume exactly the three study tabs — so kill it, drop the session
# file, and launch with the three PDFs as args. Back up bookmarks.json
# first (it holds only test artifacts today, but a real bookmark must
# never be the price of a test run) and write the old-format fixture:
# one CDC entry, page 5 (0-based 4), with NEITHER new field — no
# `label`, no `end` — keyed by the canonical path, as the store
# derives it.
pkill -f "target/release/pdfviewer" 2>/dev/null || true
# Wait for exit before touching session.json: the app saves on exit
# (F5), and deleting the file mid-exit lets that save resurrect it
# with stale recents/dark-mode for the next launch.
for _ in $(seq 1 20); do pgrep -f "target/release/pdfviewer" >/dev/null || break; sleep 0.5; done
rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pdfviewer.sock"
rm -f "$SESSION" "$SESSION.bak"  # .bak too: atomic-load resurrects main from it
sleep 1
if [ -f "$BM" ]; then cp "$BM" "$BM_BAK"; echo "bookmarks.json backed up to $BM_BAK"; fi
python3 - "$PDF1" "$BM" <<'PYEOF'
import json, os, sys
pdf, bm = sys.argv[1], sys.argv[2]
key = os.path.realpath(pdf)
with open(bm, "w") as f:
    json.dump({key: [{"page": 4}]}, f, indent=2)
print("old-format fixture written:", key, "page 5, no label/end")
PYEOF
cat "$BM"
PDFVIEWER_SELFTEST=1 PDFVIEWER_SELFTEST_BOOKMARKS=1 \
  "$BIN" "$PDF1" "$PDF2" "$PDF3" > /tmp/pdfviewer-gui-v24-bookmarks.log 2>&1 &
APP_PID=$!
# Poll for step 142 (the bookmarks run's terminal — it exits the
# process itself after the fresh-load check, the step-38 pattern)
# instead of a fixed sleep. Cap ~240s.
for _ in $(seq 1 48); do
  sleep 5
  if ! kill -0 "$APP_PID" 2>/dev/null; then break; fi
  grep -q "step142 bookmarks saved" /tmp/pdfviewer-gui-v24-bookmarks.log && sleep 2 && break
done
if kill -0 "$APP_PID" 2>/dev/null; then
  echo "launch 7 still running after step 142 window — killing it (the restore run below will catch staleness)"
  pkill -f "target/release/pdfviewer" 2>/dev/null || true
  sleep 2
fi
echo "--- launch 7 log (bookmarks steps 138-142) ---"
grep -E "step13[8-9]|step14[0-2]" /tmp/pdfviewer-gui-v24-bookmarks.log || echo "(no bookmarks lines yet)"
echo "--- launch 7 FAIL lines ---"
grep "FAIL:" /tmp/pdfviewer-gui-v24-bookmarks.log || echo "(no FAIL lines)"
echo "--- bookmarks.json after launch 7 (expect the renamed range + the migrated old entry) ---"
cat "$BM" 2>/dev/null || echo "(no bookmarks file)"

echo "== launch 8: three study PDFs + bookmarks restore run (steps 143-144) =="
# Step 142 exited by itself, but be safe: kill, drop the socket, and
# launch with the three PDFs as args. The session file is absent
# (launch 7 never saved one), so the args open the tabs.
pkill -f "target/release/pdfviewer" 2>/dev/null || true
# Wait for exit before touching session.json: the app saves on exit
# (F5), and deleting the file mid-exit lets that save resurrect it
# with stale recents/dark-mode for the next launch.
for _ in $(seq 1 20); do pgrep -f "target/release/pdfviewer" >/dev/null || break; sleep 0.5; done
rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pdfviewer.sock"
sleep 1
PDFVIEWER_SELFTEST=1 PDFVIEWER_SELFTEST_BOOKMARKS_RESTORE=1 \
  "$BIN" "$PDF1" "$PDF2" "$PDF3" > /tmp/pdfviewer-gui-v24-bookmarks-restore.log 2>&1 &
APP_PID=$!
# Poll for step 144 (the restore run's terminal — it stops the driver
# and leaves the app open on the three study PDFs). Cap ~240s.
for _ in $(seq 1 48); do
  sleep 5
  grep -q "step144 bookmarks done" /tmp/pdfviewer-gui-v24-bookmarks-restore.log && break
done
echo "--- launch 8 log (bookmarks steps 143-144) ---"
grep -E "step14[3-4]" /tmp/pdfviewer-gui-v24-bookmarks-restore.log || echo "(no restore lines yet)"
echo "--- launch 8 FAIL lines ---"
grep "FAIL:" /tmp/pdfviewer-gui-v24-bookmarks-restore.log || echo "(no FAIL lines)"
echo "--- bookmarks.json after launch 8 (expect no CDC entry — step 144 deleted both) ---"
cat "$BM" 2>/dev/null || echo "(no bookmarks file)"
echo "processes: $(pgrep -f 'target/release/pdfviewer' | wc -l) (expect 1)"
pgrep -af "target/release/pdfviewer" || echo "none running"

echo "== restore the backed-up bookmarks.json + plain relaunch =="
# Step 144 left the store empty for CDC in memory; the file on disk
# must go back to what the run found, and the app must reload it —
# otherwise the next bookmark the user adds would save the empty
# in-memory map over the restored file. So restore the backup, kill,
# and relaunch plain (no self-test): the fresh process loads the
# restored file at startup.
if [ -f "$BM_BAK" ]; then
  cp "$BM_BAK" "$BM"
  echo "bookmarks.json restored from backup:"
  cat "$BM"
  rm -f "$BM_BAK"
else
  rm -f "$BM"
  echo "(no backup existed — bookmarks.json removed, as found)"
fi
pkill -f "target/release/pdfviewer" 2>/dev/null || true
# Wait for exit before touching session.json: the app saves on exit
# (F5), and deleting the file mid-exit lets that save resurrect it
# with stale recents/dark-mode for the next launch.
for _ in $(seq 1 20); do pgrep -f "target/release/pdfviewer" >/dev/null || break; sleep 0.5; done
rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pdfviewer.sock"
sleep 1
"$BIN" "$PDF1" "$PDF2" "$PDF3" > /tmp/pdfviewer-gui-v24-final.log 2>&1 &
APP_PID=$!
sleep 10
echo "processes: $(pgrep -f 'target/release/pdfviewer' | wc -l) (expect 1)"
pgrep -af "target/release/pdfviewer" || echo "none running"
echo "== launch 9: three study PDFs + find-vs-global self-test (steps 145-154) =="
# Fresh instance: the running app would hand the study PDFs off to
# itself and never read PDFVIEWER_SELFTEST_FINDGLOBAL, and the steps
# assume exactly the three study tabs — so kill it, drop the socket,
# and launch with the three PDFs as args. Do NOT delete session.json:
# the steps assert dark mode is ON, and deleting the file resets the
# mode to light (the v23 lesson). Instead flip dark_mode=true in
# place, preserving tabs and recent; if the file is missing or
# corrupt, write a minimal one with dark_mode=true (launching with
# args ignores the tabs, and the mode loads from the file either way).
pkill -f "target/release/pdfviewer" 2>/dev/null || true
# Wait for exit before touching session.json: the app saves on exit
# (F5), and deleting the file mid-exit lets that save resurrect it
# with stale recents/dark-mode for the next launch.
for _ in $(seq 1 20); do pgrep -f "target/release/pdfviewer" >/dev/null || break; sleep 0.5; done
rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pdfviewer.sock"
sleep 1
python3 - "$SESSION" <<'PYEOF'
import json, sys
path = sys.argv[1]
try:
    with open(path) as f:
        d = json.load(f)
except (FileNotFoundError, json.JSONDecodeError):
    d = {"tabs": [], "active": 0, "recent": []}
d["dark_mode"] = True
with open(path, "w") as f:
    json.dump(d, f, indent=2)
print("session.json dark_mode forced true (tabs/recent preserved)")
PYEOF
PDFVIEWER_SELFTEST=1 PDFVIEWER_SELFTEST_FINDGLOBAL=1 PDFVIEWER_SELFTEST_QUERY="compiler" \
  "$BIN" "$PDF1" "$PDF2" "$PDF3" > /tmp/pdfviewer-gui-v24-findglobal.log 2>&1 &
APP_PID=$!
# Poll for step 154 (the find-global run's terminal — it stops the
# driver and leaves the app open on the three study PDFs) instead of
# a fixed sleep: steps 148/152 each wait for a full global scan
# (172 results / the "lexical" set), and frames arrive slowly when
# the window is not visible (headless GNOME). Cap ~240s.
for _ in $(seq 1 48); do
  sleep 5
  grep -q "step154 find-global done" /tmp/pdfviewer-gui-v24-findglobal.log && break
done
echo "--- launch 9 log (find-global steps 145-154) ---"
grep -E "step14[5-9]|step15[0-4]" /tmp/pdfviewer-gui-v24-findglobal.log || echo "(no find-global lines yet)"
echo "--- launch 9 FAIL lines ---"
grep "FAIL:" /tmp/pdfviewer-gui-v24-findglobal.log || echo "(no FAIL lines)"
echo "processes: $(pgrep -f 'target/release/pdfviewer' | wc -l) (expect 1)"
pgrep -af "target/release/pdfviewer" || echo "none running"


echo "== launch 10: three study PDFs + metadata fixture + metadata self-test (steps 155-159) =="
# Fresh instance: the running app would hand the study PDFs off to
# itself and never read PDFVIEWER_SELFTEST_METADATA, and the steps assume
# exactly the three study tabs + the fixture tab — so kill it, drop the
# socket, and launch with the four PDFs as args. Do NOT delete
# session.json: the steps assert dark mode is ON, and deleting the file
# resets the mode to light (the v23 lesson). Instead flip dark_mode=true
# in place, preserving tabs and recent; if the file is missing or
# corrupt, write a minimal one with dark_mode=true (launching with
# args ignores the tabs, and the mode loads from the file either way).
pkill -f "target/release/pdfviewer" 2>/dev/null || true
# Wait for exit before touching session.json: the app saves on exit
# (F5), and deleting the file mid-exit lets that save resurrect it
# with stale recents/dark-mode for the next launch.
for _ in $(seq 1 20); do pgrep -f "target/release/pdfviewer" >/dev/null || break; sleep 0.5; done
rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pdfviewer.sock"
sleep 1
python3 - "$SESSION" <<'PYEOF'
import json, sys
path = sys.argv[1]
try:
    with open(path) as f:
        d = json.load(f)
except (FileNotFoundError, json.JSONDecodeError):
    d = {"tabs": [], "active": 0, "recent": []}
d["dark_mode"] = True
with open(path, "w") as f:
    json.dump(d, f, indent=2)
print("session.json dark_mode forced true (tabs/recent preserved)")
PYEOF
PDFVIEWER_SELFTEST=1 PDFVIEWER_SELFTEST_METADATA=1 \
  "$BIN" "$PDF1" "$PDF2" "$PDF3" "$META" > /tmp/pdfviewer-gui-v25-metadata.log 2>&1 &
APP_PID=$!
# Poll for step 159 (the metadata run's terminal — it stops the
# driver and leaves the app open on the four tabs) instead of a fixed
# sleep: steps 155/156/157/159 each wait one frame for the window to
# draw, and frames arrive slowly when the window is not visible
# (headless GNOME). Cap ~240s.
for _ in $(seq 1 48); do
  sleep 5
  grep -q "step159 metadata done" /tmp/pdfviewer-gui-v25-metadata.log && break
done
echo "--- launch 10 log (metadata steps 155-159) ---"
grep -E "step15[5-9]" /tmp/pdfviewer-gui-v25-metadata.log || echo "(no metadata lines yet)"
echo "--- launch 10 FAIL lines ---"
grep "FAIL:" /tmp/pdfviewer-gui-v25-metadata.log || echo "(no FAIL lines)"
echo "processes: $(pgrep -f 'target/release/pdfviewer' | wc -l) (expect 1)"
pgrep -af "target/release/pdfviewer" || echo "none running"


echo "== final plain relaunch: drop the fixture tab, leave the app on the three study PDFs =="
# Launch 10 leaves the app open on the four tabs including the
# metadata fixture (a test artifact in /tmp). The session file now
# holds it, so a plain relaunch would restore it — kill, relaunch
# plain with the three study PDFs, and the session ends up clean
# (3 tabs, dark mode on), the same state the v24 run left.
pkill -f "target/release/pdfviewer" 2>/dev/null || true
# Wait for exit before touching session.json: the app saves on exit
# (F5), and deleting the file mid-exit lets that save resurrect it
# with stale recents/dark-mode for the next launch.
for _ in $(seq 1 20); do pgrep -f "target/release/pdfviewer" >/dev/null || break; sleep 0.5; done
rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pdfviewer.sock"
sleep 1
"$BIN" "$PDF1" "$PDF2" "$PDF3" > /tmp/pdfviewer-gui-v25-final.log 2>&1 &
APP_PID=$!
sleep 10
echo "processes: $(pgrep -f 'target/release/pdfviewer' | wc -l) (expect 1)"
pgrep -af "target/release/pdfviewer" || echo "none running"

echo "== launch 11: three study PDFs + v29 self-test (steps 160-173) =="
# Fresh instance: the running app would hand the study PDFs off to
# itself and never read PDFVIEWER_SELFTEST_V29, and the steps assume
# exactly the three study tabs with CDC active — so kill it, drop the
# socket AND the session file (+ .bak), and launch with the three
# PDFs as args (the launch-1 pattern).
pkill -f "target/release/pdfviewer" 2>/dev/null || true
# Wait for exit before touching session.json: the app saves on exit,
# and deleting the file mid-exit lets that save resurrect it.
for _ in $(seq 1 20); do pgrep -f "target/release/pdfviewer" >/dev/null || break; sleep 0.5; done
rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pdfviewer.sock"
rm -f "$SESSION" "$SESSION.bak"  # .bak too: atomic-load resurrects main from it
sleep 1
PDFVIEWER_SELFTEST=1 PDFVIEWER_SELFTEST_V29=1 PDFVIEWER_SELFTEST_QUERY="compiler" \
  "$BIN" "$PDF1" "$PDF2" "$PDF3" > /tmp/pdfviewer-gui-v29.log 2>&1 &
APP_PID=$!
for _ in $(seq 1 48); do
  sleep 5
  grep -q "step173 v29 done" /tmp/pdfviewer-gui-v29.log && break
done
echo "--- launch 11 log (v29 steps 160-173) ---"
grep -E "step16[0-9]|step17[0-3]" /tmp/pdfviewer-gui-v29.log || echo "(no v29 lines yet)"
echo "--- launch 11 FAIL lines ---"
grep "FAIL:" /tmp/pdfviewer-gui-v29.log || echo "(no FAIL lines)"
echo "processes: $(pgrep -f 'target/release/pdfviewer' | wc -l) (expect 1)"
pgrep -af "target/release/pdfviewer" || echo "none running"


echo "== launch 12: three study PDFs + v30 find self-test (steps 174-181) =="
pkill -f "target/release/pdfviewer" 2>/dev/null || true
for _ in $(seq 1 20); do pgrep -f "target/release/pdfviewer" >/dev/null || break; sleep 0.5; done
rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pdfviewer.sock"
rm -f "$SESSION" "$SESSION.bak"
sleep 1
PDFVIEWER_SELFTEST=1 PDFVIEWER_SELFTEST_V30=1 PDFVIEWER_SELFTEST_QUERY="compiler" \
  "$BIN" "$PDF1" "$PDF2" "$PDF3" > /tmp/pdfviewer-gui-v30.log 2>&1 &
APP_PID=$!
for _ in $(seq 1 48); do
  sleep 5
  grep -q "step181 v30 find done" /tmp/pdfviewer-gui-v30.log && break
done
echo "--- launch 12 log (v30 steps 174-181) ---"
grep -E "step17[4-9]|step18[0-1]" /tmp/pdfviewer-gui-v30.log || echo "(no v30 lines yet)"
echo "--- launch 12 FAIL lines ---"
grep "FAIL:" /tmp/pdfviewer-gui-v30.log || echo "(no FAIL lines)"
echo "processes: $(pgrep -f 'target/release/pdfviewer' | wc -l) (expect 1)"
pgrep -af "target/release/pdfviewer" || echo "none running"


echo "== launch 13: three study PDFs + v31.1 colour-match self-test (steps 182-187) =="
pkill -f "target/release/pdfviewer" 2>/dev/null || true
for _ in $(seq 1 20); do pgrep -f "target/release/pdfviewer" >/dev/null || break; sleep 0.5; done
rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pdfviewer.sock"
rm -f "$SESSION" "$SESSION.bak"
sleep 1
PDFVIEWER_SELFTEST=1 PDFVIEWER_SELFTEST_V31=1 PDFVIEWER_SELFTEST_QUERY="compiler" \
  "$BIN" "$PDF1" "$PDF2" "$PDF3" > /tmp/pdfviewer-gui-v31-1.log 2>&1 &
APP_PID=$!
for _ in $(seq 1 48); do
  sleep 5
  grep -q "step187 v31 scrub done" /tmp/pdfviewer-gui-v31-1.log && break
done
echo "--- launch 13 log (v31.1 steps 182-187) ---"
grep -E "step18[2-7]" /tmp/pdfviewer-gui-v31-1.log || echo "(no v31 lines yet)"
echo "--- launch 13 FAIL lines ---"
grep "FAIL:" /tmp/pdfviewer-gui-v31-1.log || echo "(no FAIL lines)"
echo "processes: $(pgrep -f 'target/release/pdfviewer' | wc -l) (expect 1)"
pgrep -af "target/release/pdfviewer" || echo "none running"

echo "== final plain relaunch after v31.1 run: three study PDFs, dark, single chrome =="
pkill -f "target/release/pdfviewer" 2>/dev/null || true
for _ in $(seq 1 20); do pgrep -f "target/release/pdfviewer" >/dev/null || break; sleep 0.5; done
rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pdfviewer.sock"
# Restore Urbish's real annotations (backed up before launch 1).
if [ -d "$ANN_BAK" ]; then
  rm -rf "$ANN"
  mv "$ANN_BAK" "$ANN"
  echo "annotations restored from backup"
fi
sleep 1
python3 - "$SESSION" <<'PYEOF'
import json, sys
path = sys.argv[1]
try:
    with open(path) as f:
        d = json.load(f)
except (FileNotFoundError, json.JSONDecodeError):
    d = {"tabs": [], "active": 0, "recent": []}
d["dark_mode"] = True
d["theme"] = "Dark"
d["sidebar_collapsed"] = False
d.pop("rail_density", None)
d.pop("chrome_mode", None)
d.pop("thumbnail_density", None)
with open(path, "w") as f:
    json.dump(d, f, indent=2)
print("session.json reset to dark + single chrome + expanded sidebar")
PYEOF
"$BIN" "$PDF1" "$PDF2" "$PDF3" > /tmp/pdfviewer-gui-v29-final.log 2>&1 &
APP_PID=$!
sleep 10
echo "processes: $(pgrep -f 'target/release/pdfviewer' | wc -l) (expect 1)"
pgrep -af "target/release/pdfviewer" || echo "none running"

echo "--- all launches FAIL lines ---"
grep "FAIL:" /tmp/pdfviewer-gui-v24.log /tmp/pdfviewer-gui-v24-restore.log /tmp/pdfviewer-gui-v24-links.log /tmp/pdfviewer-gui-v24-reopen.log /tmp/pdfviewer-gui-v24-export.log /tmp/pdfviewer-gui-v24-bookmarks.log /tmp/pdfviewer-gui-v24-bookmarks-restore.log /tmp/pdfviewer-gui-v24-findglobal.log /tmp/pdfviewer-gui-v25-metadata.log /tmp/pdfviewer-gui-v29.log /tmp/pdfviewer-gui-v30.log /tmp/pdfviewer-gui-v31-1.log 2>/dev/null || echo "(no FAIL lines anywhere)"
echo "done. app left running on the three study PDFs (PID $APP_PID) — v31.1: sampled dark palette (ADR-064), fit fills pane, live find at bottom, focus ring, scrub bar"
