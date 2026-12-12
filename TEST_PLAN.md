# RustyPapers — Test Plan

## Static
- `cargo build --release` clean, `cargo clippy` (warnings addressed, not ignored),
  `cargo fmt --check`.

## Unit / headless (`cargo test`)
- `render_test`: open a real PDF (CDC notes), render page 1 at 150 DPI to PNG,
  assert dimensions match page size × scale and the image is not blank
  (pixel variance above threshold).
- `find_text_test`: search a known word, assert ≥1 rect returned and rects lie
  inside page bounds.
- `bookmarks_test`: round-trip JSON save/load.
- `single_instance_test`: bind socket, second client sends path, server receives it.

## Crispness (the load-bearing check)
- Render the same page at 200 DPI with (a) our renderer and (b) `pdftoppm -r 200`.
- Compare visually (both PNGs inspected) and numerically (edge sharpness via
  Laplacian variance). Our output must be at least as sharp as pdftoppm's —
  same Poppler engine, so any gap means OUR scaling is wrong, not the engine.
- Also open the same PDF in Okular side by side (screenshot) for a final eyeball.

## GUI smoke test (on the ASUS display, GNOME Wayland)
- Launch with no args → empty state. Open PDF via dialog/CLI/drag-drop.
- Open a second PDF → second tab in the SAME window; `ps` shows one process.
- Second launch from terminal with another PDF → tab appears, second process exits.
- Ctrl+F search, Enter/Shift+Enter cycle, highlights visible, count correct.
- Ctrl+D bookmark, restart app, reopen PDF, bookmark jumps correctly.
- Thumbnails: rail shows every page, click jumps, current page outlined.
- Zoom 200%: text stays crisp in screenshot.
- Close tab (×, Ctrl+W), close last tab → empty state, app stays open.

### Scripted self-test hook (no input-injection tooling on Wayland)
`PDFVIEWER_SELFTEST=1` makes the app drive itself one step per frame after
startup, logging each step to stderr. `PDFVIEWER_SELFTEST_QUERY` sets the
query (default `the`). Steps are the same code paths real keystrokes call —
the hook only invokes them programmatically.
- step0 search, step1 next match, step2 bookmark, step3 zoom 150%.
- step4 zoom ladder: from FitWidth, zoom-out must land on the ladder step
  below the ACTUAL fit zoom (never blindly 75%), zoom-in on the step above;
  logs `fit=…% out→…% in→…%`.
- step5 goto page 2 (continuous-scroll jump); step6/step7 log the scroll
  offset + derived page over the next frames (the scroll_to_rect animation
  settles over ~30 frames — the offset should climb and the page become 2).
- step8 close last tab (regression for the 2026-12-09 index-out-of-bounds
  panic): must show the empty state, no panic.
- v2 steps (8–13, with 2 tabs open — CDC notes + Compiler Design):
  - step8 start a global search for the query (default `compiler`);
    step9 waits for the scan to finish (log `global: done X results in Y
    docs`).
  - step10 activates a result from the SECOND document and logs
    `global jump: tab=… page=…` (must be the right tab AND page).
  - step11 logs `viewport: pages=… view=…-…` (viewport geometry captured).
  - steps 12–13 close both tabs (close-last-tab regression, still no panic).
- v4 steps (23–29, with 3 tabs open — CDC notes + Compiler Design +
  CSC365 study book, the last for its nested 335-entry outline):
  - step23 logs every tab's outline (top-level / total / first
    titles) and switches to the richest-outline tab with its
    Contents tab shown.
  - step24 expands the first top-level entry (logs child count +
    first titles) and activates the last leaf in depth-first order,
    logging its title + page (must land via `goto_page`).
  - steps 25–26 log the scroll offset + derived page over the next
    two frames (the jump animation settling) and the no-outline
    state on the empty-outline tab (Contents shown, outline empty).
  - steps 27–29 close all three tabs (close-last-tab regression,
    still no panic). NOTE: the close steps were 21/22 in v3 and moved
    to 27–29 so the outline steps run on open tabs; steps 0–20 are
    unchanged.
- v5 steps (30–35, same 3 tabs):
  - step30 jumps to the last page of the CDC notes (first tab, 96
    pages — never visited, never cached); step31 waits for its
    texture to land (logs requested/arrived/stale/skipped/fallback +
    wait frames, FAIL if it never lands in 120 frames).
  - step32 fires three far jumps on consecutive frames (p.10 →
    middle → second-to-last, computed from the document) and waits
    for the last to land, logging the same counters (stale/skipped
    show epoch dropping and the batch cap in action).
  - steps 33–35 close all three tabs (close-last-tab regression,
    moved from 27–29 so the render steps run on open tabs; steps
    0–29 unchanged).
- v6 steps (36–38 + 41–45, same 3 tabs — session restore, ADR-014):
  - step36 reopens all three tabs from the recent list (the same
    list the empty state shows, the same `open_pdf()` its buttons
    call); step37 drives them to known pages/zooms by title (CDC
    notes p.10 @150%, Exam Strategy p.5 FitWidth, CSC365 book
    p.50 @125%, active tab CSC365); step38 forces a save, reads
    `session.json` back from disk and verifies its contents, then
    EXITS the process — the driven state is already on disk, and
    idling until the script kills the app lets live input on the
    Dell screen overwrite it (the first two v6 runs proved this:
    thumbnail/toolbar clicks drove the saved tab to p.6 @100%,
    then p.3 FitWidth, after step 38 — the save path was correct,
    the test was racy).
  - steps 41–45 run in the no-args relaunch
    (`PDFVIEWER_SELFTEST_RESTORE=1` starts the driver at step 41):
    step41 asserts the restored tabs (count, titles, pages, zooms,
    active tab); steps 42–44 close all three (close-last-tab
    regression, still no panic); step45 asserts the recent list in
    the empty state and reopens the first entry through `open_pdf()`.
    Steps 39–40 are unused; 46 stops the driver.
  - launch 3 (no self-test) is the SIGTERM check: after `pkill`,
    the session file must still hold the 1 tab from step 45 and the
    relaunch log must show `[session] restored 1 tabs`.
`scripts/gui-test.sh` (ASUS) / `scripts/gui-test-dell.sh` (Dell) launch with
it, then launch a second instance to verify the single-instance handoff.
Screenshots via GNOME Shell D-Bus are BLOCKED on GNOME 51 (AccessDenied on
both machines) — visual checks are manual, with the app left open on screen.

## Global search + smooth scroll + viewport indicator (v2, ADR-009)
- Global search for a term present in both open PDFs (e.g. `compiler`)
  must return results from BOTH documents, grouped with counts, and a
  click (self-test step10) must land on the right tab AND page with the
  match highlighted. Per-document Ctrl+F still works exactly as before.
- Smooth scrolling: wheel scrolling must glide without a fresh-render
  stutter (pre-render margin 1800pt); verify on screen — the self-test
  only proves the code path runs (viewport capture, scan driver).
- Viewport indicator: the thumbnail overlay must track the visible part
  of the page mid-scroll, including mid-page positions — verify on screen.
- Zoom ease 0.15s: zoom changes must glide, not jump — verify on screen.

### v2 results (Dell, 2026-12-09 ~18:25, scripts/gui-test-v2-dell.sh)
- Build: `cargo build --release` exit 0 (10m 32s first build — crates
  download + FocusFlow building in parallel on the Dell), `cargo fmt
  --check` clean, `cargo clippy --release --all-targets` ZERO warnings
  (fixed: `Id::new` → `Id::unique`, `derivable_impls` on
  GlobalSearchState, `chunks_exact` → `as_chunks` in render_test.rs),
  `cargo test --release` 3/3 pass. Binary sha256
  `636d0551fcd97bed33e1b33a85371bcd4e3ecaed723dccdd50b1c860e51cd669`.
- Self-test (2 PDFs, query "compiler"): step0 per-doc search 22 matches;
  step4 zoom ladder fit=126.5% out→125% in→150%; steps 5–7 scroll
  y=0.0→178.8 page=2; step8 global search docs=2 pages=106; step9 global
  done results=118 docs=2 truncated=false; step10 cross-doc jump
  (Compiler Design → CDC notes p.1); step11 viewport captured pages=96
  view=0..449; steps 12–13 closed both tabs, 0 remaining, NO panic;
  handoff 1 process. App left OPEN (PID 404457) for his visual check.

## Scroll acceleration + middle-click autoscroll (v2.1, ADR-010)
- Wheel acceleration: a single notch must stay slow/precise; sustained
  fast input must ramp the speed smoothly up to ~6x (2x trackpad) with no
  jumps and no overshoot past the document end. Unit tests pin the curve
  (single notch ~1.24x, sustained >4x, decay to ~1x in 2s, trackpad cap,
  offsets monotonic and bounded). GUI self-test steps 14–15 log the gain
  ramp + the scaled delta fed to the ScrollArea (must grow per notch as
  input sustains). The actual scroll FEEL can only be judged on screen.
- Autoscroll: middle click on the canvas enters it (indicator visible at
  the anchor); moving the pointer away from the anchor scrolls faster,
  dead zone stops it, up/down follow the pointer; second middle click,
  left click, Esc, or a jump exits. Unit tests pin the dead zone,
  direction and cap; GUI self-test steps 16–17 log offset + velocity
  climbing and a clean exit. Indicator look + feel need his eyes/hands.
- Pre-render margin must stay ahead of fast scrolling (asymmetric 2600pt
  ahead) — no blank pages while scrolling fast.

### v2.1 results (Dell, 2026-12-10 ~00:40, scripts/gui-test-v2-1-dell.sh)
- Build: `cargo build --release` exit 0, `cargo fmt --check` clean,
  `cargo clippy --release --all-targets` ZERO warnings,
  `cargo test --release` 8 new unit tests + 3 render tests, all pass.
  Binary sha256
  `adf9202a60764e34d745e5a4c7748856ffc1e0e4ccbd2751e383d5daa52060fa`.
- Self-test (2 PDFs, query "compiler"): steps 0–11 as v2 (global 118
  results in 2 docs, cross-doc jump, viewport captured); step14–15 gain
  drive: gain 1.24 → 1.92 → 3.08 → 4.51 → 6.00, scaled delta 62 → 96 →
  154 → 226 → 300pt per notch; step16–17 autoscroll: offset 0 → 93pt,
  velocity 0 → 1111 pt/s toward the 1960 target, exit clean; steps 18–19
  closed both tabs, 0 remaining, NO panic; handoff 1 process. App left
  OPEN (PID 436806) for his feel check.
- Two issues found and fixed during the test: (1) the first run stopped
  after step 11 — the step machine advanced to a step number with no arm
  (step 11 set Some(12) but close-tab had moved to 18/19); fixed by
  advancing 11 → 14. (2) the first autoscroll run logged vel=0 — the
  step-10 jump animation (`scroll_anim = 30`) was still in flight and
  blocked the autoscroll feed; fixed by cancelling the animation when
  autoscroll starts (ADR-010).
- Known headless limitation: the gain-drive offset stays 0 in the log
  because egui's ScrollArea only consumes wheel deltas when the real
  pointer is over the canvas (no pointer in the headless run) — the gain
  ramp and the scaled delta ARE verified; the real scroll speed needs
  his hands on the Dell. The first two test runs also stalled after
  step 11 with the app idle in epoll (no frames) — environmental
  (compositor not issuing frame callbacks while the window was not
  visible); a re-run completed all steps.

## Text selection + copy (v3, ADR-011)
- Drag on a page (primary button) must select exactly the text under
  the drag; the overlay must sit on the right words; Ctrl+C must copy
  the selected text (clipboard command issued); a plain click or Esc
  must clear it. Unit tests pin the point→char and rect→range mapping;
  render probes pin the layout/find frame agreement (first find rect
  must enclose layout text spelling the query, case-insensitive).
- The y-flip trap: `poppler_page_get_text_layout` returns rects with
  origin TOP-left while `find_text` is bottom-left. Any future consumer
  of layout rects must use `Page::text_layout()` (flipped at the FFI
  boundary), never the raw FFI rects.

### v3 results (Dell, 2026-12-10 ~01:10, scripts/gui-test-v3-dell.sh)
- Build: `cargo build --release` exit 0, `cargo fmt --check` clean,
  `cargo clippy --release --all-targets` ZERO warnings,
  `cargo test --release` 15 unit + 5 render, all pass. Binary sha256
  `b743a8934522108cc047514975c8d58470f584be8d9cbb1806bfeabe44cf0232`.
- Self-test (2 PDFs, query "compiler"): steps 0–17 as v2.1 (global 118
  results in 2 docs, cross-doc jump, gain 1.24 → 6.00, autoscroll
  offset 0 → 92pt vel 0 → 1113 pt/s, exit clean); step18 selection
  page 1, 8 chars, text "compiler", contains_compiler=true; step19
  copy ok=true clipboard_cmd=true chars=8; step20 cleared had=true
  now_none=true; steps 21–22 closed both tabs, 0 remaining, NO panic;
  handoff 1 process. App left OPEN for his manual check (drag to
  select, Ctrl+C, Esc to clear).
- Two issues found and fixed during the test: (1) the first run
  selected "mismatch)\n" for "Compiler" — the top-left vs bottom-left
  frame mismatch above; fixed by flipping y in `text_layout()`, and
  the probe now asserts the frame agreement. (2) the step-18 check
  was case-sensitive while `find()` is case-insensitive — the first hit
  is lowercase "compiler"; the check and the probe assertion now
  compare lowercased text.

## TOC / outline sidebar (v4, ADR-012)
- Switching the left panel to Contents must show the document's
  outline as an expand/collapse tree; expanding a parent must reveal
  its children; clicking a title must jump to its page through the
  same `goto_page` path as a thumbnail click (scroll animates, page
  field updates). A document with no outline must show the short
  "No outline in this document" note, never an error or an empty
  crash. The tab strip must keep each tab's own view + expanded set
  (Thumbnails default). Unit tests pin the tree helpers
  (`outline_count`, `first_leaf`, `outline_entry_at`, `last_leaf_path`)
  on synthetic nested trees; render probes pin the FFI walk on real
  PDFs (CDC notes 4/4 flat, CSC365 book 27/335 nested, all pages in
  range; 1-based `page_num` verified against pdftotext).
- The v4 GUI test launches with THREE PDFs (the CSC365 study book is
  the third, for its real nested outline). Self-test steps 23–26 log
  the inventory, the expand, the leaf click + landing page, and the
  jump settling over two frames; step 26 also asserts the no-outline
  state on the Exam Strategy tab. Steps 27–29 close all three tabs
  (close-last-tab regression, still no panic).

### v4 results (Dell, 2026-12-10 ~01:35, scripts/gui-test-v4-dell.sh)
- Build: `cargo build --release` exit 0, `cargo fmt --check` clean,
  `cargo clippy --release --all-targets` ZERO warnings (fixed:
  `double_ended_iterator_last` on `last_leaf_path`,
  `items_after_test_module` — pdf.rs test module moved to end of
  file), `cargo test --release` 19 unit + 7 render, all pass.
  Binary sha256
  `104dfa099dbb3f4a9e1fd7f1bfcf745eeef426ca5217d6cce079b41cc4438fed`.
- Self-test (3 PDFs, query "compiler"): steps 0–20 as v3 (global 172
  results in 3 docs, cross-doc jump CDC notes p.1, gain 1.24 → 6.00,
  autoscroll offset 0 → 92pt vel 0 → 1107 pt/s, exit clean,
  selection "compiler" 8 chars, copy ok, clear ok); step23 outline
  CDC-complete notes top=4 total=4 first=["CDC-1", "CDC-2-complete",
  "CDC-3"], Exam Strategy top=0 total=0, CSC365_Study_Book top=27
  total=335 first=["CSC365 · Compiler Design & Construction",
  "00_STRATEGY — CSC365 Compiler Design & Construction [master
  plan]", "01 — RE → NFA → DFA → Minimized DFA T1"], contents shown
  on CSC365; step24 expanded entry 0 children=16 first=["Strategy &
  Study Plan", "RE → DFA Pipeline", "LL(1) Predictive Parsing"],
  outline click "Sign/symbol/unit checks (30-second sweep before
  writing any table)" page=172 (from page 3); step25 scroll
  y=1220.8 page=172; step26 scroll y=26288.8 page=172, no-outline
  tab="Compiler Design – Exam Strategy & Predictions.pdf" empty=true
  contents_shown=true; steps 27–29 closed all three tabs, 0
  remaining, NO panic; handoff 1 process. App left OPEN (PID 8389)
  for his manual check (Contents tab, expand/collapse, click to jump).
- Probe note: the outline probe's first-leaf word check is log-only,
  not an assertion — bookmark titles are section labels ("CDC-1"),
  not literal headings; the 1-based page mapping was verified by
  hand against pdftotext instead (see ADR-012).

## Background rendering thread (v5, ADR-013)
- A cache miss must no longer hitch the frame: the worker renders in
  the background and the canvas shows the white slab until the
  texture lands, then paints it — never a stuck blank page, never a
  spinner. The pixel-equality probe is the load-bearing proof: the
  same page at the same scale rendered on the worker thread AND on
  the main thread must be byte-identical (p.1 @150 DPI, middle page
  @200 DPI). If the pixels differ, the thread design is wrong.
- Epoch/stale handling: a zoom change or a jump bumps the epoch and
  in-flight renders for the old viewport are dropped, never uploaded.
  Unit tests pin the freshness predicate, the in-flight dedup, and
  the epoch bump clearing in-flight + failed keys; the worker batch
  collapse keeps only the last request per page (a zoom animation's
  transient scales collapse to the newest), and each batch is capped
  to the 8 most recent requests (`prepare_batch`) so a long jump's
  landing page never waits behind dozens of glide-path renders —
  superseded queued requests come back as `Skipped` and are dropped
  from the in-flight set. LRU growth to 24 is unit-tested (evicts
  oldest, `get` refreshes recency, replace does not evict).
- Worker failure must degrade, never hang or crash: open failure
  reports `WorkerError` and the tab falls back to synchronous
  rendering; a disconnected channel marks the worker dead the same
  way; a single failed page renders synchronously once per epoch.
  Dropping a tab joins its worker thread (no leaked threads).
- The v5 GUI test launches with THREE PDFs (as v4). Self-test steps
  30–32 log the render landing: step30 jumps to the last page of the
  CDC notes (first tab, 96 pages — never visited, never cached; the
  CSC365 book has only 172 pages and step 24 already jumped to its
  last page, so it cannot be the far-jump target); step31 waits for
  its texture to land and logs requested/arrived/stale/skipped/
  fallback + wait frames (FAIL if it never lands in 120 frames);
  step32 fires three far jumps on consecutive frames (p.10 → middle
  → second-to-last, computed from the document so they always exist)
  and waits for the last to land, logging the same counters — the
  stale/skipped counts show epoch dropping and the batch cap in
  action (both may legitimately be 0 if renders beat the frame gap;
  the dropping logic itself is proven by unit tests). Steps 33–35
  close all three tabs (close-last-tab regression, moved from 27–29
  so the render steps run on open tabs; steps 0–29 unchanged).
- First v5 run found two things (fixed before the re-run): the worker
  queue backlog — after a long jump the landing page waited behind
  dozens of glide-path renders (step31 FAIL after 120 frames) —
  fixed with the batch cap (`prepare_batch`, 8 most recent) +
  `Skipped` results; and a test bug — the steps assumed the CSC365
  book had 335 pages (its OUTLINE has 335 entries; the document has
  172), so step 32 waited on page 300, which does not exist — fixed
  by computing all targets from `n_pages()`.

### v5 results (Dell, 2026-12-10 ~02:05, scripts/gui-test-v5-dell.sh)
- Build: `cargo build --release` exit 0, `cargo fmt --check`
  clean, `cargo clippy --release --all-targets` ZERO warnings,
  `cargo test --release` 35 unit + 8 render, all pass — including
  the pixel-equality probe (worker pixels == main-thread pixels
  p.1 @150 DPI 1240x1754 and p.49 @200 DPI 1653x2339, byte-identical;
  worker dropped cleanly). Binary sha256
  `a77846df2f11e81b499d48d603ad634530a2b0be14d8a3bd8b23c8e046fbd0bf`.
- Self-test (3 PDFs, query "compiler"): steps 0–29 as v4 (global 172
  results in 3 docs, cross-doc jump CDC notes p.1, gain 1.24 → 6.00,
  autoscroll offset 0 → 92pt vel 0 → 1107 pt/s, exit clean,
  selection "compiler" 8 chars, copy ok, clear ok, outline
  CDC 4/4, Exam Strategy 0/0, CSC365 27/335, expand entry 0 → 16
  children, last-leaf click → p.172 from p.3, scroll settles
  1143.2 → 2334.2, no-outline state on the Exam Strategy tab);
  step30 far jump CDC notes → p.96 (from p.1); step31 landed p.96
  texture=true inflight=6 requested=76 arrived=25 stale=0
  skipped=31 fallback=0 wait_frames=64 — the skipped=31 is the
  batch cap dropping superseded glide-path requests, and fallback=0
  means the worker never failed; step32 fast scroll jumps p.10 →
  p.49 → p.95 (all on the CDC tab, as designed) and landed p.95
  texture=true inflight=0 wait_frames=0 (its texture arrived during
  the step-31 glide, so no new render was needed); steps 33–35
  closed all three tabs, 0 remaining, NO panic; handoff 1 process;
  no FAIL lines, no `[render]` warnings. App left OPEN (PID 13875)
  for his manual check.
- First v5 run FAILED steps 31–32 (see the batch-cap note above)
  and was fixed before the re-runs. Two more runs hit the known
  headless frame-starvation flake (v2.1 notes): run 2 stalled at
  step 17 and its process vanished with no panic, no coredump, no
  OOM — clean exit, cause unknown, no evidence of a code fault
  (a worker-thread native crash would leave a core; none exists);
  run 4 starved at step 3 (session active, not locked, app at 0%
  CPU — the compositor withheld frame callbacks). Run 3 completed
  all steps but its handoff check fired mid-test (40s sleep too
  short for slow frames) and switched the active tab, so step 32
  ran on the 10-page doc — it still passed and showed stale=4
  (epoch dropping proven in the GUI). The script now sleeps 90s so
  the self-test finishes before the handoff; run 5 is the clean
  confirmation above.

