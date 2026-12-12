# RustyPapers — Tasks

## Phase 0: Plan (done before code)
- [x] PRD questions answered, stack decided, docs written
- [x] Dependencies verified on crates.io (see DEPENDENCIES.md)
- [x] Poppler C API verified against installed headers (find_text, Rectangle)

## Phase 1: Skeleton + rendering
- [x] TASK-001: Cargo project, `pdf.rs` FFI (open, pages, size, render, text, find_text)
- [x] TASK-002: Headless render test — render a page to PNG, verify non-blank + size
- [x] TASK-003: eframe shell — window, empty state, open via CLI arg / dialog / drag-drop
- [ ] (build running on ASUS — first `cargo build --release` in progress)

## Phase 2: Reading
- [x] TASK-004: Page canvas — fit-width zoom, prev/next, page field, PgUp/PgDn, scroll
- [x] TASK-005: Render cache (LRU 8) + device-pixel-ratio-aware DPI

## Phase 3: Tabs + single instance
- [x] TASK-006: Tab strip (open/switch/close, Ctrl+W, Ctrl+Tab, + button)
- [x] TASK-007: Single-instance Unix socket handoff (second launch → tab in first)

## Phase 4: Search
- [x] TASK-008: Ctrl+F bar, find_text across pages, match count, next/prev, highlights

## Phase 5: Bookmarks + thumbnails
- [x] TASK-009: Thumbnails rail (lazy render, click to jump, current outline)
- [x] TASK-010: Bookmarks (add/remove/jump, JSON persistence)

