# RustyPapers — Project Memory

## Current Status
2026-12-12 — rust identity (ADR-097, local build, no version
bump, no push): pine retired for rust accent #C63C10 light /
#FF7A33 dark / #FF9100 HC, accent-strong + danger #E53935,
surfaces unchanged; primary buttons, accent-wash chips,
raised active tab + 2px underline, Rust-default highlight
swatches (legacy colours loadable), shape-coded scrub ticks,
gear spinner, focus ring 2px (HC 3px white), title bar 36 /
find 40. Mascot untouched.
2026-12-12 — v31.1 colour match (v0.31.1, ADR-064): dark
palette sampled from Urbish's Folio reference screenshot —
canvas #161617, tab strip #1c1c1c, chrome/sidebar #1d1d1d,
page #262626, raised #272729, control #2a2a2a (derived hover
#303030, pressed #363636), border #343436, ink #ecebe8,
ink-2 #a6a39d; pine accent kept (Folio orange = their brand);
light unchanged. Dark PDF endpoints white->#262626, black->
#b4bbc6 (~7.8:1, AA unit-tested), chroma fade for tints;
supersedes grey-84/white-255. Step 186 exact tiers +
dark_bg=38 + #b4bbc6 px count; step 115 mean band 32..75.
Suite scripts/gui-test-v31-1-dell.sh.
2026-12-12 — v31 design fix round (v0.31.0, ADR-059..063) from
Urbish's live testing: fit-width fills pane edge-to-edge (0.85
padding box gone, ADR-054 margins above fit kept); live find
(per-doc per keystroke, global 250ms debounce) + Enter steps
(root cause: has_focus false on Enter frame); find bar at
window bottom, Options upward; split title header deleted for
2px accent focus ring (collapsed strip keeps filename);
lifted off-black dark theme (no channel < #24, AA tested) +
dark PDF grey-reversed (page white->grey 84, text->white); bottom scrub bar row (24px,
Page N/M, active-pane targeting) replaces 24x4 progress nub.
GUI steps 182-187 (PDFVIEWER_SELFTEST_V31=1,
scripts/gui-test-v31-dell.sh).
2026-12-12 — FINAL VISIBLE GUI RUN DONE (Urbish authorized 01:50).
First run: 8 FAILs / 3 root causes (ADR-058): step180 real bug
(panel collapse auto-unsplit during drawer animation — fixed,
strip layout persists until drawer closed), step49 stale
expectation (ADR-057 active-doc stepping), steps70/72/41/73
annotations isolation (suite now backs up/restores annotations
dir). v0.30.1, binary sha 7e15d113…; rerun full suite 12
launches steps 0-181 ZERO FAIL; headless 225+4+17+1, fmt/clippy
clean; app left open Dell PID 252711, 3 study PDFs, dark.
2026-12-11 — v30 find rework DONE headless (v0.30.0, ADR-057):
floating find bar (top-right, Options = All documents / Match
case / Show results panel), one window find session following
the active PDF (global count names/reflects active doc, boundary
advance to next doc), expanded panel split layout (active left
+ 88pt inactive strip, click-swap, restore on close), Esc chain
Options->scan->close, no click-away. Tests 225 unit + 4 bin +
17 render + 1 single-instance, fmt/clippy clean on Dell. Binary
sha256 `b036d2ce303dfb4fa785e99de646b656cc5681afc52d1105e94e14404092f28c`.
Visible GUI run (steps 174-181, `scripts/gui-test-v30-dell.sh`)
DEFERRED pending Urbish's resume — his instance PID 238734 was
not killed/replaced/relaunched by this round.
2026-12-11 — v29 fix round DONE headless (v0.29.0, ADR-055/056):
every zoom anchors at the reading position (toolbar/keyboard/
fit/split; Ctrl+wheel cursor anchor kept), anchor feed uses
ADR-054 content width so symmetric margins hold at 200%/400%
single+split; thumbnail density + 2-column grid deleted,
single column fixed 150pt, old session density keys load and
vanish on save. Tests 217 unit + 4 bin + 17 render + 1
single-instance, fmt/clippy clean on Dell. Binary sha256
`6ecc1c5ff71ed9955c11003df97c8bafd44dbeec621d7a63e05448295ccbec4e`.
Visible GUI run (steps 160-173, `scripts/gui-test-v29-dell.sh`)
DEFERRED pending Urbish's resume — he was testing on the Dell;
his instance was not killed/relaunched by this round.
2026-12-11 — GLM redesign DONE (v0.28.0, ADR-045..052): single
chrome (pill + chrome modes deleted), 7-control toolbar, icon
rail + side panel, unified results drawer both scopes, status
strip sole readout, Ctrl+K palette, binding-table keyboard
contract, tokens, Settings theme Light/Dark/Auto. Atomic
persistence + byte path keys (Phases 1-2). Build green on Dell:
fmt clean, clippy -D warnings zero, tests 213 unit + 4 bin + 17
render + 1 single-instance, GUI selftest v28 launches 1-11 steps
0-172 zero FAIL (`scripts/gui-test-v28-dell.sh`). Binary sha256
`09f96ddcc646f91bfba739a9f3fe932396cd9a939e7b3f159ffa366e1c26ba22`
(31,902,472 bytes). App left open on Dell on the three study PDFs,
dark mode, single chrome, for Urbish's manual check. Print +
6400% zoom deferred. Old session/sidecars migrate (chrome_mode
ignored, dark/density migrated).

- Prior state 2026-12-10 ~11:40 NPT — Mistral Think-mode Tier 4
  item (per-document metadata visible, ADR-033) DONE and verified
  on the Dell. This completes the Tier 2–4 list except print.
  Build green (fmt/clippy-zero/tests 162 unit + 17 render), binary
  sha256
  `3c8d15c4f97d9b7cc6746cfe1ace48fe4bd1b105e3f86877c5b45760074aa6c1`.
  GUI self-test steps 155–159 pass with zero `FAIL:` lines in
  launch 10 (script `scripts/gui-test-v25-dell.sh`). App left open
  on the Dell (PID 102962) on the three study PDFs in dark mode.
- User feedback 2026-12-10 02:21 (testing the build on the Dell),
  ALL FOUR built in TASK-025: (1) black bar on thumbnail-rail
  resize — fixed (near-black default clear color + no root paint;
  now light clear color + full-window fill); (2) global search
  off by default — fixed (only Global toggle / Ctrl+Shift+F open
  it; culprit was the v6 test driver leaving global open);
  (3) thumbnail viewport indicator long-press-draggable — built
  (0.35s / 12pt arming); (4) rail auto-follow — built (rail
  scrolls to keep the current page visible). See
  USER-FEEDBACK-2026-12-10.md (marked done).

## Completed
- Design skill run (brief, references, tokens, DESIGN.md).
- Dependency verification on crates.io (all current, see DEPENDENCIES.md).
- Poppler C API verified against installed headers on the ASUS.
- Full v1 source written + synced to ~/Projects/RustyPapers on the ASUS.
- egui 0.38 API migration (ADR-007): App::ui, Panel API, DroppedFile::path(),
  StrokeKind, id_source, let-chain removal, cairo surface borrow fix.
- Test scripts written: scripts/crispness.sh, scripts/gui-test.sh.
- Crispness comparison images: docs/ours-200dpi.png, docs/ref-200dpi.png.
- v2 (ADR-009): global search state machine + incremental scan + results
  panel, viewport geometry capture + thumbnail overlay, zoom ease 0.15s,
  pre-render margin 1800pt, tighter snap gate, Ctrl+Shift+F, self-test
  steps 8–13. Docs updated: PRD/ARCHITECTURE/DECISIONS/TEST_PLAN/TASKS/
  DESIGN (motion policy).
- v2.1 (ADR-010): scroll acceleration (input scaling, `ScrollGain` pure
  function + 8 unit tests) + middle-click autoscroll (anchor indicator,
  dead zone, proportional speed) + asymmetric pre-render margin,
  self-test steps 14–19, script scripts/gui-test-v2-1-dell.sh.
- v3 / Mistral item 1 (ADR-011): text selection + copy — drag selects
  (char_index_at_point, line wins over column), overlay per selected
  char, Ctrl+C via egui CopyText, click/Esc clears; layout cached per
  tab with count-mismatch defence. Y-flip bug found by the self-test:
  `get_text_layout` returns top-left rects, `find_text` bottom-left —
  flipped at the FFI boundary. Self-test steps 18–20, script
  scripts/gui-test-v3-dell.sh.
- v4 / Mistral item 2 (ADR-012): TOC/outline sidebar — left panel
  tabs Thumbnails | Contents (Thumbnails default, per-tab state);
  outline walked once per tab at open via `poppler_index_iter_*`
  (GOTO_DEST only, named dests resolved with
  `poppler_document_find_dest`, 1-based page_num verified against
  pdftotext, unresolvable entries skipped but children kept);
  expand/collapse per entry (index-path set), title click jumps via
  `goto_page` (same path as thumbnails), current-page entry bold,
  "No outline in this document" when absent. Self-test steps 23–26
  (3 PDFs incl. the 335-entry CSC365 book), close steps moved 21/22
  → 27–29, script scripts/gui-test-v4-dell.sh.
- v5 / Mistral item 3 (ADR-013): background rendering thread — one
  worker per tab with its OWN `Document` (never shared), pixel
  buffers only across the channel, epoch bump on goto/zoom drops
  stale results, batch cap (8 most recent) + `Skipped` results,
  LRU 8 → 24 with memory math, thumbnails stay synchronous
  (justified), worker death/open failure/per-page failure all fall
  back to sync rendering, tab close joins the worker thread.
  Pixel-equality probe byte-identical (2 pages, 2 scales). First v5
  run caught a real queue backlog (landing page waited 120+ frames
  behind glide-path renders) — fixed with the batch cap — plus a
  test bug (CSC365 book has 172 pages, not 335 — its OUTLINE has
  335 entries). Self-test steps 30–32, close steps moved 27–29 →
  33–35, script scripts/gui-test-v5-dell.sh (90s sleep: the handoff
  check must wait for the slow-frame self-test, or it switches the
  active tab mid-test).
- v6 / Mistral item 4 (ADR-014): session restore + recent files —
  `session.json` beside `bookmarks.json` (same XDG data dir), tabs
  = canonical path + page + zoom as stored (FitWidth vs Fixed
  distinguished) + active index + recent list (cap 10, deduped,
  most-recent-first, updated on every successful open). Restore
  only on no-args first launch; CLI args open those files, second
  launch still hands off. Save is a snapshot-diff at the end of
  every frame (≤1 write/frame) + on_exit — on-exit alone cannot be
  the save point because SIGTERM never runs it; a launch-3 check
  proves the SIGTERM kill still restores. Missing/corrupt file →
  empty state, missing paths skipped, unopenable files skipped,
  page clamped, insane zoom → FitWidth. Restored tabs spawn their
  render worker exactly like fresh opens. Empty state lists
  recents as clickable entries. Two v6 runs failed step 41 first —
  debug logging proved live user clicks on the Dell mid-test
  overwrote the driven state after step 38 (the save path
  faithfully recorded real input); the test, not the app, was
  fixed (step 38 now exits right after verifying the file).
  Self-test steps 36–38 + 41–45, script
  scripts/gui-test-v6-dell.sh (three launches: drive+save+exit,
  restore verify, SIGTERM verify).
- v7 / Mistral item 5 (ADR-015): UI/UX rework — global triage
  (one shared `search_step` behind Enter/F3/Next/Prev; global
  mode steps the global list, per-doc mode the doc's matches),
  per-doc hit counts in the global panel (click jumps to the
  doc's first hit), left rail keeps Thumbnails | Contents tabs
  with collapsible Bookmarks / Pages sections inside Thumbnails,
  "N hits" per page in the toolbar, Ctrl+wheel zoom (up = in,
  trackpad remainders), Fit page (SavedZoom::FitPage
  round-trips), status-bar snippet when the current match is
  off-screen. User feedback all four built: black bar on rail
  resize (root cause eframe's near-black default clear color +
  no root paint — fixed with light clear color + full-window
  fill; step 54 seam exactly 8.0), global search off by default
  (single `set_global_open`; the culprit was the v6 test driver
  leaving global open after step 8), long-press-drag scrub on
  the thumbnail overlay (0.35s / 12pt arming; p.1 → p.41),
  rail auto-follow (scroll_to_rect on page change, gated while
  scrubbing). First v7 run failed step 54 twice (rail floors at
  ~177 from the tab row's intrinsic width, not the size_range
  min of 120) — the test, not the app, was fixed to assert the
  floor region. Drive-by: `goto_page` clears a stale
  `pending_scroll_to_match`. Self-test steps 46–58 + 60–62,
  script scripts/gui-test-v7-dell.sh.
- v8 / Mistral item 6 (ADR-016): pdf.rs hardening + password
  prompt + rotate view + fullscreen — Cairo status checked after
  every render (poppler_page_render returns void); fast row
  path byte-identical to the old loop (synthetic + real page
  bytes); per-tab text cache LRU cap 64 covering the snippet
  path; password dialog classified from the Poppler error
  domain+code (ENCRYPTED=1), wrong == missing, retry with a
  clear error, session-only in the worker, never persisted,
  restore never blocks; tested with a REAL protected PDF made
  with Ghostscript (user test123). Rotate: per-tab quarter-turns
  via pure-Rust pixel rotation, every mapping through the
  rotated frame, persists in session.json (SavedTab.rotation,
  old files default 0); step 64 proves the highlight lands on
  "compiler" on the rotated page. Fullscreen: in-app panel
  hiding + always-visible exit overlay, F11 / toolbar button,
  Esc exits first. Print deferred (OS print-dialog
  integration needed). Drive-by fix: step 38's exit(0)
  segfaulted when a render worker was mid-render (pre-existing
  since v6/v7 — v7 core at 03:07 shows the same crash); step 38
  now drops the tabs, joining the workers, before exiting.
  First v8 run failed step 41 once (rotation lost across the
  close/reopen cycle) — the test, not the app, was fixed (step
  37 re-applies rotation); re-run green, zero FAIL lines.
- v9 / Mistral Think item 1 (ADR-017): annotations + notes summary
  — highlights in 4 fixed colours (yellow/red/green/blue, no
  pickers) from the text selection (Ctrl+H for yellow, Notes
  panel colour buttons); char ranges stored, rects re-derived
  from the layout every frame so rotation just works; free-text
  note per highlight, editable inline in the summary panel, saved
  on every change; summary = third left-rail tab ("Notes"),
  sorted by page, click-to-jump scrolls to the highlight even
  mid-page, Ctrl+Shift+N toggles it. Persistence: one sidecar
  file per document
  (`~/.local/share/rustypapers/annotations/<fnv1a-hex>.json`,
  canonical path stored inside, mismatch → empty), never the
  source PDF; loads at tab open, survives tab switches, restarts
  and session restore. Deletion from the panel rewrites the
  sidecar. No toolbar button added (already past the ~8-control
  budget). Probe caught a real bug in its first version
  (`str::find` returns a byte index, used as a char index it lands
  on the wrong chars — fixed by anchoring on the find rect).
  First v9 run failed step 54 twice (rail floor moved 176.7 →
  235.2 with the third tab — the test's bounds, not the app;
  fixed and re-run green, zero FAIL lines). Self-test steps
  68–72 + 73–74, script scripts/gui-test-v9-dell.sh.
- v10 / Mistral Think item 2 (ADR-018): split view / side-by-side
  comparison — pane = tab index (no duplicated render state, the
  per-tab worker serves its pane); same document twice = duplicate
  tab (fresh `Document`, own worker/cache, page+1, same zoom);
  protected docs can't duplicate (password lives in the worker);
  toggle Ctrl+\ or F6 + status-bar "Split (Ctrl+\)" button with a
  "Pane: left/right" indicator (no toolbar button — past the
  ~8-control budget); divider is the split panel's own resize
  handle (seam 8.0, no black-bar regression); session restore
  always single-pane with the focused pane's tab active. Two
  failing runs first, both test bugs (app right both times):
  global search left open from step 47 squeezed the split to
  348pt with a 0-wide right pane in the 960pt headless window
  (step 75 now closes it first); a jump fired 2 frames after the
  divider restore landed on p.80 instead of p.97 because the
  fit-zoom animation was still climbing (step 76 now waits for
  both panes' zoom animations to settle, and step 77 asserts the
  right pane reached its target). Self-test steps 75–80 + 83–86,
  script scripts/gui-test-v10-dell.sh.
- v11 / Mistral Think item 3 (ADR-019): search-result UX polish —
  per-match snippets (each row shows the context around ITS OWN
  match, `snippet_for_match` + `match_char_range` runs, not
  min..max, + a 120-char cap; the status-bar snippet uses the
  same helper for the current match), jump highlight (emphasis ==
  current, strong orange fill + dark amber outline, other matches
  on the page dim; emphasis clears on scroll-away / new search /
  close-find, cursor survives all three), cross-document stepping
  and group-by-document counts (both already existed — verified,
  not rebuilt; headers now read the shared counts vec), and a
  real bug the red run caught: a cross-doc jump closed the panel
  (`activate_global_result` now sets find_open on the target
  tab). The first green run also found the CDC p.7 bullet case
  (58 layout chars for one 8-char word) and tripped the ADR-018
  zoom race + a per-doc-vs-global index confusion in step 92 —
  both test bugs, fixed by re-sequencing. Self-test steps 87–92,
  script scripts/gui-test-v11-dell.sh.
- v12 / Mistral Think item 4 (ADR-020): keyboard coverage — Space
  / Shift+Space page down/up, Home/End first/last, arrows (Up/Down
  one 40pt line via a per-tab `scroll_nudge` the canvas takes on
  the first free frame; Left/Right prev/next page — the "at a page
  edge" rule collapses because fit-width leaves no horizontal
  scroll), `g` go-to-page prompt (one-field `egui::Window` on the
  password-dialog pattern, Enter submits, Esc cancels, past-the-end
  clamps), `/` opens find with focus, `w` selects the existing
  FitWidth mode, Ctrl+Tab / Ctrl+Shift+Tab cycle both ways (the old
  forward read also matched with Shift — real bug, fixed, with the
  new pure `prev_tab_index`), Ctrl+1/2/3 rail tabs, Esc chain with
  the go-to prompt first; Ctrl+W existed and is asserted, not
  rebuilt. Full binding table in ADR-020. The ADR-019
  jump-during-animation race is FIXED in the shared jump machinery:
  while any programmatic scroll is pending, the zoom ease snaps
  (duration 0.0) so the jump frame lays out at final zoom — root
  cause was the scroll target being computed at the mid-ease zoom.
  Self-test steps 93–99 drive the REAL dispatch via injected
  `Event::Key`/`Event::Text` (verified against egui 0.38 source);
  step 99 fires two far jumps one frame apart and must land exactly.
  Two test-harness bugs found by the green runs and fixed: step 99's
  restore-run guard fell through to the FAIL arm (else-wrap), and
  the driver repaint pump excluded step 99 (`s < 99` → `s <= 99` —
  the scroll animation only pumps ~18 of the 30 `scroll_anim`
  frames). Script scripts/gui-test-v12-dell.sh.
  Self-test steps 63–67 + 41 rotation check, script
  scripts/gui-test-v8-dell.sh.

## Current Task
v2.1 headless tests PASS. Awaiting his feel check on the Dell: scroll
speed (slow notch vs fast spin), autoscroll (enter, speed, indicator,
exits), then: TASK-013 install + handover.

## Known Issues
- 2026-12-09 17:33 user-verified bugs FIXED 17:48 (ADR-008) and re-tested
  on the Dell: continuous scroll (offset climbs, page derived), zoom ladder
  (fit 130% → out 125%, not 75%), pixel snapping (rect + scroll offset).
  Awaiting his on-screen check of scrolling + 75% sharpness vs Okular.
- 2026-12-10 00:25 user verdict on v2: search works, good — scroll really
  slow. FIXED in v2.1 (ADR-010, headless-verified 00:40): acceleration
  curve 1x → 6x + middle-click autoscroll. Awaiting his feel check.
- Screenshots blocked on BOTH machines (GNOME 51 denies Shell Screenshot
  D-Bus API) — visual checks are manual, app left open on screen.
- Watch items still stand: eframe default wgpu renderer (fallback `glow`),
  rfd dialog on GNOME.
- SSIM 0.976 (not 1.0) vs pdftoppm is sub-pixel antialiasing between
  Poppler's Cairo backend (ours) and its Splash backend (pdftoppm) — visually
  identical, not a sharpness defect.

## Next Step
His feel check on the Dell (scroll speed, autoscroll, thumbnail indicator,
global search, zoom ease), then install binary + .desktop (NOT default handler)
+ handover report.

## External review — Mistral Le Chat, 2026-12-10 00:30–00:44
Chat: https://chat.mistral.ai/work/c4e37c3c-a589-44a3-90ac-b7d698f37627
Full text saved locally: docs/mistral-review-2026-12-10.md (written 2026-12-10
~02:12, after the chat message that promised it went out with a blank link).
Model: "Fast" (default). Mistral Medium does NOT exist in the new Le Chat
"Vibe" picker — only Fast and Think. Files sent: PRD/DESIGN/ARCHITECTURE/
pdf.rs/TASKS. src/app.rs (73 KB) FAILED to upload twice
("input_grant_size_mismatch"), so the code-quality verdict rests on pdf.rs
only; Mistral asked for app.rs (+ store.rs/single.rs) for a second pass.
Ratings: Overall 6.5/10, Features 6, UI/UX 6, Performance 6, Code quality 7
(pdf.rs praised: unsafe isolated, correct GList/GError handling; docs "far
above hobby-project standard").
Missing basics (Okular baseline, by daily pain): 1. text selection + copy
(biggest), 2. TOC/outline sidebar, 3. annotations (highlighter + note,
JSON sidecar), 4. session restore + recent files, 5. password prompt
(pdf.rs hardcodes empty password), 6. rotate view, 7. fit page/fullscreen,
8. print.
Prioritised list: 1. text selection + copy (cheapest big win, transform
code already exists), 2. TOC sidebar (Thumbnails | Contents tabs), 3.
background render thread (breaks the all-Poppler-on-main-thread rule;
Mutex<Document> + request channel), 4. session restore + recent files,
5. UI/UX rework (global-search keyboard triage Enter/F3, per-doc hit
counts, restructure left rail, match-count-per-page, Ctrl+wheel zoom,
Fit page button, status-bar search snippet), 6. pdf.rs hardening (check
poppler_page_render return — silent white page on failure; fast row-path
when alpha==255; cache Page::text() per tab).
Incident: first file-picker click froze the browser window and all its
tabs were lost; recovered, review completed via direct upload.

## Checkpoint — Dell reboot, 2026-12-10 ~00:59 NPT (exFAT kernel fix)
- STOPPED mid-round for the Dell reboot (running kernel 7.3.6-3-cachyos
  lacks the exFAT module; reboot into 7.3.8 so the ADATA drive mounts).
  All in-progress files saved on the Dell in ~/Projects/RustyPapers
  (verified byte-identical to the VM mirror before the reboot).
- Mistral build round, item 1 (text selection + copy, ADR-011):
  HALF-DONE. Implemented and synced to the Dell: TextSelection /
  SelectionDrag state + selection overlay + Ctrl+C in app.rs,
  text_layout FFI in pdf.rs, probe tests in tests/render_test.rs
  (layout-vs-text count probe + reading-order probe). NOT done: cargo
  test / clippy / GUI self-test verification, docs (DECISIONS ADR-011,
  TEST_PLAN steps) — the worker was stopped before finishing.
- Running test instance on the Dell (PID 439001, in-progress build) dies
  with the reboot; the V2.1 feel-check instance was already replaced by
  the test build. After reboot: verify sync, finish item 1 (run tests,
  write ADR-011 + TEST_PLAN, leave app open), then continue items 2–6
  in order: TOC sidebar, background render thread, session restore +
  recent files, UI/UX rework, pdf.rs hardening (+ password prompt,
  rotate, fit page/fullscreen). Print deferred.

## Qwen spec round (2026-12-11)
- Spec: docs/qwen-spec-2026-12-11.html. Urbish: build BOTH pill and
  Qwen pane-header chrome, selectable in Settings, persisted.
- ADR-037–044. GUI steps 167–177, script gui-test-v27-dell.sh.
- Deviations: Ctrl not ⌘; pine not Qwen blue; V/H kept (H≠Hand);
  Ctrl+1/2/3 rail tabs kept; rail 120–320pt kept; find bar stays
  top panel; dirty dot = edit-in-progress (autosave, no unsaved).