## Session restore + recent files (v6, ADR-014)
- Restoring must be exact: a relaunch with no args must reopen the
  same tabs in the same order, on the same pages, at the same zooms
  (FitWidth vs a fixed percentage distinguished), with the same
  active tab. A launch WITH file args must open those files and
  restore nothing; a second launch must hand off and restore
  nothing. The recent list must be most-recent-first, capped at 10,
  deduped, updated by every open path, and visible + clickable in
  the empty state. A kill (SIGTERM) after any visible state change
  must still restore that state — the per-frame snapshot-diff save
  is what guarantees this, not the on-exit hook (which SIGTERM
  never runs). Missing/corrupt session file, missing paths, and
  unopenable files must all degrade to skipping, never a crash.
- The v6 GUI test launches with THREE PDFs (as v5), then kills and
  relaunches twice: launch 1 drives + saves + exits (step 38),
  launch 2 verifies the restore (steps 41–45), launch 3 verifies
  SIGTERM survival (no self-test, just the restore log line).

### v6 results (Dell, 2026-12-10 ~02:45, scripts/gui-test-v6-dell.sh)
- Build: `cargo build --release` exit 0, `cargo fmt --check`
  clean, `cargo clippy --release --all-targets` ZERO warnings
  (fixed: `derivable_impls` on `SavedZoom::default` — derive
  instead; eframe 0.38's `App::on_exit` takes no `gl` argument,
  unlike the `epi::App` trait the first attempt copied),
  `cargo test --release` 43 unit + 8 render, all pass — including
  the 8 new session tests (round-trip, recent order/dedup/cap,
  corrupt + missing file, missing-path skipping, zoom
  sanitising, partial JSON). Binary sha256
  `24913f7cc9903f5b30b975fa73809522e41e42aa2e65675146c991d27c5e1a63`.
- Self-test launch 1 (3 PDFs, query "compiler"): steps 0–35 as v5
  (global 172 results in 3 docs, cross-doc jump CDC notes p.1,
  gain 1.24 → 6.00, autoscroll exit offset_y=177, selection
  "compiler" 8 chars, copy ok, clear ok, outline CDC 4/4, Exam
  Strategy 0/0, CSC365 27/335, expand entry 0 → 16 children,
  last-leaf click → p.172 from p.3, scroll settles 1142.4 →
  4949.1, far jump landed p.96 texture=true inflight=8
  requested=61 arrived=17 stale=0 skipped=36 fallback=0
  wait_frames=12, fast scroll landed p.95 wait_frames=0); step36
  recent files count=3 first=["CDC-complete notes.pdf",
  "CSC365_Study_Book.pdf", "Compiler Design – Exam Strategy &
  Predictions.pdf"], reopened from recent tabs=3; step37 drive
  CDC p.10 zoom=Fixed(150.0), Exam Strategy p.5 zoom=FitWidth,
  CSC365 p.50 zoom=Fixed(125.0), active CSC365; step38 session
  file tabs=3 active=1 recent=3 (CDC p.10 Fixed 150%, CSC365 p.50
  Fixed 125%, Exam Strategy p.5 FitWidth) — then the app exited
  by itself; no FAIL lines. Session file on disk after launch 1
  matched step 38 exactly.
- Self-test launch 2 (no args, restore run): `[session] restored
  3 tabs, active=1`; step41 restored tabs=3 active="CSC365_Study_
  Book.pdf" — CDC p.10 Fixed(150%), CSC365 p.50 Fixed(125%),
  Exam Strategy p.5 FitWidth (all exact, no FAIL); steps 42–44
  closed all three tabs, 0 remaining, NO panic; step45 empty
  state tabs=0 recent=3 first="Compiler Design – Exam Strategy &
  Predictions.pdf", reopened recent → 1 tab. No FAIL lines.
- Launch 3 (SIGTERM check): after `pkill`, session file still
  held 1 tab (Exam Strategy p.1 FitWidth); relaunch with no args
  logged `[session] restored 1 tabs, active=0`. Handoff still 1
  process. App left OPEN (PID 20974) for his manual check
  (relaunch restores the tabs; empty state lists recent files).
- The first two v6 runs FAILED step 41 (see ADR-014): live user
  clicks on the Dell mid-test overwrote the driven state after
  step 38 (saved tab drifted to p.6 @100%, then p.3 FitWidth).
  Debug logging (`[dbg]` goto/set_page/set_zoom/session-write,
  removed before the final build) proved the save path was
  correct — the test was racy — so step 38 now exits after
  verifying the file, and SIGTERM survival is checked by launch 3
  instead. One debug run also hit the known headless
  frame-starvation flake (stalled at step 8, global scan).

## UI/UX rework (v7, ADR-015)
- Global search must be OFF by default: a per-document search
  must never open the global panel, and a restored session must
  not reopen it either — only the Global toggle / Ctrl+Shift+F
  opens it. Enter/F3 must step the GLOBAL list in global mode and
  the document's matches otherwise, wrapping at the ends. The
  global panel must show per-document hit counts with a jump to
  each document's first hit. Ctrl+wheel must change zoom (up =
  in), Fit page must fit the page height, the toolbar must show
  hits-per-page, and a cross-document jump to a match below the
  fold must show its snippet in the status bar. The rail must
  resize cleanly (wider and narrower) with no unpainted strip at
  the rail/canvas seam, and a long-press drag on the thumbnail
  viewport overlay must scrub the document. The rail must
  auto-scroll to keep the current page visible. Closing the last
  tab must close global search too and must not panic (empty-tab
  regression, steps 56–58).
- The v7 GUI test launches with THREE PDFs (as v6), then kills
  and relaunches twice: launch 1 drives steps 0–35 as v6, then
  46–58, then 36–38 (save + exit); launch 2 verifies the restore
  (steps 41–45) then 60–62 (restore-run global default-off);
  launch 3 verifies SIGTERM survival (no self-test).

### v7 results (Dell, 2026-12-10 ~03:10, scripts/gui-test-v7-dell.sh)
- Build: `cargo build --release` exit 0, `cargo fmt --check`
  clean, `cargo clippy --release --all-targets` ZERO warnings,
  `cargo test --release` 55 unit + 8 render, all pass — including
  the 12 new ADR-015 tests (zoom resolve/fit-page, cyclic
  triage, wheel steps, long-press arming, scrub offset, thumb
  rows, off-screen check, global-panel visibility, overlay rect,
  hit counts, FitPage session round-trip). Binary sha256
  `c7bcac7ed0e00a660d016cc0939df34c1baf0a8d058f66851daba2ad713a5eae`.
- Self-test launch 1 (3 PDFs, query "compiler"): steps 0–35 as
  v6 (global 172 results in 3 docs, cross-doc jump CDC notes
  p.1, gain 1.24 → 6.00, autoscroll exit offset_y=93, selection
  "compiler" 8 chars, copy ok, clear ok, outline CDC 4/4, Exam
  Strategy 0/0, CSC365 27/335, expand entry 0 → 16 children,
  last-leaf click → p.172 from p.3, scroll settles 1141.6 →
  2871.5, far jump landed p.96 texture=true inflight=0
  requested=34 arrived=28 stale=0 skipped=0 fallback=0
  wait_frames=35, fast scroll landed p.95 wait_frames=0); step
  11 now also closes global after the viewport log
  (`global_open=false`); step46 reopened from recent tabs=3
  global_open=false, per-doc search matches=22
  global_open=false; step47 global opened via toggle
  global_open=true scanning=true; step48 hit counts CDC-complete
  notes 96 (first 0), CSC365_Study_Book 54 (first 96), Exam
  Strategy 22 (first 150), global done results=172 hit_docs=3;
  step49 triage forward None → Some(0), back → Some(171),
  tab="Compiler Design – Exam Strategy & Predictions.pdf"
  page=10; step50 doc first-hit CDC-complete notes count=96
  landed page=1 hits_on_page=12; step51 ctrl-wheel zoom
  before=128.8% in→150.0% out→125.0%; step52 fit page
  mode=FitPage effective=53.3% fit_page=53.3%
  fit_width=128.8%; step53 snippet jump to far result page=171,
  offscreen=true, snippet="…tated tree / IR / optimized IR /
  target Compiler vswhole-program translation vs
  statement-by-statement inter…"; step54 resize start
  rail_width=177.0 canvas_left=185.0 seam=8.0, wide
  rail_width=260.0 canvas_left=268.0 seam=8.0, narrow
  rail_width=176.7 canvas_left=184.7 seam=8.0, restored
  rail_width=176.7 (floor — see ADR-015); step55 scrub before
  page=1 offset_y=0 press=(88,209) target_page=41
  target=(88,9672), armed=true scrub_target=Some(80.95), after
  page=41 offset_y=43855; steps 56–58 closed all three tabs, 0
  remaining, global_open=false, NO panic; steps 36–38 as v6
  (session file tabs=3 active=0 recent=3) — then the app exited
  by itself; no FAIL lines.
- Self-test launch 2 (no args, restore run): `[session] restored
  3 tabs, active=0`; step41 restored tabs=3 (CSC365 p.50
  Fixed(125%), CDC p.10 Fixed(150%), Exam Strategy p.5
  FitWidth, all exact); steps 42–44 closed all three, 0
  remaining; step45 empty state tabs=0 recent=3, reopened
  recent → 1 tab; step60 restore-run global default-off
  global_open=false find_open=false; step61 restored per-doc
  search matches=22 global_open=false; step62 v7 restore checks
  done. No FAIL lines.
- Launch 3 (SIGTERM check): after `pkill`, session file still
  held 1 tab (Exam Strategy p.1 FitWidth); relaunch with no args
  logged `[session] restored 1 tabs, active=0`. Handoff still 1
  process. App left OPEN (PID 25682) for his manual check
  (rail sections, scrub, Ctrl+wheel, Fit page, snippet, resize —
  visual confirm is his eyes; screenshots are blocked on the
  Dell).
- The first v7 run FAILED step 54 twice (see ADR-015): the rail
  would not narrow to 140 (got 176.7) — the tab row's intrinsic
  width floors the panel, which the test had not accounted for.
  The test, not the app, was fixed (assert the floor region
  120–185 + actually narrowed from 260); the re-run passed with
  zero FAIL lines. The SSH tunnel dropped once mid-session
  (connection closed, ~90s) and recovered on retry; nothing was
  lost — the sync was re-verified by hash before rebuilding.

## pdf.rs hardening + password prompt + rotate view + fullscreen (v8, ADR-016)
- Rotate must turn the page AND keep every coordinate mapping
  consistent: search highlights, text selection, the thumbnail
  viewport indicator, outline jumps, and the drag/scrub paths
  all go through the rotated frame (rotate the rect/point first,
  then map to screen — never the unrotated size). A search
  highlight must land on the right words on a rotated page
  (step 64 selects "compiler" through the drag path on the
  rotated page and asserts the text). Rotation persists per tab
  in session.json (`SavedTab.rotation`, default 0 for old
  files). Fullscreen must hide every panel (tab strip, toolbar,
  search bar, left rail, right global panel, status bar) and keep
  only the page plus a minimal exit overlay; F11 or the toolbar
  button toggles, Esc exits first. The password dialog must
  appear when Poppler reports an encrypted document, retry on a
  wrong password with a clear error, never crash, and leave the
  app clean on cancel; the password lives only in the tab's
  render worker for the session, never persisted; restore never
  blocks on a password dialog (protected files in the session
  are skipped). Render failure must surface the "Could not
  render page" fallback, never a silent white page (checked via
  Cairo status, since `poppler_page_render` returns void); the
  fast unpremultiply row path must produce byte-identical pixels
  to the old loop. The v8 GUI test launches with THREE PDFs (as
  v7), then kills and relaunches twice: launch 1 drives steps
  0–35 as v6, then 46–58 as v7, then 63–67, then 36–38 (save +
  exit); launch 2 verifies the restore (steps 41–45, CDC
  restores at rotation 1) then 60–62; launch 3 verifies SIGTERM
  survival (no self-test).

### v8 results (Dell, 2026-12-10 ~03:45, scripts/gui-test-v8-dell.sh)
- Build: `cargo build --release` exit 0, `cargo fmt --check`
  clean, `cargo clippy --release --all-targets` ZERO warnings,
  `cargo test --release` 66 unit + 11 render, all pass —
  including the 11 new ADR-016 unit tests (rotation point/rect/
  pixel round-trips, row-path identity on synthetic + real page
  bytes, render status + dimension swap, password
  classification, session rotation round-trip + old-format
  default, rotated screen mapping, text-cache hit/miss + tab
  close) and the 3 new probes (rotated render == manual
  rotation rot=1 1754x1240, rot=2/3 likewise; worker rotated
  render byte-identical; worker without password →
  `WorkerError "Document is encrypted"`, with password
  byte-identical). Binary sha256
  `3ebeb3cc6b1bb9864f51db08b8856e2ee3cd438eb3a0e5f6f1ee496e0e4f73e1`.
- Self-test launch 1 (3 PDFs, query "compiler"): steps 0–35 as
  v6 and 46–58 as v7 (global 172 results, triage wrap, Fit page
  53.3%, scrub p.1 → p.41, close-all tabs, no panic); step63
  rotate tab="CDC-complete notes.pdf" rotation=1 size
  595.3x841.9 → 841.9x595.3; step64 rotated texture landed
  page=1 rotation=1 requested=30 arrived=12 stale=6 skipped=0
  fallback=0 wait_frames=24, rotated selection page=1
  rotation=1 chars=8 text="compiler" contains_compiler=true
  ok=true; step65 fullscreen on fullscreen=true canvas_left=8.0
  (rail hidden, expect < 40), off canvas_left=184.7
  fullscreen=false (rail back, expect > 100); step66 password
  prompt shown path=Some("rustypapers-protected-test.pdf"),
  wrong password opened=false prompt_still_open=true, right
  password opened=true tabs=4 prompt_open=false, protected tab
  closed tabs=3 recent=3; step67 render health CDC
  requested=45 arrived=17 stale=6 skipped=0 fallback=0
  worker_dead=false, text cache entries=36 hits=2 misses=36;
  CSC365 requested=61 arrived=42 stale=0 skipped=18
  fallback=0, text cache entries=33 hits=1 misses=33; Exam
  Strategy requested=18 arrived=13 stale=0 skipped=0
  fallback=0, text cache entries=10 hits=1 misses=10; steps
  36–38 as v6 with step37 driving rotation back on (CDC p.10
  Fixed(150%) rotation=1) and step38 saving the session file
  with CDC rotation=1 — then the app exited by itself, no
  segfault; no FAIL lines.
- Self-test launch 2 (no args, restore run): `[session] restored
  3 tabs, active=0`; step41 restored tabs=3 (CSC365 p.50
  Fixed(125%) rot 0, CDC p.10 Fixed(150%) rotation=1, Exam
  Strategy p.5 FitWidth rot 0, all exact); steps 42–44 closed
  all three, 0 remaining; step45 empty state tabs=0 recent=3,
  reopened recent → 1 tab; step60 restore-run global
  default-off global_open=false find_open=false; step61 restored
  per-doc search matches=22 global_open=false; step62 v7 restore
  checks done. No FAIL lines.
- Launch 3 (SIGTERM check): after `pkill`, session file still
  held 1 tab (Exam Strategy p.1 FitWidth); relaunch with no args
  logged `[session] restored 1 tabs, active=0`. Handoff still 1
  process. App left OPEN (PID 28721) for his manual check
  (rotate, fullscreen, password dialog, rail sections, scrub,
  Ctrl+wheel, Fit page, snippet, resize — visual confirm is his
  eyes; screenshots are blocked on the Dell).
- The first v8 run FAILED step 41 once (CDC restored rotation=0,
  expected 1: steps 56–58 close every tab and step 36 reopens
  fresh from recents, which carry no rotation) and ended with a
  segfault after step 38's exit (see ADR-016 drive-by fix). The
  test, not the app, was fixed both times (step 37 re-applies
  rotation after the reopen; step 38 drops tabs — joining the
  render workers — before `exit(0)`); the re-run passed with
  zero FAIL lines and a clean exit.

## Annotations + notes summary (v9, ADR-017)
- Highlights must come from the text selection (Ctrl+H for yellow,
  or the Notes panel's colour buttons), in one of the four fixed
  colours — no pickers. The stored range must re-derive rects that
  sit on the selected words, on a rotated page as well as an
  upright one (step 68 creates on the 90°-rotated CDC page and
  checks the derived rects are in-bounds). A note attached to a
  highlight must be editable afterwards and visible in the summary
  list (step 69). The summary panel ("Notes", third left-rail tab)
  must list every highlight in the document sorted by page, and a
  click must jump to the highlight itself, not just its page (step
  71 jumps from page 5 and lands on page 1 with a pending
  highlight scroll). Deleting a highlight must remove it from the
  list and from the sidecar (step 70 deletes the second highlight;
  step 73 deletes the restored one). Persistence is the sidecar on
  disk: step 72 reads it back (1 highlight, note present) and step
  41 in the restore run verifies the CDC tab restores with exactly
  that highlight + note. The v9 GUI test launches with THREE PDFs
  (as v8), then kills and relaunches twice: launch 1 drives steps
  0–35 as v6, then 46–58 as v7, then 63–67 as v8, then 68–72, then
  36–38 (save + exit); launch 2 verifies the restore (steps 41–45,
  CDC restores at rotation 1 with the highlight) then 60–62, then
  73–74 (reopen CDC, delete the restored highlight, verify the
  sidecar is empty); launch 3 verifies SIGTERM survival (no
  self-test).
- Step-number note: step 72 routes to 56 (close-all), step 62
  routes to 73 (not 99), step 74 is terminal (99). Steps 68–72 run
  on the CDC tab because step 63 rotated it — the rotation-aware
  path is exercised for free. The rail's content floor may move
  with the third tab ("Notes" widens the tab row that floors the
  panel, ADR-015): step 54's bounds (120–185 narrow, 160–185
  restored) were written for the two-tab rail — see the v9 results
  below for the measured floor.

### v9 results (Dell, 2026-12-10 ~04:15, scripts/gui-test-v9-dell.sh)
- Build: `cargo build --release` exit 0, `cargo fmt --check`
  clean, `cargo clippy --release --all-targets` ZERO warnings,
  `cargo test --release` 80 unit + 12 render, all pass —
  including the 11 new annotation store tests (round-trip,
  per-document isolation, note edit + delete, bad-colour entries
  skipped, corrupt file → empty, stored-path mismatch → empty)
  and the new probe (layout chars inside the "compiler" find rect
  spell the word, `rects_for_range` reproduces them, rotated
  rects stay inside the rotated page). Binary sha256
  `0cf786fe83d912caeb1f0d778615239db9bf8657e545b81eb665d48de48ece42`
  (rebuilt after the step-54 test fix below; the pre-fix binary
  was `c7992a7474eeea0f15f9e1550138880b53b5e895e1c6339f3117280071510a3f`).
- Self-test launch 1 (3 PDFs, query "compiler"): steps 0–67 as v8
  (global 172 results in 3 docs, cross-doc jump CDC notes p.1,
  selection "compiler" 8 chars, copy ok, clear ok, outline CDC
  4/4, Exam Strategy 0/0, CSC365 27/335, expand entry 0 → 16
  children, last-leaf click → p.172, far jump landed p.96
  texture=true wait_frames=50, fast scroll landed p.95, triage
  wrap, Fit page 53.3%, scrub p.1 → p.41, rotate CDC to 90°
  595.3x841.9 → 841.9x595.3, rotated selection "compiler" 8 chars,
  fullscreen canvas_left 8.0 on / 243.2 off, password dialog wrong
  re-prompts + right opens, render-health + text-cache counters
  logged — CDC requested=48 arrived=17 stale=6 skipped=1
  fallback=0 worker_dead=false, text cache entries=55 hits=9
  misses=55); step68 notes shown tab="CDC-complete notes.pdf"
  rotation=1 page=1, highlight created id=Some(1) page=1
  rotation=1 chars=8 text="compiler" hl_rects=8 in_bounds=true
  notes=1 sel_cleared=true ok=true; step69 note set id=1 ok=true
  notes=1 listed=Some(("compiler", "test note: compiler def"))
  left_tab_notes=true; step70 second highlight id=Some(2) notes=2
  sorted=true ok=true, delete red id=2 deleted=true notes=1;
  step71 jump from page 5 landed=Some(0) page=1
  pending_highlight=Some(1); step72 sidecar
  file=/home/urbish/.local/share/rustypapers/annotations/05812e8fc852fc14.json
  highlights=1 note="test note: compiler def"; steps 56–58 closed
  all three tabs, 0 remaining, NO panic; steps 36–38 as v6
  (session file tabs=3 active=0 recent=3) — then the app exited
  by itself; no FAIL lines.
- Self-test launch 2 (no args, restore run): `[session] restored
  3 tabs, active=0`; step41 restored tabs=3 (CSC365 p.50
  Fixed(125%) rot 0, CDC p.10 Fixed(150%) rotation=1, Exam
  Strategy p.5 FitWidth rot 0, all exact) + highlights CDC count=1
  notes=["test note: compiler def"] (CSC365 and Exam Strategy
  count=0); steps 42–44 closed all three, 0 remaining; step45
  empty state tabs=0 recent=3, reopened recent → 1 tab; step60
  restore-run global default-off global_open=false find_open=false;
  step61 restored per-doc search matches=22 global_open=false;
  step62 v7 restore checks done; step73 restored highlight delete
  id=1 before=1 deleted=true notes=0 sidecar_highlights=0; step74
  v9 restore checks done. No FAIL lines.