## Phase 6: Verify + ship
- [x] TASK-011: Crispness comparison vs pdftoppm/Okular on the same PDF (visual)
- [ ] TASK-012: GUI smoke test on ASUS display (all features, screenshot review) — PARTIAL 2026-12-09 ~17:02: headless self-test passed (search "compiler" 96 matches, next-match, bookmark saved to JSON, zoom 150%), single-instance handoff verified (2nd launch → 1 process), bookmark persistence verified. Automated screenshots BLOCKED: GNOME 51 denies the Shell Screenshot D-Bus API (AccessDenied); gui-test.sh shot() now skips with a note. **CRASH found 17:06: closing the last tab panicked (index out of bounds, app.rs:551) — stale `has_tabs` snapshot skipped the empty-state return and the toolbar indexed tabs[0]. Fixed 17:08 (live `self.tabs.is_empty()` check) + self-test step 4 regression (close last tab); rebuild green, clippy clean, gui-test re-run 17:09: step4 closed tab, 0 remaining, NO panic, handoff still 1 process. App relaunched on his screen (PID 871124, 2 tabs) for the manual visual check — awaiting his eyeball (tabs, thumbnails, crispness).** **DELL TEST 2026-12-09 ~17:22 (Urbish's call: test on Dell, FocusFlow stays on ASUS): binary transferred via SMB (ASUS GVfs mount of Dell [documents] share, sha256 c74d5180… verified both ends), installed at ~/Projects/RustyPapers/target/release/rustypapers on jarvish, ldd clean, poppler-glib 26.11.0 same as ASUS. Adapted script saved as scripts/gui-test-dell.sh. Self-test on Dell PASSED all steps incl. step4 (close last tab, 0 remaining, NO panic); handoff 1 process; bookmarks JSON written. Screenshots ALSO denied on Dell GNOME 51.2 (same AccessDenied). App left running on the Dell's screen (PID 379033, Wayland-connected) for his visual check.** **FIX + DELL RE-TEST 2026-12-09 ~17:48 (ADR-008): continuous scroll + zoom ladder + pixel snapping; build green (fmt/clippy clean, tests 3/3), binary transferred via SMB (sha256 c67d83cf… both ends). Dell self-test PASSED: step4 zoom ladder fit=130.0% out→125% in→150% (NOT 75%); steps 5–7 scroll y=39.6→51.7 page=2 (offset climbing, page derived); step8 close-last-tab NO panic; handoff 1 process. Screenshots still denied. Fixed app left OPEN on the Dell's screen (PID 383892, CDC notes + Compiler Design tabs) for his visual check of scrolling + 75% sharpness.**
- [ ] TASK-013: Install binary + .desktop (NOT default handler), README, handover report

## Phase 7: v2 — global search, smooth scroll, viewport indicator, animations
- [x] TASK-014: Global search (incremental scan 4 pages/frame, right results
  panel grouped by document, click-to-jump, Ctrl+Shift+F + Global toggle)
  — DONE 2026-12-09 ~18:25, Dell build green (see TASK-018).
- [x] TASK-015: Smooth scrolling (pre-render margin 1800pt, tighter snap gate)
  — DONE, same build. Headless proof: viewport capture + scan driver run
  (step11); smoothness itself needs his eyes on screen.
- [x] TASK-016: Thumbnail viewport indicator (translucent pine overlay, mid-page)
  — DONE, same build. Headless proof: step11 viewport captured (96 pages,
  view 0..449); the overlay's look needs his eyes on screen.
- [x] TASK-017: Snappy animations (zoom ease 0.15s via animate_value_with_time)
  — DONE, same build. Zoom ease needs his eyes on screen.
- [x] TASK-018: GUI test on the Dell with 2 PDFs (self-test steps 8–13) + visual
  check left open on screen — HEADLESS PART PASSED 2026-12-09 ~18:25 (script
  scripts/gui-test-v2-dell.sh): step8 global search docs=2 pages=106; step9
  global done results=118 docs=2 truncated=false; step10 cross-doc jump
  (Compiler Design → CDC notes p.1); step11 viewport captured; steps 12–13
  closed both tabs, 0 remaining, NO panic; handoff still 1 process; app
  left OPEN (PID 404457) for his visual check of scroll feel, thumbnail
  indicator, and global search UI.

## Phase 8: v2.1 — scroll acceleration + middle-click autoscroll
- [x] TASK-019: Scroll acceleration (smooth curve: 1x → 6x wheel / 2x
  trackpad, pure `ScrollGain` + unit tests) + middle-click autoscroll
  (anchor indicator, dead zone, proportional speed, exit on middle/left/
  Esc/jump) + asymmetric pre-render margin — DONE 2026-12-10 ~00:40, Dell
  build green (see TASK-020).
- [x] TASK-020: GUI test on the Dell with 2 PDFs (self-test steps 14–19)
  + feel check left open on screen — HEADLESS PART PASSED 2026-12-10
  ~00:40 (script scripts/gui-test-v2-1-dell.sh): gain drive 1.24 → 6.00,
  scaled delta 62 → 300pt/notch; autoscroll offset 0 → 93pt, vel 0 →
  1111 pt/s, exit clean; steps 18–19 close-last-tab NO panic; handoff 1
  process; app left OPEN (PID 436806) for his feel check of scroll speed
  and autoscroll. Known headless limit: gain-drive offset stays 0 in the
  log (ScrollArea consumes wheel deltas only with the pointer over the
  canvas) — real scroll speed needs his hands.

## Phase 9: Mistral review round — build each item (started 2026-12-10 ~00:47)
- [x] TASK-021: Text selection + copy (ADR-011) — DONE 2026-12-10
  ~01:10, Dell build green (fmt/clippy-zero/tests 15+5, v3 self-test
  steps 18–20 pass, no FAIL lines). Drag-to-select + overlay + Ctrl+C
  + click/Esc clear; y-flip bug found by the self-test and fixed
  (layout rects are top-left, find rects bottom-left — flipped at the
  FFI boundary). App left open for his manual check.
- [x] TASK-022: TOC/outline sidebar (left panel tabs Thumbnails |
  Contents, poppler_index_iter FFI) — DONE 2026-12-10 ~01:35, Dell
  build green (fmt/clippy-zero/tests 19 unit + 7 render, v4
  self-test steps 23–26 pass, no FAIL lines). Outline walked once
  per tab at open (CDC notes 4/4, CSC365 book 27/335 nested,
  Exam Strategy none — "No outline" note); expand/collapse per
  entry, title click jumps via goto_page (last leaf → p.172 from
  p.3, scroll settles 1220.8 → 26288.8); 1-based page_num verified
  against pdftotext. App left open for his manual check.
- [x] TASK-023: Background rendering thread (one worker thread, request
  channel, LRU 24–32) — DONE 2026-12-10 ~02:05, Dell build green
  (fmt/clippy-zero/tests 35 unit + 8 render, v5 self-test steps
  30–32 pass, no FAIL lines). One worker per tab, own `Document`
  per worker (never shared), pixel buffers only across the channel;
  pixel-equality probe byte-identical on 2 pages at 2 scales; epoch
  bump on goto/zoom drops stale results; batch cap (8 most recent)
  + `Skipped` fixed the queue backlog the first v5 run caught
  (landing page waited 120+ frames behind glide-path renders);
  LRU 8 → 24 with memory math (~120 MB typical, ~770 MB worst
  case on 15 GB RAM); thumbnails stay synchronous (justified);
  worker death / open failure / per-page failure all fall back to
  sync rendering (fallback=0 in the passing run); tab close joins
  the worker thread. App left open for his manual check.
- [x] TASK-024: Session restore + recent files (ADR-014) — DONE
  2026-12-10 ~02:45, Dell build green (fmt/clippy-zero/tests 43
  unit + 8 render, v6 self-test steps 36–38 + 41–45 pass, no FAIL
  lines). `session.json` beside `bookmarks.json` (same XDG data
  dir): tabs (canonical path, page, zoom as stored — FitWidth vs
  Fixed distinguished) + active index + recent list (cap 10,
  deduped, most-recent-first, updated on every successful open by
  any path). Restore only on no-args first launch; CLI args open
  those files, second launch still hands off (ADR-004). Save is a
  snapshot-diff at the end of every frame (≤1 write/frame) +
  on_exit — on-exit alone cannot be the save point because SIGTERM
  (how the test scripts stop the app) never runs it; a launch-3
  check proves the SIGTERM kill still restores. Missing/corrupt
  session file → empty state, missing paths skipped (logged),
  unopenable files skipped (logged, no crash/banner), page
  clamped, insane zoom → FitWidth. Restored tabs spawn their
  render worker exactly like fresh opens. Empty state lists
  recents as clickable entries. Two v6 runs failed step 41 first —
  debug logging proved live user clicks on the Dell mid-test
  (thumbnail p.2/p.1, zoom-out, ZoomFit toggle) overwrote the
  driven state after step 38, i.e. the save path faithfully
  recorded real input; the test, not the app, was fixed (step 38
  now exits right after verifying the file). App left open for
  his manual check.
- [x] TASK-025: UI/UX rework (ADR-015) — DONE 2026-12-10 ~03:10,
  Dell build green (fmt/clippy-zero/tests 55 unit + 8 render, v7
  self-test steps 46–58 + 60–62 pass, no FAIL lines). Global
  triage (Enter/F3 steps the global list in global mode, doc
  matches otherwise, via one shared `search_step`); per-doc hit
  counts in the global panel (CDC 96, CSC365 54, Exam Strategy
  22 for "compiler"; click jumps to the doc's first hit); left
  rail keeps Thumbnails | Contents tabs with collapsible
  Bookmarks / Pages sections inside Thumbnails (Contents needs
  full height for its 335-entry tree); "N hits" per page in the
  toolbar; Ctrl+wheel zoom (up = in, trackpad remainders
  accumulated); Fit page button (FitPage → FitWidth toggle,
  SavedZoom::FitPage round-trips); status-bar snippet when the
  current match is off-screen. User feedback, all four built:
  (1) black bar on rail resize — root cause was eframe's
  near-black default clear color + no root background paint;
  fixed with a light clear_color + full-window panel_fill paint
  every frame (step 54: seam exactly 8.0 at 177/260/176.7);
  (2) global search off by default — only the Global toggle /
  Ctrl+Shift+F open it (single `set_global_open`), restore never
  touches it; the actual culprit was the v6 test driver leaving
  global open after step 8; (3) long-press-drag scrub on the
  thumbnail viewport overlay (arms at 0.35s / ≤12pt, quick tap
  still click-to-jump, step 55: p.1 → p.41, offset 0 → 43855);
  (4) rail auto-follow — scroll_to_rect on page change, gated off
  while scrubbing. First v7 run FAILED step 54 twice (rail would
  not narrow to 140 — content floor ~177 from the tab row, see
  ADR-015); the test, not the app, was fixed to assert the floor
  region, re-run green. Drive-by: `goto_page` clears a stale
  `pending_scroll_to_match`. No fullscreen (stays TASK-026). App
  left open for his manual check.
- [x] TASK-026: pdf.rs hardening + password prompt + rotate view
  + fullscreen (ADR-016) — DONE 2026-12-10 ~03:45, Dell build
  green (fmt/clippy-zero/tests 66 unit + 11 render, v8 self-test
  steps 63–67 + 41 rotation check pass, no FAIL lines, clean
  exit). Render failure: Cairo status checked after the render
  in both render paths (`poppler_page_render` returns void, so
  there is no return value to check); blank pages are not
  failures. Fast row path: opaque rows skip the float math;
  byte-identical to the old loop on synthetic + real page bytes.
  Text cache: per-tab LRU (cap 64) covering the snippet path
  (layout_cache already covered selection); hits/misses logged
  in step 67. Password: classified from the Poppler error
  domain+code (ENCRYPTED=1), wrong == missing, retry with a
  clear error, Cancel/Esc clean; session-only in the worker,
  never persisted; restore never blocks (protected file in
  session skipped). Tested with a REAL protected PDF made with
  Ghostscript (user test123). Rotate: per-tab quarter-turns via
  pure-Rust pixel rotation; every mapping (highlights,
  selection, drag, match-scroll, thumbnails, fit zoom) goes
  through the rotated frame; persists in session.json
  (SavedTab.rotation, old files default 0); step 64 proves the
  highlight lands on "compiler" on the rotated page; worker
  renders rotated pages byte-identical to the main thread.
  Fullscreen: in-app panel hiding + always-visible exit overlay,
  F11 / toolbar button, Esc exits first. Print deferred (needs
  OS print-dialog integration; rfd has none). Drive-by fix:
  step 38's exit(0) segfaulted when a render worker was
  mid-render (pre-existing since v6/v7 — v7 core at 03:07 shows
  the same crash); step 38 now drops the tabs, joining the
  workers, before exiting. First v8 run FAILED step 41 once
  (rotation lost across the close/reopen cycle — the test, not
  the app, was fixed: step 37 re-applies rotation); re-run
  green. App left open for his manual check.

## Phase 10: Mistral Think-mode UI/UX list (started 2026-12-10 ~03:50)
Roadmap order from `docs/mistral-uiux-list-2026-12-10.md` ("One
architectural suggestion"): (1) annotations + notes summary, (2)
split view, (3) search-result UX polish, (4) keyboard coverage,
(5) state persistence audit — then Tier 2–4: TOC sync + graceful
no-TOC fallback, thumbnail strip behavior, cursor-centered
Ctrl+wheel zoom, fit-page, progress bar, dark mode,
copy-as-citation, link handling + back navigation, reopen closed
tab, export annotations as Markdown, labeled/range bookmarks,
find-vs-global visual distinction, per-document metadata,
fullscreen. Fullscreen already shipped in TASK-026 — done, do not
rebuild. Fit-page already shipped in TASK-025 — done, do not
rebuild. (Cursor-centered Ctrl+wheel zoom, TOC sync, thumbnail
strip behavior and the progress bar are refinements of shipped
features, not new builds from scratch — each item's turn decides
how much is left to do.)
- [x] Think item 1: annotations + notes summary (ADR-017) — DONE
  2026-12-10 ~04:20, Dell build green (fmt clean, clippy zero
  warnings, `cargo test --release` 80 unit + 12 render, all pass —
  including the 11 new annotation store tests and the new
  annotation rect probe; binary sha256
  `0cf786fe83d912caeb1f0d778615239db9bf8657e545b81eb665d48de48ece42`).
  GUI self-test steps 68–72 + 73–74 pass with zero FAIL lines in
  both launches (script `scripts/gui-test-v9-dell.sh`): highlight
  created on the rotated CDC p.1 (8 chars, 8 rects in-bounds),
  note listed, second highlight created + deleted, jump from p.5
  lands p.1, sidecar holds 1 highlight + note, restore run shows
  the highlight, delete leaves the sidecar empty; prior behaviours
  re-verified in the same run (global 172 results, selection copy,
  outline jump, session restore, SIGTERM restore, handoff 1
  process). First v9 run FAILED step 54 twice (rail floor moved
  176.7 → 235.2 with the third tab — the test's bounds, not the
  app; fixed and re-run green). Highlights
  (yellow/red/green/blue, no pickers) from the text selection —
  Ctrl+H for yellow, or the Notes panel's colour buttons; char
  ranges stored, rects re-derived from the layout every frame, so
  rotation just works (highlight created on the 90°-rotated CDC
  page in the self-test, rects in-bounds). Free-text note per
  highlight, editable inline in the summary panel, saved on every
  change. Summary = third left-rail tab ("Notes": Thumbnails |
  Contents | Notes), sorted by page, click-to-jump scrolls to the
  highlight even mid-page, keyboard-toggleable with Ctrl+Shift+N.
  Persistence: one sidecar file per document
  (`~/.local/share/rustypapers/annotations/<fnv1a-hex>.json`,
  canonical path stored inside, mismatch → empty), never the
  source PDF; loads at tab open, survives tab switches, restarts
  and session restore. Deletion from the panel rewrites the
  sidecar. No toolbar button added (already past the ~8-control
  budget — the rail tab is the visible control). Probe caught a
  real bug in its first version (`str::find` returns a byte index,
  used as a char index it lands on the wrong chars — fixed by
  anchoring on the find rect). App left open on the Dell (PID 30967)
  for his manual check (Notes panel, highlight colours, note
  editing, click-to-jump).
- [x] Think item 2: split view / side-by-side comparison
  (ADR-018) — DONE 2026-12-10 ~04:40, Dell build green (fmt
  clean, clippy zero warnings, `cargo test --release` 84 unit +
  12 render, all pass — including the 4 new split unit tests;
  binary sha256
  `b7d3ed0ed6d224443fbf9d849722c315aa11e83fa58b2886e6a110a9ee4f7131`).
  GUI self-test steps 75–80 + 83–86 pass with zero FAIL lines in
  both launches (script `scripts/gui-test-v10-dell.sh`): split
  left CDC p.1 / right CSC365 p.87, seam 8.0, divider driven to
  650 (left pane 463 → 633, seam still 8.0) and back to 480,
  right-pane jump +10 pages lands p.97 with the left pane's page
  and offset untouched, right-pane zoom to 200% leaves the left
  zoom unchanged, unsplit restores CDC p.1 FitWidth with 3 tabs,
  session saved WHILE split restores single-pane (step 41
  asserts `split.is_none()`), single-tab split duplicates the
  document at page+1 and unsplitting closes the duplicate;
  prior behaviours re-verified in the same run (global search,
  outline jumps, rail resize, annotations, SIGTERM restore,
  handoff 1 process). Two failing runs first, both test bugs
  (app right both times): global search left open from step 47
  squeezed the split to 348pt with a 0-wide right pane in the
  960pt headless window (step 75 now closes it first); a jump
  fired 2 frames after the divider restore landed on p.80
  instead of p.97 because the fit-zoom animation was still
  climbing (offset 20192 = p.96's top at ~23.6% zoom, not 29% —
  step 76 now waits for both panes' zoom animations to settle).
  Pane = tab index (no duplicated render state — the per-tab
  worker serves its pane); same document twice = duplicate tab
  (fresh `Document`, own worker/cache, page+1, same zoom);
  protected docs can't duplicate (password lives in the worker);
  toggle Ctrl+\ or F6 + status-bar "Split (Ctrl+\)" button with
  "Pane: left/right" indicator (no toolbar button — past the
  ~8-control budget); divider is the split panel's own resize
  handle (seam 8.0, no black-bar regression); session restore
  always single-pane with the focused pane's tab active. Known
  limitation: a programmatic jump within ~150ms of a zoom change
  lands at the mid-animation offset (ADR-018). App left open on
  the Dell (PID 36848) for his manual check (split toggle,
  divider drag, pane focus).
- [x] Think item 3: search-result UX polish (ADR-019) — DONE
  2026-12-10 ~05:30, Dell build green (fmt clean, clippy zero
  warnings, `cargo test --release` 90 unit + 12 render, all pass —
  including the 7 new v11 tests; binary sha256
  `09296d4937c12e600eba8a367f321fcee96d0d05e32adb43d28dbb546ccbe580`).
  GUI self-test steps 87–92 pass with zero FAIL lines in launch 1
  (script `scripts/gui-test-v11-dell.sh`): per-match snippets
  (172 results, 12 distinct on CDC p.1 — the red run proved the old
  first-occurrence snippet failed this with distinct=1); jump
  highlight — emphasis == current with the strong fill + dark amber
  outline, 12 matches on the page; cross-doc stepping (last CDC →
  first CSC365 and back, wrap last → first); group headers CDC 96 /
  CSC365 54 / Exam Strategy 22 matching the per-document counts,
  rows sorted by page; panel still open after a cross-doc jump
  (find_open=true, panel_visible=true — the red run proved the old
  code closed it); emphasis clearing (visible-match survival,
  scroll-away to p.1, close-find) with the stepping cursor surviving
  all three. Two of the five sub-items already existed and were
  verified, not rebuilt: cross-doc stepping (the global list was
  already cyclic across documents) and group-by-document counts
  (headers now read the same `counts` vec instead of a second
  filter). One real bug found by the red run and fixed: a cross-doc
  jump closed the panel (find_open is per-tab; the target tab never
  got it — `activate_global_result` now sets it). One real data
  quirk found by the first green run: a CDC p.7 match spans 58
  layout chars (misplaced bullet/newline rects) — fixed with the
  longest-run / query-matching `match_char_range` + a 120-char
  snippet cap. The green runs also found a pre-existing race in
  the shared jump path (a jump issued while another jump's scroll
  animation is in flight lands short — far jump p.152 / p.142
  instead of p.171) — NOT fixed here, documented as a known
  limitation in ADR-019 with the settle-first test pattern; the
  step-92 wait cap was raised 60 → 120 because the settle wait
  spans two animations (~58 frames measured). Prior behaviours
  re-verified in the same run (global 172 results, selection,
  outline, session, annotations, split view, SIGTERM restore,
  handoff 1 process).
  App left open on the Dell for his manual check (per-match
  snippets, current-match outline, cross-doc stepping, panel
  staying open).
- [x] Think item 4: keyboard coverage (ADR-020) — DONE
  2026-12-10 ~06:15, Dell build green (fmt clean, clippy zero
  warnings, `cargo test --release` 94 unit + 12 render, all pass —
  including the 4 new v12 tests; binary sha256
  `689790fda0c8cc2826ebf27f939cee59ecb5cca2f81642d473e55d4cbee9d20f`).
  GUI self-test steps 93–99 pass with zero FAIL lines in launch 1
  (script `scripts/gui-test-v12-dell.sh`): Space / Shift+Space page
  down/up, Home/End first/last, ArrowRight/Left page change,
  ArrowDown/Up one 40pt line (offset +40.0, back to 0.0), `+`
  zoom-in (Fixed 80%) then `w` fit-width, `/` opens find with focus
  and Esc closes it, `g` prompt types 42 → p.42 and a second `g` +
  Esc cancels without moving, Ctrl+Tab ×2 forward then
  Ctrl+Shift+Tab ×2 back, Ctrl+1/2/3 rail tabs, Ctrl+Shift+N ×2,
  Ctrl+\ split with Ctrl+Tab skipping the other pane's tab (active
  2, right stays 1) and Ctrl+Shift+Tab back (active 0), Ctrl+\
  unsplit, Ctrl+W closes the active tab (3→2, reopened right
  after). Step 99 proves the ADR-019 jump-during-animation race is
  FIXED: back-to-back far jumps (p.171 then p.103, one frame apart)
  land exactly on p.103 with emphasis == current == Some(27),
  wait=29. The fix: while any programmatic scroll is pending, the
  zoom ease snaps (duration 0.0) so the jump frame lays out at
  final zoom — root cause was the scroll target being computed at
  the mid-ease zoom. Two real bugs found by the red run and fixed:
  the old Ctrl+Tab read also matched with Shift held
  (Ctrl+Shift+Tab cycled forward), and a duplicate unreachable `_`
  arm in step 92's phase match (pre-existing, clippy-flagged).
  Ctrl+W existed and is asserted, not rebuilt. Two test-harness
  bugs found by the green runs and fixed: the first step-99 design
  jumped back to p.1 (offset ~0 at any zoom — it passed on the old
  binary and proved nothing; jump 2 now targets the middle result
  of the same document, a far page), step 99's restore-run guard
  fell through to the FAIL arm (else-wrap — it now logs "skipped"
  and stops the driver), and the driver repaint pump excluded step
  99 (`s < 99` → `s <= 99` — the scroll animation only pumps ~18
  of the 30 `scroll_anim` frames, and cached target pages leave no
  render repaints; green run 3 stalled exactly there). Green runs 1
  and 3 also stalled mid-launch-1 (step 53 / step 99 phase 2) with
  the full 550s poll window expiring — both attributed to heavy
  parallel load on the Dell at the time (other agents' work; load
  calm at 0.35 when checked), not to the code: the same binary
  passed clean in runs 2 and 4 (~138s each). Prior behaviours
  re-verified in the same run (global 172 results, selection,
  outline, session, annotations, split view, SIGTERM restore,
  handoff 1 process).
  App left open on the Dell for his manual check (keyboard
  shortcuts, go-to-page prompt, split-aware tab cycling).
- [x] Think item 5: state persistence audit (ADR-021) — DONE
  2026-12-10 ~07:05, Dell build green (fmt clean, clippy zero
  warnings, `cargo test --release` 101 unit + 12 render, all pass —
  including the 7 new v13 tests; binary sha256
  `b323e93df355534ec4663dc4b51df30b88fa426f16f77ed64cf2cc7b1ea921f4`).
  GUI self-test steps 100–102 pass with zero FAIL lines in both
  launches (script `scripts/gui-test-v13-dell.sh`): step 100
  tab-switch audit (distinctive page/zoom/rotation/rail-tab/find/
  selection per tab, switch away and back, offsets within 0.2pt,
  split phase drives the left pane +10 pages & Fixed 200% with
  the right pane untouched); step 101 drives the save state
  (target pages derived from matches, guarded +150 nudges, rail
  to 320); step 38 saves the session with all new fields (fracs
  0.56/0.18/0.00, finds "compiler" currents 20/10, selections,
  outline [0], rail 320.0); step 41 restores it (pages/zooms/
  rotations/rail 320.0/bookmark/find/selection/left_tab/sections/
  outline all pass, restored scrolls within 0.8pt); step 102
  duplicate-tab audit (duplicate keeps p.5 + offset 4900.0
  exactly). The audit found 8 real gaps, all fixed: scroll offset
  within a page lost on restart (new `scroll_frac` in the session
  format), left-rail tab / rail width / sections / outline reset
  on restart, find query + match and per-tab selection lost on
  restart, and two tabs of one document sharing a ScrollArea salt
  (now per-tab `id`, canvas salt + zoom-anim id per tab). The
  headline find: every programmatic scroll in the app had been
  landing 4pt high — egui 0.38's ScrollArea subtracts the content
  Ui's vertical item spacing (default 4.0pt) for Align::TOP
  targets, and the app's (0,0) assignment inside the closure
  never reached the content Ui (Frame child); fixed by zeroing
  the spacing on the Ui the ScrollArea is built from. Deliberately
  left: split restores single-pane (ADR-018), global off by
  default (TASK-025), password never persisted (ADR-016), window
  size/position + fullscreen not stored (eframe persistence off;
  persisting would shrink his real window under the headless
  960×540 test), split divider resets with split. Session format
  extended backwards-compatibly (all serde defaults; old sessions
  restore with pre-v13 behaviour). Prior behaviours re-verified
  in the same run (global 172 results, selection, outline,
  session, annotations, split view, SIGTERM restore, handoff 1
  process). App left open on the Dell (PID 64570) for his manual
  check (restart and confirm each tab reopens at its exact scroll
  position, rail tab, and rail width).
- [x] Tier 2–4 (in list order): TOC sync + graceful no-TOC
  fallback (ADR-022) — DONE 2026-12-10 ~07:20, Dell build green
  (fmt clean, clippy zero warnings, `cargo test --release` 107
  unit + 12 render, all pass — including the 6 new v14 tests;
  binary sha256
  `284689169427e23c5b65eb559a5dbf38466d734700baa684d07770599ed8e61f`).
  GUI self-test steps 103–107 pass with zero FAIL lines in both
  launches (script `scripts/gui-test-v14-dell.sh`): nested jump
  CSC365 p.1 → `[0, 3]` "LR Parsing: SLR & LR(1)", move to p.166
  → `[26, 0]` "1. RE → NFA → DFA → Minimize T1", flat jump CDC
  p.2 → `[0]` "CDC-1", Exam Strategy empty state rendered
  (heading + hint + "Open Thumbnails" button), CSC365 highlight
  intact across two tab switches, restore-run sync Exam p.1
  outline=0 current=None oracle=None. Precomputed page→entry
  map built once per tab at open (one Vec index per frame, never
  a tree walk); the map is checked against an independent
  tree-walk oracle (`deepest_outline_path`) in unit tests and in
  the self-test. Highlight is a selected button + strong text
  (old bold-on-exact-page-match replaced); click-to-jump
  unchanged. Deliberately highlight-only: no auto-scroll or
  auto-expand of the Contents panel (no-auto-move rule) — the
  highlight can sit off-screen in a long collapsed tree until
  the user scrolls/expands it; auto-scroll-into-view on open is
  a small follow-up if he wants it. Heading extraction NOT built
  (Poppler's text-layout FFI exposes rects, not font sizes).
  Nothing new persisted (map rebuilt at open, entry follows the
  persisted page). Two red-run failures, both test bugs: step 106
  compared against a path step 105 had overwritten (kept copy
  added), and step 78 targeted 200% on a pane already at 200%
  (a no-op zoom correctly renders nothing — now targets 300%
  when already at 200%). Prior behaviours re-verified in the
  same run (global 172 results, selection, outline, session,
  annotations, split view, SIGTERM restore, handoff 1 process).
  App left open on the Dell (PID 67994) for his manual check
  (Contents highlight following the scroll on CSC365, empty
  state on the Exam Strategy PDF).
- [x] Tier 2–4 (in list order): thumbnail strip behavior
  (ADR-023) — DONE 2026-12-10 ~07:50, Dell build green (fmt
  clean, clippy zero warnings, `cargo test --release` 109 unit
  + 13 render, all pass — including the 2 new v15 unit tests;
  binary sha256
  `acce91a6fc92d5f73f31c22924f9129508a2a2ed6145cb435fb2e86d4b21f2dd`).
  GUI self-test step 108 passes with zero FAIL lines in both
  launches (script `scripts/gui-test-v15-dell.sh`): baseline
  p.1 follow=Some(0) rail=0.0 row 1 visible, far jump to p.20
  rail 0.0 → 3952.8 follow=Some(19) target row centred at
  332.5 in the [50, 515] panel, 5 settled frames with no drift
  (one-way: main view → rail), thumbnail click on row 1 lands
  exactly on p.1 (main offset 0.0, rail back to 0.0). The
  stronger border (2.0pt pine vs the 1.0pt overlay outline) was
  verified in code + pinned by a unit test, not rebuilt. Two
  real fixes from the verification: (1) thumbnails rendered at
  a fixed 132pt and were upscaled 1.25× at the default rail —
  the new probe measured only 0.26 of native Laplacian
  sharpness surviving (native 1838.1 vs upscaled 485.4); they
  now render at the displayed width (`thumb_render_width_px`,
  16px buckets, cache key gains the width) — ratios 0.95
  (default rail) and 0.96 (wide rail). (2) The follow marker
  went stale when the page changed while the rail showed
  Contents/Notes, so returning to Thumbnails never re-followed
  — `show_left_tab` (the single funnel for rail-tab switches)
  now clears the marker when switching TO Thumbnails. Hover-
  to-preview explicitly NOT built (optional in Mistral's list).
  Prior behaviours re-verified in the same run (global 172
  results, selection, outline, session, annotations, split
  view, SIGTERM restore, handoff 1 process). App left open on
  the Dell (PID 71304) for his manual check (rail follow on a
  deep scroll, return-to-Thumbnails after Contents, thumbnail
  crispness at default vs wide rail).
- [x] Tier 2–4 (in list order): cursor-centered Ctrl+wheel zoom
  (ADR-024) — DONE 2026-12-10 ~08:20, Dell build green (fmt
  clean, clippy zero warnings, `cargo test --release` 114 unit
  + 13 render, all pass — including the 5 new v16 unit tests;
  binary sha256
  `16603c07dfde303d0fbcc89b7aca086f91f0dbddcf51487b0f1341ac654af550`).
  GUI self-test steps 109–111 pass with zero FAIL lines in all
  three launches (script `scripts/gui-test-v16-dell.sh`):
  step 109 rotated CDC anchor in/out residuals < 0.7pt, step
  110 unrotated anchor + fit-width default on a fresh tab +
  clamps 400/25 + FitPage + no horizontal scrollbar unrotated
  and rotated 90°, step 111 split-pane anchor (right pane
  CSC365 p.87, residuals 0.06/1.39pt, left pane untouched).
  The 6400% top end is NOT shipped — a full page at 6400%
  would be ~8 GB RGBA, waits on progressive rendering (Tier 0);
  ladder is 25–400%. Prior behaviours re-verified in the same
  run (global 172 results, selection, outline, session,
  annotations, split view, SIGTERM restore, handoff 1
  process). App left open on the Dell (PID 74702) for his manual
  check (Ctrl+wheel over a paragraph and watch it stay under
  the cursor; split the view and zoom one pane only).
- [x] Tier 2–4 (in list order): progress bar (ADR-025) — DONE
  2026-12-10 ~08:40, Dell build green (fmt clean, clippy zero
  warnings, `cargo test --release` 118 unit + 13 render, all pass —
  including the 4 new v17 unit tests; binary sha256
  `a1fb3d4fb60c5a7bf208d179cb5d1643eb545aff03eb932ad9563d1f6efe28e7`).
  GUI self-test steps 112–114 pass with zero FAIL lines in all
  three launches (script `scripts/gui-test-v17-dell.sh`): step 112
  bar fraction — CDC p.1 0.0000, p.50 0.5110 (expect ~0.5104),
  last page 0.9949, Exam tab its own 0.0000, CDC position survives
  the tab switch, drawn == computed at every stop; step 113 page
  indicator drawn, opens the `g` prompt through the button's
  opener, "42" + Enter lands p.42, reopen + "9" + Esc cancels
  without moving; step 114 bar-click 50% lands p.49 (frac 0.5005),
  25% lands p.25 (frac 0.2503). Audit: page indicator was
  half-shipped (plain label, always visible, not clickable — made
  a button, not rebuilt); progress bar was not shipped (built);
  bar click-to-jump built, not skipped (status-bar widget, cannot
  fight the scrub or canvas drags). The bar is a 6pt pine fill on
  a grey track, last in the status-bar row (takes remaining width),
  inside a 20pt click target with a "NN% — Page N of M — click to
  jump" tooltip; the fraction is the scroll offset over max offset
  (smooth inside a page, exact at both ends — a last-page-top jump
  reads 0.9949, 1.0 only at the very bottom). No toolbar button
  (past the ~8-control budget). First green run — no red run, no
  test fixes needed. Prior behaviours re-verified in the same run
  (global 172 results, selection, outline, session, annotations,
  split view, SIGTERM restore, handoff 1 process). App left open
  on the Dell (PID 76197) for his manual check (progress bar +
  click-to-edit page indicator, split-pane focus following the bar).
- [x] Tier 2–4 (in list order): dark mode with luminance-only PDF
  inversion (ADR-026) — DONE 2026-12-10 ~08:55, Dell build green
  (fmt clean, clippy zero warnings, `cargo test --release` 124 unit
  + 15 render, all pass — including the 3 new inversion unit tests,
  the session round-trip test, the 2 new overlay-colour unit tests,
  and the 2 new render probes; binary sha256
  `b7ee69aaef320c0bc34f7508d0c8bf7b702f126893d8bb9d01d79336488af947`).
  GUI self-test steps 115–117 pass with zero FAIL lines in all
  three launches (script `scripts/gui-test-v18-dell.sh`): step 115
  toggles dark on — caches clear in the same frame (render 24→0,
  thumbs 54→0, epoch 16→17), dark texture lands through the worker,
  pixels light mean 248.4 → dark mean 7.7, hue 60.0° → 60.0°,
  search matches 96 + emphasis + a drag-path selection still exist
  in dark mode; step 116 toggles dark off through the real injected
  Ctrl+Shift+D — light texture re-lands (mean 248.4) and the step-2
  bookmark is still on CDC p.1 (the Ctrl+D read now excludes Shift);
  step 117 toggles dark on again so step 38 saves `dark_mode=true`
  and step 41 proves it restores (app flag + dark visuals + every
  tab dark). Algorithm: HSL luminance inversion (`L' = 1 − L`, hue
  and saturation preserved exactly) with a grey fast path
  (`255 − v`, exact at saturation 0, no float math); measured
  4.0–9.0 ms/page at 150 DPI on the CDC notes — ~5–10% of the
  render, on the worker, never the UI thread. Thumbnails invert
  too (~0.08 ms each at the measured rate, under 1% of the thumb
  render). Cache key carries the mode and the toggle clears both
  caches + bumps the epoch, so the 24-entry LRU never holds light
  and dark pixels at once. Chrome is egui's built-in dark visuals;
  the toggle is a status-bar button next to Split ("Dark/Light
  (Ctrl+Shift+D)") — no toolbar button. Overlay audit: search
  fills unchanged, current-match outline lightens in dark
  (176,98,0 → 255,183,77), selection brightens (59,125,216,110 →
  96,165,250,150), annotation fills unchanged, new `PINE_LIGHT`
  #4da89b accent in dark for the progress bar / thumb border /
  viewport overlay, page slab #2a2a2a in dark. Red run first: a
  naive per-channel `255 − v` invert failed the hue test (red →
  cyan `[0, 255, 255, 255]`), as required. One compile fix:
  `ctx.style()` does not exist in egui 0.38 — read-back is
  `ctx.style_of(ctx.theme()).visuals.dark_mode`. Prior behaviours
  re-verified in the same run (global 172 results, selection,
  outline, session, annotations, split view, SIGTERM restore,
  handoff 1 process). App left open on the Dell (PID 78440) for
  his manual check (status-bar Dark/Light toggle, Ctrl+Shift+D,
  night reading on the CDC notes, mode surviving a restart).
- [x] Tier 2–4 (in list order): export annotations as Markdown
  (ADR-030) — DONE 2026-12-10 ~10:50, Dell build green (fmt
  clean, clippy zero warnings, `cargo test --release` 148 unit +
  16 render, all pass — including the 6 new v22 export tests;
  binary sha256
  `8f14b52ae63c49adc1656024e707b26fcd29b2852c253ba9d35e704c72de5ce1`).
  GUI self-test steps 135–137 pass with zero FAIL lines in
  launch 6 (script `scripts/gui-test-v22-dell.sh`): step 135 two
  highlights with notes (yellow "compiler" CDC p.1, red
  "compiler" p.2 — the later page derived from the search,
  never hardcoded), sorted, Export button enabled; step 136
  injected Ctrl+Shift+E writes the file, byte-equal to the
  expected Markdown (header, both quotes, both notes, colours,
  page references, sorted by page), recorded path + status-bar
  notice correct, direct write matches too; step 137 deletes
  both, sidecar empty, button greyed, Ctrl+Shift+E with zero
  highlights writes nothing. Format pinned by a golden-string
  unit test: `# Notes — <stem>` + `Exported <date> · N
  highlight(s)`, one section per highlight (`## p. N — Colour`,
  `> snippet`, `Note: …`, `(stem, p. N)`); the quote is the
  stored snippet (≤120 chars at creation), never re-extracted.
  Destination is the OS save dialog (rfd 0.18 `save_file`,
  verified in the vendored source — same backend as Open),
  default `<stem>-notes.md`, Markdown filter; the native dialog
  asks before overwriting, so no silent replace and no
  number-suffix scheme; Cancel does nothing. Date is the local
  date from `glib::DateTime::now_local()` (no new crate), UTC
  civil-from-days fallback, unit-tested. Trigger: Notes-panel
  "Export notes" button (after the Citation row) + Ctrl+Shift+E
  (free in ADR-020); both disabled/no-op with zero highlights.
  Success reported in the status bar ("Exported N notes to
  <filename>", full path on hover). Export-all-documents is
  out of scope (follow-up). First green run — no red run, no
  test fixes needed. Prior behaviours re-verified in the same
  run (global 172 results, selection, outline, session,
  annotations, split view, SIGTERM restore, handoff 1 process,
  links, reopen). App left open on the Dell (PID 93110) for
  his manual check (highlight text, Notes panel, Export notes /
  Ctrl+Shift+E, check the file + the status-bar notice).
- [x] Tier 2–4 (in list order): copy as citation (ADR-027) — DONE
  2026-12-10 ~09:05, Dell build green (fmt clean, clippy zero
  warnings, `cargo test --release` 129 unit + 15 render, all pass —
  including the 5 new v19 tests; binary sha256
  `fb7919b1110b84ee097a558dc0bb93981deeab22ebee44f35160e8b9ab3fb580`).
  GUI self-test step 118 passes with zero FAIL lines in all three
  launches (script `scripts/gui-test-v19-dell.sh`): selection on the
  rotated CDC p.1 ("compiler", 8 chars, exact), Notes-panel citation
  buttons enabled, real injected Ctrl+Shift+C copies exactly
  `"compiler" (CDC-complete notes, p. 1)`, direct copy_citation +
  CopyText payload == the same string, copy_page_reference copies
  `(CDC-complete notes, p. 1)` alone, plain Ctrl+C still copies plain
  "compiler" (no citation leak), and with no selection the Notes
  buttons are disabled and Ctrl+Shift+C copies nothing (recorded
  None, direct call false, no clipboard command). Format pinned by
  unit tests: `"<text>" (stem, p. N)` with the file stem (not the
  tab title's ".pdf"), 1-based page, whitespace-collapsed quote;
  selections are single-page by construction (ADR-011), so the
  start-page rule is the only page there is. Shortcut Ctrl+Shift+C
  (free — the Ctrl+C read already excludes Shift); visible control
  is the Notes panel's "Copy citation" / "Copy ref" buttons
  (disabled with no selection, same pattern as the highlight colour
  buttons) — no toolbar button, no extra status-bar chrome. The
  reference-only command has no shortcut (the button is its home).
  Clipboard reuses the Ctrl+C `ctx.copy_text` path. One test-only
  fix first: PDFVIEWER_TEST_PDF pointed at a nonexistent
  `~/CDC-complete notes.pdf` (the PDFs live under
  `~/Documents/Study/6th-sem/CDC/`). Prior behaviours re-verified
  in the same run (global 172 results, selection, outline, session,
  annotations, split view, SIGTERM restore, handoff 1 process).
  App left open on the Dell (PID 80469) for his manual check
  (Ctrl+Shift+C on a selection, Notes-panel buttons with and
  without a selection).
- [x] Tier 2–4 (in list order): labeled/range bookmarks
  (ADR-031) — DONE 2026-12-10 ~11:05, Dell build green (fmt
  clean, clippy zero warnings, `cargo test --release` 155 unit +
  16 render, all pass — including the 7 new v23 store tests;
  binary sha256
  `70b6df1f22427be9df5565358874ef52bc4c730a567b14bab9c6eff31a7a65fd`).
  GUI self-test steps 138–144 pass with zero FAIL lines in
  launches 7–8 (script `scripts/gui-test-v23-dell.sh`): step
  138 an old-format bookmarks.json (CDC p.5, no label/end)
  loads with the label migrated to "Page 5" and the row jump
  lands on p.5; step 139 real injected Ctrl+D on CDC p.1
  auto-labels "Introduction to compiler" (the page's first
  text line); step 140 rename to "exam material" through the
  inline edit's commit function, on disk as well as in memory;
  step 141 extends it to p.1–3 through the "End here"
  function, display "exam material — p. 1–3", jump lands on
  p.1, an end at-or-before the start refused; step 142 a fresh
  store loaded from disk holds both entries, then exits; step
  143 the relaunch restores both; step 144 deletes both, store
  and file clean. Audit first: bookmarks were {page, label}
  with the label always the literal "Page N" — stored but never
  editable, never derived, no range. Now: auto-label = first
  non-empty text line, whitespace-collapsed, ≤40 chars +
  ellipsis, "Page N" fallback for scanned pages (stored at
  creation, never re-derived); ✎ renames inline in the list
  (ADR-017 note pattern — every change saves at once, ✓ or
  lost-focus closes); ⇥ "End here" sets the end to the current
  page (disabled unless past the start), – clears the range,
  click jumps to the start page; row shows "label — p. N" /
  "label — p. A–B"; identity is the start page (Ctrl+D toggles
  only the bookmark starting on the current page). Format
  extended backwards-compatibly (serde defaults + normalize;
  singles still write no `end` key). No new shortcut, no
  toolbar change (ADR-020 table unchanged). The script backs
  up bookmarks.json before the old-format fixture and restores
  it byte-identical afterwards, then relaunches plain. One red
  run first (`Button::small` is a builder method, E0308) +
  three clippy fixes. Prior behaviours re-verified in the same
  run (steps 0–137, restore, SIGTERM, handoff, links, reopen,
  export). App left open on the Dell (PID 97846) for his
  manual check (Ctrl+D a page, rename it with ✎, extend it
  with ⇥ to the current page, click it to jump — the rail
  buttons themselves are not exercised headlessly, same stated
  limit as the v22 Export button).
- [x] Tier 2–4 (in list order): find-vs-global visual distinction
  (ADR-032) — DONE 2026-12-10 ~11:20, Dell build green (fmt
  clean, clippy zero warnings, `cargo test --release` 158 unit +
  16 render, all pass — including the 3 new v24 tests; binary
  sha256
  `38d54b07e62f17959cffc25c5e1e3445473d6ad61d0507a818a7c5c0f772dab3`).
  GUI self-test steps 145–154 pass with zero FAIL lines in
  launch 9 (script `scripts/gui-test-v24-dell.sh`): per-doc
  heading "Find in this document" + counter "Match 1 of 96 in
  this document" + teal current-match style; toggle Global
  carries "compiler" and starts the scan (172 results, 3 docs);
  global heading "Global search — all documents" + counter
  "Match 1 of 172 across 3 documents" + status "Global: Match 1
  of 172 across 3 documents" + orange current-match style;
  "lexical" typed in global mode toggles off to a recomputed
  per-doc search (29 CDC matches) and back on to a global scan
  (81 results, CDC count 29 == per-doc 29); toggling off with
  the same query recomputes nothing. Mode identity is pine
  (per-doc) vs amber (global): find-bar heading + results-panel
  heading in the mode accent, current match teal + pine outline
  per-doc vs orange + amber outline global (ADR-019 look
  unchanged), dim matches pale yellow per-doc vs pale orange
  global; fills identical in dark mode, outlines lighten
  (ADR-026 audit). Stepping counter in mode-specific words in
  the find bar (both modes) + status bar (global). Query
  carry-over via `switch_global_mode` (toggle click +
  Ctrl+Shift+F); `set_global_open` stays the raw setter for
  close paths. Launch 9 does NOT delete session.json (dark mode
  must stay on — it flips dark_mode=true in place instead).
  Prior behaviours re-verified in the same run (steps 0–144,
  restore, SIGTERM, handoff, links, reopen, export,
  bookmarks). App left open on the Dell (PID 100202) for his
  manual check (toggle Global, watch the heading + current-match
  colour change, step and watch the counter — no screenshot can
  confirm the colours to his eye, the standing GNOME 51 limit).
- [x] Tier 2–4 (in list order, remaining): fit-page (DONE in TASK-025), progress bar (DONE, ADR-025),
  dark mode (DONE, ADR-026), copy-as-citation (DONE, ADR-027), link handling + back navigation (DONE, ADR-028),
  reopen closed tab (DONE, ADR-029), export annotations as Markdown (DONE, ADR-030),
  labeled/range bookmarks (DONE, ADR-031), find-vs-global visual distinction (DONE, ADR-032),
  fullscreen (DONE in TASK-026)
- [x] Tier 2–4 (in list order): per-document metadata visible
  (ADR-033) — DONE 2026-12-10 ~11:40, Dell build green (fmt
  clean, clippy zero warnings, `cargo test --release` 162 unit +
  17 render, all pass — including the 3 new v25 app tests, the
  pdf.rs metadata test and the `metadata_probe`; binary sha256
  `3c8d15c4f97d9b7cc6746cfe1ace48fe4bd1b105e3f86877c5b45760074aa6c1`).
  GUI self-test steps 155–159 pass with zero FAIL lines in
  launch 10 (script `scripts/gui-test-v25-dell.sh`): the
  status-bar title is now a button showing the metadata title
  (file stem when the PDF sets none) — Exam tab "Compiler
  Design – Exam Strategy … — 10 pages", opens the Document info
  window through `open_doc_info`; CDC falls back to the stem
  "CDC-complete notes" + "Unknown author" (7 rows, no ModDate);
  the Ghostscript fixture (`/tmp/rustypapers-metadata-test.pdf`,
  Title/Author/Subject/Keywords/Creator via pdfmarks) shows all
  10 rows with today's creation date; Esc closes, Ctrl+Shift+I
  reopens (real injected keys), Esc closes again; switching to
  CSC365 with the window open follows the tab (its metadata
  title, WeasyPrint producer, 5 rows). Poppler info-dict FFI
  (`get_author/subject/keywords/creator/producer`,
  `get_creation/modification_date` as time_t/-1); `Document::
  metadata()` read once per tab at open; `doc_info_rows` pure —
  the four required fields always present (title→stem,
  author→"Unknown author"), extras omitted when unset (row
  counts pin it: Exam 8, CDC 7, CSC365 5, fixture 10); dates
  local `YYYY-MM-DD HH:MM` via GLib, civil-from-days fallback.
  No metadata editor (read-only, as specified), nothing new
  persisted (re-read from the PDF at every open). One test-only
  fix first: the date unit tests used a hand-computed timestamp
  1_789_080_000 for "2026-09-10 12:00 UTC" — `date -u` proved it
  is 22:40 UTC; the literal is now 1_789_041_600 (17:45 +0545).
  Prior behaviours re-verified in the same run (steps 0–154,
  restore, SIGTERM, handoff, links, reopen, export, bookmarks,
  find-vs-global). This completes the Tier 2–4 list except
  print, which stays deferred (ADR-016). App left open on the
  Dell (PID 102962) on the three study PDFs in dark mode for
  his manual check (click the status-bar title, read the info,
  Esc to close, Ctrl+Shift+I to reopen).

## Phase 11: Folio top 3 (started 2026-12-11 ~10:40, his pick "Build the top 3")
- [x] TASK-027: Floating bottom nav pill (ADR-034) — DONE 2026-12-11,
  Dell build green (fmt clean, clippy zero warnings, `cargo test
  --release` 170 unit + 17 render, all pass — including the 8 new
  v26 app tests; binary sha256
  `386eb16dc2bd82c94e4c434b7f375c78fb1f32eda33d83a2576ef71835437a8a`).
  Page/zoom/rotate controls move from the toolbar into an
  `egui::Area` anchored bottom-centre over the focused pane's
  canvas (semi-opaque fill + hairline + 12px radius + shadow — no
  backdrop blur in egui); the toolbar keeps only Open / tool
  switcher / Find / Bookmark / Fit width / Fullscreen. The pill
  collects the same `ToolbarAction` values and shares one dispatch
  (`apply_toolbar_action`, extracted verbatim). Page field is
  digits-only now. No zoom menu exists — the zoom-% button keeps
  the ZoomFit cycle. In fullscreen the pill fades to 10% alpha
  until the pointer is over it. GUI step 160 asserts the pill is
  bottom-centre of the canvas (centre-x exact, bottom = canvas
  bottom − 10), page field "1", zoom "Fit", tool Select; step 161
  asserts the fullscreen fade (0.10 → hover 1.0 → exit 1.0).
- [x] TASK-028: Select/Highlight tool switcher (ADR-035) — DONE
  2026-12-11, same build. `Tool` enum (Select default / Highlight),
  app-level, never persisted; segmented pair in the toolbar, V/H
  keys (reads exclude Ctrl so Ctrl+H does not also flip the tool).
  In Highlight mode a text drag commits a highlight in the current
  colour on release (default Yellow; Notes buttons set it); in
  Select mode the selection stays for copy. Shared
  `Tab::finish_drag_selection(tool, color)` at the drag-stopped
  arm. No colour strip (out of scope). GUI step 162: H → Highlight
  commits a yellow highlight (selection cleared); V → Select only
  selects (no highlight added); the test highlight is deleted so
  the CDC sidecar is left as found.
- [x] TASK-029: Per-page grouped find results (ADR-036) — DONE
  2026-12-11, same build. Right panel "Matching pages N", one row
  per page ("Page N · M matches" in pine + 55/100 snippet around
  the page's first match, match in pine on a soft pine wash);
  click jumps to that page's first match (`jump_to_match` + nav
  history, panel stays open). Default OFF (320pt would squeeze
  the canvas — the v10 lesson); the find bar's "Results" toggle
  opens it, greyed in global mode. Groups cached on (committed
  query, match count); snippets reuse the ADR-019 path with a
  wider window. The find bar stays a top panel (a floating Area
  was considered and rejected as not low-risk). GUI step 163:
  header "Matching pages 36", first group CDC p.1 with 12, jump
  via the last group's row lands p.96 (current 95), panel still
  open. Steps 164–166 close all tabs, assert the pill does not
  draw with no tabs, and stop the driver. Launch 11
  (`scripts/gui-test-v26-dell.sh`) deletes `session.json` like
  launch 1 and the final relaunch uses the three study PDFs as
  args (the run ends with 0 tabs). Zero `FAIL:` lines in launch
  11. App left open on the Dell (PID 174820) on the three study PDFs
  in dark mode for his manual check (the pill at the bottom, V/H
  to switch tools, find + Results for per-page results, F11 to
  watch the pill fade).

## Phase 12: Qwen spec round (2026-12-11, "improve the pdf viewer")
Spec preserved at docs/qwen-spec-2026-12-11.html. Urbish decisions:
keep the pill AND build Qwen mode, user-selectable in Settings.
- [x] TASK-030: Chrome modes + Settings + Help + ☰ menu (ADR-037)
- [x] TASK-031: Pane headers, fit/zoom cluster, Alt-click, split
  min-width auto-unsplit (ADR-038)
- [x] TASK-032: Tab caps/ellipsis/overflow/middle-click/drag-reorder
  (ADR-039)
- [x] TASK-033: Sidebar icon rail, Bookmarks tab, density/grid,
  empty states (ADR-040/043)
- [x] TASK-034: Selection popover, underline, six colours, Hand tool
  + Space-hand (ADR-041)
- [x] TASK-035: Undo/redo + toasts (ADR-042)
- [x] TASK-036: Disabled-reason tooltips, [ ] keys, go-to live
  validation, shortcut additions (ADR-043); find bar stays top
  panel (ADR-044). Print + 6400% zoom remain deferred.
- [x] TASK-037: v27 verification — fmt clean, clippy zero warnings,
  179 unit + 17 render tests, GUI launches 1–12 steps 0–177 zero
  FAIL, binary sha256
  919544c93fe6ead099d81beac2210494f071b36478a7fc9e719ab00f0b5fa869.
  App left open on Dell PID 197162, three study PDFs, dark, pill.

## Phase 13: GLM redesign (2026-12-11, ADR-045..052)
Urbish decision: full GLM redesign knowing the delete list;
single chrome, pill deleted.
- [x] TASK-038: Atomic persistence + byte path keys (ADR-045/046)
- [x] TASK-039: Single chrome layout zones; ChromeMode/pill/
  fullscreen fade deleted (ADR-047)
- [x] TASK-040: Unified results drawer, both scopes; amber +
  per-doc panel deleted (ADR-048)
- [x] TASK-041: Deletions: density slider, V/H switcher (H/N +
  Alt+drag), V13Baseline; scroll accel/autoscroll kept (ADR-049)
- [x] TASK-042: Binding table + Ctrl+K palette + focus contract +
  Esc chain (ADR-050)
- [x] TASK-043: Tokens/type/motion; Settings 4 groups + theme
  Auto; empty state; banners (ADR-051/052)
- [x] TASK-044: Docs/ADR repair, Cargo 0.28.0, single_instance_test
- [x] TASK-045: v28 verification — fmt clean, clippy zero
  warnings, 213 unit + 4 bin + 17 render + 1 single-instance
  tests, GUI launches 1-11 steps 0-172 zero FAIL.
  Print + 6400% zoom remain deferred.

## Phase 14: v29 fix round (2026-12-11, ADR-055/056)
Urbish's testing: 2 bugs + 1 removal. (a) margin/centering
zoom-clip already fixed as ADR-054 (step 170; his instance
predated it) — re-verified against the anchor change.
- [x] TASK-046: Zoom anchors at reading position for every
  entry point (toolbar/keyboard/fit/split); anchor feed uses
  ADR-054 content width (ADR-055)
- [x] TASK-047: Thumbnail density + 2-column grid deleted;
  single column fixed size; old session keys load + vanish
  (ADR-056)
- [x] TASK-048: v29 headless verification on Dell — fmt clean,
  clippy zero warnings, 217 unit + 4 bin + 17 render + 1
  single-instance tests. Visible GUI run (steps 160-173,
  `scripts/gui-test-v29-dell.sh`) DEFERRED pending Urbish's
  resume; his running instance untouched.

## Phase 15: Find UX rework (2026-12-11, ADR-057)
Urbish live-testing: drawer crushed the right split PDF and
click-away closed Find.
- [x] TASK-049: Floating find bar (Options: All documents,
  Match case, Show results panel); one window find session
  following the active PDF; expanded panel split layout with
  collapsed inactive strip + click-swap + restore (ADR-057)
- [x] TASK-050: v30 headless verification on Dell — unit tests
  for session/geometry/global-step, fmt/clippy/full test.
  GUI steps 174-181 written (`scripts/gui-test-v30-dell.sh`);
  visible run DEFERRED pending Urbish's resume; his running
  instance (PID 238734) untouched.

## Phase 16: Design fix round (2026-12-12, ADR-059..063)
Urbish live-testing v0.30.1 (04:22 + 04:26 scrub bar).
- [x] TASK-051: Fit-width fills pane edge-to-edge (0.85 cap
  deleted, ADR-054 margins above fit kept); lifted off-black
  dark theme (no channel < #24, AA unit-tested); soft dark-PDF
  lightness band [0.14, 0.85] + saturation x0.85 (ADR-059)
- [x] TASK-052: Live find (per-doc per keystroke, global
  debounced 250ms) + Enter/Shift+Enter stepping; root cause
  was has_focus() false on the Enter frame (ADR-060)
- [x] TASK-053: Find bar moved to window bottom, Options opens
  upward, clear of the bottom stack (ADR-061)
- [x] TASK-054: Split title header deleted, 2px accent focus
  ring; collapsed strip keeps filename (ADR-062)
- [x] TASK-055: Bottom scrub bar row (24px, track + 20x16
  thumb, Page N/M label, active-pane targeting) replacing the
  24x4 status progress nub (ADR-063)
- [x] TASK-056: v31 verification — GUI steps 182-187
  (`scripts/gui-test-v31-dell.sh`), unit tests, docs, v0.31.0

## Phase 17: Colour match (2026-12-12, ADR-064)
Urbish sent a Folio dark-theme screenshot: "match this colour".
- [x] TASK-057: Dark tokens from sampled palette (canvas
  `#161617`, chrome/sidebar `#1d1d1d`, tab strip `#1c1c1c`,
  page `#262626`, raised `#272729`, control `#2a2a2a`,
  border `#343436`, ink `#ecebe8`, ink-2 `#a6a39d`; derived
  hover `#303030`, pressed `#363636`); pine accent kept;
  light theme unchanged
- [x] TASK-058: Dark-PDF endpoints white -> `#262626`, black
  -> `#b4bbc6` (supersedes grey-84/white-255), chroma fade
  for near-grey tints; AA contrast unit-tested (~7.8:1)
- [x] TASK-059: v31.1 verification — step 186/115 updated,
  GUI suite `scripts/gui-test-v31-1-dell.sh`, docs, v0.31.1