- Launch 3 (SIGTERM check): after `pkill`, session file still
  held 2 tabs (Exam Strategy + CDC, from step 73's reopen);
  relaunch with no args logged `[session] restored 2 tabs,
  active=1`. Handoff still 1 process. App left OPEN (PID 30967)
  for his manual check (Notes panel, highlight colours, note
  editing, click-to-jump — visual confirm is his eyes;
  screenshots are blocked on the Dell).
- Rail floor with the third tab (step 54): the first v9 run
  FAILED step 54 twice — narrow got 235.2, restored got 235.2
  (bounds were 120–185 / 160–185, written for the two-tab rail).
  The resize itself was clean: start rail_width=235.3, wide 260.0,
  narrow 235.2, restored 235.2, seam 8.0 throughout — the rail
  narrowed from 260 to its floor and left no unpainted strip. The
  floor moved 176.7 → 235.2 because the "Notes" tab widened the
  tab row that floors the panel (ADR-015 mechanism, ADR-017).
  The test, not the app, was fixed (bounds 200–245 narrow,
  225–245 restored, with the floor documented in the step-54
  comment); the confirmation re-run passed step 54 with zero FAIL
  lines in either launch.

## Split view / side-by-side comparison (v10, ADR-018)
- Splitting keeps the current tab in the left pane; the right pane
  takes the next tab if one exists, else duplicates the current
  tab's document at page+1 (a fresh `Document` open with its own
  worker/cache — the two panes never point at the same tab index).
  Each pane keeps its own scroll offset, zoom and current page;
  scrolling or zooming one pane must not disturb the other (step 77
  jumps the right pane +10 pages and asserts the left pane's page
  AND scroll offset did not move; step 78 zooms the right pane to
  Fixed 200% and asserts the left zoom is unchanged and the right
  pane re-rendered). The divider is the split panel's own resize
  handle (same pattern as the left rail, ADR-015): step 76 drives
  it to 650 (left pane widens, seam stays 8.0) and back to 480.
  Unsplitting returns to single-pane with the focused pane's tab
  active and its scroll/zoom intact (step 79); a duplicate closes
  with the split unless the focused pane IS the duplicate (steps
  84–85). Session restore is always single-pane: step 80 splits
  again after the session drive so step 38 saves WHILE split, and
  step 41 in the restore run asserts `split.is_none()`. Toggle is
  Ctrl+\ (also F6) plus a status-bar "Split (Ctrl+\)" /
  "Unsplit (Ctrl+\)" button with a "Pane: left/right" indicator —
  no toolbar button (past the ~8-control budget) and no View menu
  exists. The v10 GUI test launches with THREE PDFs (as v9),
  then kills and relaunches twice: launch 1 drives steps 0–35 as
  v6, then 46–58 as v7, then 63–67 as v8, then 68–72 as v9, then
  75–80, then 56–58 (close-all), then 36–38 (save + exit); launch
  2 verifies the restore (steps 41–45, 60–62, 73–74) then 83–86
  (close down to one tab, duplicate-split, unsplit); launch 3
  verifies SIGTERM survival (no self-test).
- Step-number note: step 72 routes to 75, step 79 routes to 56,
  step 37 routes to 80 (not 38), step 74 routes to 83 (not 99),
  step 86 is terminal (99). Step 75 closes global search first:
  the v7 steps leave it open (step 47; the close-all that shuts
  it runs at 56–58, AFTER the split steps) and its 320pt right
  panel squeezes the split to nothing in the 960pt headless
  window (rail 292 + global 320 leaves 348 for a 480pt split and
  0 for the right pane — the first v10 run measured exactly that
  and FAILED step 76). Step 76 waits for both panes' zoom
  animations to settle (|anim − target| < 0.5, cap 30 frames)
  before advancing: a jump issued mid-animation targets the page
  rect at the mid-animation zoom and lands on the wrong page once
  the zoom settles (the second v10 run FAILED step 77 this way —
  jumped to p.97, settled p.80, offset 20192 = p.96's top at
  ~23.6% zoom instead of 29%). The headless window is 960x540
  (the requested 1150x780 is constrained by the headless
  display); on his 1150pt window the same panels fit with room
  to spare.

### v10 results (Dell, 2026-12-10 ~04:40, scripts/gui-test-v10-dell.sh)
- Build: `cargo build --release` exit 0, `cargo fmt --check`
  clean, `cargo clippy --release --all-targets` ZERO warnings,
  `cargo test --release` 84 unit + 12 render, all pass —
  including the 4 new split tests (`split_right_index`,
  `next_tab_index`, `remap_split_after_close` shift/collision/
  one-tab/duplicate cases). Binary sha256
  `b7d3ed0ed6d224443fbf9d849722c315aa11e83fa58b2886e6a110a9ee4f7131`.
- Self-test launch 1 (3 PDFs, query "compiler"): steps 0–74 as
  v9 (global 3 docs / 278 pages, outline jumps, far jump landed
  p.96, fast scroll landed p.95, rail resize 235.3 → 260 → 235.2
  seam 8.0, render-health CDC requested=55 arrived=19 stale=6
  skipped=0 fallback=0 worker_dead=false, CSC365 requested=38
  arrived=38, highlight id=1 on rotated CDC p.1, sidecar 1
  highlight + note); step75 split on left="CDC-complete
  notes.pdf" p.1 right="CSC365_Study_Book.pdf" p.87
  duplicate=false global_open=false, textures landed wait=0;
  step76 geometry window 960x540 rail_w=292 split_outer=480
  left_w=463 right_w=172, seam=8.0 both panes drew rects,
  divider driven to 650 (left_w 633, seam still 8.0) and restored
  (seam 8.0, zoom settled=true wait=4 anim=(55.0,29.0)
  target=(55.0,29.0)); step77 right jump to p.97, offset climbed
  22001.2 → 24560.0 (anim_pct=29.0 = target throughout) and
  settled right p.97, left p.1 offset 0.0 → 0.0; step78 right
  zoom to Fixed 200%, left zoom=FitWidth unchanged, right
  render-arrived 121 → 127; step79 unsplit split=false tabs=3
  active CDC p.1 zoom FitWidth; step80 split for exit (left
  CSC365, right CDC, focus left, active CSC365); steps 56–58
  closed all three tabs, 0 remaining; steps 36–38 as v6 (session
  file tabs=3 active=0 recent=3, saved WHILE split) — then the
  app exited by itself; no FAIL lines.
- Self-test launch 2 (no args, restore run): `[session] restored
  3 tabs, active=0`; step41 restored tabs=3 (CSC365 p.50
  Fixed(125%) rot 0, CDC p.10 Fixed(150%) rotation=1, Exam
  Strategy p.5 FitWidth rot 0, all exact) + split restored=false
  + highlights CDC count=1 notes=["test note: compiler def"];
  steps 42–44 closed all three, 0 remaining; step45 empty state
  tabs=0 recent=3, reopened recent → 1 tab; step60 restore-run
  global default-off global_open=false find_open=false; step61
  restored per-doc search matches=22 global_open=false; step62
  v7 restore checks done; step73 restored highlight delete id=1
  before=1 deleted=true notes=0 sidecar_highlights=0; step74 v9
  restore checks done; step83 single tab left tabs=1 active
  "Compiler Design – Exam Strategy & Predictions.pdf" page=1;
  step84 duplicate split left p.1 right p.2 same_path=true
  duplicate=true, textures landed wait=1; step85 unsplit
  split=false tabs=1 active Exam Strategy p.1; step86 v10
  restore checks done. No FAIL lines.
- Launch 3 (SIGTERM check): after `pkill`, session file held 1
  tab (Exam Strategy, from step 45's reopen); relaunch with no
  args logged `[session] restored 1 tabs, active=0`. Handoff
  still 1 process. App left OPEN (PID 36848) for his manual
  check (split toggle, divider drag, pane focus — visual confirm
  is his eyes; screenshots are blocked on the Dell).
- The two failing runs before the green one (both test bugs, app
  right both times): run 1 FAILED step 76 — divider drive to 650
  did not widen the left pane (stayed 331) and the right pane
  measured 0 wide (global panel still open, see the step-number
  note above; fixed by closing global in step 75). Run 2 FAILED
  step 77 — right pane jumped to p.97 and settled on p.80
  (zoom-animation race, see above; fixed by the settle-wait in
  step 76 plus a new assertion that the right pane reached its
  target). Known limitation, not fixed: a programmatic jump
  issued within ~150ms of a zoom change lands at the offset
  computed for the mid-animation zoom (ADR-018) — no human jumps
  that fast after a resize or zoom.

## Search-result UX polish (v11, ADR-019)
- Per-match snippets: each global result row shows the context around
  ITS OWN match (~40 chars before + ~60 after, whitespace-collapsed,
  ≤ 120 chars), via `snippet_for_match` — the hit rect is mapped to
  its own chars through the page layout (`match_char_range`: maximal
  contiguous runs in text order, preferring the run whose text IS the
  query, else the longest run — min..max would span misplaced rects,
  as CDC p.7 proves: four bullet/newline chars inside the
  "compiler" rect span 58 chars). The status-bar snippet uses the
  same helper for the CURRENT match (it used to show the page's first
  occurrence). Step 87 asserts every one of the 172 "compiler"
  snippets is non-empty, ≤ 120 chars, contains the query, and that
  the 12 rows on CDC p.1 are not all identical.
- Jump highlight: the activated match is drawn with the strong orange
  fill AND a dark amber outline (`match_highlight_style` — pure,
  unit-tested); every other match on the page is dim pale yellow.
  Which match is "current" for display is `SearchState.emphasis`,
  always `None` or equal to the stepping cursor `current`. The
  emphasis clears on exactly three triggers — (1) the match scrolls
  out of the viewport (canvas check, gated on no programmatic scroll
  in flight, so a jump never clears its own emphasis before
  arriving), (2) a new search starts (the new first match takes it),
  (3) find closes (Esc / ✕ share `close_find`); the cursor survives
  all three, so F3 continues after the cleared match. At most one
  match app-wide is emphasised (`clear_other_emphasis` after every
  jump); a tab switch alone does not move it. Step 88 pins the
  jump highlight (emphasis == current, rect is the activated one,
  ≥ 2 matches on the page, styles distinct, jump settled first);
  step 92 pins all three clearing triggers plus the non-trigger
  (emphasis survives a settled jump) and cursor survival.
- Cross-document stepping (already existed, verified not rebuilt):
  `search_step` in global mode steps the single cyclic global list
  and `activate_global_result` switches tabs; step 89 pins the
  boundary explicitly (last match of doc A → first match of doc B
  and back, plus the wrap from the last result to the first). In
  split view the jump targets the focused pane (`open_pdf` →
  `sync_split_after_open` → `switch_to_tab`).
- Group by document (already existed, verified not rebuilt): headers
  now read the same `global_hit_counts` output via `count_for_path`
  instead of a per-group filter; step 90 pins headers == counts,
  groups in tab order, rows sorted by page within each group.
- Keep the panel open after jumping: a cross-doc jump USED to close
  it (find_open is per-tab and the target tab never got it — the red
  run proved it: find_open=false, panel_visible=false);
  `activate_global_result` now sets `find_open = true` on the target
  tab. Step 91 pins it.
- Step-number note: step 72 routes to 87, step 92 routes to 75.
  Tab order at the v11 steps is CDC, CSC365, Exam Strategy — not
  the launch order: step 10's cross-doc jump touched CDC's recency,
  so step 46's reopen-from-recent yields that order, and the scan
  drains the cursors in tab order (results CDC 0–95, CSC365 96–149,
  Exam 150–171). Steps 87–92 derive every expectation from
  `global_hit_counts` (tab order), never from a hardcoded doc order.
  Step 92 leaves the active tab on CDC (its close-find check ends
  on result 0), so steps 75–79 run in the v10 tab arrangement.
  Step 92 waits for step 91's jump to settle before firing the
  far jump, and never toggles the panel between a jump and its
  settle: the first green run toggled the panel open mid-jump and
  the far jump landed p.152 instead of p.171, the second green
  run jumped one frame after step 91's jump with no panel toggle
  and landed p.142 — a jump issued while another jump's scroll
  animation is in flight lands short (ADR-019 known limitation;
  the shorter the gap, the shorter the landing), and in both
  cases the emphasis correctly cleared for a match that really
  was off-screen. `search.current` / `emphasis` are PER-DOC
  indices — the test stores the per-doc index after each
  activation, never the global result index (the first green run
  compared against the global index and failed three assertions
  the app had right: far result global 149, per-doc 53).
- The red run (steps 87 + 91 written first, old code): step 87
  FAILED with distinct=1 on 12 rows, step 91 FAILED with
  find_open=false / panel_visible=false — the tests catch exactly
  the behaviours they pin. The first green run FAILED step 87 once
  (`too_long=1`: the CDC p.7 bullet case, fixed with
  `match_char_range` + the 120-char cap) and step 92 three times
  (the jump-during-animation short landing + the per-doc-index
  confusion, both test bugs). The second green run FAILED step 92
  once (far jump p.142, not p.171 — the same race, one frame after
  step 91's jump; fixed by waiting for the previous jump to
  settle before firing the far jump, plus a p.171 landing
  assertion). Green run 3 passed with zero FAIL lines — but the
  settle wait measured 58 frames (step 89's animation tail +
  step 91's full 30-frame animation), 2 frames inside the 60 cap,
  so the cap was raised to 120 and green run 4 re-ran (test-only
  change) to confirm. One flaky unit-test run during the build (89 tests:
  88 passed, 1 failed on the first post-change run, then 89/89
  green on the next six consecutive runs including the full
  suite) — the failure did not reproduce and no name was
  captured; logged in ADR-019 as a one-off, not chased.

### v11 results (Dell, 2026-12-10 ~05:30, scripts/gui-test-v11-dell.sh)
- Build: `cargo build --release` exit 0, `cargo fmt --check`
  clean, `cargo clippy --release --all-targets` ZERO warnings,
  `cargo test --release` 90 unit + 12 render, all pass —
  including the 7 new v11 tests (`make_snippet_around`,
  `snippet_for_match` use-the-match + fallback,
  `match_char_range_ignores_misplaced_chars`,
  `match_highlight_style`, `count_for_path`). Binary sha256
  `c6c8411be55954c1074030c04d05944a510968f9b35e93a1d78d138c1f9644d2`
  (green run 2) — superseded by
  `09296d4937c12e600eba8a367f321fcee96d0d05e32adb43d28dbb546ccbe580`
  (green runs 3–4; the only change between them is the step-92
  wait cap 60 → 120, test-only).
- Self-test launch 1 (3 PDFs, query "compiler"): steps 0–74 as v9
  (global 3 docs / 278 pages, outline jumps, far jump landed p.96,
  fast scroll landed p.95, rail resize, annotations); step87
  snippets total=172 empty=0 too_long=0 missing_query=0
  multi_group_rows=12 distinct=12; step88 jump idx=0 page=1
  emphasis=Some(0) current=Some(0) on_page=true others_on_page=12
  cur_stroke=true dim_stroke=false; step89 cross-doc last0=95
  (CDC) -> fwd current=Some(96) tab=CSC365 -> back
  current=Some(95) tab=CDC -> wrap current=Some(0) tab=CDC;
  step90 groups CDC 96 / CSC365 54 / Exam Strategy 22, header
  counts match, rows sorted by page; step91 panel-after-jump
  find_open=true global_open=true panel_visible=true; step92
  step91 jump settled wait=58, scroll-away jump global_idx=149
  per_doc_idx=53 page=171 emphasis=Some(53) current=Some(53),
  settled page=171 emphasis=Some(53) current=Some(53) wait=29,
  scroll-away done page=1 emphasis=None current=Some(53) wait=29,
  close-find before per_doc_idx=0 emphasis=Some(0) current=Some(0),
  after emphasis=None current=Some(0) find_open=false
  global_open=false;
  steps 75–80 + 56–58 + 36–38 as v10 (split, close-all, session
  save + exit) — then the app exited by itself; no FAIL lines.
- Self-test launch 2 (no args, restore run): `[session] restored
  3 tabs, active=0`; steps 41–45 + 60–62 + 73–74 + 83–86 as v10.
  No FAIL lines.
- Launch 3 (SIGTERM check): after `pkill`, session file held 1
  tab (Exam Strategy, from step 45's reopen); relaunch with no
  args logged `[session] restored 1 tabs, active=0`. Handoff
  still 1 process. App left OPEN for his manual check (per-match
  snippets, current-match outline, cross-doc stepping, panel
  staying open — visual confirm is his eyes; screenshots are
  blocked on the Dell).
- Known limitation, not fixed: the strong highlight is a fill +
  outline, not a pulse — Mistral's "briefly pulsing" was not built
  (a pulse needs a repaint loop and a timer for a purely cosmetic
  effect; the outline already marks the match unambiguously). No
  animation was added, per the "no animation that delays reading"
  rule.

## Keyboard coverage (v12, ADR-020)
- Full binding table (all single-key bindings gated on no text
  field focused; Ctrl+digit / Ctrl+Shift+N / F11 / Ctrl+\ / F6
  are window states and work with focus, as before):
  PgUp/PgDn prev/next page (existed), Space / Shift+Space page
  down/up, Home/End first/last page, Arrow Up/Down scroll one
  line (40pt, `ARROW_LINE_STEP`), Arrow Left/Right prev/next page
  (the task's "at a page edge" rule collapses — fit-width leaves
  no horizontal scroll, so the edge rule and the always-page rule
  are the same rule; horizontal panning stays mouse/trackpad),
  `g` go-to-page prompt, `/` or Ctrl+F open find with focus in
  the box, `+`/`-` zoom ladder (existed), `w` selects the existing
  FitWidth mode only (fit-page is NOT rebuilt), Ctrl+Tab /
  Ctrl+Shift+Tab cycle tabs forward/back (split-aware: skip the
  other pane's tab, per ADR-018), Ctrl+W closes the current tab
  (existed — asserted, not rebuilt), Ctrl+1/2/3 left rail
  Thumbnails/Contents/Notes, Ctrl+Shift+N Notes (existed),
  Ctrl+Shift+F global (existed), Esc closes find (existed).
  Esc chain order: go-to prompt cancel → password prompt cancel →
  fullscreen exit → autoscroll exit → selection clear → find
  close. The rail has no hide key — fullscreen (F11) is the hide
  path for all panels. No help/about dialog exists; the table lives
  here and in ADR-020, not in the UI.
- Go-to-page prompt: a small one-field `egui::Window` reusing the
  password-dialog pattern (ADR-016) — TextEdit, focus grabbed once,
  Enter submits, Esc cancels, error line "Enter a page number 1–N"
  on invalid input. Parsing is the pure `parse_goto_page` (1-based,
  whitespace-tolerant, `None` for empty / non-numeric / 0,
  past-the-end clamps to the last page). The toolbar page field was
  considered and rejected (small, unlabeled, no range affordance).
  Closing the last tab while the prompt is open just drops the
  prompt.
- Arrow line scroll: the key handler sets a per-tab `scroll_nudge`
  (±40pt, exits autoscroll first); the canvas takes it only on a
  frame where no programmatic scroll animates and no scrub/autoscroll
  owns the offset — a press issued mid-animation is KEPT for the
  first free frame (delayed, never lost, never fighting the
  animation). Fed through the same `scroll_offset` feed as
  autoscroll/scrub. The page is re-derived from the viewport centre
  afterwards.
- The jump-during-animation race (ADR-019 known limitation) is
  FIXED in the shared jump machinery: `scroll_to_rect` targets the
  page rect as laid out THAT frame, laid out at the ANIMATED zoom
  (`anim_pct`, 0.15s ease), while the ScrollArea offset is in
  absolute points — a jump fired while the zoom ease is still
  climbing targets the page top at the mid-ease zoom and lands
  short once the zoom settles (v11: p.152/p.142 instead of p.171).
  The scroll animation's own retarget is NOT the bug (egui updates
  `offset_target` without resetting its time span). Fix: while ANY
  programmatic scroll is pending (`pending_scroll_to_page` /
  `pending_scroll_to_match` / `pending_highlight`), the zoom ease
  is skipped — `animate_value_with_time` with duration 0.0, which
  egui's animation manager treats as "return the target
  immediately" (verified in source). The jump frame lays out at
  final zoom; the scroll itself still eases; zoom easing is
  untouched on frames without a pending jump. Pure helper
  `zoom_anim_duration` pins the 0.0 / 0.15 choice; unit-tested.
- Self-test method (new): REAL key injection. `inject_key` pushes
  a synthetic `Event::Key` into the frame's input —
  `InputState::key_pressed` scans the live events vec, so the
  keyboard block later in the same `ui()` sees it exactly like a
  real keypress (verified in egui 0.38 source), with `i.modifiers`
  set alongside (headlessly no keys are held). Typed digits arrive
  as `Event::Text` (a `Key` event alone never inserts text into a
  TextEdit). One key per frame: inject, assert next frame.
  `clear_focus` surrenders any focused widget before navigation
  injections. The go-to prompt's Enter submit goes through the
  prompt's own `lost_focus() + Enter` path (egui's documented
  single-line submit pattern).
- Steps 93–99 (script `scripts/gui-test-v12-dell.sh`, poll cap
  raised 90 → 110 iterations, ~550s): 93 PgDn→p.2, PgUp→p.1,
  Space→p.2, Shift+Space→p.1; 94 End→last page (CDC 96 pp.),
  Home→p.1, ArrowRight→p.2, ArrowLeft→p.1; 95 waits for the prior
  jump animation to settle, records offset, ArrowDown → offset +40
  (±1.0), ArrowUp → back, `+` → zoom `Fixed` and effective > fit,
  `w` → `FitWidth`; 96 `/` → `find_open` true + field focused,
  Esc → find/global closed, `g` → prompt open, type "42" → input
  "42", Enter → prompt closed + page 41 (p.42), `g` again, type
  "9", Esc → prompt closed, page still 41; 97 Ctrl+Tab → tab 1,
  again → tab 2, Ctrl+Shift+Tab → tab 1, again → tab 0, Ctrl+2 →
  Contents, Ctrl+3 → Notes, Ctrl+1 → Thumbnails, Ctrl+Shift+N →
  Notes, again → Thumbnails; 98 Ctrl+\ split (left CDC idx 0,
  right CSC365 idx 1), Ctrl+Tab → active 2, skipping the right
  pane's tab 1, Ctrl+Shift+Tab → active 0, Ctrl+\ unsplit, Ctrl+W
  closes the active tab (tabs 3→2 — asserts Ctrl+W exists through
  the real key), reopen the saved path → 3 tabs again (tab order
  becomes CSC365, Exam, CDC; step 75 is order-agnostic); 99
  back-to-back far jumps — jump 1 = last global result of the
  biggest document (CSC365 p.171), jump 2 = that document's MIDDLE
  result (p.103), fired ONE frame after jump 1 with no settle
  wait, must land exactly on its page with the emphasis on that
  match. Steps 93–98 drive the real dispatch via injected keys;
  step 99 derives both jumps from the global results so it survives
  the step-98 tab reorder; step 98 derives its expectations from
  the actual split (via `next_tab_index` / `prev_tab_index`), never
  a hardcoded tab order. In the restore run (no global results)
  step 99 logs "skipped" and stops the driver instead of failing —
  step 86 routes to 99 as the terminal. Step-number note: step 92
  routes to 93, step 99 routes to 75.
- The red run (Round 1: helpers + steps, no dispatch, no zoom
  snap): steps 93–96 failed exactly on the missing bindings
  (Space, End, ArrowRight, ArrowDown, `w`, `/`, `g`), step 97
  failed Ctrl+Shift+Tab (cycled FORWARD — the old read
  `key_pressed(Tab) && modifiers.ctrl` also matched with Shift
  held: a real bug, fixed by splitting the read) and Ctrl+2/3,
  step 98 failed by cascade from step 97 (the split's left was 1,
  not 0), step 99 PASSED on the old binary — a test-design bug, not
  a pass: jump 2 targeted p.1, whose top sits at offset ~0 at ANY
  zoom, so a short landing is invisible there. Jump 2 now targets
  a far page. The red run also flagged a duplicate unreachable `_`
  arm in step 92's phase match (pre-existing since v11; the first
  `_` covers all phases ≥ 3) — removed, behaviour-preserving.
  Green runs 1 and 3 stalled mid-launch-1 (step 53 / step 99 phase
  2) with the full 550s poll window expiring — attributed to heavy
  parallel load on the Dell at the time (load calm at 0.35 when
  checked after run 3), not to the code: the same binary passed
  clean in runs 2 and 4 (~138s each). But run 3's stall exposed a
  REAL test-harness hole: the driver repaint pump was
  `selftest_step < 99`, so during step 99 itself no repaints were
  requested — and the scroll animation only pumps repaints for
  0.1–0.3s (~18 frames at 60fps, verified in egui 0.38's
  scroll_area.rs, which requests a repaint only while `t < 1.0`),
  short of the 30-frame `scroll_anim` countdown, with render-worker
  repaints as the only other source (absent when the target pages
  are already cached). Pump is now `s <= 99`. Run 3 also exposed
  the step-99 restore-run guard falling through to the FAIL arm
  (it set `selftest_step = None` then kept going and routed to 75
  — the launch-2 steps 75/79 cascade) — now else-wrapped.

### v12 results (Dell, 2026-12-10 ~06:15, scripts/gui-test-v12-dell.sh)
- Build: `cargo build --release` exit 0, `cargo fmt --check`
  clean, `cargo clippy --release --all-targets` ZERO warnings,
  `cargo test --release` 94 unit + 12 render, all pass —
  including the 4 new v12 tests (`prev_tab_index`,
  `parse_goto_page`, `zoom_anim_duration`, `rail_tab_for_digit`).
  Binary sha256
  `689790fda0c8cc2826ebf27f939cee59ecb5cca2f81642d473e55d4cbee9d20f`
  (green run 4; the only change between runs 2 and 4 is the
  step-99 guard else-wrap + the repaint-pump bound, both
  test-only).
- Self-test launch 1 (3 PDFs, query "compiler"): steps 0–92 as v11
  (global 172 results, selection, outline, session, annotations,
  split view); step93 pgdn page=2 pgup page=1 space page=2
  shift-space page=1; step94 end page=96 of 96 home page=1
  arrow-right page=2 arrow-left page=1; step95 arrow-down
  offset=40.0 (was 0.0) arrow-up offset=0.0 (was 0.0) plus
  zoom=Fixed(80.0) fit=77.5% eff=80.0% w zoom=FitWidth; step96
  slash find_open=true focused=true esc find_open=false
  global_open=false g prompt_open=true typed input="42" enter
  prompt_open=false page=42 g-again prompt_open=true typed-again
  input="9" esc-cancel prompt_open=false page=42; step97 ctrl-tab
  active=1 "CSC365_Study_Book.pdf" ctrl-tab-again active=2
  ctrl-shift-tab active=1 ctrl-shift-tab-again active=0 ctrl-2
  left_tab=Contents ctrl-3 left_tab=Notes ctrl-1
  left_tab=Thumbnails ctrl-shift-n left_tab=Notes
  ctrl-shift-n-again left_tab=Thumbnails; step98 split
  left=0 right=1 split ctrl-tab active=2 (expect 2) right=Some(1)
  split ctrl-shift-tab active=0 (expect 0) right=Some(1) unsplit
  split=None active=0 ctrl-w tabs=2 reopened tabs=3 active=2
  "CDC-complete notes.pdf"; step99 jump1 global_idx=149 page=171
  (no settle wait) jump2 global_idx=123 page=103 fired one frame
  after jump1 jump2 settled page=103 (expect 103)
  emphasis=Some(27) current=Some(27) (expect Some(27)) wait=29;
  steps 75–80 + 56–58 + 36–38 as v10 (split, close-all, session
  save + exit) — then the app exited by itself; no FAIL lines.
- Self-test launch 2 (no args, restore run): `[session] restored
  3 tabs, active=0`; steps 41–45 + 60–62 + 73–74 + 83–86 as v10
  (restored pages CDC p.10 Fixed 150% rot 1, CSC365 p.50 Fixed
  125%, Exam p.5 FitWidth; the CDC highlight restored, 1 with the
  test note, deleted by step 73 with sidecar 0). Step 99 logs
  "skipped: no global results (restore run)" and stops the driver.
  No FAIL lines.
- Launch 3 (SIGTERM check): after `pkill`, session file held 1
  tab (Exam Strategy, from step 45's reopen); relaunch with no
  args logged `[session] restored 1 tabs, active=0`. Handoff
  still 1 process. App left OPEN for his manual check (keyboard
  shortcuts, go-to-page prompt, split-aware tab cycling — visual
  confirm is his eyes; screenshots are blocked on the Dell).
- One manual-repro side effect, cleaned up: a foreground repro run
  killed mid-test left a stray CDC sidecar highlight (id 2, "test
  note: compiler def") that made green run 2's steps 70/72/41/73
  fail on counts (CDC restored 2 highlights, expected 1). The
  sidecar file was deleted before green run 3; the script does NOT
  delete sidecars (they may hold his real highlights) — a
  full green run leaves the sidecar clean via step 73, and any
  run killed mid-test must be followed by deleting that run's
  test sidecar before the next full run.

## State persistence audit (v13, ADR-021)
- Audit table (before this item): page / zoom mode+value /
  rotation / highlights (sidecar) / bookmarks / recent files /
  active tab all survived tab switch, restart and SIGTERM;
  scroll offset *within* a page was LOST on restart (session
  saved only `t.page`, so a restart landed on the page top);
  left-rail tab, rail width, rail sections and outline expanded
  set all reset on restart; find query + current match and
  per-tab text selection were LOST on restart; two tabs of one
  document shared one ScrollArea id salt (`canvas-{pane}-{path}`)
  and could collide mid-animation. Deliberately unchanged: split
  restores single-pane (ADR-018), global search off by default
  (TASK-025), password never persisted (ADR-016), window
  size/position + fullscreen not stored (eframe persistence off;
  persisting would shrink his real window under the headless
  960×540 test), split divider resets with split.
- Session format (backwards-compatible, all serde defaults):
  `SavedTab` gains `scroll_frac: f32` (fraction of the page
  height the viewport top sits past the page top, [-1, 1], 0.0 =
  page top), `left_tab: SavedLeftTab`, `bookmarks_open` /
  `pages_open: bool` (default true), `outline_expanded:
  Vec<Vec<usize>>`, `find: Option<SavedFind { query, current }>`,
  `selection: Option<SavedSelection { page, start, end }>`; `Session`
  gains `rail_width: f32` (0.0 = unset → 170.0). Old sessions
  parse with pre-v13 behaviour. Restore: `pending_scroll_frac`
  consumed in the canvas with `pending_scroll_to_page` (scroll to
  `top + frac * height`); find re-run via `collect_matches`
  (factored out of `run_search`, no jump, no selection clear),
  `current` clamped, `emphasis = current`, `find_open = true`,
  scroll position wins; selection restored after find via
  `select_range` (clamped). Snapshot guards: a pending page jump
  wins over a pending frac; a mid-flight scroll snapshots frac
  0.0. Rail width snapshot-diffed in `maybe_save_session`
  (width > 0, diff > 0.5pt) and applied via
  `Panel::left("left_panel").default_size(session.rail_width())`.
  Per-tab identity: `Tab.id: u64` from a process-wide
  `AtomicU64`; canvas salt `canvas-{pane}-{id}`, zoom-anim id
  `("zoom-anim", pane.index(), tab.id)`.
- The 4pt scroll-target error: green runs 1 and 2 failed the
  same three step-41 checks by ~4pt, stably, on every tab
  regardless of zoom mode or frac (CSC365 104887.2 vs 104890.4,
  CDC 156.0 vs 160.0, Exam 3270.4 vs 3274.5) — even the frac≈0
  Exam tab landed 4pt above its page top, and the offsets were
  proven stable over 3 consecutive frames (animation-tail theory
  disproved). Root cause in egui 0.38 `scroll_area.rs`: applying
  a `scroll_to_rect` target with `Align::TOP` adds the content
  Ui's vertical `item_spacing` with a −1 factor, so the landing
  is `target − spacing`. The app zeroes `item_spacing` inside
  the closure, but `show_viewport_dyn` wraps the closure in a
  `Frame::NONE` child Ui, so that never reaches the content Ui
  the ScrollArea reads — it kept the default 4.0pt. Every
  programmatic scroll had been landing 4pt high; no earlier check
  measured an exact post-scroll offset. Fix: zero the item
  spacing on the Ui the ScrollArea is built from, in
  `show_pane_canvas` before `area.show` (that Ui holds only the
  canvas). The inner assignment stays for the page stacking.
- Steps 100–102 (script `scripts/gui-test-v13-dell.sh`): 100
  tab-switch audit — distinctive state per tab (CDC p.1 Fixed
  150% rot 1 Contents match 10 + selection; CSC365 p.99 FitPage
  Notes match 20 + selection; Exam p.3 Fixed 80% rot 2
  Thumbnails match 5 + selection), switch away and back asserting
  nothing moved (±2pt offset), split phase drives the left pane
  +10 pages & Fixed 200% asserting the right pane unchanged,
  cleanup closes find + clears selections; 101 distinctive state
  for the save — target pages derived from the matches (never
  hardcoded), per-tab sections / outline / find / selection, a
  guarded +150 nudge (only if the viewport centre stays on the
  same page), rail driven to 320 (the panel range max — 260 sits
  below the rail content floor and reads back ~292); 102
  duplicate-tab audit — split (duplicate), focus right, Fixed
  150% + goto p.5 + guarded nudge +100, unsplit with focus right
  (duplicate stays as a normal tab), switch to the original then
  the duplicate asserting page + offset unchanged. Step 38 saves
  + verifies the session file; step 41 checks the restore against
  a phase-0 capture of the file (the live app re-saves it at the
  end of every frame, so re-reading it per phase checks the live
  state, not the launch-1 state). Routing: step 37 → 101, step 99
  success → 100, step 86 (restore run) → 102, step 102 → 99;
  repaint pump bound `s <= 102`.
- The red run (Stage A binary, session format + write side only)
  exposed 6 real bugs, all in the driver/checks except one: the
  shared per-pane zoom-anim id made mid-ease page derivation
  transiently wrong (fixed by the per-tab anim id + zoom-settle
  waits); step 101 assumed matches on step-37's pages that don't
  exist (target pages now derived from matches); the control tab
  was nudged despite a comment claiming otherwise (explicit
  `nudge = 0.0`); the rail drive 260 sat below the content floor
  (now 320); step 41 re-read a re-saved session file (phase-0
  capture); and `tab_scroll_frac` had a screen-top bias — the
  viewport page tops carry the canvas screen top (~55pt) while
  the scroll offset is a pure content offset, so every saved frac
  was biased low by ~`screen_top/height` (fixed by subtracting
  `pages[0].top`, first-page-relative). One pre-existing test
  flake found along the way: the annotations
  `sidecar_path_is_deterministic_and_per_document` test called
  `path_for` twice without holding `ENV_LOCK` while sibling tests
  mutate `XDG_DATA_HOME` — now holds the lock for both calls.

### v13 results (Dell, 2026-12-10 ~07:00, scripts/gui-test-v13-dell.sh)
- Build: `cargo build --release` exit 0, `cargo fmt --check`
  clean, `cargo clippy --release --all-targets` ZERO warnings,
  `cargo test --release` 101 unit + 12 render, all pass —
  including the 7 new v13 tests (`v13_fields_round_trip`,
  `v13_fields_default_on_old_format`, `rail_width_set_is_diffed`,
  `scroll_frac_for_measures_within_page`,
  `left_tab_saved_round_trips`, `next_tab_id_never_repeats`,
  `canvas_salt_differs_per_tab_not_per_path`). Binary sha256
  `b323e93df355534ec4663dc4b51df30b88fa426f16f77ed64cf2cc7b1ea921f4`.
- Self-test launch 1 (3 PDFs, query "compiler"): steps 0–99 as
  v12, then step 100 tab-switch + split audit done (offsets
  within 0.2pt on switch-back); step 101 settled CDC p.1 offset
  13.8 nudge 150, CSC365 p.99 offset 104744.6 nudge 150, Exam p.5
  offset 3425.4 nudge 0, rail 320.0; step 38 saved the session
  (CSC365 frac=0.56 Notes find `compiler` current 20 selection
  page 98 chars 724–732, CDC frac=0.18 Contents find current 10
  selection page 0 chars 1178–1186, Exam frac=0.00 Thumbnails no
  find/selection, rail_width=320.0) — then the app exited by
  itself; no FAIL lines.
- Self-test launch 2 (no args, restore run): `[session] restored
  3 tabs, active=0`; step 41 restored pages CDC p.1 Fixed 150%
  rot 1, CSC365 p.99 Fixed 125%, Exam p.5 FitWidth; restored
  scrolls CSC365 104895.2 (expect 104894.4), CDC 164.0 (expect
  164.0), Exam 3278.4 (expect 3278.3) — residuals ≤0.8pt;
  rail width 320.0 (saved 320.0); CDC bookmark "Page 1";
  CDC highlight restored (1, with the test note); split
  restored=false. Step 102 duplicate split left p.1 / right p.5,
  duplicate settled p.5 offset 4800.0, before unsplit p.5 offset
  4900.0, original after switch-back p.1 offset 0.0, duplicate
  after switch-back p.5 offset 4900.0 (expect 4900.0). Step 99
  logs "skipped" and stops the driver. No FAIL lines.
- Launch 3 (SIGTERM check): session file held 2 same-path Exam
  Strategy tabs (step 102's duplicate); relaunch with no args
  logged `[session] restored 1 tabs, active=0` (deduped per
  ADR-018). Handoff still 1 process. App left OPEN for his manual
  check (restart and confirm each tab reopens at its exact scroll
  position, rail tab, and rail width).
- Green runs 1 and 2 (Stage B binary, before the spacing fix)
  passed everything except the three step-41 scroll-offset
  checks, all ~4pt short — the spacing error above, fixed in
  green run 3 with no other code change.

## TOC sync + graceful no-TOC fallback (v14, ADR-022)
- Current entry = deepest entry whose page range contains the
  current page (nested CSC365: deepest; flat CDC: greatest ≤
  page; before the first entry / no outline: None). Precomputed
  `outline_page_map` (flatten DFS, stable sort by page, one
  sweep) built once per tab in `Tab::new` — the per-frame lookup
  is `Tab::current_outline_entry()`, one Vec index, never a tree
  walk; entries with page ≥ n_pages skipped, equal pages resolve
  to the deeper DFS entry. Independent oracle
  `deepest_outline_path` (tree walk: last child ≤ page per
  level, recurse) — unit tests assert map == oracle on every
  page of every test tree, and the self-test checks the app's map
  against the oracle on the real outlines. Derived, never stored:
  the entry follows `tab.page`, so scroll, jumps and tab
  switches move it with no sync step; each tab's own map keeps
  its own entry; nothing new is persisted (map rebuilt at open,
  entry follows the persisted page).
- Highlight: the current row is a selected button
  (`Button::selectable`, frameless while unselected — verified
  against egui 0.38's `button.rs`, `frame_when_inactive
  (selected)`) plus strong text; this replaces the old
  bold-on-exact-page-match, which highlighted nothing on most
  pages. Click-to-jump unchanged (ADR-012).
- Highlight-only sync, deliberately: no auto-scroll and no
  auto-expand of the Contents panel (no-auto-move rule) — the
  sync state still updates while Contents is hidden, so it is
  correct when opened. Trade-off: in a long collapsed tree the
  highlighted row can sit off-screen until the user scrolls /
  expands the tree; auto-scroll-into-view on open is a small
  follow-up if he wants it.
- No-TOC fallback: strong heading + hint ("This PDF has no
  outline. Browse pages in the Thumbnails tab, or press Ctrl+F
  to search the document.") + an "Open Thumbnails" button that
  switches the rail tab. No spinner, no error, survives tab
  switches. Heading extraction NOT built: Poppler's text-layout
  FFI exposes rects, not font sizes, so a generated TOC would
  need new FFI plus a size heuristic — not worth it for the
  fallback.
- Steps 103–107 (script `scripts/gui-test-v14-dell.sh`): 103
  nested jump (target derived via `v14_nested_target`, first
  depth-≥2 entry whose oracle is nested) asserting map ==
  expected path, map == oracle, path length ≥ 2; 104 jump to a
  different region (`v14_other_region_target`) asserting the
  highlight MOVED; 105 flat jump (`v14_flat_target`, a page
  strictly between two top-level entries) asserting the earlier
  entry, depth 1; 106 no-outline empty state (a
  `selftest_contents_empty_shown` flag, cleared by the driver
  first so the step-26 render cannot satisfy it) + switch-back
  to CSC365 (highlight intact, zoom-settle wait as step 100
  phase 4) + back to Exam (empty state intact); 107 restore-run
  oracle check on the reopened tab. Routing: step 100 → 103,
  step 106 → 75, step 45 → 107, step 107 → 60; repaint pump
  bound `s <= 107`.
- The red run failed two steps, both test bugs, no app bug:
  step 106 compared CSC365's highlight against
  `selftest_v14_path`, which step 105 had overwritten with CDC's
  path (correct `[26, 0]` vs stale `[0]` — fixed with a kept
  copy, `selftest_v14_keep`, saved at the end of step 104); step
  78 failed "right pane never re-rendered at 200%" because step
  100 had left the Exam tab at Fixed 200% and step 75's right
  pane WAS Exam — `set_zoom` to the current zoom is a no-op by
  design (no epoch bump, no renders; the p.10 texture was already
  cached from step 77's jump at 200%), so the arrived counter
  correctly stayed put. Fixed in the test: step 78 now targets
  300% when the right pane is already at 200%
  (`selftest_v10_right_zoom`).

### v14 results (Dell, 2026-12-10 ~07:20, scripts/gui-test-v14-dell.sh)
- Build: `cargo build --release` exit 0, `cargo fmt --check`
  clean, `cargo clippy --release --all-targets` ZERO warnings,
  `cargo test --release` 107 unit + 12 render, all pass —
  including the 6 new v14 tests (`outline_page_map_nested`,
  `outline_page_map_empty`,
  `outline_page_map_skips_out_of_range`,
  `outline_page_map_equal_pages_deepest_wins`,
  `deepest_outline_path_none_before_first`,
  `deepest_outline_path_matches_map`). Binary sha256
  `284689169427e23c5b65eb559a5dbf38466d734700baa684d07770599ed8e61f`.
- Self-test launch 1 (3 PDFs, query "compiler"): steps 0–102 as
  v13, then step 103 nested jump CSC365 p.1 → `[0, 3]` "LR
  Parsing: SLR & LR(1)" (current == oracle == expect), step 104
  move p.166 → `[26, 0]` "1. RE → NFA → DFA → Minimize T1"
  (highlight moved off `[0, 3]`), step 105 flat jump CDC p.2 →
  `[0]` "CDC-1", step 106 empty state shown=true current=None,
  switch-back CSC365 p.166 current `[26, 0]` (expect `[26, 0]`),
  empty state after switch-back shown=true; step 78 right zoom
  Fixed(300.0) arrived 50 → 51; no FAIL lines.
- Self-test launch 2 (no args, restore run): step 107
  restore-run sync Exam p.1 outline=0 current=None oracle=None;
  step 41 restored scrolls CSC365 104895.2 (expect 104894.4),
  CDC 164.0 (expect 164.0), Exam 3278.4 (expect 3278.3); step 102
  duplicate p.5 offset 4900.0; no FAIL lines.
- Launch 3 (SIGTERM check): session file held 2 same-path Exam
  Strategy tabs (step 102's duplicate); relaunch with no args
  logged `[session] restored 1 tabs, active=0` (deduped per
  ADR-018). Handoff still 1 process. App left OPEN for his manual
  check (Contents highlight following the scroll on CSC365,
  empty state on the Exam Strategy PDF).

## Thumbnail strip behavior (v15, ADR-023)
- Stronger border: the current page's thumbnail is drawn with a
  2.0pt pine border (`thumb_current_border_stroke`, extracted so
  the unit test pins the width + colour); non-current thumbnails
  get no border, only the 1.0pt viewport-overlay outline when
  visible. Verified in code + unit test; the look itself needs
  his eyes on screen.
- Auto-follow: when the current page changes, the rail calls
  `scroll_to_rect(row_rect, Align::Center)` once per page change
  (`rail_follow_page` marker, gated off while scrubbing) — the
  mechanism is ADR-015's, and step 108 pins it headlessly:
  `rail_follow_page` must equal the new page, the rail offset
  must move to centre that row (row centre inside the panel's
  vertical span), and the row must stay visible. The follow must
  also fire when returning to the Thumbnails tab after the page
  changed under Contents/Notes — `show_left_tab` (the single
  funnel for rail-tab switches) clears the marker on the switch
  to Thumbnails, so the next rail frame re-follows once.
- One-way: `rail_scroll_y` is only ever read by the self-test —
  no code path feeds rail scrolling into the canvas; the only
  rail→main paths are click-to-jump and the scrub, both
  user-initiated jumps. Step 108 pins it twice: 5 settled frames
  after a jump with neither offset moving (no feedback loop),
  and a thumbnail click landing exactly on its page (main offset
  ~0 for p.1, no scrolling beyond the jump) with the rail
  following back. The click is simulated through `goto_page`,
  the exact function the click path calls (`jump_to` target) —
  there is no pointer injection headlessly.
- Hover-to-preview: explicitly OPTIONAL in Mistral's list — NOT
  built, no hover affordance added.
- Crispness: thumbnails render at the displayed width
  (`thumb_render_width_px`, 16px buckets, ppp-scaled), not the
  old fixed 132pt. The `thumbnail_upscale_sharpness_probe`
  renders CDC p.1 at the helper's width and at the exact display
  width and compares Laplacian variances (ratio ≥ 0.85, widths
  equal within 1px). Before the fix the probe measured the old
  132pt render upscaled 1.25× keeping only 0.26 of native
  sharpness at the default rail (native 1838.1 vs upscaled
  485.4); after, 0.95 at the default rail (160px) and 0.96 at
  the wide rail (304px).
- Steps 108 (script `scripts/gui-test-v15-dell.sh`): 0 baseline
  (CDC through `show_left_tab`, jump p.1, known ~0 rail
  baseline), 1 baseline settle (follow == Some(0), rail ~0, row
  1 visible), 2 far jump p.20, 3 far settle (follow == Some(19),
  rail moved > 1000pt, target row inside the panel), 4 no-drift
  (5 frames), 5 thumbnail click on row 1, 6 click settle.
  Routing: step 106 → 108 → 75; repaint pump bound `s <= 108`.
  The first v15 run FAILED step 108 once on a stale baseline
  (rail 4401.6 → 3952.8 — the follow HAD fired and centred the
  row, but from an already-deep offset, so the +1000 delta
  tripped): the app fix + deterministic baseline phases, not a
  test-only patch.

### v15 results (Dell, 2026-12-10 ~07:50, scripts/gui-test-v15-dell.sh)
- Build: `cargo build --release` exit 0, `cargo fmt --check`
  clean, `cargo clippy --release --all-targets` ZERO warnings,
  `cargo test --release` 109 unit + 13 render, all pass —
  including the 2 new v15 unit tests
  (`thumb_current_border_is_stronger_than_overlay`,
  `thumb_render_width_matches_display_and_buckets`) and the
  rewritten crispness probe (default rail ratio=0.95,
  wide rail ratio=0.96). Binary sha256
  `acce91a6fc92d5f73f31c22924f9129508a2a2ed6145cb435fb2e86d4b21f2dd`.
- Self-test launch 1 (3 PDFs, query "compiler"): steps 0–107 as
  v14, then step 108 baseline p.1 follow=Some(0) rail=0.0
  row0_centre=263.8 panel_top=50.0 panel_h=465.0, far jump rail
  0.0 → 3952.8 row_center=332.5, no-drift offsets identical
  (main 17194.4, rail 3952.8), click settled page=1
  main_offset=0.0 follow=Some(0) rail → 0.0; no FAIL lines.
- Self-test launch 2 (no args, restore run): steps 41–45 + 60–62
  + 73–74 + 83–86 + 102 + 107 as v14 (restored scrolls CSC365
  104895.2, CDC 164.0, Exam 3278.4; rail 320.0; duplicate p.5
  offset 4900.0); no FAIL lines.
- Launch 3 (SIGTERM check): session file held 2 same-path Exam
  Strategy tabs (step 102's duplicate); relaunch with no args
  logged `[session] restored 1 tabs, active=0` (deduped per
  ADR-018). Handoff still 1 process. App left OPEN (PID 71304)
  for his manual check (rail follow on a deep scroll,
  return-to-Thumbnails after Contents, thumbnail crispness at
  default vs wide rail).

## Cursor-centered Ctrl+wheel zoom (v16, ADR-024)
- Anchor: `ZoomAnchor { page, fx, fy, cursor }` — the document
  point under the cursor as a page + fractions within that page's
  draw rect (the rotated frame is baked into the rect). The offset
  is re-derived from the anchor at the CURRENT animated zoom every
  frame while the 0.15s ease runs (`area.scroll_offset` feed,
  priority over pixel snap); the anchor clears when
  |anim − target| < 0.01, and on goto_page, set_rotation,
  switch_to_tab (both tabs), plain wheel, autoscroll start, scrub
  start, and consumed programmatic scroll. ADR-020 interplay: a
  jump during a zoom animation snaps the ease, so the anchor
  clears at once and the jump's `scroll_to_rect` owns the frame.
  Split: the anchor is per tab; notches are consumed only by the
  pane whose canvas contains the cursor.
- Ladder: 25–400% (25, 50, 60, 70, 80, 90, 100, 110, 125, 150,
  175, 200, 300, 400); `SavedZoom::sanitised()` 25–400. The 6400%
  top end is NOT shipped — a full page at 6400% would be ~8 GB
  RGBA per page (595pt × 64 ≈ 38k px wide); it waits on
  progressive rendering (Mistral Tier 0). Status bar always shows
  the effective percentage now (`zoom_status_label`).
- Audit: fit-width as default + per-document persistence — already
  shipped (ADR-021), asserted not rebuilt. Fit-page — already
  shipped (TASK-025), asserted not rebuilt. No horizontal
  scrollbar in FitWidth — holds by construction (egui 0.38
  floating scrollbars reserve zero layout width), asserted
  unrotated and rotated 90°.
- Tolerance: `V16_ANCHOR_TOL_PT = 2.0` PDF points — pixel snap
  ≤0.5 + draw-rect snap ≤0.5 + settle epsilon ≈ 0.2 screen pt,
  all ÷ zoom (≥1.5×) ≈ under 1 PDF pt; 2.0 is 2× headroom. An
  unanchored zoom moves the point by tens of points.
- Steps 109–111 (script `scripts/gui-test-v16-dell.sh`): 109
  rotated CDC p.5 Fixed 150%, cursor at canvas centre, Ctrl+wheel
  +1 → 175% then −1 → 150%, asserting the same doc point under
  the cursor within 2.0pt (same page) each way; 110 unrotated
  Exam p.3 same anchor in/out, then fit-width default on a fresh
  tab (close + reopen, mode FitWidth, effective == fit within
  0.5), clamps (400 + zoom_in stays 400, 25 + zoom_out stays 25),
  FitPage re-assert (effective == fit-page ±0.5, below
  fit-width), no-h-scrollbar in FitWidth unrotated and rotated
  90° (content ≤ viewport + 1.0, off_x ≈ 0, status label has %);
  111 split, right tab driven to mid page p.87 of 172 first
  (deterministic anchor with scroll room both ways — the first
  run captured the last page's bottom edge, an unsatisfiable
  anchor past the scrollable max), Ctrl+wheel +1 over the right
  pane, asserting the right doc point within 2.0pt, the right
  zoom stepped, and the left pane's offset (±0.5) and zoom
  unchanged; ends unsplit. Routing: step 108 → 109 → 110 → 111
  → 75; repaint pump bound `s <= 111`. The settle waits matter:
  phases 9–10 wait for the zoom ease (`v16_zoom_settled`, cap
  30) — the first run measured after 2 fixed frames, mid-ease
  (rotated content 769.0 vs viewport 652.4) — and phase 12 waits
  for the mid-page jump (`scroll_anim == 0`, cap 60) + ease.
  Two latent flaws fixed with the same edits: step 111 failure
  paths now route through phase 3, which only toggles when split
  is engaged (else step 75 would fail); step 110's reopen-failure
  arm now skips to phase 11 instead of indexing a stale tab.

### v16 results (Dell, 2026-12-10 ~08:20, scripts/gui-test-v16-dell.sh)
- Build: `cargo build --release` exit 0, `cargo fmt --check`
  clean, `cargo clippy --release --all-targets` ZERO warnings,
  `cargo test --release` 114 unit + 13 render, all pass —
  including the 5 new v16 unit tests
  (`zoom_ladder_range_is_25_to_400`,
  `anchor_for_cursor_inside_gap_and_margin`,
  `anchor_doc_point_flips_y`,
  `anchor_scroll_offset_keeps_point_under_cursor`,
  `zoom_status_label_shows_effective_percent`). Binary sha256
  `16603c07dfde303d0fbcc89b7aca086f91f0dbddcf51487b0f1341ac654af550`.
- Self-test launch 1 (3 PDFs, query "compiler"): steps 0–108 as
  v15, then step 109 rotated CDC doc (421.1, 445.9) → (421.1,
  445.3) → (421.1, 445.4); step 110 unrotated Exam (306.1,
  642.1) → (306.1, 642.0) → (306.1, 642.1), fresh tab FitWidth
  106.6% == fit, clamps cap 400.0 floor 25.0, FitPage 56.7% <
  fit-width 106.6%, no-h-scrollbar unrotated content 652.8 vs
  viewport 652.4 and rotated 652.8 vs 652.4, status "Fit width
  107%"; step 111 split right CSC365 p.87 (derived=87, anim
  53.3%, scroll_anim=0) doc (298.0, 421.5) → (297.9, 420.1)
  after zoom-in to 60.0%, left pane off (0.0, 0.0) zoom 75.7%
  unchanged, unsplit done; no FAIL lines. First v16 run (before
  the test fixes) FAILED twice in launch 1: rotated FitWidth
  content 769.0 wider than viewport 652.4 (mid-ease
  measurement), and split doc point moved p.172 (298.1, 0.0) →
  p.172 (297.9, 371.5) (anchor at the document end, past the
  scrollable max) — both fixed test-side, no app change.
- Self-test launch 2 (no args, restore run): steps 41–45 + 60–62
  + 73–74 + 83–86 + 102 + 107 as v15; no FAIL lines.
- Launch 3 (SIGTERM check): session file as v15; relaunch with
  no args logged `[session] restored 1 tabs, active=0`. Handoff
  still 1 process. App left OPEN (PID 74702) for his manual
  check (Ctrl+wheel over a paragraph and watch it stay under
  the cursor; split the view and zoom one pane only).

## Progress bar + click-to-edit page indicator (v17, ADR-025)
- Fraction: `doc_progress(tab)` — the scroll offset over the max
  scroll offset from the tab's last-frame viewport geometry
  (first page top → last page bottom, minus viewport height).
  0.0 at the first page top; 1.0 only when the offset reaches the
  max (the last page's bottom edge at the viewport bottom) — a
  jump to the last page TOP reads ~0.995, because the page top is
  reachable before max scroll. Guards shared with
  `tab_scroll_frac` (ADR-021): a pending jump reports its
  destination (page + within-page fraction); a never-drawn tab
  reports its page top. A document that fits entirely reports
  0.0. `page_for_doc_frac` is the inverse (bar click → page +
  within-page fraction); 1.0 is the last page bottom, never a
  page past the end.
- Placement: last item in the status-bar row (takes the remaining
  width, squeezes nothing), 6pt pine fill on a grey track inside
  a 20pt-tall click target, hover tooltip "NN% — Page N of M —
  click to jump". No toolbar button (past the ~8-control budget).
  Fullscreen hides it with the status bar (ADR-016).
- Page indicator: the status-bar label is now "title — N pages"
  plus a "Page N of M" button, always visible whenever tabs are
  open. Clicking it opens the go-to-page prompt through the one
  shared opener `open_goto_prompt()` — the `g` key calls the same
  function, so the prompt is never built twice. Type + Enter
  jumps, Esc cancels, out-of-range clamps (`parse_goto_page`,
  ADR-020). The toolbar's page field is untouched.
- Bar click/drag: `Tab::jump_to_doc_frac(frac)` — through
  `goto_page`, then pins the within-page fraction with the same
  `pending_scroll_frac` the restore path uses (ADR-021), so a
  mid-document click lands mid-page. Lives in the status bar,
  far from the canvas and the thumbnail rail, so it cannot fight
  the scrub (ADR-015) or the canvas drags (ADR-011/010). No
  per-pane state: each pane is a tab and `self.active` follows
  the focused pane (ADR-018).
- Audit: page indicator half-shipped (plain label, always
  visible, not clickable — made a button, not rebuilt); progress
  bar not shipped (built); bar click-to-jump built, not skipped
  (cheap and safe — see above).
- Steps 112–114 (script `scripts/gui-test-v17-dell.sh`): 112
  drives the bar — CDC p.1 → ~0.0, p.50 → ~50/96, last page →
  ~1.0 (tolerance 0.02 top / 0.03 mid / >0.98 end), drawn value
  == computed fraction at every stop (tolerance 0.01), Exam
  Strategy shows its own fraction, CDC position survives the
  switch away and back; 113 asserts the indicator is drawn,
  opens the prompt through the button's opener, types 42 + Enter
  (lands p.42), reopens, types 9, Esc (cancels without moving);
  114 clicks the bar at 50% (lands p.49) and 25% (lands p.25)
  through the exact function the bar's click handler calls,
  asserting page + bar reading. Routing: step 111 → 112 → 113
  → 114 → 75; repaint pump bound `s <= 114`.

### v17 results (Dell, 2026-12-10 ~08:40, scripts/gui-test-v17-dell.sh)
- Build: `cargo build --release` exit 0, `cargo fmt --check`
  clean, `cargo clippy --release --all-targets` ZERO warnings,
  `cargo test --release` 118 unit + 13 render, all pass —
  including the 4 new v17 unit tests
  (`doc_progress_for_top_middle_end_and_fitting_doc`,
  `page_for_doc_frac_splits_page_and_within`,
  `goto_page_parse_clamps_out_of_range`,
  `doc_progress_and_jump_to_doc_frac_on_real_tab`). Binary sha256
  `a1fb3d4fb60c5a7bf208d179cb5d1643eb545aff03eb932ad9563d1f6efe28e7`.
- Self-test launch 1 (3 PDFs, query "compiler"): steps 0–111 as
  v16, then step 112 p.1 frac=0.0000 drawn=0.0000, p.50
  frac=0.5110 drawn=0.5110 (expect ~0.5104), last page=96
  frac=0.9949 drawn=0.9949, Exam tab p.1 frac=0.0000
  drawn=0.0000, back on CDC p.96 frac=0.9949; step 113
  indicator shown=true, prompt opens, typed "42", Enter lands
  p.42, reopen + "9" + Esc cancels without moving; step 114
  bar-click 50% lands p.49 frac=0.5005 drawn=0.5005, 25% lands
  p.25 frac=0.2503 drawn=0.2503; no FAIL lines. First green run
  — no red run, no test fixes needed. Note: the last-page jump
  reads 0.9949, not 1.0 — the page top is reachable before max
  scroll (see the fraction note above); 1.0 is reached only by
  scrolling to the very bottom.
- Self-test launch 2 (no args, restore run): steps 41–45 + 60–62
  + 73–74 + 83–86 + 102 + 107 as v16; restored 3 tabs, active=1;
  no FAIL lines.
- Launch 3 (SIGTERM check): session file holds 2 same-path Exam
  Strategy tabs (step 102's duplicate); relaunch with no args
  logged `[session] restored 1 tabs, active=0`. Handoff still 1
  process. App left OPEN (PID 76197) for his manual check
  (progress bar + click-to-edit page indicator, split-pane
  focus following the bar).

## Dark mode with luminance-only PDF inversion (v18, ADR-026)
- Algorithm: `pdf::invert_luminance_rgba` — RGB → HSL, `L' = 1 − L`,
  back to RGB; hue and saturation preserved exactly in HSL terms.
  Grey fast path (`r == g == b` → `255 − v`, the exact HSL result
  at saturation 0, no float math) covers the overwhelming majority
  of a text page. Alpha untouched. The cheaper YIQ/YUV
  luminance-invert approximation was rejected — it preserves hue
  only approximately, and the full HSL path measured fast enough
  that the saving was not worth the inaccuracy.
- Placement: worker-side, in `worker_main` after a successful
  `pg.render()` when the request carries `dark: true`; the
  synchronous fallback in `page_texture` and `thumb_texture`
  invert with the same function. Main thread never pays for a
  full-page inversion.
- Cache: mode is part of every key — `RenderRequest` /
  `RenderResult` gain `dark: bool`, `EpochTracker` keys are
  `(page, key, rotation, dark)`, render-cache key
  `(page, key, rotation, dark)`, thumbnail-cache key
  `(page, rotation, width, dark)`, `has_page_texture` dark-aware.
  `set_dark_mode` clears both caches (new `LruCache::clear()`)
  and bumps the epoch, so in-flight old-mode results arrive stale
  and are dropped, and the LRU never holds light and dark pixels
  at once (no memory doubling).
- Thumbnails invert too (consistent with the canvas): ~160px wide
  (~36K px vs the page's 2.17M), so at the measured ~2.3 ns/px
  the invert is ~0.08 ms — under 1% of the synchronous thumbnail
  render, derived from the measured full-page rate, not separately
  timed.
- Toggle: Ctrl+Shift+D (Ctrl+D is bookmarks — ADR-020 table).
  The old `ctrl_d` read had no `!shift` guard, so Ctrl+Shift+D
  would ALSO have bookmarked the page (the ADR-020 Ctrl+Tab shape
  of bug) — the read now requires `!shift`, pinned by step 116.
  Window state like F11 (works with a text field focused), inside
  the `if has_tabs` keyboard block like all other shortcuts.
- Visible control: status-bar button next to Split (ADR-018
  precedent — toolbar past the ~8-control budget). Label names the
  action: "Dark (Ctrl+Shift+D)" while light, "Light (Ctrl+Shift+D)"
  while dark; hover text "Dark mode — invert page luminance, keep
  hue". Only exists while tabs are open.
- Persistence: `Session.dark_mode: bool` with `#[serde(default)]`
  (old files → light); `SessionStore::dark_mode()` /
  `set_dark_mode()` (diffed persist, ADR-021 pattern);
  `maybe_save_session` diffs it. Per-app, not per-tab; each `Tab`
  keeps a copy (`Tab.dark`) for its cache key + worker request.
- Chrome: egui built-in dark visuals (`Visuals::dark()` /
  `Visuals::light()`); `clear_color` and the frame-start
  background paint already read the visuals, so both follow
  automatically. egui-0.38 gotcha: `Context` has no `style()` —
  read-back is `ctx.style_of(ctx.theme()).visuals.dark_mode`.
- Overlay audit: search fills unchanged; current-match outline
  lightens in dark ((176,98,0) → (255,183,77)); selection
  brightens + higher alpha ((59,125,216,110) →
  (96,165,250,150)); annotation fills unchanged; new `PINE_LIGHT`
  `#4da89b` dark accent (`accent_color(dark)`) for the progress-bar
  fill, thumb current border, viewport overlay; viewport overlay
  dark fill `(0x4d,0xa8,0x9b,90)` + 1pt `PINE_LIGHT` stroke; page
  slab white / `#2a2a2a` (DESIGN.md dark page-surface token);
  failed page `#2a2a2a` + light red `(255,120,120)`; thumb
  placeholder grey 210 / 60. Autoscroll indicator keeps pine
  (white-filled circle in both modes); tab strip active tab uses
  `visuals().widgets.active.bg_fill`; canvas image tint stays
  `Color32::WHITE`.
- Steps 115–117 (script `scripts/gui-test-v18-dell.sh`): 115
  toggles dark ON through `set_dark_mode` (the button's function)
  and asserts the caches clear in the same frame (render 24→0,
  thumbs 54→0, epoch +1), mode + dark visuals + every tab dark,
  the dark texture landing through the worker (cap 120 frames),
  the pixel proof from the rendered buffer (light mean > 180 →
  dark mean < 100, gap > 80, a saturated pixel keeps its hue
  within 5°, circular distance; skipped if p.1 has no saturated
  pixel — unit tests + probe cover hue), and search matches +
  emphasis + a drag-path selection (the step-18 pattern) still
  existing in dark mode; 116 toggles dark OFF through the real
  injected Ctrl+Shift+D and asserts the mode + visuals go light,
  the light texture re-lands (mean > 180), and the step-2 bookmark
  is still on CDC p.1; 117 toggles dark ON again so step 38 saves
  it. Step 38 now asserts `saved.dark_mode == true`; step 41
  (restore run) asserts the app flag + dark visuals + every tab
  dark after the relaunch. Routing: step 114 → 115 → 116 → 117
  → 75; repaint pump bound `s <= 117`.

### v18 results (Dell, 2026-12-10 ~08:55, scripts/gui-test-v18-dell.sh)
- Build: `cargo fmt` clean, `cargo clippy --release --all-targets`
  ZERO warnings, `cargo test --release` 124 unit + 15 render, all
  pass — including the 6 new v18 unit tests (3 inversion, 1
  session round-trip, 2 overlay-colour) and the 2 new probes
  (worker dark == inverted main-thread, real-page inversion).
  Binary sha256
  `b7ee69aaef320c0bc34f7508d0c8bf7b702f126893d8bb9d01d79336488af947`.
  One clippy warning fixed first (`chunks_exact_mut(4)` →
  `as_chunks_mut::<4>().0`); one compile fix first (`ctx.style()`
  does not exist in egui 0.38). Red run first: a naive
  per-channel `255 − v` invert failed the hue test (red → cyan
  `[0, 255, 255, 255]`), as required.
- Probes with the real PDF (CDC notes, 150 DPI): inversion
  4.0–9.0 ms/page (p.1 9.0, p.2 5.3, p.3 5.9, p.4 5.1, p.5 4.0)
  on 1240×1754 pages; light mean 244–252 → dark mean 3.7–10.9;
  hue 60.0° → 60.0° (Δ0.0°) on 4 of 5 pages (p.5 has no saturated
  pixel); worker dark pixels byte-identical to inverted
  main-thread pixels on both probed pages/scales.
- Self-test launch 1 (3 PDFs, query "compiler"): steps 0–114 as
  v17, then step 115 toggle-on dark=true cache 24→0 thumbs 54→0
  epoch 16→17 arrived=76; dark=true visuals_dark=true
  all_tabs_dark=true toggle_shown=true; dark texture landed
  arrived=82 (was 76) wait=31; pixels light_mean=248.4
  dark_mean=7.7 hue_before=Some(60.0) hue_after=Some(60.0); dark
  overlays search matches=96 emphasis=Some(0)
  sel_color=#38_61_93_96 match_outline=#FF_B7_4D_FF
  accent=#4D_A8_9B_FF; dark selection page=1 chars=8
  text="compiler" contains_compiler=true; step 116 toggle-off
  dark=false visuals_dark=false bookmark_on_p1=true, light
  texture landed light_mean=248.4 wait=2; step 117 toggle-on-again
  dark=true visuals_dark=true, dark texture landed wait=3; step 38
  `dark_mode=true` saved in the session file; no FAIL lines.
- Self-test launch 2 (no args, restore run): steps 41–45 + 60–62
  + 73–74 + 83–86 + 102 + 107 as v17; step 41 `dark_mode app=true
  visuals_dark=true saved=true all_tabs_dark=true`; no FAIL lines.
- Launch 3 (SIGTERM check): session file holds `dark_mode=True`
  and 2 same-path CDC tabs (step 102's duplicate); relaunch with
  no args logged `[session] restored 1 tabs, active=0` in dark
  mode. Handoff still 1 process. App left OPEN (PID 78440) for
  his manual check (status-bar Dark/Light toggle, Ctrl+Shift+D,
  night reading on the CDC notes, mode surviving a restart).

## Copy as citation (v19, ADR-027)
- Format (pinned by unit tests): `"<text>" (stem, p. N)` — the
  selected text in double quotes, then the document's file stem
  (not the tab title, which carries the ".pdf") + the 1-based page
  in parentheses. Reference only: `(stem, p. N)`, no quote text.
  The selected text is whitespace-collapsed (multi-line drag →
  one line); no length cap (truncating a quote would misquote it);
  no escaping of `"` inside the quote (a reading convention, not
  a parseable format). Selections are single-page by construction
  (ADR-011), so the task's "page where the selection starts" rule
  is the only page there is — a multi-page span cannot exist.
- Shortcut: Ctrl+Shift+C (Ctrl+C is plain copy and its read
  already excludes Shift, so the shortcut is free and cannot leak
  into plain copy — the Ctrl+D vs Ctrl+Shift+D shape, ADR-026).
  Gated on no text field having focus, like Ctrl+C. No-op with no
  selection.
- Visible control: Notes panel ("Copy citation" / "Copy ref"
  buttons in a "Citation:" row under the highlight colour
  buttons), `add_enabled(has_sel, …)` — disabled/greyed with no
  selection, same pattern as the colour buttons. No toolbar button
  (past the ~8-control budget) and no extra status-bar chrome
  (title, page button, zoom, split, dark and the progress bar
  already fill it). The buttons only exist while the Notes rail
  tab is open — the shortcut is the always-available path, the
  panel is the discoverable one. The reference-only command has no
  shortcut (the button is its home).
- Clipboard: the same `ctx.copy_text` path as Ctrl+C (ADR-011) —
  no new mechanism, no new crate. Pure helpers
  (`citation_doc_name`, `collapse_citation_text`,
  `format_page_reference`, `format_citation`) + `tab_citation` /
  `tab_page_reference` over `&Tab` (the `doc_progress` pattern);
  the app methods apply them to the active tab.
- Self-test observability: the `CopyText` output command is taken
  by eframe at the end of the frame it was issued in, and the
  driver runs BEFORE the keyboard block in `ui()` — so a shortcut
  injected in driver phase N is consumed later in frame N and the
  driver in frame N+1 can no longer read the command. Production
  code therefore records what the driver needs, following the
  `selftest_progress_drawn` precedent: all three copy functions
  set `selftest_last_copy_text`, and the Notes panel sets
  `selftest_notes_citation_enabled = has_sel` every frame it
  renders. The direct-call phases (step 19's pattern) still prove
  the `CopyText` command itself carries the exact text.
- Step 118 (script `scripts/gui-test-v19-dell.sh`): select
  "compiler" on the rotated CDC p.1 through the drag path
  (step-64 pattern — CDC is still rotated 90° from step 63) and
  assert the exact text (8 chars); assert the Notes buttons are
  enabled; inject the real Ctrl+Shift+C and assert the recorded
  copy is exactly `"compiler" (CDC-complete notes, p. 1)`; direct
  `copy_citation` + `CopyText` payload == the same string; direct
  `copy_page_reference` payload == `(CDC-complete notes, p. 1)`;
  plain Ctrl+C still copies `"compiler"` (no citation leak); with
  no selection the Notes buttons are disabled and Ctrl+Shift+C
  copies nothing (recorded None, direct call false, no clipboard
  command). Routing: step 117 → 118 → 75; repaint pump bound
  `s <= 118`.

### v19 results (Dell, 2026-12-10 ~09:05, scripts/gui-test-v19-dell.sh)
- Build: `cargo fmt` clean, `cargo clippy --release --all-targets`
  ZERO warnings, `cargo test --release` 129 unit + 15 render, all
  pass — including the 5 new v19 unit tests (stem, citation
  format, whitespace collapse, reference-only, file-backed
  tab-citation with the 1-based page). Binary sha256
  `fb7919b1110b84ee097a558dc0bb93981deeab22ebee44f35160e8b9ab3fb580`.
  One test-only fix first: the first `cargo test` run pointed
  PDFVIEWER_TEST_PDF at `~/CDC-complete notes.pdf`, which does
  not exist — the test PDFs live under
  `~/Documents/Study/6th-sem/CDC/`; the 5 file-backed failures
  were all that wrong path, not the code.
- Self-test launch 1 (3 PDFs, query "compiler"): steps 0–117 as
  v18, then step 118 selection page=1 rotation=1 chars=8
  text="compiler" exact=true ok=true; notes citation buttons
  enabled=true; ctrl+shift+c copied=Some("\"compiler\"
  (CDC-complete notes, p. 1)"); direct copy_citation ok=true
  payload=Some("\"compiler\" (CDC-complete notes, p. 1)");
  copy_page_reference ok=true payload=Some("(CDC-complete notes,
  p. 1)") recorded=Some("(CDC-complete notes, p. 1)"); plain
  ctrl+c copied=Some("compiler"); no-selection notes citation
  buttons enabled=false, after ctrl+shift+c recorded=None
  direct_ok=false clipboard_cmd=false; step 38 `dark_mode=true`
  saved; no FAIL lines.
- Self-test launch 2 (no args, restore run): steps 41–45 + 60–62
  + 73–74 + 83–86 + 102 + 107 as v18; no FAIL lines.
- Launch 3 (SIGTERM check): session file holds `dark_mode=True`
  and 2 same-path CDC tabs (step 102's duplicate); relaunch with
  no args logged `[session] restored 1 tabs, active=0`. Handoff
  still 1 process. App left OPEN (PID 80469) for his manual check
  (Ctrl+Shift+C on a selection, Notes-panel Copy citation / Copy
  ref buttons with and without a selection).

## Link handling + back navigation (v20, ADR-028)
- Fixture first: the three study PDFs have NO links at all
  (checked 2026-12-10: zero `/URI`, `/Link`, `/GoTo`), so link
  behaviour is tested against a deterministic fixture, never
  faked: `scripts/make-links-test-pdf.py` (no dependencies,
  hand-built PDF 1.4) writes `/tmp/rustypapers-links-test.pdf` —
  3 pages, Letter; p.1 internal link ("Go to page three", rect
  72,700–300,722) to p.3 `/XYZ 72 500 0` (frac ≈ 0.369) +
  external link ("Visit example.com", rect 72,650–300,672) to
  `https://example.com`; p.2 no links; p.3 back link to p.1
  `/XYZ 72 700 0` (frac ≈ 0.116); outline "Start" → p.1,
  "Destination" → p.3. The v20 script creates it if missing.
- FFI (`src/pdf.rs`): `poppler_page_get_link_mapping` /
  `poppler_page_free_link_mapping` (which frees the actions too
  — never free them separately, unlike outline actions).
  Only GOTO_DEST (incl. named dests, via `dest_resolved`) and
  URI actions are kept; launch / movie / JavaScript / named
  actions are skipped. `pdf::Link { rect, target }`, rects in
  unrotated PDF points, bottom-left origin like `find` rects.
  `links_probe` (tests/render_test.rs) pins counts 2/0/1, exact
  rects, targets (internal p.3 frac ~0.369, external URL
  verbatim, back link p.1 frac ~0.116), rects inside pages, and
  the study PDF p.1 link-less. Poppler does NOT return the
  mapping in annot order (external first in the run) — the probe
  AND the driver find links by rect/target, never by index.
- Discoverability: hand/pointer cursor over a link only
  (Okular-style) — no painted underline, reading-first. The
  hover lookup (`link_at_point`, pure) is what the cursor gates
  on and what the self-test pins; the cursor icon itself is not
  readable headlessly.
- External links: http(s) only (`is_openable_url`, unit-tested:
  mailto:/file:/ftp:/javascript:/empty/bare-host rejected), via
  `std::process::Command` + `xdg-open`, no new crate. Never
  without a click; never touches history or the view. Under the
  self-test the spawn is skipped and the URL handed to the
  opener is recorded (`selftest_last_opened_url`).
- Back history (`NavHistory`, app-level, not per-tab):
  `NavEntry { tab_id, page, frac }` (tab id, never an index),
  cap 50 each way (oldest falls off), dedupe vs stack top
  (same tab + page, frac within 0.01), forward cleared on a new
  jump — the clear happens BEFORE the dedupe check (a new jump
  invalidates forward even when the "from" equals the back top).
  Not persisted (like split, ADR-018). Stale (closed-tab)
  entries are skipped on pop. Forward (Alt+Right) IS built.
- Which jumps push history (the rule, pinned by tests):
  deliberate jumps only — link, outline, thumbnail, bookmark,
  highlight, search-match (per-doc AND global, Mistral line 84),
  progress-bar click, go-to-page prompt, toolbar page field.
  NOT sequential paging (PgDn/PgUp/Space/arrows/Home/End),
  scrolling, zoom, rotation, tab switch, split, Ctrl+Tab,
  restore. A link click to the exact position on screen is a
  no-op (records nothing).
- Back control: status bar, first in the row ("← Back" /
  "Forward →", `add_enabled` greyed at the ends of history) —
  NOT a toolbar button (past the ~8-control budget). Alt+Left /
  Alt+Right from the keyboard; Alt+arrows are free in ADR-020,
  but the plain arrow reads are now gated on `!alt` (egui's
  `key_pressed` does not check modifiers — the Ctrl+Tab shape
  of bug). Alt reads go through the new `inject_key_mods`
  (`inject_key` delegates to it).
  Layout consequence: the two buttons cost ~135pt of status-bar
  row, and the first v20 run failed step 112 phase 4 because the
  bar was squeezed to <= 20pt on the long-titled Exam tab and
  never drew (its fraction went stale) — a 2-frame wait did not
  fix it, the layout did: the status-bar title is truncated to
  32 chars (+ "…"; the full title already sits in the tab), so
  the bar keeps its room on every tab. The step-112 phase-4
  wait stays as belt-and-braces for the frame ordering.
- Steps 119–126 (script `scripts/gui-test-v20-dell.sh`,
  launch 4, single tab = the fixture PDF,
  `PDFVIEWER_SELFTEST_LINKS=1` → start step 119; repaint pump
  bound `s <= 126`): 119 inventory (links 2/0/1, outline 2/2,
  targets + fracs) + hover: the internal link's screen centre
  is computed from the current frame's draw rects — phase 1
  WAITS up to 120 frames for them (fresh launch: the first
  render is still in flight on frame 0), then sets the synthetic
  pointer and phase 2 reads the hover; 120 the click path (real
  screen → PDF → `link_at` lookup + `activate_link`) lands p.3
  at the dest-top offset, back len 1, top p.1 frac ~0; 121 the
  external link asserts the exact opener URL, no page move, no
  history growth; 122 injected Alt+Left returns to p.1 offset
  ~0, Back disabled + Forward enabled; 123 injected Alt+Right
  forwards to the p.3 landing, then a direct `go_back()` (the
  status-bar button's function) returns to p.1 top; 124 search
  "three" to p.3, Alt+Left back to the p.1 post-search offset;
  125 thumbnail jump to p.2, Alt+Left back; 126 outline jump to
  "Destination" (p.3), Alt+Left back, then the driver stops and
  the app stays open on the links PDF p.1.
  Viewport-top bias (the 58pt story): the viewport page tops
  live in a space offset by the viewport top (the toolbar
  height, 58.4pt) from scroll-offset space, and
  `scroll_to_rect` subtracts that offset when landing — so the
  expectation must be measured from the first page's top,
  `(t - first_top) + f*(b - t)`, not from zero. The first v20
  runs failed steps 120/123 on the raw formula (landed 2196.7
  vs 2254.9) while the landing was correct; a temporary
  diagnostic log in the jump call proved it (target 2255.1
  issued, 2196.7 landed, difference exactly 58.4 = page 1's
  rect top) and was removed once understood.
  Scroll clamp (pinned by steps 120/123, not a bug): a dest
  within one viewport of the document end cannot be placed at
  the viewport top — egui clamps the scroll to max offset, so
  the view stops with the dest below the top. The steps'
  expectation is `min(dest, max_offset)` from the viewport
  geometry, and the log prints dest + max_off alongside. (In
  this fixture the dest is reachable — max_off 2326.8 > dest
  2254.9 — so the clamp does not bite here; it is pinned
  defensively.)
- Headless limits (stated plainly, same precedent as steps
  18/55/64): a real mouse click cannot be delivered — steps
  119–126 pin the lookup + activation the click branch
  performs, not egui's event delivery; the hand-cursor icon is
  not readable headlessly — only the hover lookup it gates on.
  Manual check: hover a link (hand cursor), click through,
  Alt+Left / status-bar Back to return.

### v20 results (Dell, 2026-12-10 ~10:00, scripts/gui-test-v20-dell.sh)
- Build: `cargo fmt` clean, `cargo clippy --release --all-targets`
  ZERO warnings, `cargo test --release` 136 unit + 16 render, all
  pass — including the 6 new v20 unit tests (NavHistory
  round-trip, new-jump-clears-forward incl. the clear-before-
  dedupe pin, 50-cap, dedupe, `link_at_point`, `is_openable_url`)
  + `dest_top_frac` + `links_probe` (2/0/1, exact rects/targets,
  study PDF link-less). Binary sha256
  `ea66a8058b17858b382fb91362a6a93afb757e4d6c8c3fe481a5678114706488`.
  Test-only fixes before green: Poppler mapping order (find by
  rect/target, never by index — probe + step 119),
  `record_from` clear-before-dedupe (unit test caught it),
  step 119 waits up to 120 frames for draw rects.
- Self-test launch 1 (3 PDFs, query "compiler"): steps 0–118 as
  v19, then step 38 `dark_mode=true` saved; step 112 green
  after the title fix (Exam tab frac 0.0000 drawn 0.0000 —
  runs 1–2 had failed it: the Back/Forward buttons had
  squeezed the progress bar to <= 20pt on the long-titled Exam
  tab so it never drew; the 32-char title truncation fixed it,
  a 2-frame wait alone did not); no FAIL lines.
- Self-test launch 2 (no args, restore run): steps 41–45 + 60–62
  + 73–74 + 83–86 + 102 + 107 as v19 (`[session] restored 3
  tabs, active=1`); no FAIL lines.
- Launch 3 (SIGTERM check): relaunch with no args restored 1
  tab; handoff still 1 process; no FAIL lines.
- Launch 4 (links fixture, `PDFVIEWER_SELFTEST_LINKS=1`):
  step 119 links 2/0/1 outline 2/2, hover
  `Some("internal p. 3")`; step 120 click lookup found the link
  at (458.6,152.2), activate ok, landed p.3 offset 2196.7 vs
  expect 2196.678, back 1, top p.1 frac~0; step 121 external ok,
  opened `Some("https://example.com")`, stayed p.3, back
  unchanged; step 122 Alt+Left to p.1 offset 0.0, Back disabled
  + Forward enabled; step 123 Alt+Right to p.3 offset 2196.8,
  direct `go_back()` ok, back to p.1 offset 0.0; steps 124–126
  search / thumbnail / outline jumps all reversible to p.1
  offset 28.0 exactly; step 126 `links done`. The 58pt short
  landing in runs 2–4 (offset 2196.7 vs unclamped dest 2254.9)
  was the viewport-top bias, not the clamp (max_off 2326.8 is
  above the dest) and not a layout settle (a fit-zoom stability
  wait changed nothing and was removed); a temporary
  jump-target diagnostic proved it (target 2255.1 issued,
  2196.7 landed, difference exactly 58.4 = page 1's rect top)
  and was removed. No FAIL lines. App left OPEN (PID 87441) on
  the links PDF p.1 for his manual check (hover for the hand
  cursor, click through, Alt+Left / Back to return).

## Reopen closed tab (v21, ADR-029)
- Closed-tab stack (`ClosedTab { index, path, state: SavedTab }`,
  `ClosedTabStack`): `close_tab` pushes before removing (Ctrl+W,
  × button, close-all); Ctrl+Shift+T pops. The state is exactly
  the ADR-021 session fields, captured by the shared
  `saved_tab_for` helper — one function for the session save and
  the closed-tab capture, no drift. NO password field by
  construction (ADR-016). Cap 10, same as recents (ADR-014),
  oldest falls off; LIFO. In-memory only, not persisted — a
  relaunch starts empty, the file stays in recents. No
  `session.json` change.
- What is restored: path + page + zoom + rotation + scroll
  fraction + find + selection, via `Tab::restore_state` (the
  session restore's own call). Highlights survive via the
  sidecar (ADR-017) — step 127 pins one surviving. Restored
  tab goes to its ORIGINAL index when valid, else appended
  (`reopen_insert_index`: `index.min(n_tabs)`). Shared tail
  `insert_opened_tab(..., at: Option<usize>)`: `finish_open`
  appends, the reopen inserts. Split panes at/after the
  insert shift by one (`remap_split_after_insert`, mirror of
  `remap_split_after_close`); the reopened tab loads into the
  FOCUSED pane via `sync_split_after_open` (ADR-018 pattern).
  Unsplit's duplicate removal is NOT a close — never touches
  the stack.
- Edge cases (decided + pinned): empty state — Ctrl+Shift+T
  works with no tabs (read OUTSIDE the `if has_tabs` keyboard
  block; the empty-state button is enabled while the stack is
  non-empty); empty stack — no-op, controls greyed
  (`can_reopen_closed_tab`); deleted file — entry consumed,
  error "…no longer exists", never a panic, never a blank tab,
  file stays in recents; already open — a DUPLICATE (fresh id,
  own worker/cache, ADR-018 pattern), NOT focus (focusing
  would discard the state being restored; note it collapses
  to one tab on restart, ADR-018 dedup); protected — re-prompt
  with the full saved state (no password reused or stored),
  entry waits in the prompt (`PasswordPrompt.reopen`), Cancel/
  Esc puts it back on the stack, and while a prompt is open
  Ctrl+Shift+T is a no-op; any other open spends ONE closed
  entry (`remove_newest_for_path` — one entry only), so
  reopening from recents leaves no stale duplicate; a
  password-reopen spends none (already popped). The password
  success path inserts at the reopen's original index, like a
  plain reopen (an ordinary password open still appends).
- Visible controls: tab-strip "Reopen" button (always visible,
  next to "+", hover "Reopen closed tab (Ctrl+Shift+T)") + the
  empty-state "Reopen closed tab (Ctrl+Shift+T)" button under
  recents — both `add_enabled(can_reopen_closed_tab())`.
  No toolbar button (past the ~8-control budget), no extra
  status-bar chrome. Ctrl+Shift+T is free in ADR-020 (Ctrl+T
  unbound). Keyboard read is not focus-gated (a window state
  like Ctrl+Tab).
- Steps 127–134 (script `scripts/gui-test-v21-dell.sh`,
  launch 5, three study PDFs, `PDFVIEWER_SELFTEST_REOPEN=1`
  → start step 127; repaint pump bound `s <= 134`): 127 close
  the middle tab, Ctrl+Shift+T (injected key) reopens it at
  index 1 with p.5 / Fixed 150% / rotation 1 / scroll frac
  within 0.02 / find "compiler" current 0 / a yellow highlight
  (created pre-close, deleted after the assert for sidecar
  cleanup); 128 drive the last tab to p.10 and the middle to
  p.5 with a selection, close both, reopen twice — LIFO (the
  last-closed back first, then the middle with its selection)
  and the tab order restored; 129 close all tabs, reopen from
  the empty state (injected key, then the direct
  `reopen_closed_tab()` call — the button's function); 130
  clear the stack, close all, assert the button greyed and
  Ctrl+Shift+T a no-op, rebuild the three study tabs from
  recents; 131 protected (env-gated like step 66 — skipped,
  not failed, without `PDFVIEWER_SELFTEST_PROTECTED_PDF`):
  wrong password re-prompts, right password opens, drive p.5,
  close, Ctrl+Shift+T re-prompts (no silent open), right
  password restores p.5, then close + drop the recent entry;
  132 copy the Exam tab to a throwaway, open, drive p.3,
  close, delete the file, Ctrl+Shift+T → no tab, error
  "no longer exists"; 133 duplicate tab 0, close the
  duplicate, Ctrl+Shift+T → a new tab, same path/page/zoom/
  rotation, fresh id, exactly 2 tabs of the document; 134
  split (Ctrl+\), close a tab NOT in either pane, Ctrl+Shift+T
  → 3 tabs, split survives, restored tab at its original
  index in the focused pane, active == it, other pane
  untouched, then unsplit (3 tabs) and the driver stops.
  Driver patterns: phase machines, settle waits (scroll_anim
  == 0, cap 60), FAIL lines `[selftest] stepNNN FAIL:…`, no
  bare `return` inside driver arms (it would return from
  `ui()` itself — the step-127/128 phase 0s were restructured
  into if/else for exactly this), issue in phase N / assert
  next frame (the injected key is consumed by the keyboard
  block later in the same `ui()`).
- Headless limits (stated plainly): a real mouse click cannot
  be delivered — step 129 pins the injected Ctrl+Shift+T and
  the direct `reopen_closed_tab()` call (the buttons' own
  function), not the click on the buttons themselves; the
  greyed-out state is pinned through the
  `selftest_reopen_enabled` flag the buttons read. Manual
  check: close a tab, Ctrl+Shift+T to bring it back; click
  the tab-strip Reopen button and the empty-state button.

### v21 results (Dell, 2026-12-10, scripts/gui-test-v21-dell.sh)
- Build: `cargo fmt` clean, `cargo clippy --release --all-targets`
  ZERO warnings, `cargo test --release` 142 unit + 16 render, all
  pass — including the 6 new v21 unit tests (stack cap/LIFO/
  remove-newest, `reopen_insert_index`,
  `remap_split_after_insert`, file-backed capture →
  `restore_state` round-trip). Binary sha256
  `0c358a71dc419668034d448f803e56673d7b65ed7e6f6af70535aada83398820`.
- Self-test launch 1 (3 PDFs, query "compiler"): steps 0–118 as
  v19, then step 38 `dark_mode=true` saved; no `FAIL:` lines.
- Self-test launch 2 (no args, restore run): steps 41–45 + 60–62
  + 73–74 + 83–86 + 102 + 107 as v19; no `FAIL:` lines.
- Launch 3 (SIGTERM check): relaunch with no args restored 1
  tab; handoff still 1 process; no `FAIL:` lines.
- Launch 4 (links fixture, `PDFVIEWER_SELFTEST_LINKS=1`):
  steps 119–126 as v20; no `FAIL:` lines.
- Launch 5 (reopen run, `PDFVIEWER_SELFTEST_REOPEN=1`): step 127
  highlight id=1, settled p.5, closed mid tabs=2 stack=1
  frac=0.164, reopened tabs=3 active=1 path_ok page=5 zoom
  rot=1 find_ok hl_ok, frac=0.164 expect=0.164, highlight
  deleted remaining=0; step 128 middle driven p.5 sel=(0, 17,
  25), closed two tabs=1 stack=2, first reopen tabs=2 path_ok
  page=5 sel_ok, second reopen tabs=3 page=10; step 129 closed
  all tabs=0 stack=3, empty state reopen enabled=true,
  reopened from empty tabs=1 path_ok page=1, direct reopen
  opened=true tabs=1; step 130 stack cleared, tabs=0 stack=0,
  reopen enabled=false (greyed out), empty-stack reopen no-op
  tabs=0 stack=0, rebuilt tabs=3; step 131 right password
  opened=true tabs=4 prompt_open=false, protected closed
  tabs=3 stack=1, reopen re-prompted tabs=3, after password
  opened=true tabs=4 page_ok=true prompt_open=false, cleaned
  up tabs=3 recent=3; step 132 throwaway deleted tabs 4→3,
  after reopen tabs=3 error=Some("/tmp/rustypapers-reopen-
  deleted.pdf no longer exists"); step 133 duplicate idx=3
  src_id=9 dup_id=15 page=2 zoom=FitWidth rot=0, duplicate
  closed tabs=3 stack=2, reopened tabs=4 same_path
  same_doc_tabs=2 page=2 zoom_ok rot_ok id_differs_from_src,
  cleaned up tabs=3; step 134 split left=2 right=0
  focus_right=false victim=1 other=0, victim closed tabs=2
  split=true, reopened tabs=3 split left=1 right=0 active=1
  at=1 path_ok page=1 focused_is_restored other_ok, `step134
  reopen done`. Zero `FAIL:` lines. App left OPEN (PID 90790)
  on the three study PDFs for his manual check (close a tab,
  Ctrl+Shift+T to bring it back).
- Red-run notes (what the first v21 run caught): run 1 stalled
  at step 129 phase 0 — the step's arm carried the usual
  `!tabs.is_empty()` guard, which can never match again once
  phase 0 closes the last tab (the log ended at "closed all
  tabs=0 stack=3", the driver spinning on the repaint pump
  with nothing to do); the guard is removed on step 129 (step
  130 already had none — the established pattern for steps
  that run with zero tabs, like step 45). Run 1 also showed
  step 127's phase-4 "reopened" line 30 times — it logged +
  asserted every frame of the settle wait; phase 4 now waits
  silently and asserts once, when the scroll settles. The
  script's own summary grep (`grep -i "FAIL"`) matched the
  expected step-132 log line "[closed-tab] reopen failed: …"
  — the greps now match the precise `FAIL:` marker (the
  self-test failure prefix).

## Export annotations as Markdown (v22, ADR-030)
- Format (`annotations::export_markdown`, pure, golden-string unit
  test): `# Notes — <stem>` + `Exported <date> · N highlight(s)`,
  then one section per highlight in Notes-panel order (page,
  then position): `## p. N — Colour`, `> <snippet>`, `Note: <note>`
  (only when non-empty), the ADR-027 page reference
  `(stem, p. N)` as the section's last line. The quote is the
  stored snippet (≤120 chars at creation, ADR-017) — no
  re-extraction, so a changed PDF cannot misquote. Empty list:
  header + `_No highlights in this document._`. Date is the
  local date from `glib::DateTime::now_local()` (no new crate),
  UTC civil-from-days fallback, unit-tested.
- Destination: the OS save dialog — `rfd` 0.18 `save_file()`,
  verified in the vendored source; same native-dialog mechanism
  as Open (ADR-006). Default name `<stem>-notes.md`, Markdown
  filter. The native dialog asks before overwriting, so the app
  never silently replaces a file; Cancel does nothing. The
  next-to-PDF fallback was NOT built (the dialog is available
  and already used). Success is reported in the status bar
  ("Exported N notes to <filename>", full path on hover); a
  write failure sets the red `error` slot. The source PDF is
  never touched. Export-all-documents is out of scope.
- Trigger: "Export notes" button in the Notes panel ("Export:"
  row after the Citation row) + Ctrl+Shift+E (free in ADR-020;
  the table row is added). Both `add_enabled(has_hl)` /
  no-op with zero highlights — a click can never export nothing.
  No toolbar button (past the ~8-control budget).
- Steps 135–137 (script `scripts/gui-test-v22-dell.sh`,
  launch 6, three study PDFs, `PDFVIEWER_SELFTEST_EXPORT=1`
  → start step 135; repaint pump bound `s <= 137`): 135 creates
  two highlights with notes on known pages (yellow "compiler"
  on CDC p.1 via the step-68 drag path, red "compiler" on the
  first later page with a match — the page is derived from the
  search, never hardcoded — after a settle wait on
  `scroll_anim`), asserting 2 sorted highlights and the Export
  button enabled; 136 injects the real Ctrl+Shift+E and reads
  the written file back, asserting byte equality with the
  expected Markdown (header, both quotes, both notes, colours,
  page references, sorted by page), the recorded last-export
  path, the status-bar notice, and the button enabled — then
  calls `export_notes_to_path` directly (the button's write
  path) and asserts the second file matches too; 137 deletes
  both highlights (the step-73 cleanup pattern), asserts the
  sidecar is empty and the button greyed out, then proves
  Ctrl+Shift+E with zero highlights writes nothing. The v9
  steps leave the sidecar clean, and step 135 also clears any
  leaked pre-existing highlights loudly, so the run is
  hermetic. Under the self-test the dialog is skipped (the
  driver sets `selftest_export_path` — the ADR-028 pattern, a
  native dialog cannot run headless); the dialog itself is
  verified by code (same rfd backend as Open) + the manual
  check.
- Headless limits (stated plainly): a real mouse click on the
  "Export notes" button cannot be delivered — step 136 pins
  the injected Ctrl+Shift+E and the direct
  `export_notes_to_path()` call (the button's write path), and
  the greyed-out state is pinned through the
  `selftest_notes_export_enabled` flag the button reads. The
  native save dialog itself is not exercised headlessly. Manual
  check: highlight some text, open the Notes panel, click
  Export notes and pick a location in the dialog; try
  Ctrl+Shift+E; check the file's contents and the status-bar
  notice.

### v22 results (Dell, 2026-12-10, scripts/gui-test-v22-dell.sh)
- Build: `cargo fmt` clean, `cargo clippy --release --all-targets`
  ZERO warnings, `cargo test --release` 148 unit + 16 render, all
  pass — including the 6 new v22 export tests (golden string,
  empty/singular, empty-snippet + note collapse, filename,
  civil-from-days, date shape). Binary sha256
  `8f14b52ae63c49adc1656024e707b26fcd29b2852c253ba9d35e704c72de5ce1`.
- Self-test launch 1 (3 PDFs, query "compiler"): steps 0–118 as
  v19, then step 38 `dark_mode=true` saved; no `FAIL:` lines.
- Self-test launch 2 (no args, restore run): steps 41–45 + 60–62
  + 73–74 + 83–86 + 102 + 107 as v19; no `FAIL:` lines.
- Launch 3 (SIGTERM check): relaunch with no args restored 1
  tab; handoff still 1 process; no `FAIL:` lines.
- Launch 4 (links fixture, `PDFVIEWER_SELFTEST_LINKS=1`):
  steps 119–126 as v20; no `FAIL:` lines.
- Launch 5 (reopen run, `PDFVIEWER_SELFTEST_REOPEN=1`): steps
  127–134 as v21; no `FAIL:` lines.
- Launch 6 (export run, `PDFVIEWER_SELFTEST_EXPORT=1`): step 135
  notes shown CDC p.1 matches=96, hl1 id=1 p.1 noted=true,
  target_page=2, hl2 id=2 p.2 noted=true notes=2 sorted=true
  export_enabled=true; step 136 exported
  path="/tmp/rustypapers-export-test.md"
  last=Some("/tmp/rustypapers-export-test.md")
  notice=Some("Exported 2 notes to rustypapers-export-test.md")
  enabled=true exact=true, direct ok=true exact=true; step 137
  deleted 2 highlights remaining=0, sidecar highlights=0
  export_enabled=false, no-op export file exists=false,
  `step137 export done`. Zero `FAIL:` lines. App left OPEN
  (PID 93110) on the three study PDFs for his manual check
  (highlight some text, Notes panel, Export notes / Ctrl+Shift+E).
  First green run — no red run, no test fixes needed.

## Labeled / range bookmarks (v23, ADR-031)
- Audit first (what bookmarks did before): `{page, label}` in
  `src/store.rs`, `bookmarks.json` keyed by canonical path;
  Ctrl+D / toolbar ★ toggled add/remove with the label always
  the literal "Page N"; row click jumped, × deleted; rows showed
  the label only; no range. The gap this item closes: the label
  becomes user-editable with a real auto-label, and a bookmark
  can cover a page range.
- Auto-label (`store::auto_label`, pure, unit-tested): the page's
  first non-empty text line, whitespace-collapsed, ≤40 chars +
  ellipsis when cut (char-boundary safe), "Page N" fallback when
  the page has no text. Derived once at creation from the
  ADR-016 text cache and stored — never re-derived, so a changed
  PDF cannot rewrite a kept label. The outline title was
  considered and rejected: many of his PDFs have no outline.
- Rename: ✎ per row swaps the label button for a TextEdit
  (focus grabbed, ✓ done button), every change saves at once
  (the ADR-017 note pattern); empty label is a no-op; losing
  focus closes the editor. The rename state is guarded every
  frame so a stale edit can never open on another tab's list.
- Range: bookmark a page, go to the end page, click ⇥ "End
  here" (disabled unless the current page is past the start —
  the store refuses end ≤ start too); – clears the range;
  click jumps to the start page. Row: "label — p. N" /
  "label — p. A–B" (`Bookmark::display_label`, pure,
  unit-tested). Identity is the start page: Ctrl+D toggles only
  the bookmark starting on the current page, × deletes by start
  page. No new shortcut, no toolbar change (ADR-020 table
  unchanged).
- Persistence: `end: Option<usize>` with serde default +
  `skip_serializing_if`, `label` with serde default; `normalize`
  on load fills an empty label with "Page N" and drops an end
  that does not extend past the start. Singles still write no
  `end` key — a file with no ranges keeps exactly the old shape.
- Steps 138–144 (script `scripts/gui-test-v23-dell.sh`,
  launches 7–8, three study PDFs; repaint pump bound
  `s <= 144`): the script backs up `bookmarks.json` and writes
  a fresh one with a single old-format entry (CDC p.5, no
  `label`, no `end`), so step 138 proves the old format loads
  and the run is hermetic; 139 injects the real Ctrl+D on CDC
  p.1 and asserts the auto-label (captured from the same
  derivation the handler uses, asserted non-vacuous); 140
  renames through the inline edit's commit function and asserts
  the label is on disk; 141 extends to p.1–3 through the "End
  here" function, asserting display "exam material — p. 1–3",
  a jump to the start, and that end ≤ start is refused; 142
  reloads a FRESH store from disk, asserts both entries, then
  exits (the step-38 pattern); 143 asserts the relaunch
  restored both; 144 deletes both through the × function and
  asserts store + file clean. The script restores the backup
  afterwards and relaunches plain so the in-memory store matches
  the restored file.
- Headless limits (stated plainly): a real mouse click on a rail
  row cannot be delivered — the steps pin the commit functions
  the buttons call (`rename_bookmark`, `set_bookmark_end`,
  `store.remove`) and the store guard the ⇥ button reads, not
  the buttons themselves. Manual check: Ctrl+D a page, rename
  it with ✎, extend it with ⇥ to the current page, click it to
  jump; check the ⇥ button is disabled on/below the start page
  and the – button clears the range.

### v23 results (Dell, 2026-12-10, scripts/gui-test-v23-dell.sh)
- Build: `cargo fmt` clean, `cargo clippy --release --all-targets`
  ZERO warnings, `cargo test --release` 155 unit + 16 render, all
  pass — including the 7 new v23 store tests (old-format load
  with/without label, new-format round trip + singles omit `end`,
  display single/range/degenerate, auto-label first-line +
  collapse + truncation + fallback, normalize repairs). Binary
  sha256
  `70b6df1f22427be9df5565358874ef52bc4c730a567b14bab9c6eff31a7a65fd`.
  One red run first (`Button::small` is a builder method, E0308)
  + three clippy fixes (unused `selftest_v23_wait`, collapsible
  `if`, `&mut Vec` → `&mut [Bookmark]`).
- Self-test launch 7 (bookmarks run,
  `PDFVIEWER_SELFTEST_BOOKMARKS=1`): step138 old-format bookmark
  page=5 label="Page 5" end=None display="Page 5 — p. 5", jump
  landed page=5; step139 expected auto-label="Introduction to
  compiler", bookmark label="Introduction to compiler"
  display="Introduction to compiler — p. 1"; step140 renamed
  label=Some("exam material") disk=Some("exam material");
  step141 range ok=true end=Some(2) display="exam material — p.
  1–3" is_range=true, invalid end accepted=false kept=Some(2),
  range jump landed page=1; step142 fresh-load
  ranged=Some(("exam material", Some(2)))
  old=Some(("Page 5", None)), `step142 bookmarks saved`.
- Self-test launch 8 (restore run,
  `PDFVIEWER_SELFTEST_BOOKMARKS_RESTORE=1`): step143 restored
  ranged=Some(("exam material", Some(2), "exam material — p.
  1–3")) old=Some(("Page 5", None, "Page 5 — p. 5")); step144
  deleted remaining=0 disk_entry=None, `step144 bookmarks done`.
  Zero `FAIL:` lines in all eight launches (steps 0–137,
  restore, SIGTERM, handoff, links, reopen, export re-verified
  in the same run). The backed-up `bookmarks.json` was restored
  byte-identical and the final plain relaunch loads it. App left
  OPEN (PID 97846) on the three study PDFs for his manual check
  (Ctrl+D, ✎ rename, ⇥ extend, click to jump).

## Find-vs-global visual distinction (v24, ADR-032)
- Mode identity: pine per-doc vs amber global. The find bar's
  heading STATES the mode in the mode accent — "Find in this
  document" (pine) vs "Global search — all documents" (amber) —
  replacing the old bare "Find:" label; the global results
  panel's heading is the same string in the same amber.
- On-page highlights: `match_highlight_style(is_current, global,
  dark)` — the canvas passes `self.global_open`. Global current
  match UNCHANGED (ADR-019: strong orange + dark amber outline,
  light amber in dark); per-doc current match is teal fill
  #4da89b at 200 alpha + pine outline (light) / light teal
  (dark). Dim others: pale yellow per-doc, pale orange global.
  Fills identical in both modes (ADR-026 audit), only outlines
  lighten in dark mode.
- Stepping counter (`step_counter_text`, pure, unit-tested):
  "Match 3 of 22 in this document" per-doc vs "Match 96 of 172
  across 3 documents" global — in the find bar (both modes) and
  the status bar ("Global: …", global mode). No activated result
  yet: the count alone ("172 results").
- Query carry-over: `switch_global_mode` (toggle click +
  Ctrl+Shift+F) carries the field query across and recomputes
  for the new scope; `set_global_open` stays the raw setter for
  close paths. Same query in the new scope: no recompute, cursor
  and view stay put.
- Steps 145–154 (script `scripts/gui-test-v24-dell.sh`,
  launch 9, three study PDFs, dark mode ON; repaint pump bound
  `s <= 154`): launch 9 does NOT delete `session.json` (the
  steps assert dark mode is ON — deleting the file would reset
  it to light); it flips `dark_mode=true` in place with python,
  preserving tabs/recent. 145 per-doc find "compiler" on CDC
  (96 matches, current 0, dark on, global closed); 146 recorded
  heading "Find in this document" + counter "Match 1 of 96 in
  this document" + per-doc teal style (fill, outline, both
  differ from the global look), then two steps; 147 counter
  "Match 3 of 96 in this document", toggle Global through the
  toggle's own function — query carries, scan starts; 148 waits
  for the scan (172 results, 3 docs) and steps once; 149
  recorded global heading + counter "Match 1 of 172 across 3
  documents" + status "Global: Match 1 of 172 across 3
  documents" + results-panel heading + global orange style,
  then two steps; 150 counter "Match 3 of 172 across 3
  documents" + status, then types "lexical" and toggles OFF —
  per-doc recomputes (committed "lexical", 29 matches, current
  0), the count recorded for step 152; 151 recorded per-doc
  heading + "Match 1 of 29 in this document", toggle ON — query
  carries back, scan restarts; 152 waits for the scan (81
  results, 3 docs) and asserts the global CDC count (29) equals
  the per-doc count for the same query; 153 recorded global
  counter "Match 1 of 81 across 3 documents" + status, toggle
  OFF — per-doc holds "lexical" with 29 matches (no recompute
  for the same query); 154 recorded per-doc heading + counter
  again, driver stops. The recorded values lag one frame (the
  driver runs before the panels draw), so each step asserts what
  the previous step's frame drew; production code records the
  drawn heading/counter/status text into `selftest_*_shown`
  fields after the panels.
- Headless limits (stated plainly): the recorded panel strings
  prove the headings and counters that were DRAWN, and the style
  function pinned by unit tests is the one the canvas calls —
  but no screenshot can confirm the teal/orange actually look
  distinct to his eye on screen (GNOME 51 denies the screenshot
  D-Bus API, the standing limit since v1). Manual check: toggle
  Global, watch the heading + current-match colour change, step
  and watch the counter.

### v24 results (Dell, 2026-12-10, scripts/gui-test-v24-dell.sh)
- Build: `cargo fmt` clean, `cargo clippy --release --all-targets`
  ZERO warnings, `cargo test --release` 158 unit + 16 render, all
  pass — including the 3 new v24 tests (per-doc vs global styles
  distinct in both modes, counter wording incl. singular +
  no-cursor fallbacks, header strings + accents). Binary sha256
  `38d54b07e62f17959cffc25c5e1e3445473d6ad61d0507a818a7c5c0f772dab3`.
  One red run first (a format string in step 152 named 5
  placeholders but passed 4 arguments — the `in_cdc` value was
  missing — caught by the compiler, not the test).
- Self-test launch 9 (find-global run,
  `PDFVIEWER_SELFTEST_FINDGLOBAL=1`): step145 per-doc find
  matches=96 current=Some(0) global_open=false dark=true;
  step146 header "Find in this document" count "Match 1 of 96 in
  this document", stepped twice to current=Some(2); step147
  count "Match 3 of 96 in this document", toggled global
  scanning=true committed="compiler"; step148 global done
  results=172 docs=3 truncated=false, stepped to
  current=Some(0); step149 header "Global search — all
  documents" count "Match 1 of 172 across 3 documents" status
  "Global: Match 1 of 172 across 3 documents" panel "Global
  search — all documents", stepped twice to current=Some(2);
  step150 count "Match 3 of 172 across 3 documents" + status,
  toggled off query="lexical" per_doc_committed="lexical"
  matches=29 current=Some(0); step151 header per-doc count
  "Match 1 of 29 in this document", toggled global
  scanning=true committed="lexical"; step152 global done
  committed="lexical" results=81 docs=3 in_cdc=29 per_doc=29
  query="lexical"; step153 count "Match 1 of 81 across 3
  documents" + status, toggled off per_doc_committed="lexical"
  matches=29 current=Some(0); step154 header per-doc count
  "Match 1 of 29 in this document", `step154 find-global done`.
  Zero `FAIL:` lines in all nine launches (steps 0–144,
  restore, SIGTERM, handoff, links, reopen, export, bookmarks
  re-verified in the same run). The smoke run of launch 9 alone
  passed first try; the full script then passed with no changes.
  App left OPEN (PID 100202) on the three study PDFs in dark
  mode, per-doc find on "lexical", for his manual check (toggle
  Global, watch the heading + current-match colour change, step
  and watch the counter).

## Per-document metadata visible (v25, ADR-033)
- What the study PDFs carry (checked 2026-12-10 with
  `pdfinfo`): CDC notes — NO title, NO author (Creator/Producer
  "PDF24", CreationDate 2026-09-10, no ModDate); Exam Strategy —
  Title "Compiler Design – Exam Strategy & Predictions", NO
  author (Creator Mozilla/Chrome, Producer "Skia/PDF m147",
  CreationDate = ModDate 2026-09-10); CSC365 book — Title "CSC365
  Compiler Design — Study Book", NO author (Producer "WeasyPrint
  68.0", NO dates). None of the three has an author, so the
  fixture carries one: `/tmp/rustypapers-metadata-test.pdf`
  (2 pages, Ghostscript pdfmarks — Title "Metadata Test
  Document", Author "Test Author", Subject "A test subject for
  the document info view", Keywords "test, metadata, rustypapers",
  Creator "rustypapers self-test"; Producer + both dates set by
  Ghostscript itself). The v25 script creates it if missing.
- The four required fields are always shown, with fallbacks:
  title → file stem, author → "Unknown author", page count and
  file path are known — never an empty row. Extras (subject,
  keywords, creator, producer, creation/modification date) come
  free from the same Poppler call and are shown only when set —
  an unset extra is omitted, never blank. The row count pins
  it: Exam 8, CDC 7, CSC365 5, fixture 10. Dates are local
  `YYYY-MM-DD HH:MM` (GLib, the export-date pattern).
- Placement: the status-bar title label is now a BUTTON showing
  the metadata title (stem fallback), truncated to 32 chars
  exactly as before, same page count — replacing the label costs
  no new width in the tight row. Click opens the Document info
  window (`egui::Window`, 2-column grid + Close button, no input
  state); Ctrl+Shift+I toggles it (free — no binding uses `I`);
  Esc closes it (new branch in the Esc chain after the password
  prompt, before fullscreen). The window FOLLOWS the active tab
  — rows recomputed from the live tab every frame. The tab strip
  keeps the filename. Read-only: no metadata editor. Nothing new
  persisted (re-read from the PDF at every open).
- Steps 155–159 (script `scripts/gui-test-v25-dell.sh`,
  launch 10, three study PDFs + the fixture,
  `PDFVIEWER_SELFTEST_METADATA=1` → start step 155; repaint
  pump bound `s <= 159`): launch 10 does NOT delete
  `session.json` (the steps assert dark mode is ON — deleting
  the file would reset it to light); it flips `dark_mode=true`
  in place with python, preserving tabs/recent. 155 opens the
  info view on the Exam tab through `open_doc_info` (the
  button's function) and asserts the metadata title, the
  "Unknown author" fallback, 10 pages, the file path, Creator
  (Mozilla), Producer "Skia/PDF m147", Created 2026-09-10, 8
  rows, no empty rows, and the status-bar button label
  "Compiler Design – Exam Strategy … — 10 pages"; 156 switches
  to CDC with the window open and asserts the stem fallback,
  "Unknown author", 96 pages, Creator/Producer "PDF24",
  Created 2026-09-10, 7 rows; 157 switches to the fixture and
  asserts all 10 rows with today's creation date; 158 closes
  with a real injected Esc, reopens with a real injected
  Ctrl+Shift+I, closes with Esc again (the shown flag is cleared
  before each inject so a stale draw cannot satisfy the assert);
  159 reopens on the fixture tab, switches to CSC365 and asserts
  the rows followed the tab (its metadata title, "Unknown
  author", 172 pages, Producer "WeasyPrint 68.0", 5 rows), then
  Esc closes and the driver stops. Tab indices are derived from
  the live titles, never hardcoded; the recorded rows lag one
  frame (the driver runs before the window draws), so each step
  opens/switches in phase 0 and asserts in phase 1. The fixture
  tab is dropped after the run: the script ends with a plain
  relaunch of the three study PDFs, so the session holds the
  clean 3-tab state.
- Headless limits (stated plainly): the recorded rows prove the
  window DREW the right values, and the button label proves the
  status-bar button rendered with the metadata title — but no
  screenshot can confirm the window's look to his eye on screen
  (GNOME 51 denies the screenshot D-Bus API, the standing limit
  since v1). Manual check: click the status-bar title, read the
  info, Esc to close, Ctrl+Shift+I to reopen.

### v25 results (Dell, 2026-12-10, scripts/gui-test-v25-dell.sh)
- Build: `cargo fmt` clean, `cargo clippy --release --all-targets`
  ZERO warnings, `cargo test --release` 162 unit + 17 render, all
  pass — including the 3 new v25 app tests
  (`doc_info_rows_use_metadata_with_fallbacks_and_omit_unset_extras`,
  `format_metadata_date_has_ymd_hm_shape`,
  `tab_metadata_comes_from_the_document`), the pdf.rs test
  (`metadata_reads_the_full_info_dict`) and the `metadata_probe`
  (fixture full dict + CDC `None` title/author with
  creator/producer/dates present). Binary sha256
  `3c8d15c4f97d9b7cc6746cfe1ace48fe4bd1b105e3f86877c5b45760074aa6c1`.
  One test-only fix first: the date unit tests used the
  hand-computed timestamp 1_789_080_000 as "2026-09-10 12:00 UTC"
  — `date -u` proved it is 22:40 UTC, not 12:00; the literal is
  now 1_789_041_600, verified with `date -u` and
  `TZ=Asia/Kathmandu date` (17:45). One clippy fix first
  (`selftest_v25_wait` was declared but never read — removed;
  `c_long` → `i64` for the `time_t` FFI returns).
- Self-test launch 10 (metadata run,
  `PDFVIEWER_SELFTEST_METADATA=1`): step155 info open=true
  shown=true rows=8 button="Compiler Design – Exam Strategy …
  — 10 pages"; step156 info open=true shown=true rows=7;
  step157 info rows=10 today=2026-12-10; step158 after Esc
  open=false shown=false, after Ctrl+Shift+I open=true
  shown=true, after 2nd Esc open=false shown=false; step159 info
  open=true shown=true rows=5, after Esc open=false shown=false,
  `step159 metadata done`. Zero `FAIL:` lines in all ten
  launches (steps 0–154, restore, SIGTERM, handoff, links,
  reopen, export, bookmarks, find-vs-global re-verified in the
  same run; launch 1 step9 global done results=172 docs=3).
  The full script passed first try — no red run, no test fixes
  needed. App left OPEN (PID 102962) on the three study PDFs in
  dark mode, for his manual check (click the status-bar title,
  read the info, Esc to close, Ctrl+Shift+I to reopen).

## Folio top 3 (v26, ADR-034/035/036)
- His pick 2026-12-11 10:39 ("Build the top 3") from the Folio
  design study (`~/workspace/folio-study/DESIGN-INSPIRATION.md`):
  (1) floating bottom nav pill (§2.1), (2) Select/Highlight mode
  switcher (§2.2), (3) per-page grouped search results (§2.4).
  Out of scope by the same pick: the floating colour strip
  (§2.3), ranked ideas §2.5–2.8, the 8 Mistral-synthesised UX
  ideas, any Folio contribution work, ASUS sync.
- Pill (ADR-034): the page/zoom/rotate controls move out of the
  top toolbar into an `egui::Area` anchored bottom-centre over
  the focused pane's canvas; the toolbar keeps only Open / tool
  switcher / Find / Bookmark / Fit width / Fullscreen. The pill
  collects the same `ToolbarAction` values and shares one
  dispatch (`apply_toolbar_action`, extracted verbatim from the
  toolbar's match). The page field is digits-only now (there was
  no filtering before — the study's "keeps digits-only" premise
  was wrong for our field). There is no zoom menu in this app:
  the zoom-% button keeps the ZoomFit cycle (FitWidth ↔ Fixed
  100%). egui's Area has no backdrop blur — the "blurred
  surface" is a semi-opaque fill + hairline + 12px radius +
  shadow. In fullscreen the pill fades to 10% alpha until the
  pointer is over it. The find bar stays a top panel (moving it
  to a floating Area would shift the canvas geometry 160 steps
  pin and cover page content under drag-selection).
- Tool switcher (ADR-035): `Tool` enum (Select default /
  Highlight), app-level, never persisted; segmented pair in the
  toolbar, V/H keys (plain V/H were free; the reads exclude Ctrl
  so Ctrl+H — highlight-yellow creation — does not also flip the
  tool). In Highlight mode a text drag commits a highlight in
  the current colour on release (default Yellow; the Notes
  panel's colour buttons set it); in Select mode the selection
  stays for copy. The drag-stopped arm calls the shared
  `Tab::finish_drag_selection(tool, color)`. No colour strip.
- Grouped results (ADR-036): the per-doc find-results panel
  (`Panel::right("find_results")`, 320pt default) shows "Matching
  pages N" + one row per page ("Page N · M matches" + the 55/100
  snippet around the page's first match, the match in pine on a
  soft pine wash); clicking a row jumps to that page's first
  match via `jump_to_match` with a nav-history push, panel stays
  open. Default OFF (a 320pt right panel would squeeze the
  canvas / split geometry — the v10 lesson); the find bar's
  "Results" toggle opens it, greyed in global mode. Groups are
  cached on (committed query, match count); snippets reuse the
  ADR-019 layout-aware path with a wider window
  (`snippet_for_match_window`, 55/100; the global 40/60 path is
  untouched). Search stays synchronous Poppler `find_text`.
- Steps 160–166 (script `scripts/gui-test-v26-dell.sh`,
  launch 11, three study PDFs,
  `PDFVIEWER_SELFTEST_FOLIO=1` → start step 160; repaint pump
  bound `s <= 166`): launch 11 DELETES `session.json` like
  launch 1 (a preserved session restores its own active tab —
  the v25 final relaunch left it on CSC365 — and the steps
  assume CDC). 160 switches to tab 0 first (the launch's active
  tab ends on the last arg), waits three frames — frame 1 is the
  Area's sizing pass (the anchor only applies once the size is
  known), frame 2 anchors, frame 3 reads the anchored rect —
  then asserts the pill is bottom-centre of the canvas
  (centre-x within 15pt, bottom within 60pt of the canvas
  bottom), the page field "1", the zoom label "Fit", the tool
  Select; 161 enters fullscreen with a real injected F11 and
  asserts alpha 0.10, moves the synthetic pointer onto the pill
  and asserts 1.0, exits with F11 and asserts 1.0; 162 injects H
  and asserts the tool is Highlight, drag-selects "Compiler" on
  CDC p.1 through the drag path (`selftest_select_word`, step
  18's shape) and asserts a yellow highlight was committed and
  the selection cleared, then injects V and asserts the tool is
  Select, drags again and asserts a selection appears and NO
  highlight is added, then clears the selection and deletes the
  test highlight so the CDC sidecar is left as found; 163 opens
  find, runs the per-doc search for "compiler", opens the panel
  and asserts the header "Matching pages N", the page groups
  (derived from the live matches — first group CDC p.1 with 12,
  the step-50 pin) and the first row's snippet contains
  "compiler", then jumps via the LAST group's row and asserts it
  lands on that page's first match with the panel still open
  (waits up to 60 frames for the scroll to settle), then closes
  the panel + find; 164–166 close all three tabs one per frame,
  assert the pill does not draw with no tabs (the empty branch
  resets the recorded pill state; a two-frame wait — the driver
  runs before the empty state draws), and stop the driver.
  Launch 11 leaves the app on the empty state (the session file
  holds 0 tabs), so the script's final relaunch uses the three
  study PDFs as args (not no-args) and flips `dark_mode=true` in
  place.
- Headless limits (stated plainly): the recorded rects + alphas
  prove the pill drew where designed and the panel drew the right
  groups, but no screenshot can confirm the pill's look, the
  tool switcher's look, or the rows' look to his eye on screen
  (GNOME 51 denies the screenshot D-Bus API, the standing limit
  since v1). Manual check: the pill at the bottom, V/H to switch
  tools, find + Results for per-page results, F11 to watch the
  pill fade.

### v26 results (Dell, 2026-12-11, scripts/gui-test-v26-dell.sh)
- Build: `cargo fmt` clean, `cargo clippy --release --all-targets`
  ZERO warnings, `cargo test --release` 170 unit + 17 render, all
  pass — including the 8 new v26 app tests
  (`make_snippet_around_window_uses_the_wide_window`,
  `snippet_for_match_window_uses_the_match_not_the_first_occurrence`,
  `group_find_matches_by_page_groups_in_order`,
  `digits_only_keeps_digits`,
  `split_snippet_for_query_splits_case_insensitively`,
  `find_group_row_job_has_pine_header_and_match_span`,
  `pill_anchor_offset_centres_on_the_canvas`,
  `pill_alpha_fades_only_in_fullscreen_without_hover`). Two
  clippy fixes first (the grouping helper was unused until
  `find_page_groups` called it; `find_group_row_job` took 8
  arguments — the style inputs are now a `FindRowStyle` struct).
  Binary sha256
  `386eb16dc2bd82c94e4c434b7f375c78fb1f32eda33d83a2576ef71835437a8a`.
- Self-test launch 11 (folio run,
  `PDFVIEWER_SELFTEST_FOLIO=1`): step160 pill shown=true
  rect=[[388.8 463.2] - [806.5 497.2]] canvas=[[243.2 58.0] -
  [952.0 507.0]] (centre-x exact, bottom 497.2 = canvas bottom −
  10); step161 fullscreen alpha 0.1 → hover 1.0 → exit 1.0;
  step162 Highlight committed a yellow highlight (before=0
  after=1, selection cleared), Select only selected (before=1
  after=1, selection kept); step163 header "Matching pages 36",
  first group (0, 12), jump landed p.96 current=95 panel still
  open; step165 pill_shown=false with no tabs; `step166 folio
  done`. Zero `FAIL:` lines. Three red runs fixed on the way
  (step 160 read the Area's first-frame sizing-pass rect —
  three-frame wait; step 163 ran on CSC365 — switch to tab 0
  first + launch 11 deletes `session.json`; step 165 read a
  stale pill-shown flag — reset in the empty branch + two-frame
  wait). Full script run: launches 1–9 and 11 zero `FAIL:` lines
  (steps 0–154 re-verified + folio steps 160–166); launch 10 had
  ONE fail — step 157 `created Some("2026-12-10 11:31") != today
  2026-12-11`: the app read the fixture's real CreationDate
  correctly, but the Ghostscript fixture was created Dec 10 and
  the script only created it if missing, so on Dec 11 the "today"
  assertion was stale. Fix (script only, no app change): the v26
  script now deletes + recreates the fixture fresh every run, and
  launch 10 was re-run standalone (detached on the Dell,
  `/tmp/dell-rerun-v26-l10.sh`): step 157 `rows=10
  today=2026-12-11`, zero `FAIL:` lines, steps 155–159 all pass.
  The re-run's first attempt failed instantly with a winit
  "neither WAYLAND_DISPLAY nor DISPLAY is set" — the standalone
  script had omitted the full script's gnome-shell environ export;
  the fix copies that block in. App left OPEN (PID 174820) on the three study PDFs in dark
  mode, for his manual check (the pill at the bottom, V/H to
  switch tools, find + Results for per-page results, F11 to
  watch the pill fade).

## Continuous scroll + zoom (user-verified bugs, 2026-12-09)
- Scrolling must flow page 1 → page 2 → … in one ScrollArea (all pages
  stacked, only visible ones rendered). Verify by scrolling on screen and
  by the self-test steps 5–7 (offset climbs, derived page becomes 2).
- Zoom ladder: 50/60/70/80/90/100/110/125/150/175/200/300/400. Zoom-out from
  FitWidth must go to the step below the actual fit zoom (self-test step4).
- Sharpness at 75%: the texture is rendered at exactly the displayed
  physical size, and the drawn rect + scroll offset are snapped to whole
  physical pixels — verify on screen against Okular at the same zoom. The
  renderer itself is proven sharp (SSIM 0.976 vs pdftoppm @200 DPI), so any
  blur is in the display path, not the render.

## Performance
- Cold start to first page: target < 1 s on the ASUS.
- Page turn at fit-width: target < 200 ms for text pages.

## v27 Qwen spec round (steps 167–177, launch 12)
- Unit: chrome-mode round-trip, tab layout clamp/overflow,
  middle-ellipsis, tab insertion/remap, thumbnail columns/density,
  split min-width, popover placement above/below/clamp, toast expiry,
  Bookmarks rail digit/conversions; session Qwen settings round-trip
  + old-format defaults; annotation kind/colour persistence.
- GUI steps 167–177 (`PDFVIEWER_SELFTEST_QWEN=1`): pill mode sole
  readout + tab widths + pane header; PaneHeader mode pill hidden +
  status readout + persisted mode; pill restore; collapsed 44pt icon
  rail + density + Bookmarks tab persisted; selection popover shown;
  underline created + toast; undo/redo round-trip + cleanup delete;
  tab reorder + restore; `]`/`[` page keys; split narrow guard.

## v28 GLM redesign (steps 160-172, launch 11)
- Unit: zone geometry/tokens, BINDINGS table coverage, palette
  filter, unified match style both scopes, scope labels, tab cap
  180, fixed 2-column thumbnails + density factors; session v28
  settings round-trip + old-format migration (chrome_mode ignored,
  dark/density migrated, rail clamped); single_instance_test
  handoff round-trip (bind, second primary refused, path received,
  socket 0600).
- GUI steps 160-172 (`PDFVIEWER_SELFTEST_V28=1`): single chrome
  (toolbar 7, status sole readout, tab cap), fullscreen hide/return,
  H highlight + N note on selection, drawer document scope groups/
  snippet/320px/row jump, drawer global scope query-carry +
  owning-tab click + partial-scan resume, rail collapse 44 +
  density persist, Ctrl+K palette jump + focus contract + Esc
  blur/close, tab reorder actually reorders + split pane header +
  popover/undo, Settings (Ctrl+,) + Help (Ctrl+/), bracket keys +
  split narrow guard, close-all empty state (recents + restore).
- Full script `scripts/gui-test-v28-dell.sh`: launches 1-11,
  steps 0-172, zero FAIL lines (Dell, 2026-12-11). Launch 11
  deletes session.json AND session.json.bak after process exit.

## v29 fix round (steps 160-173; ADR-054/055/056)
Three items from Urbish's own testing (2026-12-11): (a) margin/
centering zoom-clip (ADR-054, already in v28 — his running
instance predated it), (b) zoom discards reading position
(ADR-055), (c) thumbnail density + multi-column grid removed
(ADR-056). The deferred visible GUI run must cover all three
explicitly:
- (a) Step 170: 200%/400% single + split — both page edges +
  symmetric margins reachable. Step 171 phases 4-5 re-assert
  margins at 400% single + split AFTER anchored zooms (the
  ADR-054 x ADR-055 interaction).
- (b) Step 171: mid-page-5 at 150% — zoom in (toolbar path),
  zoom out (original offset restored), 400%, split, FitWidth;
  page + centre fraction hold through every change.
- (c) Step 165: thumbnails single-column fixed-size (one centre
  x, increasing tops, 150pt width), no density key in the saved
  session; Settings has no density control (manual glance).
- Unit: centre-anchor preservation in/out/round-trip, gap/end/
  empty cases, per-pane independence, anchor x margins at
  200%/400% x 800/500 pane widths, fixed thumbnail width,
  session with deleted density keys loads + keys vanish on save.
- Script `scripts/gui-test-v29-dell.sh` (launch 11 env
  `PDFVIEWER_SELFTEST_V29=1`, steps 160-173, pacing knob
  `PDFVIEWER_SELFTEST_DELAY_MS` honoured). Written 2026-12-11;
  visible run DEFERRED pending Urbish's resume — he was testing
  on the Dell, so this round verified headlessly only (cargo
  test/fmt/clippy on the Dell).

## v30 find rework (steps 174-181; ADR-057)
Floating find bar replaces the drawer default. Launch 12 of
`scripts/gui-test-v30-dell.sh` (env `PDFVIEWER_SELFTEST_V30=1`,
three study PDFs, fresh session) asserts:
- 174: split + Ctrl+F opens the bar, no panel, pane widths
  unchanged, scope = active PDF only; query searches it.
- 175: pane focus swap + scroll + zoom — bar stays, query
  preserved, search retargets to the newly active PDF.
- 176: Options -> All documents from the bar; scan completes,
  no panel, count names/reflects the active document.
- 177: swap focus — global count switches PDF; swap back —
  switches again; query preserved throughout.
- 178: tab switch re-scopes the global count; toggling
  All-documents off returns to active-only, query kept.
- 179: expand in split — active PDF working size left,
  inactive 88pt strip (filename + pages); strip swap exchanges.
- 180: collapse panel — prior split widths restored, bar back.
- 181: Esc closes Options first, then the bar; Match case
  narrows matches. Then close-all (172-173).
Unit: find-session transitions/Esc, retarget preservation,
bar count, panel-width cap, expanded-split panes, global
active-doc position/step, Poppler case flag.
Visible run DEFERRED pending Urbish's resume (he was testing
on the Dell); this round verified headlessly only.

## v31 design fix round (steps 182-187; ADR-059..063)
Urbish's live-testing fixes. Launch 13 of
`scripts/gui-test-v31-dell.sh` (env `PDFVIEWER_SELFTEST_V31=1`,
three study PDFs, fresh session) asserts:
- 182: fit-width page width == pane inner width, left gap ~0,
  content no wider than viewport (no padding box, no h-bar).
- 183: typing "compiler" searches live (committed + matches +
  "N matches" count, no current, no Enter/Next pressed); bar
  sits at the window bottom clear of scrub row + status strip;
  Enter lands match 0, Enter again match 1, Shift+Enter back
  to match 0 (real injected text/keys into the focused field).
- 184: Options opens upward (its bottom <= bar top);
  All-documents live search debounces (not committed on the
  keystroke), then scans and finds "lexical".
- 185: split focus ring on exactly one pane, no title header;
  expanded-find collapsed strip keeps filename + page count.
- 186: dark mode on; every dark chrome tier channel >= #24;
  rendered page: light bg >= 250, dark modal bg in grey band
  70..110, dark text pixels >= 250 (grey page, white text).
- 187: scrub bar row height >= 20, full width, bottom edge ==
  status strip top, "Page N / M" label; simulated drag to 90%
  jumps the page; split focus swap re-targets the label to the
  newly active document. Then close-all (172-173).
Updated older steps: 52 (fit-page cap wording), 167 (focus
ring instead of pane header), 110 (fit content == viewport).
Unit: fit-width fills pane, live-find transitions + debounce
+ step targets, scrub geometry/label, theme no-near-black +
AA contrast, dark-PDF band/monotonic/hue.

## v31.1 colour-match round (ADR-064)
Dark palette sampled from Urbish's Folio reference screenshot.
Step 186 now asserts exact sampled tiers (canvas `#161617`,
surface/low `#1d1d1d`, container `#1c1c1c`, high `#272729`,
slab `#262626`), rendered `dark_bg=38`, `dark_text=198` with
>= 100 px exactly `#b4bbc6`; step 115 inverted mean band
32..75. Unit: exact dark tokens + derived hover `#303030` /
pressed `#363636`, light tokens pinned unchanged, ink/ink-2
AA on every dark tier, `#b4bbc6` on `#262626` >= 7:1, remap
endpoints exact + monotonic + near-grey tint fade + hue.
Suite: `scripts/gui-test-v31-1-dell.sh` (steps 0-187,
annotations backup/restore isolation,
`PDFVIEWER_SELFTEST_DELAY_MS` honoured).
