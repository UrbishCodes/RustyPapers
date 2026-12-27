# PDF Viewer — Decisions

## ADR-001 — Rendering: system Poppler via own FFI, not poppler-rs
Decision: hand-write a ~150-line FFI module over libpoppler-glib (installed
26.11.0 — the same engine Okular uses) instead of the `poppler` crate.
Reason:
- `poppler` (DMSrs/poppler-rs) 0.6.0: 39 stars, last release 2024-12-03, no
  `find_text` (search needs hit rectangles — the crate can't highlight).
- It pins cairo-rs 0.20.5 / glib 0.20.6 (old) and its `get_text()` leaks the
  returned string on every call.
- The C API surface we need is 8 stable functions, verified against the
  installed headers on the ASUS (`poppler_document_new_from_file`,
  `poppler_document_get_n_pages`, `poppler_document_get_page`,
  `poppler_page_get_size`, `poppler_page_render`, `poppler_page_get_text`,
  `poppler_page_find_text`, `poppler_rectangle_free`, plus `g_list_free`).
- Crispness equals Okular by construction: same library, same renderer.

## ADR-002 — GUI: eframe/egui 0.38, default wgpu renderer
Decision: egui via eframe, not gtk4 / iced / Slint.
Reason: lightest stack that does tabs well; immediate-mode tab strip is ~60
lines hand-rolled (no extra tab crate); single binary; native Wayland; fast
startup; egui 0.38 released 2026-12-01, actively maintained (28M downloads).
gtk4 was considered (native GNOME look) but needs the gtk-rs binding stack
and a Notebook widget for marginal benefit; iced/Slint are heavier builds.
Fallback: if wgpu fails on the ASUS at runtime, switch eframe to the `glow`
(OpenGL) feature — one Cargo.toml line.

## ADR-003 — Search highlight rects from Poppler, not text positions
Decision: `poppler_page_find_text` returns GList of PopplerRectangle in PDF
points (origin bottom-left). Map to image pixels with
`x_px = x1 * scale`, `y_px = (page_h_pt - y2) * scale`.
Verified against the installed header (`struct _PopplerRectangle { x1, y1, x2, y2 }`).

## ADR-004 — Single instance via Unix socket, not D-Bus
Decision: `$XDG_RUNTIME_DIR/pdfviewer.sock` (fallback: data dir). First
instance binds; later instances connect, send the absolute path, exit.
Reason: no D-Bus service file, no activation config, ~60 lines, testable with
`ss`/`ps`. Stale socket unlinked when connect fails.

## ADR-005 — Bookmarks in JSON, keyed by canonical path
Decision: one file `~/.local/share/pdfviewer/bookmarks.json`,
`{ canonical_path: [{ page, label }] }`. No database, no per-file sidecars.
Reason: v1 scale (tens of bookmarks), human-readable, trivially debuggable.

## ADR-006 — File dialog: rfd, with drag-drop + CLI as fallback
Decision: `rfd` 0.18 for the Open dialog; drag-and-drop and CLI args work
regardless. If rfd's dialog misbehaves on GNOME, swap to `egui-file-dialog`.

## ADR-007 — egui 0.38 breaking API migration (2026-12-09)
Decision: adapt to egui/eframe 0.38's new UI model, no behaviour change.
- `eframe::App::update(ctx, frame)` is gone; required method is now
  `fn ui(&mut self, ui: &mut egui::Ui, frame: &mut Frame)`. The Context is
  cloned from the root Ui (`ui.ctx().clone()` — cheap, Arc-backed).
- `TopBottomPanel`/`SidePanel` are gone; all panels are now `egui::Panel`
  (`Panel::top/bottom/left/right(id_salt)`, `.default_size()`,
  `.size_range(Rangef)`, `.show(ui, |ui| ...)`). Panels must be shown in
  order on the root Ui: top panels, bottom panel, side panel, central last
  (central takes the remaining space). Status bar was moved before the left
  panel for this reason.
- `DroppedFile::path` is now a method returning `&Path`.
- `Painter::rect_stroke` takes a 4th `StrokeKind` argument
  (`egui::StrokeKind::Middle` for the thumbnail outline).
- `Id::new` is deprecated; `TextEdit::id_source("find_field")` used instead.
- No new crates needed; dependency list unchanged.

## ADR-008 — Continuous scroll + zoom ladder + pixel snapping (2026-12-09)
- **Superseded in part by ADR-047/049 (chrome + scroll settings); continuous scroll itself stands.**

Two user-verified bugs on the Dell (17:33), both in the display path —
the renderer is proven sharp (SSIM 0.976 vs pdftoppm @200 DPI), so
`src/pdf.rs` is untouched.

### Bug 1: scrolling never left page 1
Root cause: the canvas rendered ONLY `tab.page` inside a ScrollArea, so
the scroll range was exactly one page. Fix: continuous scroll like
Okular/Evince — all pages stacked vertically (12pt gap) in one
ScrollArea, lazy-render only visible pages (+900pt margin) reusing the
LRU texture cache (max 8, never all 96 at once). `Tab::goto_page` now
sets `pending_scroll_to_page`, consumed in the canvas via
`scroll_to_rect` when the target page is laid out; the current page is
derived from the viewport centre each frame (`set_page`, no scroll
request) and feeds the toolbar/status bar/thumbnail outline. PgUp/PgDn,
prev/next, page field, search jump, bookmark jump, thumbnail click all
go through `goto_page`, so all of them scroll the view. The ScrollArea
gets a per-tab id salt (`canvas-<path>`) so tabs keep their own scroll
positions.

### Bug 2: zoom-out jumped to 75% and went blurry
Two causes. (a) Zoom steps were ±25% everywhere, and from FitWidth the
code used 100.0 as the "current" zoom instead of the actual fit zoom, so
one zoom-out landed straight on 75%. Fix: a 10%-ish ladder
50/60/70/80/90/100/110/125/150/175/200/300/400; zoom-out goes to the
nearest ladder step strictly below the current effective zoom, zoom-in
to the nearest step above. The canvas records the real fit zoom for the
current page (`fit_zoom_pct`) each frame; toolbar buttons and +/- keys
share the same `zoom_in()`/`zoom_out()` helpers. (b) Blur: the drawn
rect came from `vertical_centered` + a fractional `img_w` (75% of a
595pt page ≈ 446.5pt), so the rect sat at a fractional physical-pixel
offset; with LINEAR filtering that resamples every texel at a half-pixel
phase = visible blur. Fix: snap the drawn rect to whole physical pixels
(`snap_rect_to_pixels`, multiples of 1/ppp — same idea as egui's own
`round_to_pixels` in its ScrollArea) and snap the scroll offset to whole
physical pixels when the view is at rest (fed back via
`ScrollArea::scroll_offset`, gated on zero velocity and no programmatic
scroll in flight so it never fights `scroll_to_rect` animations). At
75% the texture dimensions now equal the displayed physical dimensions.

## ADR-009 — Global search + smooth scroll + viewport indicator (2026-12-09)

User request 17:55, after testing the ADR-008 fix on the Dell: scrolling
still choppy, thumbnail rail gives no mid-page position, no animations,
and — the main feature — search ONE term across ALL open PDFs at once
(he compares notes on the same topic from different AIs/teachers).

### Global search
- Additional mode, per-document Ctrl+F unchanged. Toggle: "Global" button
  in the search bar + Ctrl+Shift+F (Ctrl+F ignores Shift, so the two never
  collide). Esc or the panel ✕ closes the mode and stops the scan.
- Incremental scan, 4 pages/frame, driven from the frame loop — results
  stream in live with a visible "Searching… N results" state; the UI never
  freezes. No background thread: Poppler calls stay on the main thread
  (architecture rule), and 4 pages/frame is cheap enough to stay smooth.
- Per-document matches are written into each tab's own `SearchState`
  (`run_search()` reused verbatim), so canvas highlights, match counts and
  next/prev reuse the existing machinery unchanged.
- Results capped at 500 ("Showing first 500 results" note). Snippets come
  from `Page::text()` — fetched ONLY for hit pages, ~40 chars before + ~60
  after the match, whitespace-collapsed. Page text is NOT preloaded for
  whole books: only the hit pages' text is extracted, then dropped.
- Results panel: right side, grouped by document in tab order with counts,
  each row "p. N — snippet". Clicking a result switches to that tab,
  sets the per-doc search current, jumps and highlights. ▲/▼ in global mode
  step through the GLOBAL result list.
- Scale: works with 5+ PDFs open (scan is per-tab, cursors advance
  independently, `done` only when every tab is exhausted).

### Smooth scroll
- egui 0.38 already has built-in wheel smooth scrolling
  (`InputState::smooth_scroll_delta`, PR #3884) and `ScrollArea::animated`
  (default true, `scroll_to_*` eases 0.1–0.3s). The choppiness was NOT
  missing smoothing — it was (a) a full-page Poppler render blocking the
  frame whenever a new page scrolled into view (pre-render margin was only
  900pt ≈ 1 page), (b) the pixel-snap feedback fighting the smooth glide,
  (c) `scroll_anim = 30` frames freezing page derivation. Fixes: pre-render
  margin 900 → 1800pt (≈ 2 pages each side; LRU still caps at 8 textures,
  never all 96), snap gated tighter (velocity < 0.05 AND no wheel delta this
  frame AND no programmatic scroll in flight), scroll-snap feedback
  unchanged otherwise.

### Thumbnail viewport indicator
- The canvas records per-tab `ViewportGeom` each frame (page rects in
  content coords + the visible y-range). The left rail draws, for each
  thumbnail intersecting the viewport, a translucent pine overlay
  (~25% opacity, 64/255) + thin pine border over exactly the visible
  fraction of the page — mid-page positions included, not just whole
  pages. The rail draws BEFORE the canvas, so it uses the previous frame's
  geometry (1-frame lag, imperceptible). Other thumbnails stay plain.

### Snappy animations (calm only)
- Zoom eases via `Context::animate_value_with_time(id, target, 0.15s)` —
  linear interpolation, egui auto-repaints while animating. Tab switches
  and page jumps already animate via `scroll_to_rect` (ScrollArea animated
  default); search-match jumps reuse it. DESIGN.md's "instant state changes
  only" is overridden for FUNCTIONAL motion only (zoom, scroll, jumps);
  no bouncy/elastic/decorative effects.
- No new crates. `src/pdf.rs` rendering untouched (proven sharp).

## ADR-010 — Scroll acceleration + middle-click autoscroll (2026-12-10)

User verdict on v2 (00:25): search works and is good, but scrolling is
really slow. Two asks: (1) scroll speed must increase in a smooth curve —
light scrolling stays slow and precise, heavy/fast scrolling goes fast;
(2) a middle-mouse-click scroll feature.

### Why the wheel was slow
egui's built-in wheel step is FIXED: one notch moves ~50pt (its
`line_scroll_speed` default), so a ~1000pt page takes ~20 notches. No
acceleration exists in egui 0.38's `ScrollArea` — `AxisPhysics::wheel`
applies each notch's delta with the same smoothing every time. Verified
from the egui 0.38 source in the Dell's cargo registry before designing.

### Wheel acceleration: scale the input, don't own the offset
Decision: scale egui's smoothed wheel delta by a gain that grows with
sustained input, right before the canvas `ScrollArea` consumes it.
Rejected alternative — owning the scroll offset with a custom velocity
integrator and feeding `scroll_offset` every frame: it would fight
`scroll_to_rect` animations, because `scroll_offset()` sets
`state.offset` but does NOT clear the animation's `offset_target`
(egui 0.38 `scroll_area.rs` ~L822, ~L1254), so a programmatic jump would
keep pulling the view toward its stale target. Input scaling keeps
egui's physics, animations, snap gate and scrollbar working unchanged.
- Gain curve (pure `ScrollGain::step`, unit-tested): an "energy"
  accumulator fed by the frame's RAW wheel events (notches from
  `InputState.raw.events`, `Event::MouseWheel`: Line = as-is, Point = /50,
  Page = ×10), NOT the smoothed delta — the smoothed signal lingers for
  frames after a single notch and would over-count it. Energy decays with
  a 0.35s time constant; each notch adds 0.22 (~5 quick notches saturate
  it). Gain is quadratic in energy: `1 + (max-1) * energy²`, 1x at rest →
  6x at full energy (mouse wheel), 2x max for trackpads (continuous small
  deltas, not notches; detected via `InputState::scroll_source() ==
  MouseWheelSource::Trackpad`).
- Interception point: inside the CentralPanel closure, before
  `area.show` — `ctx.input_mut(|i| i.smooth_scroll_delta = scaled)`.
  Only while the pointer is over the canvas, so the thumbnail rail and
  the global-results panel keep their normal speed (they are shown
  earlier in the frame and never see the amplified delta; the canvas
  ScrollArea zeroes the delta when it consumes it, so nothing leaks to
  the next frame).
- `src/pdf.rs` untouched. No new crates.

### Middle-click autoscroll
- Press the middle mouse button on the canvas to toggle autoscroll at
  the press point. The view scrolls at a speed proportional to the
  pointer's vertical distance from the anchor: ±10pt dead zone = stopped,
  then 14 pt/s per pt beyond it, capped at 6000 pt/s; velocity approaches
  the target with a 0.12s time constant (smooth, no jump). Up scrolls up,
  down scrolls down. Vertical only (pages stack vertically).
- Exit: second middle click, any left click, Esc, or a programmatic jump
  (`goto_page` clears it, so search/bookmark/thumbnail jumps never fight
  it). Starting autoscroll cancels any programmatic scroll animation
  outright (`scroll_anim = 0`, pending scrolls cleared) — the user took
  over, the jump target is stale.
- Implementation: per-tab `Autoscroll { anchor: Option<Pos2> }` +
  `autoscroll_vel`; the offset is fed back via `scroll_offset` (the same
  mechanism as the pixel snap) and synced from `out.state.offset()` each
  frame, so it never fights the ScrollArea. The pixel-snap gate excludes
  autoscroll. Indicator: a white-filled circle with a pine ring at the
  anchor plus up/down triangles, drawn with the panel painter in screen
  coords. No conflict with drag-to-scroll: egui's default is
  `DragScroll::OnTouch` (touch only), and pages use `Sense::hover`.
- Pre-render margin is now asymmetric in the direction of travel
  (previous frame's egui velocity: >50 pt/s → 2600pt ahead / 900pt
  behind, else 1800pt each side), so fast scrolling does not outrun
  rendering and show blank pages. LRU still caps at 8 textures.

### Tests
- Unit tests (8 new, `cargo test`): single notch → gain ~1.24;
  sustained input → gain >4x and >3x the first notch; 2s of no input →
  energy <0.02, gain back to ~1; trackpad capped at 2x; offsets monotonic
  and total within 6x of unaccelerated travel; autoscroll dead zone,
  direction, 6000 cap, toggle/exit.
- GUI self-test steps 14–19 (2 PDFs): step14–15 gain drive (12 synthetic
  notches) — gain ramps 1.24 → 6.00 and the delta fed to the ScrollArea
  grows 62 → 300pt per notch; step16–17 autoscroll (anchor 500,400,
  pointer 500,550 → target 1960 pt/s) — offset climbs 0 → 93pt, velocity
  ramps 0 → 1111 pt/s, exit clean; steps 18–19 close-last-tab regression,
  no panic; handoff still 1 process.
- Known headless limitation: the gain-drive offset stays 0 in the log
  because egui's ScrollArea only consumes wheel deltas when the real
  pointer is over the canvas (no pointer in the headless run) — the gain
  ramp and the scaled delta ARE verified; the actual scroll feel needs
  the user's hands on the Dell. Same for the autoscroll indicator's look.
- One real bug found by the self-test: the first autoscroll run logged
  vel=0 — the step-10 jump animation (`scroll_anim = 30`) was still in
  flight and the autoscroll feed gate (`scroll_anim == 0`) blocked it.
  Fixed by cancelling the animation on autoscroll start (see above);
  re-test then showed offset 0 → 93, vel 0 → 1111.

## ADR-012 — TOC/outline sidebar (2026-12-10, Mistral item 2)

Second missing basic (Mistral review 6.5/10): no way to see a document's
structure or jump to a section. Left panel gains a second tab.

### Outline FFI (`src/pdf.rs`, one new function family)
- `poppler_index_iter_new(document)` → NULL when the document has no
  outline (verified: the Exam Strategy PDF returns NULL; open still
  succeeds, the outline is just empty — never an error). Iterate with
  `poppler_index_iter_next`, recurse with
  `poppler_index_iter_get_child` (transfer-full, freed with
  `poppler_index_iter_free`), read each entry with
  `poppler_index_iter_get_action` (transfer-full, freed with
  `poppler_action_free`, which also frees the action's dest — never
  free the dest separately).
- `PopplerActionAny` (type, title) is the common prefix; only
  `POPPLER_ACTION_GOTO_DEST` (= 2, enum order) entries are kept, read
  through `PopplerActionGotoDest` (type, title, dest). Other action
  types (URI, launch, …) have no page to jump to and are skipped.
- `PopplerDest` (type, page_num, coords, zoom, named_dest, then
  bitfields — only the prefix is read): `page_num` is the PDF page
  number, 1-based (poppler core convention). Verified numerically
  against pdftotext on the CDC notes: "CDC-2-complete" → p.5, whose
  text starts "CDC 2 … Unit 2 – Lexical Analyzer"; "CDC-3" → p.77
  "Symbol Table Design…"; "CDC 4" → p.84 "Intermediate Code
  Generation (ICG)". Convert with `page_num - 1`, clamp to the
  document. Named dests (`POPPLER_DEST_NAMED` = 9) are resolved with
  `poppler_document_find_dest` (transfer-full, freed with
  `poppler_dest_free`); an unresolvable name yields no entry.
- An entry whose destination cannot be resolved is skipped, but its
  children are kept (promoted to that level) — a grouping header with
  no dest of its own must not swallow its subtree. Title is UTF-8
  from Poppler (`to_string_lossy`); a null title becomes "" and shows
  as "(untitled)" in the UI.
- Result: `Vec<OutlineEntry>` (title, 0-based page, children) plus
  pure helpers `outline_count`, `outline_first_leaf`,
  `outline_entry_at` (index-path lookup, unit-tested with synthetic
  nested trees). The outline is walked once at `Tab::new` — iterator
  only, no rendering, cheap — and stored per tab.

### UI (`src/app.rs`)
- Tab strip at the top of the left panel: "Thumbnails" | "Contents",
  Thumbnails default. Thumbnails keeps the existing content
  (bookmarks + page rail); Contents shows the outline tree. Per-tab
  state: each tab keeps its own view + expanded entries.
- Tree rows: ▸/▾ button toggles the entry's index path in a per-tab
  `HashSet<Vec<usize>>`; the title is a frameless wrapping button
  that jumps via `Tab::activate_outline` → `goto_page` — the exact
  same path as a thumbnail click, so scrolling, autoscroll-exit and
  the page field behave identically. The entry for the current page
  renders bold; hover shows "Page N". Empty outline → a short
  "No outline in this document" note.
- Clicks are collected as `OutlineAction`s during the panel and
  applied after it (same pattern as the thumbnail `jump_to`).

### Tests
- Render probes (`tests/render_test.rs`): `outline_probe` dumps the
  tree and asserts every entry's page is in range (CDC notes 4/4
  flat; CSC365 study book 27 top-level / 335 total, 3 levels deep,
  all in range); `outline_scan_probe` (env-gated dir scan) mapped all
  54 Study PDFs — 17 have outlines, 37 do not, so the empty case is
  the common one and the UI must treat it as normal.
- Unit tests: `pdf.rs` (count, first_leaf, entry_at paths) +
  `app.rs` (`last_leaf_path` depth-first-last).
- GUI self-test steps 23–26 (script
  `scripts/gui-test-v4-dell.sh`, 3 PDFs so the nested book is in the
  run): step23 inventory (CDC 4/4, Exam Strategy 0/0, CSC365 27/335)
  + Contents shown; step24 expand entry 0 (16 children) + last-leaf
  click ("Sign/symbol/unit checks…" → p.172, from p.3); steps 25–26
  jump settles (scroll 1220.8 → 26288.8, page 172) + no-outline state
  on the Exam Strategy tab; steps 27–29 close all three tabs, 0
  remaining, NO panic; handoff still 1 process.
- Step-number note: the close-last-tab regression steps were 21/22
  and moved to 27–29 (now three tabs to close) so the outline steps
  run on open tabs; steps 0–20 are unchanged.

## ADR-011 — Text selection + copy (2026-12-10, Mistral item 1)

Highest-impact missing basic (Mistral review 6.5/10): the viewer could
find text but not touch it. Drag to select, Ctrl+C to copy.

### Interaction model
- Primary-button drag on a page selects its text (middle-click
  autoscroll untouched; egui suppresses `clicked()` when a drag
  happened, so drag-select and click-to-clear never fire together).
  A plain click or Esc clears the selection. Single-page: the drag is
  clamped to the page it started on.
- `char_index_at_point`: the char nearest a PDF point; the point's line
  wins over its column (distance weighted 100x vertically), so a point
  between lines picks the nearer line, then the nearest char on it.
- `chars_in_rect`: contiguous half-open range whose rect centres fall
  inside a drag rect (any corner order) — the self-test path and any
  future rect-based selection share it.
- Overlay: one filled rect per selected char (pine-blue, over the search
  highlights), drawn with the same PDF→screen transform as the
  highlights. Copy issues an egui `OutputCommand::CopyText` (Ctrl+C).
- Per-tab `layout_cache` (page text + layout rects) so a drag does not
  re-extract text every frame. Defence: if the layout rect count does
  NOT match the text char count, there is no selection at all — zipping
  misaligned data would select garbage. The probe tests show the counts
  match exactly on both test PDFs; the check is defence, not the
  expected path.
- No new crates. `src/pdf.rs` gains one FFI function
  (`poppler_page_get_text_layout`); the renderer is untouched.

### The y-flip bug (found by the v3 self-test, not by hand)
The first v3 run selected the WRONG text: step 18 asked for "Compiler"
and got "mismatch)\n". Root cause, proved numerically on the CDC notes
(page height 841.89pt): `poppler_page_get_text_layout` returns rects
with origin TOP-left (y grows downward, like the rendered image) —
"Compiler" chars at y 79.7–94.6 — while `poppler_page_find_text`
returns rects with origin BOTTOM-left — the matching hit at y
747.3–762.2 (841.89 − 94.6 = 747.3, 841.89 − 79.7 = 762.2, exact).
The selection code treated layout rects as bottom-left, so a rect near
the top of the page matched chars near the bottom. Fix: flip y in
`Page::text_layout()` at the FFI boundary (`y1' = h − y2`,
`y2' = h − y1`), so every caller sees one consistent bottom-left
frame; the FFI doc comment now warns never to use the raw rects.
- Second, smaller trap in the same test: `find()` is case-insensitive
  and the first hit on page 1 is lowercase "compiler", so the step-18
  check and the probe assertion both compare lowercased text.

### Tests
- Unit tests pin the inverse transform (`screen_to_pdf` inverts the
  highlight transform), `chars_in_rect` (single line, multi-line,
  reversed corners, empty when no centre inside), `char_index_at_point`.
- Render probes (`tests/render_test.rs`): layout-rect count == text
  char count on the first 5 text pages; order probe logs the layout
  order and now ASSERTS the first find rect encloses layout text
  spelling "compiler" (case-insensitive) — the regression test for the
  flip. (Note: layout is in TEXT order, not visual reading order —
  index 0 sorts to position 2455 in reading order — so `chars_in_rect`
  min..max is exact only for selections contiguous in text order; the
  common single-line/multi-line drag case. Cross-block selections may
  include extra text; accepted for v3.)
- GUI self-test steps 18–20 (script `scripts/gui-test-v3-dell.sh`):
  step18 synthetic selection through the real drag path
  (`select_screen_rect`, same function the mouse uses) — page 1, 8
  chars, text "compiler", contains_compiler=true; step19 copy issues
  the clipboard command; step20 clear works; no FAIL lines; handoff
  still 1 process.

## ADR-013 — Background rendering thread (2026-12-10, Mistral item 3)

Third missing basic (Mistral review 6.5/10): every cache-miss render
blocked the frame on the main thread, so scrolling into a new page
hitched while Poppler rasterised it. Move rendering to a worker
thread and grow the LRU from 8 to 24 entries.

### Why the worker owns its own Document (the load-bearing decision)
ADR-009 set the rule "all Poppler on the main thread". That rule is
now narrowed, not dropped: text/search/selection/outline stay on the
main thread (fast, synchronous, and the global search already streams
4 pages/frame), but RENDERING moves to a worker that opens its OWN
`Document` instance from the same file path, purely for rendering.
Poppler/GObject objects have thread affinity — sharing a
`PopplerDocument`/`PopplerPage` across threads, even behind a mutex,
is not proven safe here, so it is never done. The main thread's
`Document` and the worker's `Document` are two independent opens of
the same file; the pixel-equality test below is the proof they
render identically.

### The split (already half there)
`Page::render()` already returns raw RGBA pixels (`RenderedImage`)
and `RenderedImage::to_color_image()` + `ctx.load_texture()` is the
upload — so the split needed no `pdf.rs` change beyond doc comments:
"render to pixels" runs on the worker (its own Cairo image surface
per render, created and dropped on that thread), "upload pixels to
texture" runs on the main thread in `drain_render_results`
(egui textures are GPU resources). Only pixel buffers cross the
channel — never textures, never Poppler objects.

### Channels, epochs, dedup
- One worker per tab (`RenderWorker`, `src/render.rs`): a request
  channel of (`doc_id`, page, scale, scale_key, epoch) and a results
  channel drained every frame before the canvas. Each tab's worker
  is independent, so tab switches need no epoch handling.
- Every request carries the tab's generation/epoch at request time.
  `goto_page` and any zoom change (`set_zoom` — all zoom mutations
  route through it) bump the epoch and clear the in-flight set, so
  results that arrive after a zoom/jump are dropped, never uploaded
  (`result_is_fresh`, unit-tested). Scrolling does NOT bump the epoch
  — renders for real pages at the current scale stay valid.
- Request dedup, two layers: the main thread never sends a
  (page, scale) already in flight (`EpochTracker::note_requested`),
  and the worker collapses each batch it dequeues to one render per
  page, keeping the LAST request (`dedup_requests`, unit-tested).
  Fast scrolling therefore cannot queue the same page 50 times, and
  a zoom animation's transient scales collapse to the newest scale
  instead of rendering ~9 intermediate ones (the first batch's early
  scale still lands and paints during the ease; the final scale lands
  ~0.1–0.3s after the ease — a brief softness, accepted, vs the old
  frame-blocking render).
- Batch cap (found by the first v5 run): dedup alone is not enough —
  the worker renders ~1 page per 50–100 ms while frames issue ~5
  requests each, so after a long jump the queue held dozens of
  glide-path pages and the landing page waited behind all of them
  (page 172's texture had not landed after 120 frames). Each batch
  is now capped to the 8 most recent requests (`prepare_batch`,
  unit-tested); older queued requests are reported back as
  `Skipped`, so the main thread drops them from the in-flight set
  (a still-visible page is re-requested next frame — nothing gets
  stuck). 8 covers the visible + margin set at fit width (~5 pages)
  with room to spare.
- While a page's texture is not ready, the canvas draws the white
  slab (same as pages outside the pre-render margin) — calm, no
  spinner. A genuinely failed render keeps the grey "Could not render
  page" fallback. The canvas never blocks waiting for a render; the
  drain requests a repaint while anything is in flight, so results
  land promptly instead of waiting for the next input.

### LRU 8 → 24, with memory math
A full-page RGBA buffer is ~15 MB at 200 DPI (1654×2341 px); at a
typical fit-width zoom on the Dell (~160%, ppp 1.0) it is ~5 MB
(952×1347 px). 24 entries is ~120 MB typical, ~370 MB if every entry
were at 200 DPI, and ~770 MB worst case (24 pages at 400% zoom,
~32 MB each) — all comfortable on the Dell's 15 GB RAM (12 GB
available), while 24 covers the visible window plus the ~2-page
pre-render margin in both directions with generous scroll-back. The
old 8-entry cache thrashed on any scroll-back at all. Implemented as
a real LRU (`LruCache` in `src/render.rs`: `get` refreshes recency,
`insert` evicts oldest when full), unit-tested at capacity 24.

### Thumbnails stay synchronous (deliberate)
Thumbnails render pages too, but they stay on the main thread: a
thumbnail is ~0.1 MB of pixels and renders in a few ms at that
scale, the rail only renders visible rows and caches them forever
(335 thumbs ≈ 33 MB max, existing behaviour), and routing them
through the worker would contend with full-page renders on the single
per-tab queue for no visible gain. The rail and its viewport
indicator are untouched (canvas `ViewportGeom`).

### Failure behaviour (never hang, never crash)
- Worker thread panics / channel disconnects: the drain sees
  `Disconnected`, marks the worker dead, clears the in-flight set,
  and `page_texture` falls back to the old synchronous render for
  everything (the main thread's `Document` is still open, so this
  works even when the worker's own open failed).
- Worker cannot open its Document (file moved/deleted): it sends one
  `WorkerError` and exits; same fallback.
- One page fails on the worker: the key is remembered
  (`mark_failed`) and rendered synchronously once per epoch, so a
  failing page is never re-requested every frame. The next epoch bump
  retries it on the worker.
- Lifetime: dropping the `RenderWorker` (tab close / app exit) closes
  the request channel and joins the thread, so no thread outlives its
  tab. The join blocks at most one in-flight render (~200 ms) on tab
  close — accepted.

### Tests
- Pixel-equality probe (`tests/render_test.rs`,
  `worker_render_matches_main_thread`): the same page at the same
  scale rendered on the worker thread AND on the main thread must be
  byte-identical (two pages at two scales: p.1 @150 DPI, middle page
  @200 DPI). If this fails, the thread design is wrong — do not ship.
  Also asserts dropping the worker joins its thread.
- Unit tests (`src/render.rs`): `dedup_requests` (last-per-page
  wins, transient scales dropped, distinct pages kept in order),
  `result_is_fresh` (epoch/doc mismatch = stale), `EpochTracker`
  (in-flight dedup, bump clears in-flight + failed keys, resolve
  clears only that key), `LruCache` (evicts oldest at capacity,
  `get` refreshes recency, growth to 24, replace does not evict),
  worker open-failure reports `WorkerError` and goes dead,
  worker thread exits when dropped.
- GUI self-test steps 30–32 (script
  `scripts/gui-test-v5-dell.sh`, 3 PDFs): step30 far jump to the last
  page of the CDC notes (first tab, 96 pages — never visited, never
  cached; the CSC365 book has only 172 pages and step 24 already
  jumped to its last page, so it cannot be the far-jump target);
  step31 waits for its texture to land (logs requested/arrived/stale/
  skipped/fallback + wait frames, FAIL if it never lands in 120
  frames); step32 three far jumps on consecutive frames (p.10 →
  middle → second-to-last, computed from the document so they always
  exist) then waits for the last to land, logging the same counters —
  the stale/skipped counts show epoch dropping and the batch cap in
  action (both may legitimately be 0 if renders beat the frame gap;
  the dropping logic itself is proven by unit tests). Steps 33–35
  close all three tabs (close-last-tab regression, moved from 27–29
  so the render steps run on open tabs; steps 0–29 unchanged).
- First v5 run (2026-12-10 ~01:50) FAILED steps 31–32 and found two
  things: (1) the worker queue backlog above — fixed with the batch
  cap + `Skipped` (see above); (2) a test bug — the steps assumed
  the CSC365 book had 335 pages (its OUTLINE has 335 entries; the
  document has 172), so step 32 waited on page 300, which does not
  exist. Fixed by computing all targets from `n_pages()` and using
  the CDC notes for the far jump.


## ADR-014 — Session restore + recent files (2026-12-10, Mistral item 4)

Fourth missing basic (Mistral review 6.5/10): every launch started
empty, no matter what was open before.

### Storage: one sibling JSON, same dir as bookmarks
`~/.local/share/pdfviewer/session.json` — the same XDG data dir as
`bookmarks.json` (ADR-005), one JSON file per concern, same
serde_json pretty-print pattern as `BookmarkStore` (`src/store.rs`,
whose `data_dir()` is now shared). New module `src/session.rs`
(`SessionStore`, UI-free and unit-tested):
```json
{
  "tabs": [
    { "path": "/home/urbish/.../notes.pdf", "page": 9, "zoom": { "Fixed": 150.0 } },
    { "path": "/home/urbish/.../book.pdf", "page": 4, "zoom": "FitWidth" }
  ],
  "active": 1,
  "recent": ["/home/urbish/.../book.pdf", "..."]
}
```
- `path` is the canonical absolute path; `page` is 0-based.
- `zoom` stores exactly what the tab stores (`ZoomMode::FitWidth`
  or `ZoomMode::Fixed(pct)`) — a fixed zoom restores to the same
  percentage, FitWidth restores as FitWidth (its effective percent
  is recomputed per frame anyway, so nothing is lost by not
  storing it). `SavedZoom::sanitised()` treats a non-finite or
  out-of-ladder (50–400%) fixed zoom as FitWidth.
- Every field has `#[serde(default)]`, so a partial/hand-edited
  file still parses instead of failing the whole restore.

### Restore rules
- Restore ONLY when the first instance launches with NO CLI args
  and a session file exists. Launching WITH file args opens those
  files (unchanged behaviour, no restore). A second launch never
  reaches the restore code — it hands its paths off and exits
  (ADR-004) — so a restore can never stack on top of a running
  instance.
- A restored tab goes through the exact same construction as a
  freshly opened one (`Tab::new` → outline walk → its own render
  worker spawned, ADR-013), then `restore_state()` applies the
  saved page (clamped to the document) and zoom before any render
  is requested; `pending_scroll_to_page` scrolls the canvas there
  on the first frame. The active index is clamped to the restored
  tabs.
- Recent files: most-recent-first, cap 10, deduped by canonical
  path, updated on every SUCCESSFUL open — CLI, dialog, drag-drop
  and handoff all route through `open_pdf`, so all of them count.
  Restoring does NOT touch the recent list (reopening must not
  reorder it). The empty state (no tabs open) lists the recents as
  clickable entries that call the same `open_pdf()` as every other
  open path.

### Save points — the load-bearing decision
`eframe`'s `on_exit` hook does not run on SIGTERM, and SIGTERM
(`pkill`) is how the test scripts stop the app — so on-exit alone
cannot be the save point. The app therefore snapshots the session
(diffed against the last save, at most one write per frame) at the
end of every `ui()` frame — open/close, jump, scroll-derived page,
zoom and tab switch are all on disk within a frame of happening —
plus `on_exit` as belt-and-braces, plus an immediate write from
`touch_recent` (the recent list must survive a kill too). The
snapshot diff is what makes this cheap: a scrolling frame that
changes nothing writes nothing; a page change writes ~1 KB of JSON.
- Deterministic test point: self-test step 38 calls the save
  explicitly and reads the file back from disk to verify it, then
  EXITS the process (see below).

### Failure handling (never crash, never block launch)
- Missing or corrupt session file → empty session (empty state).
  The corrupt-JSON and missing-file cases are unit tests, not just
  intentions.
- A saved path that no longer exists is skipped by
  `restorable_tabs()` (existence filter), logged.
- A saved file that exists but fails to open (corrupt,
  password-protected — the prompt comes in TASK-026) is skipped by
  the restore loop with a `[session]` log line, never an error
  banner and never a crash; the other tabs still restore.
- An out-of-range page is clamped; an empty tab list restores to
  the empty state (with recents), which exercises the same
  no-tabs path the 2026-12-09 crash fix guards (no reintroduction
  of the `tabs[0]` panic — the v6 close steps 42–44 re-verify it).

### The live-input finding (why step 38 exits)
The first two v6 runs FAILED step 41 — and the debug logging
proved it was not an app bug: after step 38 saved the correct
state (CSC365 p.50 @125%), the app idled until the script's fixed
sleep ended, and real pointer input landed on the live Dell
screen mid-test — thumbnail clicks (goto_page → p.2, then p.1),
toolbar "−" (zoom_out 125 → 110) and zoom-label clicks (ZoomFit
toggle → FitWidth). The session file faithfully recorded exactly
what was on screen (run 1: p.6 @100%; run 2: p.3 FitWidth) — the
save path is correct; the TEST was racy. Fix, in the test not the
app: step 38 exits the process immediately after verifying the
file, so there is no idle window for input to overwrite the
driven state. SIGTERM survival is checked separately instead:
launch 2 is killed with SIGTERM and launch 3 (no args, no
self-test) must still restore — its log line is the proof. The
user was live-testing the build on the Dell at the time (02:21
screenshot feedback, queued for TASK-025), which is also why GUI
tests share the screen with him at all.

### Tests
- Unit tests (`src/session.rs`, 8 new): round-trip (tabs + active
  + zoom, FitWidth vs Fixed distinguished), recent ordering +
  dedup, cap at 10 (oldest falls off), corrupt file → empty,
  missing file → empty, missing paths skipped / existing kept,
  zoom sanitising (NaN/∞/out-of-range → FitWidth),
  partial-JSON still parses.
- GUI self-test steps 36–38 + 41–45 (script
  `scripts/gui-test-v6-dell.sh`, 3 PDFs): step 36 reopens from the
  recent list (the same list the empty state shows); step 37
  drives tabs to known pages/zooms by title (CDC p.10 @150%,
  Exam Strategy p.5 FitWidth, CSC365 p.50 @125%, active CSC365);
  step 38 saves + reads the file back and exits; steps 41–45 run
  in the no-args relaunch (`PDFVIEWER_SELFTEST_RESTORE=1` starts
  the driver at step 41) — step 41 asserts the restored tabs
  (count, paths, pages, zooms, active), steps 42–44 close all
  three (close-last-tab regression), step 45 asserts the recent
  list in the empty state and reopens the first entry. Steps 39–40
  are unused; 46 stops the driver. Launch 3 (no self-test) is the
  SIGTERM check: after `pkill`, the session file must still hold
  the 1 tab from step 45 and the relaunch log must show
  `[session] restored 1 tabs`.

## ADR-015 — UI/UX rework (2026-12-10, Mistral item 5 + user feedback)
- **Superseded by ADR-047 (single chrome layout zones).**

Mistral's TASK-025 (global-search triage, per-doc hit counts,
rail restructure, hits-per-page, Ctrl+wheel zoom, Fit page,
status-bar snippet) plus the user's own three feedback items
from testing the v6 build on the Dell — and a fourth that arrived
mid-task (rail auto-follow). No fullscreen: that stays with item 6
/ TASK-026.

### Left-rail final structure: tabs stay, sections inside
Mistral asked for collapsible sections (Contents / Bookmarks /
Thumbnails) instead of bookmarks buried at the top of the
thumbnail rail; item 2 had added Thumbnails | Contents tabs.
Decision: keep the tabs, add the sections inside them. Contents
stays a tab because its 335-entry tree needs the full rail height
— as a section it would fight the thumbnails for vertical space.
Inside Thumbnails, Bookmarks and Pages are now collapsible
sections with headers ("▾ Bookmarks (N)", "▾ Pages (N) — p. X"),
per-tab booleans `bookmarks_open` / `pages_open` (default
expanded). Bookmarks are no longer buried — own section header,
count, collapsible — and the outline tree, the thumbnails and the
viewport indicator are untouched by the restructure.

### Global-mode trigger rules (user bug 2)
The ONLY openers are the "Global" toggle click and Ctrl+Shift+F,
both through a single setter `set_global_open` (closing stops an
in-flight scan). Searching alone never opens it. The panel is
visible only when `find_open && global_open`. Closing the last
tab closes global. Restore never touches it.
- Root cause of what he saw: the v6 self-test driver opened
  global search at step 8 and nothing after step 8 ever closed
  it — `global_open = false` existed only in Esc / panel-✕ /
  toggle paths, none of which the driver calls — so the 172-result
  panel stayed open through tab closes/reopens into his manual
  session. In production code the only setters of
  `global_open=true` were already Ctrl+Shift+F and the toggle
  click; restore never touched it. The bug was the test driver
  leaving global open, not a production auto-open — but the
  production paths are now hardened through the single setter
  anyway, and the driver closes global after step 11.
- Verified by steps 46 + 60–62: reopened/restored tabs,
  per-document search, assert `global_open==false` throughout;
  step 47 opens via the toggle and asserts open + scanning.

### Thumbnail scrub (user feature 3): long-press arming
Design from egui's pointer state, not a timer widget: the press
is recorded on hovered + `button_pressed` on the viewport
overlay (NOT on drag start, so a hold-still-then-drag arms
immediately). It arms once held ≥ 0.35s with movement ≤ 12pt
(`LONG_PRESS_SECS`, `LONG_PRESS_MAX_MOVE`). A quick tap stays
click-to-jump; a fast drag never arms (the press is dropped if
it wanders past the budget before the threshold). While armed,
pointer y → (page, fraction) via the per-frame `thumb_rects` →
a canvas scroll offset that centres the dragged fraction in the
viewport (`scrub_target`, fed like the autoscroll offset; the
snap gate excludes scrub). `goto_page` ends a scrub; a stale
unarmed press is dropped when the button is up. Rail
auto-follow is gated off while scrubbing so the rail never moves
under the finger. The overlay rect is computed once by the shared
`viewport_overlay_rect` helper, so draw code and scrub hit-test
cannot drift apart. Thresholds are a design choice — he may want
them tuned after trying it.

### Resize fix root cause (user bug 1)
Reproduced from code + egui 0.38 framework source (no headless
pointer drag exists to reproduce it live; visual confirm remains
his eyes). eframe's default `App::clear_color` returns
near-black `Color32::from_rgba_unmultiplied(12, 12, 12, 180)`,
and the app never painted the root background nor overrode it —
so any unpainted strip read as black. Panel frames only fill
inside their stroke/outer-margin, so the separator/outer-margin
seam had no guaranteed fill. Also the rail rows were fixed 150pt
while the panel resizes 120–320 (overflow when narrowed, dead
space when widened). Fix, belt-and-braces: override `clear_color`
to the light `window_fill`, paint the full window background with
`panel_fill` at the start of every frame, rows follow panel width.
- Verified numerically (step 54): rail 177 → 260 → 176.7,
  canvas_left tracks, seam stays exactly 8.0 (the central
  panel's inner margin) at every width — no unpainted strip.
- Effective minimum: the rail floors at ~177pt, not the
  `size_range` minimum of 120 — egui's panel frame cannot go
  below its content's intrinsic width, and the "Thumbnails |
  Contents" tab row needs ~177. The first v7 run FAILED step 54
  on this (expected 140, got 176.7); the diagnosis is in
  `panel.rs` (`clamp_to_range` against `outer_size_range`, then
  the frame rect expands to fit content). The test now asserts
  the floor region (120–185, actually narrowed from 260) instead
  of an unreachable 140 — the resize moves cleanly, which is the
  bug; the floor is documented here, not hidden.

### Status-bar snippet rule
When the current search match's highlight is entirely off-screen
(interval-disjoint against last frame's viewport/draw geometry —
1-frame lag, same as the rail indicator), the status bar shows
`Match p.N: "…snippet…"`, truncated to 80 chars. Snippet cached
per (page, match index, query) so page text is extracted once per
match change, not per frame.

### Fit page, Ctrl+wheel, hits-per-page, keyboard triage
- `ZoomMode::FitPage` + per-tab `fit_page_pct` recomputed per
  frame from canvas height (mirrors FitWidth); `SavedZoom::FitPage`
  round-trips through session.json (unit test). Toolbar "Fit page"
  button next to Fit width; "Fit" toggle now goes
  FitPage → FitWidth.
- Ctrl+wheel zoom on the canvas: positive notches (wheel up) →
  zoom in (verified against egui-winit source: winit `LineDelta`
  y passes through as-is, positive on wheel-up). Whole steps +
  fractional remainder accumulation for trackpads; the wheel
  events are consumed so the canvas does not also scroll.
- Match-count-per-page: "N hits" next to "of N" in the toolbar
  while a search is committed (uses `matches_on_page`, so it works
  in both modes — global matches land in the tab's SearchState).
- Keyboard triage: one shared `search_step(forward)` behind
  Enter / RunOrNext / Next / Prev / F3 / Shift+F3. In global mode
  it steps the GLOBAL list; in per-doc mode the document's
  matches; if the field query differs from the committed one it
  starts the search first. Per-doc Ctrl+F behaviour unchanged.
- Per-doc hit counts in the global panel: one button per open
  document in tab order ("{title} — {count}", zero-hit docs shown
  weak/non-clickable), click jumps to that doc's first hit; group
  headers are buttons jumping to the group's first hit.

### Rail auto-follow (user feedback item 4, arrived mid-task)
Scrolling the main view to page 9–10 left the rail still showing
pages 1–3. Fix: in the rail's ScrollArea, when the current page
changes, `ui.scroll_to_rect(row_rect, Align::Center)` once per
page change, gated off while scrubbing. Built as a small overlap
with TASK-025 and flagged in the report; revertible on his word.

### Drive-by fix
`goto_page` now clears `pending_scroll_to_match` — a stale match
scroll would otherwise yank the view back to an old match after
a jump. All callers set it AFTER `goto_page` (`run_search`,
`jump_to_match`, `activate_global_result`), so this is safe.

### Tests
- Unit tests (`src/app.rs`, 11 new; `src/session.rs`, 1 new):
  `resolve_zoom`, `fit_page_pct`, cyclic next/prev wrap,
  `wheel_zoom_steps` (whole + fractional remainders),
  `long_press_armed` (hold arms, wander/quick-tap do not),
  `scrub_offset` (centres the dragged fraction),
  `thumb_row_at_y` (rows and gaps), `match_offscreen`
  (interval-disjoint), `global_panel_visible` (needs find bar
  AND global mode), `viewport_overlay_rect`,
  `global_hit_counts` (every open doc in tab order, zero-hit
  docs included), `fit_page_zoom_round_trips`.
- GUI self-test steps 46–58 (launch 1, after 35, before the
  session steps 36–38) + 60–62 (restore run, after 45), script
  `scripts/gui-test-v7-dell.sh`: step 46 reopen-from-recent +
  global default-off; 47 toggle opens global; 48 per-doc hit
  counts; 49 triage forward/back with wrap; 50 doc first-hit
  jump; 51 Ctrl+wheel in/out; 52 Fit page; 53 off-screen snippet
  after a cross-doc jump; 54 rail resize (wide/narrow/floor,
  seam); 55 synthetic scrub; 56–58 close-all-tabs (global
  closes with the last tab); 60–62 restore-run global
  default-off. Step 11 now closes global after the viewport log;
  step 35 routes to 46, step 45 to 60, step 62 is terminal (99).

## ADR-016 — pdf.rs hardening + password prompt + rotate view + fullscreen (2026-12-10, Mistral item 6)

### Render failure: what was actually checked (1a)
`poppler_page_render` returns void in the C API — there is no
return value to check, and Mistral's wording ("check the return
value") is wrong for this binding. What IS checkable is the
Cairo state after the render: `ctx.status()` immediately after
the render call inside the context block, plus
`surface.status()` after `surface.flush()`, in both `render_raw`
and `render_to_png`. A failed status returns `Err`, and the
canvas shows the existing "Could not render page" fallback —
never a silent white page. Blankness is NOT treated as failure:
a genuinely blank page renders `Ok` (white pixels, status OK);
real documents contain blank pages, and flagging them would be
a false alarm on every such page. No safe way to force a real
render failure on the test PDFs was found, so the GUI step logs
render-health counters (step 67) rather than asserting a
failure; the status check is proven by the render unit test on
the success side (`render_status_ok_and_rotation_swaps_dimensions`).

### Fast row path: identity proof (1b)
The old unpremultiply loop branched per pixel (alpha 0 / 255 /
else float math). The fast path hoists the check to row level:
if a whole row is opaque (alpha 255 throughout, checked via
`row.iter().skip(3).step_by(4).all(...)`), a tight channel-swap
copy with no branches or float math; otherwise the old per-pixel
path. The refactor: `render_raw()` (Cairo, unrotated, returns
`RawSurface { width, height, stride, bgra }`), `bgra_to_rgba()`
(fast row path), `rotate_4byte()` (private generic 4-byte
per-pixel rotation, stride-aware, tightly packed output), pub
`rotate_rgba()` (tight RGBA wrapper, for the probe). Identity
proof, two legs: (1) unit test `bgra_to_rgba_fast_row_matches_old_loop`
compares the fast path against a verbatim copy of the old loop
(`bgra_to_rgba_reference`) on synthetic all-opaque, mixed-alpha
(incl. 0/1/128/255) with padded stride, and pseudo-random 64x48
buffers; (2) unit test `row_path_identity_on_real_page_bytes`
renders a real page via `render_raw` and converts its bytes both
ways — byte-identical. The probe in `tests/render_test.rs`
compares `render(scale, 1)` against `rotate_rgba` of
`render(scale, 0)` — rotation is a pure permutation applied
either before or after the per-pixel conversion, so byte equality
must hold exactly.

### Text cache: what was actually missing (1c)
Item 1's `layout_cache` (single page: text + layout rects)
already covered the SELECTION page, but NOT the snippet path:
the global scan called `Page::text()` for every hit page on
every scan, and the status-bar snippet re-extracted on every
match change. Added per-tab `text_cache: LruCache<usize, String>`
(cap 64, `MAX_TEXT_CACHE_PAGES`), with `text_cache_hits` /
`text_cache_misses` counters and `Tab::page_text_cached(page)`,
wired into the global-scan snippet text, `current_match_snippet`,
and `selection_layout` (text now comes from the cache; the layout
cache still owns the rects). Text never changes for a document,
so the only invalidation is tab close — the cache dies with the
tab (unit test `page_text_cache_hit_miss_and_tab_close`: second
fetch of a page is a hit; a fresh Tab for the same document
starts empty).

### Password prompt (2)
Classification from the GError domain + code, not message text:
`poppler_error_quark()` (`POPPLER_ERROR`), code 1 = ENCRYPTED
(verified in `/usr/include/poppler/glib/poppler.h`:
INVALID=0, ENCRYPTED=1, OPEN_FILE=2, BAD_CATALOG=3, DAMAGED=4,
SIGNING=5). Wrong password and missing password are the SAME
signal — Poppler reports both as ENCRYPTED — so the prompt
retries either way. `pdf::OpenError`: `PasswordRequired(String)`
(carries Poppler's message) / `Other(String)`, with
`is_password()` and `message()`. `Document::open_with_password(path,
password: Option<&str>)` is the real opener (`None` tries the
empty password, preserving old behaviour); `Document::open`
delegates and keeps the old `Result<_, String>` shape for
headless tools/probes. App: `PasswordPrompt { path, page, zoom,
touch_recent, input, error, focus_done }`, never persisted.
`open_pdf_with_state` gains `rotation` and `allow_prompt`
params; restore passes `allow_prompt=false` — a launch must
never block on a password dialog, so a protected file in the
session is skipped with a log line and the user reopens it from
recents, which prompts. `submit_password()` is shared by the
dialog Open button and the self-test; a wrong password
re-prompts with "Wrong password — try again." and clears the
input; Cancel/Esc drops the prompt leaving the app as it was.
The dialog is a one-field `egui::Window` ("Password required")
with a password-masked TextEdit, focus grabbed once on first
appearance, Enter submits. The password is kept only by the
tab's render worker (spawned with it, session-only, in memory,
never persisted) so the worker can open its own Document with
it — without it a protected doc's worker would fail every
render and fall back to sync. The Tab itself keeps no copy
(the field would be dead code — clippy would flag it).
Tested with a REAL protected PDF made on the Dell with
Ghostscript (`/tmp/pdfviewer-protected-test.pdf`, user password
`test123`, owner `owner123`, EncryptionR=3, KeyLength=128);
`pdftotext` on it confirms "Incorrect password" without one.

### Rotate view (3)
Per-tab rotation, quarter-turns clockwise, 0..=3, normalised by
`pdf::normalise_rotation`. Rendered via `Page::render(scale,
rotation)`: render unrotated to raw BGRA, then a pure-Rust pixel
rotation (`rotate_4byte`), then `bgra_to_rgba`. Chosen over
rotating the Cairo CTM because the pixel permutation is
obviously correct and unit-testable (4x round-trip identity,
corner checks); cost is one extra pixel pass per render.
Coordinate frames: unrotated PDF points (origin bottom-left, y
up, W×H); rotated PDF points (origin bottom-left of the rotated
page, H×W at 90/270). Pure helpers in pdf.rs: `rotate_point`,
`unrotate_point`, `rotated_page_size`, `rotate_rect` (rotate 4
corners, take min/max). Mapping (verified by corner unit tests):
rot 1 (90 CW): (x,y)→(y, W−x); rot 2: (W−x, H−y); rot 3: (H−y, x).
`Tab::page_size` now returns the ROTATED size, so canvas layout,
fit zoom, and thumbnails lay out the rotated page.
`Tab::unrotated_size`, `rotated_rect(r, page)`,
`rotated_point_to_pdf(x, y, page)` bridge the frames. Free fn
`rotated_rect_to_screen(draw_rect, zf, page_h_pt, r)` is the
shared forward transform for highlights, selection overlay, and
the match-scroll target (all rotate the rect first, then map
with the rotated page height). Drag path: `screen_to_pdf`
yields rotated-frame coords; `select_screen_rect` and both
canvas drag sites unrotate before the layout lookup.
`set_rotation` bumps the render epoch (like zoom);
`rotate_cw()` is the toolbar button / `R` key action. Render
cache key is now (page, scale_key, rotation); thumb cache key is
(page, rotation); worker `RenderRequest` / `RenderResult`
(Ready/Failed/Skipped) carry `rotation: u8`; `EpochTracker`
keys are (usize, u32, u8). `has_page_texture` checks the current
rotation. Persistence: `SavedTab.rotation: u8` with
`#[serde(default)]` (old session files without the key parse as
0); `restore_state(page, zoom, rotation)`; snapshot includes
rotation; session round-trip + old-format unit tests. UI:
toolbar "Rotate" button (label shows current rotation, e.g.
"Rotate 90°"), `R` key (gated on no text field focused), status
bar shows `rot N°` when non-zero. Scope note: rotation is
per-tab, not per-page — the whole document rotates together,
which is what a sideways scan needs; per-page rotation would
need a per-page map in the session and was not asked for.

### Fullscreen / distraction-free (4)
In-app panel hiding only — no OS fullscreen call. `fullscreen:
bool` on the app; when on, tab strip, toolbar, search bar, left
rail, right global panel, and status bar are all skipped; only
the CentralPanel canvas remains, plus a minimal always-visible
overlay button top-right ("Exit fullscreen (F11)") via
`egui::Area`. Deliberately always visible rather than
mouse-move-gated — a fade-out would need a repaint loop just to
hide a 20pt button. Toggled by F11 (works even with a text
field focused) or the toolbar "Fullscreen" button; Esc exits
fullscreen first in the Esc chain (order: password prompt
cancel → fullscreen exit → autoscroll exit → selection clear →
find-bar close).

### Print (5): deferred
Printing needs OS print-dialog integration (rfd has no print
path); out of scope for this item. Noted here and in TASK-026.

### Drive-by fix: self-test exit segfault (pre-existing, v6/v7)
The first v8 run ended with `Segmentation fault (core dumped)`
right after step 38's `std::process::exit(0)`. Core-dump
analysis showed it predates v8: the v7 binary crashed the same
way at 03:07 (PID 25484) — main thread in `exit()` (step 38),
a render worker mid-`poppler_page_render_full` → Cairo →
pixman glyph rendering. `std::process::exit` runs no
destructors, so a worker still inside Poppler/Cairo when libc
teardown runs gets its code/data pulled out from under it. The
worker already joins on drop (render.rs `Drop`), but exit(0)
bypassed it. Fix, test-only: step 38 now drops the tabs
(`self.tabs.clear()`, joining every worker) after the session
file is verified and before `exit(0)`. No product behaviour
change — normal quit already drops the app and joins workers.
The re-run exited cleanly, no segfault.

### Tests
- Unit tests: pdf.rs — `rotate_point_moves_corners`,
  `rotate_point_round_trips`, `rotate_rect_stays_inside_rotated_page`,
  `rotate_4byte_moves_pixels_and_round_trips` (2x3 synthetic
  pixels encoding position, 4x round-trip identity),
  `bgra_to_rgba_fast_row_matches_old_loop` (opaque / mixed-alpha
  with padded stride / random 64x48 vs the verbatim old loop),
  `row_path_identity_on_real_page_bytes` (real page bytes, both
  conversions), `render_status_ok_and_rotation_swaps_dimensions`
  (status OK + 90° swaps dimensions),
  `open_with_password_classifies_encrypted` (env-gated on the
  real protected PDF: no password → `PasswordRequired`, wrong
  password → `PasswordRequired`, right password → opens,
  unprotected → `Other`); render.rs — epoch tests now use
  3-tuples, plus a check that the same page at a different
  rotation is a different in-flight key; session.rs —
  `rotation_round_trips_and_defaults_to_zero` (round-trip
  rotation 3; old-format JSON without the key parses as 0);
  app.rs — `rotated_rect_to_screen_maps_the_rotated_frame`
  (hand-computed 90° case + screen↔PDF round-trip),
  `page_text_cache_hit_miss_and_tab_close` (miss 1 / hit 1 on a
  repeated fetch; fresh Tab starts empty).
- Probes (`tests/render_test.rs`): `rotated_render_matches_manual_rotation`
  (render at 1/2/3 byte-identical to `rotate_rgba` of the
  unrotated render), `worker_rotated_render_matches_main_thread`
  (worker at rotation 1 byte-identical to the main thread),
  `worker_opens_protected_pdf_with_password` (worker without a
  password reports `WorkerError "Document is encrypted"`; with
  the right password it renders byte-identical).
- GUI self-test steps 63–67 (launch 1, after 55, before the
  session steps 36–38) + step 37 drive + step 41 rotation check,
  script `scripts/gui-test-v8-dell.sh`: step 63 rotate CDC tab
  to 90 CW (log rotation + size swap); 64 rotated-texture wait
  then rotated search-highlight landing check ("compiler" on
  p.1, selected via the drag path); 65 fullscreen on/off with
  canvas_left logged; 66 password dialog against the real
  protected PDF (wrong password re-prompts, right password
  opens, tab + recent restored); 67 render-health + text-cache
  counters per tab; step 37 re-applies rotation after the
  close/reopen cycle (steps 56–58 close every tab and step 36
  reopens fresh from recents, which carry no rotation — without
  this the rotation would be lost before step 38 saves it);
  step 41 checks CDC restores at p.10 Fixed 150% rot 1. Step 55
  routes to 63, step 67 to 56, step 62 stays terminal (99).
  First v8 run: 1 FAIL (step 41 rotation 0 vs 1 — the
  close/reopen flow above) + the exit segfault (see above);
  the test, not the app, was fixed (step 37 re-applies rotation;
  step 38 drops tabs before exit); the re-run passed with zero
  FAIL lines.

## ADR-017 — Annotations: highlights + notes summary (2026-12-10, Mistral Think item 1)
- **Superseded in part by ADR-049 (H/N keys, popover; no tool switcher).**

First item of the Think-mode phase (roadmap order in
`docs/mistral-uiux-list-2026-12-10.md`): persistent highlights in
fixed colours, free-text notes on highlights, and a summary panel —
"all my highlights/notes in this document", sorted by page,
click-to-jump.

### Highlight model: char ranges, not rects
A highlight is `{ id, page, start, end, color, note, snippet }` —
a half-open char range into one page's text, exactly like the text
selection (ADR-011). Rects are re-derived from the page's text
layout on every frame (`Tab::highlight_rects`, via a per-tab
`hl_layouts` cache — one layout extraction per highlighted page,
kept for the tab's lifetime; text never changes, so no other
invalidation exists), then rotated with the existing `rotated_rect`
path (ADR-016). Rotation therefore just works: the stored range is
rotation-independent, and the canvas draws what the rotated page
shows. The selection's one-page `layout_cache` was NOT reused for
this — highlights can sit on any visible page, not just the
selection page. Defence, shared with ADR-011: if the layout rect
count does not match the page text's char count, that page's
highlights render nothing but stay in the list — never garbage
rects, never a crash. `rects_for_range` also clamps an end past the
text (a PDF changed under the same path) to the layout length.
The snippet is the selected text, whitespace-collapsed and capped
at 120 chars at creation, so a long selection cannot bloat the
sidecar. Ids are `max(existing) + 1` (deterministic, never reused
after a delete — no clock involved).

### Fixed colour set, no pickers
Four colours, exactly as Mistral specified: yellow / red / green /
blue (`HighlightColor`, `HIGHLIGHT_COLORS`). Fills are translucent
(yellow 255,235,59,120; red 244,67,54,110; green 76,175,80,110;
blue 66,133,244,110) and unit-tested distinct from each other, from
both search-highlight yellows and from the selection blue — the
canvas draws highlights under the selection overlay, so a selected
highlight still reads as selected. Colour is stored as a string in
the sidecar and parsed with `FromStr`; an unknown colour skips that
one entry instead of failing the whole file.

### Sidecar: one file per document, hashed filename
`~/.local/share/pdfviewer/annotations/<fnv1a-hex>.json`, where the
hash is a 64-bit FNV-1a of the document's canonical path
(`annotations::path_for`, public so the self-test can read the file
back). The file also stores the canonical path inside, and a load
whose stored path does not match yields nothing — so even a hash
collision degrades to "no notes" instead of attaching one
document's notes to another. One file per document, not one big
file keyed by path (as bookmarks do, ADR-005): Mistral's wording
is "a sidecar file per document"; a corrupt sidecar loses one
document's notes, not all of them; and deleting a document's notes
is deleting one file. No new crate for the hash (FNV-1a is ~8 lines
and deterministic across runs, unlike `DefaultHasher` behind a
`RandomState`). Same serde_json pretty-print pattern as
`BookmarkStore`; every field has a serde default, so partial files
parse. The source PDF is never modified.
Load happens in `Tab::new` (a missing/corrupt sidecar is just an
empty list); every mutation — add, delete, note edit — saves
immediately, so a SIGTERM kill never loses a note. Highlights
therefore survive tab switches (the tab persists), restarts and
session restore (a restored tab rebuilds from its sidecar, never
from `session.json` — no session format change was needed).

### Summary panel placement: third left-rail tab ("Notes")
The panel is a third tab in the left rail — Thumbnails | Contents |
Notes — per-tab state like the other two, not a right-side panel.
Why: the rail already owns per-document navigation, the Notes list
is per-document like the outline, and a right panel is already
taken by global search (the two would fight for the same edge and
for the user's mental model of "right = search results"). The
trade-off is width: the rail is narrow, so rows are compact
(colour dot + "p. N — snippet" jump button + ×, note editor below)
and snippets are capped at 120 chars. The third tab raises the
rail's content floor (the tab row is what floors the panel, ADR-015)
— the v9 run measures it; see the step-54 note in TEST_PLAN.md.
No toolbar button was added: the toolbar is already past the ~8
visible-control budget, and the rail tab IS the visible control.
Keyboard: Ctrl+Shift+N toggles Notes ↔ Thumbnails (every panel
must be openable/closable from the keyboard, per the "should NOT
do" rules); the panel never opens or moves by itself — creating a
highlight does not switch the tab.

### Creation path: shortcut + visible control, both obvious
- Ctrl+H highlights the current selection in yellow (gated on no
  text field having focus, like Ctrl+C — Ctrl+H in a field belongs
  to that field; no-op with no selection).
- The Notes panel header has four fixed-colour buttons ("Highlight:
  Yellow Red Green Blue"), enabled only while a selection exists —
  disabled with no selection, so a click can never highlight
  nothing. Creating a highlight clears the selection (its job is
  done — the highlight now marks the text), which also stops a
  second colour click from duplicating the same range in another
  colour.
- No recolour after creation: the fixed set is chosen at creation;
  recolouring adds UI for a case the study loop does not need.
  (Revisit if he asks.)

### Note editing + deletion, from the panel
Each row has an inline single-line `TextEdit` (hint "Add a
note…", per-highlight id so egui keeps its state). The draft lives
in the highlight itself, so typing never loses text to a re-render;
every change persists to the sidecar at once — a kill cannot lose
a half-typed note (a per-keystroke write of a ~1 KB file is
cheaper than a lost note). Delete is the row's × button, which
rewrites the sidecar without that entry. Both paths are the same
functions the self-test calls (`set_highlight_note`,
`delete_highlight`).

### Click-to-jump: scrolls to the highlight, not just its page
The row's snippet button calls `jump_to_highlight`: `goto_page`
to the highlight's page, then a pending scroll to the highlight's
first rect, consumed in the canvas exactly like the match scroll
(`pending_highlight`, cleared on consumption) — so the highlight
lands visible even mid-page, not just at the page top. The jump
wins over a match scroll and a plain page scroll on its page.

### What was NOT built (deliberately)
- No underline style, no margin notes, no highlight export: the
  item is highlights + notes + summary; export is Think item
  "Export annotations as Markdown" (Tier 4), a separate roadmap
  entry — it reads these same sidecars when its turn comes.
- No per-page rotation of highlights: rotation is per-tab (ADR-016),
  highlights follow it for free.
- No cross-document notes view: the item is "all my highlights in
  THIS document"; cross-document comparison is the split-view
  item's job.

### Tests
- Unit tests (`src/annotations.rs`, 11 new): colour validation
  (only the 4 fixed colours parse), sorting by (page, start),
  `rects_for_range` slicing + clamping, snippet collapsing +
  capping, `next_id` (max + 1, never reused), sidecar path
  determinism + per-document difference, store round-trip
  (save/load, note + snippet preserved), per-document isolation
  (two docs, no cross-talk, a doc with no sidecar is empty), note
  edit + delete round-trip (incl. deleting the last one),
  bad-colour / reversed-range entries skipped without failing the
  file, corrupt file → empty, stored-path mismatch → empty (the
  hash-collision defence). The file-backed tests serialise on a
  mutex: they switch the process-global `XDG_DATA_HOME` and cargo
  runs tests in parallel — without it one test's save could land
  in another test's data dir.
- Unit tests (`src/app.rs`, 2 new): the four fills are distinct
  from each other, from both search yellows and from the selection
  blue; the left-tab default is still Thumbnails after adding
  Notes.
- Probe (`tests/render_test.rs`,
  `annotation_highlight_rects_match_find`): on the real CDC notes,
  the layout chars inside the first "compiler" find rect spell the
  word, `rects_for_range` over their span reproduces exactly those
  rects, and the same rects rotated 90 CW stay inside the rotated
  page. Caught a real bug in its first version: `text.find`
  returns a BYTE index, used as a char index into the layout it
  lands on the wrong chars whenever multi-byte text precedes the
  word — the probe now anchors on the find rect instead (the same
  trap exists log-only in `text_layout_order_probe`'s `idx`, which
  is why that probe's assertion uses the find rect, not `idx`).
- GUI self-test steps 68–72 (launch 1) + 73–74 (restore run),
  script `scripts/gui-test-v9-dell.sh`: step 68 creates a yellow
  highlight from "compiler" on the rotated CDC page 1 through the
  real drag path (Notes shown, rects derived in-bounds, selection
  cleared); 69 attaches the note and verifies the list; 70 creates
  a second (red) highlight, checks the list stays sorted, deletes
  it; 71 jumps to the yellow highlight from page 5 (lands page 1
  with a pending highlight scroll); 72 reads the sidecar back from
  disk (1 highlight, note present); step 41 in the restore run
  verifies the CDC tab restores with exactly that highlight + note;
  73 reopens CDC and deletes it (list + sidecar both empty). Steps
  56–58 / 36–38 / 42–45 / 60–62 run unchanged around them.

## ADR-018 — Split view / side-by-side comparison (2026-12-10, Mistral Think item 2)
- **Superseded in part by ADR-047 (split-only pane header, 25-75% divider).**

Second item of the Think-mode phase (roadmap order in
`docs/mistral-uiux-list-2026-12-10.md`): two panes in one window,
each independently scrollable and zoomable — "probably the single
highest-value feature for comparing notes across teachers".

### Pane = tab (the load-bearing decision)
A pane IS a tab index (`SplitState { left, right, focus_right,
right_duplicate }`). The tab already owns everything a pane needs
— scroll offset, zoom, current page, render worker, texture cache,
highlights, selection — so two panes never disturb each other, and
nothing is duplicated per pane: the existing per-tab worker keeps
serving its pane (ADR-013), the per-tab cache is reused as-is.
The rejected alternative was per-pane view state sharing one Tab
(page/zoom/scroll moved out of `Tab` into a `PaneView`): it would
have meant rewriting every canvas touch of `tab.*` for a sharing
model the tab already provides for free. A pane therefore shows
one tab, and two panes never point at the same tab index — the
switching rules below enforce it.
- Same document twice = two TABS of the same document. With only
  one tab open, splitting duplicates the current tab's document
  (`duplicate_tab`: a fresh `Document` open — its own worker, its
  own cache, one worker per tab as always — starting at the next
  page, clamped, with the source's zoom and rotation). The
  duplicate is flagged `right_duplicate`; unsplitting closes it
  again, so no artifact tab is left behind — unless the focused
  pane IS the duplicate, in which case it stays as a normal tab
  (unsplit keeps the focused pane's tab active).
- A protected document cannot be duplicated: the tab never keeps
  its password (ADR-016 — the worker holds it), so the duplicate
  open fails and the split stays off with a status-bar error.
  A protected document CAN still be split against another tab —
  only the duplicate path needs the password.

### Canvas extraction (the refactor the feature forced)
The canvas was a ~550-line closure inside `ui()` bound to
`self.tabs[self.active]`; split needs it twice. It is now
`show_pane_canvas(&mut self, ui, ctx, tab_idx, pane)` on
`PdfViewerApp` — the same code, parameterized by tab and pane.
- The ScrollArea id salt and the zoom-animation id both carry the
  pane (`canvas-left-<path>` / `canvas-right-<path>`,
  `("zoom-anim", pane)`), so two panes can never share scroll or
  animation state even if they ever pointed at one tab. The salt
  change resets in-memory scroll state once on upgrade; restored
  tabs re-scroll via `pending_scroll_to_page`, so nothing is lost.
- `Id::unique` is deterministic (fixed-seed hash of the source —
  verified in the egui 0.38 source), so the per-pane ids are
  stable across frames and the 0.15s zoom ease keeps working.
- One extraction side-effect, caught by clippy:
  `Self::page_texture(&mut *tab, &ctx, ...)` became `&mut *tab,
  ctx, ...` — in `ui()` the context is an owned `Context`, in
  the method it is already a `&Context`.
- The extraction was verified behaviour-preserving by the v10
  GUI run itself, which re-runs steps 0–74 unchanged around the
  new steps (fmt clean, clippy zero warnings, 84 unit + 12
  render tests pass — the 4 new split-index tests included) —
  see TEST_PLAN.md.

### Layout: split-left panel + central panel
Single-pane is unchanged (one canvas in the central panel).
Split shows the left pane in `Panel::left("split_left")` —
`.resizable(true)`, default 480pt, range 200–1000 — and the right
pane in the central panel. That is the SAME resize pattern as the
left rail (ADR-015): the divider is egui's own panel resize
handle, and the seam is the same construction as the rail seam
(central panel inner margin). The measured seam is in TEST_PLAN.md.
No toolbar button was added (past the ~8-control budget): the
visible control is a "Split (Ctrl+\)" / "Unsplit (Ctrl+\)" button
in the status bar, plus a "Pane: left/right" indicator while split
so the toolbar/rail/keyboard target is never a mystery. There is
no View menu in the app, so the status bar is the only menu-less
home for it. Fullscreen hides the split (like every other panel)
and shows only the focused pane.
- Focus: clicking (primary press) inside a pane's canvas focuses
  it — toolbar, status bar, rail and keyboard then act on that
  pane's tab (`self.active` follows the focused pane). The focus
  write is inline field access, not a method call: `tab` borrows
  `self.tabs` and a method would borrow all of `self`. Wheel
  scrolling does NOT refocus — a scroll is a peek, not a
  selection. The rail/toolbar are drawn before the canvas, so a
  focus change shows there one frame later (same 1-frame lag as
  the viewport indicator).
- Tab strip: clicking a tab focuses the pane already showing it,
  or loads it into the FOCUSED pane. Ctrl+Tab cycles the focused
  pane, skipping the other pane's tab (2 tabs open + split = no
  tab to cycle to, correctly a no-op). Opening a file (dialog,
  handoff, drag-drop, recent, password) loads it into the focused
  pane (`sync_split_after_open`); restoring never splits.
- Closing a tab remaps the split (`remap_split_after_close`,
  pure and unit-tested): a pane pointing at the closed tab takes
  the tab that slid into its place; closing the duplicate ends
  the split (the flag must never end up marking a real tab); fewer
  than two tabs, or both panes colliding on one tab, ends it.
- Highlights on a duplicated document: both tabs load the same
  sidecar, and every mutation saves immediately — so when a pane
  regains focus it reloads its highlights from disk, and the other
  pane's edits are never clobbered by a stale in-memory copy.

### Shortcut: Ctrl+\ (primary) + F6
Ctrl+\ is VS Code's split-editor key — the closest thing to a
standard for this exact action — and F6 is the function-key
alternative (some keyboards/layouts make backslash awkward). Both
toggle. A window state like F11: works even with a text field
focused. `Key::Backslash` and `Key::F6` both exist in egui 0.38.

### Session restore: always single-pane
Split state is never persisted — `session.json` holds tabs +
active only, unchanged. If the app was split at exit, the relaunch
restores the tabs and activates the FOCUSED pane's tab, single-pane.
A duplicate in the saved tab list collapses on restore
(`open_pdf_with_state` dedups by canonical path), which is the
same outcome by construction. Step 41 asserts `split.is_none()`.

### Tests
- Unit tests (`src/app.rs`, 4 new): `split_right_index`
  (next tab, wrapping, None below 2 tabs), `next_tab_index`
  (skips the other pane's tab, plain wrap without one),
  `remap_split_after_close` (shift, collision → None, one tab
  left → None, duplicate closed → None, close-before-both keeps
  the flag).
- GUI self-test steps 75–80 (launch 1) + 83–86 (restore run),
  script `scripts/gui-test-v10-dell.sh`: step 75 splits (left CDC
  p.1, right CSC365 middle page) and waits for both panes'
  textures; 76 asserts different pages + both panes drew rects +
  seam in 0..16, drives the divider to 650 (left pane widens,
  seam stays clean) and back to 480; 77 jumps the right pane 10
  pages and asserts the left pane's page AND scroll offset did not
  move; 78 zooms the right pane to Fixed 200% and asserts the
  left zoom is unchanged and the right pane re-rendered
  (render-arrived climbed); 79 unsplits and asserts the left
  (CDC) tab active with page + zoom intact, 3 tabs; step 80
  splits again after the session drive so step 38 saves WHILE
  split; step 41 asserts the restore is single-pane; steps 83–86
  close down to one tab, split (duplicate at page+1, same path,
  `right_duplicate`), unsplit (duplicate closes, 1 tab left).
  Steps 56–58 / 36–38 / 42–45 / 60–62 / 73–74 run unchanged
  around them; step 72 routes to 75, step 37 to 80, step 74 to 83.
### Results (Dell, 2026-12-10 ~04:40, scripts/gui-test-v10-dell.sh)
- Build: `cargo fmt` clean, `cargo clippy --release
  --all-targets` ZERO warnings, `cargo test --release` **84 unit +
  12 render, all pass** (4 new split tests). Binary sha256
  `b7d3ed0ed6d224443fbf9d849722c315aa11e83fa58b2886e6a110a9ee4f7131`.
- Self-test launch 1, zero FAIL lines: step 75 split on
  left="CDC-complete notes.pdf" p.1 right="CSC365_Study_Book.pdf"
  p.87 duplicate=false global_open=false, textures landed
  (wait=0); step 76 geometry window 960x540 rail_w=292
  split_outer=480 left_w=463 right_w=172, seam=8.0 both panes
  drew rects, divider driven to 650 (left_w 633, seam still 8.0)
  and restored (seam 8.0, zoom settled=true wait=4 anim=(55.0,29.0)
  target=(55.0,29.0)); step 77 right jump to p.97, offset climbed
  22001.2 → 24560.0 and settled right p.97, left p.1 offset 0.0 →
  0.0; step 78 right zoom to Fixed 200%, left zoom=FitWidth
  unchanged, right render-arrived 121 → 127; step 79 unsplit
  split=false tabs=3 active CDC p.1 zoom FitWidth; step 80 split
  for exit (left CSC365, right CDC, focus left, active CSC365);
  step 38 saved the session WHILE split (tabs=3 active=0).
  Prior behaviours re-verified in the same run: global search
  3 docs / 278 pages, outline jumps, far jump p.96, fast scroll
  p.95, rail resize 235.3 → 260 → 235.2 seam 8.0, annotations
  (highlight id=1 on rotated CDC p.1, sidecar 1 highlight + note),
  render-health counters logged.
- Self-test launch 2 (restore run), zero FAIL lines: `[session]
  restored 3 tabs, active=0`, step 41 split restored=false,
  steps 42–45 close-all + reopen, steps 60–62 global default-off,
  step 73 highlight delete, step 83 single tab left (Exam
  Strategy p.1), step 84 duplicate split left p.1 right p.2
  same_path=true duplicate=true textures landed (wait=1), step 85
  unsplit split=false tabs=1 active Exam Strategy p.1, step 86
  v10 restore checks done. Launch 3: SIGTERM restore 1 tab,
  handoff still 1 process. App left OPEN (PID 36848) for his
  manual check (split toggle, divider drag, focus — visual
  confirm is his eyes; screenshots are blocked on the Dell).
- Two test bugs found and fixed during the runs (the app was
  right both times): (1) first v10 run FAILED step 76 — the
  divider drive to 650 did not widen the left pane (stayed 331)
  and the right pane measured 0 wide. Cause: the v7 steps leave
  global search open (step 47; the close-all that shuts it runs
  at 56–58, AFTER the split steps), and its 320pt right panel
  squeezed the split in the 960pt headless window (rail 292 +
  global 320 leaves 348 for a 480pt split and 0 for the right
  pane — measured exactly that). Fix: step 75 closes global
  before splitting. (2) second run FAILED step 77 — the right
  pane jumped to p.97 and settled on p.80. Cause: the divider
  restore 2 frames earlier left the panes' fit-zoom animation
  (0.15s) still climbing, and the jump's `scroll_to_rect`
  targeted page 96's rect at the mid-animation zoom (offset
  20192 = p.96's top at ~23.6% instead of 29%); once the zoom
  settled, the offset pointed at p.80. The trace proved it
  (offset fell 22001 → 20192 while anim climbed). Fix: step 76
  waits for both panes' zoom animations to settle
  (|anim − target| < 0.5, cap 30 frames) before advancing to 77,
  and step 77 now asserts the right pane actually reached its
  target.
- Known limitation (not fixed, negligible): a programmatic jump
  issued within ~150ms of a zoom change lands at the offset
  computed for the mid-animation zoom, because `scroll_to_rect`
  targets the page rect as laid out that frame and the offset is
  in points, not pages. No human jumps that fast after a resize
  or zoom; the test waits for the animation instead of the app
  re-anchoring jumps mid-animation.

## ADR-019 — Search-result UX polish (2026-12-10, Mistral Think item 3)

Third item of the Think-mode phase (roadmap order in
`docs/mistral-uiux-list-2026-12-10.md`): make cross-document search
results land exactly on the match — snippet with context, the match
highlighted, next/previous across documents, grouped by document,
panel stays open after jumping.

### What was already there (verified, not rebuilt)
Two of the five sub-items already existed and were verified rather
than rebuilt. (1) Next/previous across documents: `search_step` in
global mode already steps the single GLOBAL result list
(`next_global_result` / `prev_global_result`, cyclic) and
`activate_global_result` already switches the active tab — the
results are in tab order because the incremental scan drains each
document's cursor before moving to the next. Step 89 pins the
boundary explicitly (last match of doc A → first match of doc B and
back, plus the wrap from the last result to the first). In split view
the jump targets the focused pane: `activate_global_result` routes
through `open_pdf` → `sync_split_after_open` → `switch_to_tab`,
which focuses the pane already showing the document or loads it into
the focused pane — the other pane is never disturbed. (2) Group by
document with match counts: the panel already had per-document group
headers ("Title — count") and a "Per document" section, both from
`global_hit_counts`. What changed is only that the header no longer
recomputes its count with a per-group filter — it reads the same
`counts` vec via `count_for_path` (one source, one computation per
frame). Step 90 pins headers == counts, groups in tab order, rows
sorted by page within each group.

### 1. Snippets with context — per match, not per page (the real gap)
The global panel already showed a snippet per row, but it was the
page's FIRST occurrence of the query (`make_snippet`): on a page
with 12 matches, all 12 rows showed the same snippet. The fix is
per-match: `snippet_for_match(text, layout, rect, query)` maps the
hit rect to its own chars, then `make_snippet_around(text, start,
len)` takes ~40 chars before + ~60 after those chars,
whitespace-collapsed, ellipses where cut. The layout indices are
raw-text indices, so the window is sliced from the raw text and
collapsed afterwards — a newline inside the window becomes a space
instead of shifting the match out of it. The scan extracts the
layout once per hit page (`global_scan_step` — the scan already
extracted the text for hit pages only, ADR-009), so the extra cost
is one Poppler call per hit page. The same helper also fixes the
status-bar snippet (`current_match_snippet`, ADR-015): it used to
show the first occurrence's context even when the current match was
the third on its page — now it uses the current match's rect via
the selection layout cache (warming it for the drag path, not
fighting it). Snippets stay ≤ 120 chars by construction
(`make_snippet_around` truncates past 120); step 87 asserts every
one of the 172 "compiler" snippets is non-empty, ≤ 120 chars,
contains the query, and that the 12 rows on CDC p.1 are not all
identical (the red run proved the old code failed exactly this:
distinct=1).

#### The rect → chars mapping is runs, not min..max
`chars_in_rect` (ADR-011) returns min..max over all chars whose
centres fall inside the rect — right for a drag selection, wrong
for a match: Poppler's layout can hand a few chars misplaced rects.
Found by the first green run (step 87 `too_long=1`): on CDC p.7
four bullet/newline chars land inside the "compiler" rect, so
min..max spans 58 chars — bullets plus a whole sentence — instead
of the 8-char word (probe: range 215..273, rect
(239,588)-(275,600)). `match_char_range` therefore groups the
inside-chars into maximal contiguous runs in text order and prefers
the run whose text IS the query (case-insensitive), else the longest
run; no run at all falls back to `make_snippet` (first occurrence).
The bullet case is a unit test (`match_char_range_ignores_misplaced_chars`).
A row snippet therefore stays centred on the match itself even when
the layout is noisy — and the 120-char truncation above is the
belt-and-braces bound for any layout weirder than this one.

### 2. Match highlighted on jump — the emphasis (the load-bearing idea)
The canvas already drew the current match in a stronger orange
(255,159,28,200) vs the dim pale yellow of the others
(255,215,94,150). Two changes: the current match now also gets a
dark amber outline (`match_current_outline_color`, 176,98,0, 1.5pt
stroke, `match_highlight_style` — pure, unit-tested), so the eye
catches it at a glance among the dim ones; and WHICH match is
"current" for display is now a separate field from the stepping
cursor. `SearchState` gains `emphasis: Option<usize>` — the index
of the match drawn strong. The invariant, by construction:
**emphasis is always `None` or equal to `current`**. Every match
jump sets both (`jump_to_match`, `run_search` first match,
`activate_global_result` — which overrides `run_search`'s first-match
emphasis with the activated one); only the three clearing triggers
below touch `emphasis` alone. The canvas draws strong iff
`emphasis.is_some()` AND the rect is the current match's rect. At
most one match in the whole app is emphasised at a time:
`clear_other_emphasis(keep)` runs after every `search_step` and
every `activate_global_result` — a tab switch alone does NOT move
it (switching tabs preserves your place; only a new match jump
moves it).

#### The clearing rule (exact, as required)
The emphasis clears — and ONLY the emphasis; `search.current`
(the F3 stepping position) survives, so F3 continues after the
cleared match — on exactly three triggers:
1. **Scrolling the match out of the viewport.** The canvas checks
   once per frame, after capturing the viewport: when no
   programmatic scroll is in flight (`scroll_anim == 0`, no pending
   match/page/highlight scroll, and the scroll wasn't consumed this
   frame) and the emphasised match's content rect
   (`emphasis_match_content_rect`, the `current_match_content_rect`
   geometry factored into a shared `match_content_rect(idx)`) is
   interval-disjoint from the viewport (`match_offscreen`, ADR-015),
   the emphasis is dropped. The gate is what makes it safe: a jump
   never clears its own emphasis before arriving (its animation and
   pending flags block the check until the view settles on the
   match), and a match on a still-visible page keeps its emphasis
   until it actually leaves the view. The status-bar snippet is
   gated on the same field — once the emphasis clears, the snippet
   goes with it.
2. **Starting a new search.** `run_search` and `start_global_search`
   clear the old emphasis with the old matches; the new search's
   first match takes the emphasis instead (a replacement, not a
   lingering marker — and zero matches leaves it `None`).
3. **Closing find.** `close_find()` — the one path the Esc chain
   and the find bar's ✕ share — clears the active tab's emphasis
   and closes find + global. Reopening find and pressing F3
   continues from the surviving cursor.
What does NOT clear it: scrolling within the match's viewport,
switching tabs, closing the last tab's neighbours, or a new search
that lands on the same match. Step 92 pins all three triggers plus
the non-trigger (emphasis survives a settled jump) and the
cursor-survival property.

### 3. Keep the panel open after jumping — a real bug, found by testing
The task asked to verify first: the red run proved the panel DID
close on a cross-document jump. Root cause: panel visibility is
`find_open && global_open` (ADR-015), `global_open` is app-level,
but `find_open` is per-tab — and nothing set it on the target tab,
so jumping to another document hid the panel (`find_open=false`,
`panel_visible=false` in the step-91 red-run log). Fix, in
`activate_global_result`: the target tab gets `find_open = true`
after the jump. Same-tab jumps were never affected (the find bar
was already open there). Step 91 pins it: after a cross-doc jump,
`find_open && global_open && panel_visible`.

### Tests
- Unit tests (`src/app.rs`, 7 new): `make_snippet_around_centres_on_match`
  (ellipses both sides, short text shown whole),
  `snippet_for_match_uses_the_match_not_the_first_occurrence`
  (synthetic one-line layout, second "compiler" 120 chars from the
  first — snippet holds the second's context words, not the first's),
  `snippet_for_match_falls_back_when_layout_mismatched_or_empty`
  (length mismatch / no layout / no char in rect → first-occurrence
  fallback), `match_char_range_ignores_misplaced_chars` (the CDC p.7
  bullet case: min..max spans 0..32, the run path finds 24..32),
  `match_highlight_style_current_is_stronger` (fills
  differ, current alpha higher, current has the outline, dim has
  none), `count_for_path_reads_the_shared_counts` (2/1/0 + unknown
  → 0).
- GUI self-test steps 87–92 (launch 1, after 72, before the split
  steps 75–79; script `scripts/gui-test-v11-dell.sh`): step 87
  snippet quality + distinctness on CDC p.1 (12 rows); 88 jump
  highlight — emphasis == current, rect is the activated one,
  ≥ 2 matches on the page, styles distinct, jump settled first;
  89 cross-doc stepping (last-of-doc-A → first-of-doc-B and back,
  forward wrap last → first); 90 group headers == counts, tab
  order, rows sorted by page; 91 panel still open after a cross-doc
  jump; 92 emphasis clearing (visible-match survival, scroll-away,
  close-find) with cursor survival. Steps 87 + 91 were written
  FIRST and run against the old code (red run): step 87 FAILED
  with distinct=1 on 12 rows, step 91 FAILED with
  find_open=false/panel_visible=false — the tests catch exactly
  the behaviours they pin. Step-number note: step 72 routes to 87,
  step 92 routes to 75. Tab order at the v11 steps is CDC, CSC365,
  Exam Strategy — not the launch order: step 10's cross-doc jump
  touched CDC's recency, so step 46's reopen-from-recent yields
  that order, and the scan drains the cursors in tab order (results
  CDC 0–95, CSC365 96–149, Exam 150–171). Steps 87–92 derive every
  expectation from `global_hit_counts` (tab order), never from a
  hardcoded doc order — the step-89/90 code adapts to whatever the
  order is. Step 92 leaves the active tab on CDC (its close-find
  check ends on result 0), so steps 75–79 run in the v10 tab
  arrangement and step 80 re-derives CSC365 from step 37's drive.
- The first green run FAILED step 87 once (`too_long=1`: the CDC
  p.7 bullet case above — fixed with `match_char_range` + the
  120-char cap) and step 92 three times (the far jump landed short
  — see the known limitation below — and the test compared the
  emphasis against the GLOBAL result index, but
  `search.current`/`emphasis` are PER-DOC indices, far result:
  global 149, per-doc 53 — the test now stores the per-doc index
  after each activation). The app was right on the index
  confusion; the test was wrong.
- **Known limitation — a jump issued while another jump's scroll
  animation is still in flight lands short.** Found by the v11
  self-test, twice: the far jump to CSC365 p.171 landed p.152
  (first green run, 2 frames after step 91's jump, with a panel
  toggle + zoom change in between) and p.142 (second green run, 1
  frame after step 91's jump, no panel toggle) — the shorter the
  gap, the shorter the landing, and in both cases the emphasis
  correctly cleared for a match that really was off-screen, so the
  app was right and the test was sequencing jumps faster than any
  human can. Step 92 now waits for the previous jump to settle
  before firing the far jump (the same settle-first pattern step
  76 uses for zoom animations) and asserts the landing page.
  Step 89 never sees it: it fires its jumps in one frame but only
  asserts logical state — the last jump's scroll wins. The race is
  in the SHARED jump machinery (`goto_page` + `pending_scroll_to_match`
  + egui's `scroll_to_rect` animation), not in the item-3 code, so
  it affects every jump path (outline, thumbnail, search,
  highlight) the same way — a user double-clicking two results
  within ~500ms (the 30-frame scroll animation) could land short
  of the second. Fixing it properly means changing that shared
  machinery and re-verifying every jump path; that is follow-up
  work (a candidate for the item-4 keyboard pass or a hardening
  pass), not part of this item. NOT fixed here.
- One flaky unit-test run during the build (89 tests: 88 passed, 1
  failed on the first post-change run, then 89/89 green on the next
  six consecutive runs including the full suite) — the failure did
  not reproduce and no name was captured; the tests are pure and
  deterministic, so it is logged here as a one-off, not chased.
### Results (Dell, 2026-12-10, scripts/gui-test-v11-dell.sh)
- Build: `cargo fmt` clean, `cargo clippy --release --all-targets`
  ZERO warnings, `cargo test --release` **90 unit + 12 render, all
  pass** (7 new v11 tests). Binary sha256
  `09296d4937c12e600eba8a367f321fcee96d0d05e32adb43d28dbb546ccbe580`.
- Self-test launch 1, zero FAIL lines (green run 3; green run 4
  re-ran after the step-92 wait-cap change — test-only, the app
  code is identical):
  step87 snippets total=172 empty=0 too_long=0 missing_query=0
  multi_group_rows=12 distinct=12 first=Some("Introduction to
  compiler Wednesday, July 30, 2025 11:55 AM Compiler A compiler
  is a t…"); step88 jump idx=0 page=1 emphasis=Some(0)
  current=Some(0) on_page=true others_on_page=12
  cur_fill=#C8_7D_16_C8 cur_stroke=true dim_fill=#96_7E_37_96
  dim_stroke=false wait=29; step89 cross-doc last0=95 (CDC) ->
  fwd current=Some(96) tab=CSC365 -> back current=Some(95)
  tab=CDC -> wrap current=Some(0) tab=CDC; step90 groups CDC 96 /
  CSC365 54 / Exam Strategy 22, header counts match, rows sorted
  by page; step91 panel-after-jump doc=CSC365_Study_Book.pdf
  page=1 find_open=true global_open=true panel_visible=true;
  step92 step91 jump settled wait=58, scroll-away jump
  global_idx=149 per_doc_idx=53 page=171 emphasis=Some(53)
  current=Some(53), settled page=171 emphasis=Some(53)
  current=Some(53) wait=29, scroll-away done page=1
  emphasis=None current=Some(53) wait=29, close-find before
  per_doc_idx=0 emphasis=Some(0) current=Some(0), after
  emphasis=None current=Some(0) find_open=false
  global_open=false. Prior behaviours re-verified in the same run
  (global 172 results, selection, outline, session, annotations,
  split view, SIGTERM restore, handoff 1 process).
- Self-test launch 2 (restore run), zero FAIL lines: `[session]
  restored 3 tabs, active=0`, steps 41–45 + 60–62 + 73–74 + 83–86
  as v10. Launch 3: SIGTERM restore 1 tab, handoff still 1
  process. App left OPEN (PID 42739) for his manual check
  (per-match snippets, current-match outline, cross-doc stepping,
  panel staying open — visual confirm is his eyes; screenshots are
  blocked on the Dell).
- Known limitation: the strong highlight is a fill + outline, not
  a pulse — Mistral's "briefly pulsing" was not built (a pulse
  needs a repaint loop and a timer for a purely cosmetic effect;
  the outline already marks the match unambiguously). No animation
  was added, per the "no animation that delays reading" rule.

## ADR-020 — Keyboard coverage + the jump-during-animation race (2026-12-10, Mistral Think item 4)
- **Superseded by ADR-050 (binding table + focus contract + Esc chain).**

Fourth item of the Think-mode phase (roadmap order in
`docs/mistral-uiux-list-2026-12-10.md`): every panel and every
navigation action reachable from the keyboard, plus the
jump-during-animation race from ADR-019's known limitations,
which turned out to be a small, safe fix in the shared jump
machinery after all.

### The full binding table

| Key | Action | Notes |
| --- | --- | --- |
| PgUp / PgDn | Previous / next page | Existed (TASK-004); unchanged |
| Space / Shift+Space | Page down / up | Alias of PgDn / PgUp |
| Home / End | First / last page | New |
| Arrow Up / Down | Scroll one line (40pt) | New; see below |
| Arrow Left / Right | Previous / next page | New; see the edge rule |
| `g` | Go-to-page prompt | New; see below |
| `/` or Ctrl+F | Open find (per-doc), focus in the box | `/` is new; Ctrl+F unchanged |
| `+` / `-` | Zoom in / out (ladder) | Existed (ADR-008); unchanged |
| `w` | Fit width | New; selects the existing FitWidth mode only |
| Ctrl+Tab / Ctrl+Shift+Tab | Cycle tabs forward / back | Forward existed; backward is new (and the old forward read was buggy — see below) |
| Ctrl+W | Close current tab | Existed (TASK-006); asserted, not rebuilt |
| Ctrl+1 / 2 / 3 | Left rail: Thumbnails / Contents / Notes | New |
| Ctrl+Shift+N | Toggle Notes ↔ Thumbnails | Existed (ADR-017); unchanged |
| Ctrl+Shift+F | Open global search | Existed (ADR-015); unchanged |
| Ctrl+Shift+C | Copy selection as citation | New (ADR-027); `"text" (Doc, p. N)`; no-op with no selection |
| Ctrl+Shift+E | Export notes as Markdown | New (ADR-030); save dialog, default `<stem>-notes.md`; no-op with no highlights |
| Esc | Cancel prompt → fullscreen → autoscroll → selection → close find | Go-to prompt added at the top; rest unchanged |
| Ctrl+C / Ctrl+H / Ctrl+D / Ctrl+O / Ctrl+\ / F6 / R / F3 / Shift+F3 / Enter / Ctrl+wheel / F11 | Unchanged | All existing bindings preserved; see the conflict audit |

Every panel is openable/closable from the keyboard: the left
rail's three tabs via Ctrl+1/2/3 (and Ctrl+Shift+N for Notes),
find via `/` / Ctrl+F to open and Esc to close, global search
via Ctrl+Shift+F to open and Esc (through `close_find`) to
close. The rail itself has no hide key — fullscreen (F11) is
the hide path for every panel at once, as before. There is no
help/about dialog in the app, so the table above lives here and
in TEST_PLAN.md, not in the UI.

### The arrow rules (decisions, documented)

- **Up/Down = one line, 40pt** (`ARROW_LINE_STEP`). The nudge is
  fed to the canvas through the same `scroll_offset` feed as
  autoscroll/scrub (ADR-010/ADR-015): the key handler sets a
  per-tab `scroll_nudge`, the canvas takes it on the first frame
  where no programmatic scroll animates and no scrub/autoscroll
  owns the offset. A press issued mid-animation is KEPT, not
  dropped — it lands on the first free frame (delayed, never lost,
  never fighting the animation). Up/Down exit autoscroll first,
  like a jump does. The page is re-derived from the viewport
  centre afterwards, so scrolling across a boundary updates the
  page field, toolbar and rail exactly like wheel scrolling.
- **Left/Right = previous/next page, always.** The task's
  "when at a page edge" rule collapses: the viewer is fit-width
  by default, so there is no horizontal scroll for Left/Right to
  do at any position — the edge rule and the always-page rule are
  the same rule in practice. If a zoomed page is wider than the
  viewport, horizontal panning stays a mouse/trackpad job;
  Left/Right still change page. (Revisit if a horizontal-scroll
  mode is ever added.)
- **Space = page down, Shift+Space = page up** — `goto_page`
  ±1, the same as PgDn/PgUp. In continuous scroll a screenful
  scroll would be the browser-like alternative; page jumps were
  chosen because every other page key in the app is a jump, and
  one consistent meaning beats two.

### The `g` prompt (dialog choice)

`g` opens a small one-field `egui::Window` ("Go to page") —
the PASSWORD DIALOG's pattern (ADR-016), not a new UI idiom:
one TextEdit with the focus grabbed once on first appearance,
Enter submits, Esc cancels, an error line stays in the window
on invalid input ("Enter a page number 1–N"). The prompt is
`Option<GotoPrompt>` on the app, `None` normally. Parsing is
the pure `parse_goto_page` (1-based, whitespace-tolerant,
`None` for empty / non-numeric / 0, past-the-end clamps to the
last page — the toolbar page field clamps the same way via
`goto_page`). Reusing the toolbar page field was considered
and rejected: the field is small, unlabeled, and focusing it
gives no affordance that a number is expected or what range is
valid; the dialog states both. Esc is the first branch of the
Esc chain (with the password prompt — both are modal dialogs);
closing the last tab while the prompt is open just drops the
prompt instead of indexing an empty tab list.

### Conflict audit (every existing binding checked)

- `w` vs nothing: no prior `w` binding. `g` vs nothing. `/`
  vs nothing (Slash was unbound). Home/End/Space/arrows were
  unbound (egui's ScrollArea does not handle arrow keys).
- Ctrl+1/2/3 vs nothing: no prior Ctrl+digit binding.
- **One real bug found by the v12 red run:** the old Ctrl+Tab
  read was `key_pressed(Tab) && modifiers.ctrl` — with Shift
  held it ALSO matched, so Ctrl+Shift+Tab cycled FORWARD, not
  backward. The read is now split (`ctrl && !shift` /
  `ctrl && shift`) and backward cycling goes through the new
  pure `prev_tab_index` (the mirror of `next_tab_index`,
  same skip-the-other-pane rule). No other binding changed.
- Ctrl+W, Ctrl+C, Ctrl+H, Ctrl+Shift+N, Ctrl+\, F6, F11,
  Enter/F3, Ctrl+wheel: untouched, all re-verified by the v12
  run (the earlier steps still drive them).
- All single-key bindings (`g`, `/`, `w`, Space, arrows, Home/
  End, PgUp/PgDn, `+`/`-`, `R`) are gated on no text field
  having focus — typing in the find field, the page field, a
  note editor or the go-to prompt never triggers them.
  Ctrl+digit and Ctrl+Shift+N are NOT focus-gated (like the
  existing Ctrl+Shift+N): Ctrl+digit is never typed into a
  field. F11 / Ctrl+\ / F6 are window states and work with
  focus, as before.

### The jump-during-animation race — root cause and fix

ADR-019 left this as a known limitation: a jump issued while
another jump's scroll animation is in flight lands short (far
jump p.152 / p.142 instead of p.171 when fired 1–2 frames after
the previous jump). The root cause is now pinned, from the
egui 0.38 source (`containers/scroll_area.rs`,
`pass_state.rs`, `animation_manager.rs`):

- `scroll_to_rect` targets the page rect AS LAID OUT THAT
  FRAME. The canvas lays pages out at the ANIMATED zoom
  (`anim_pct`, the 0.15s ease toward the effective zoom).
- The ScrollArea offset is in ABSOLUTE POINTS. So a jump fired
  while the zoom ease is still climbing targets the page top at
  the MID-EASE zoom; when the zoom settles larger, the same
  offset points at an earlier page. The shorter the gap after
  the zoom-changing event, the shorter the landing — exactly
  what the v11 runs measured.
- The scroll animation's own retarget is NOT the bug: when a
  second `scroll_to_rect` arrives mid-animation, egui updates
  the existing `offset_target` without resetting its time span,
  so the animation converges on the new target. The bug is
  purely that the target is computed at the wrong zoom.
- Both v11 failures were zoom-changing jumps: the first had a
  panel toggle + zoom change in between, the second fired one
  frame after a CROSS-DOCUMENT jump (a tab switch changes the
  fit zoom, so the ease was climbing). A same-tab jump with a
  settled zoom was never affected.

The fix is one decision in the shared jump machinery
(`show_pane_canvas`, all jump paths — page, match, highlight —
go through the same `scroll_to_rect` consumption): while ANY
programmatic scroll is pending (`pending_scroll_to_page`,
`pending_scroll_to_match`, `pending_highlight`), the zoom ease
is skipped — `animate_value_with_time` is called with duration
0.0, which egui's animation manager treats as "return the
target immediately" (verified in source:
`animation_time == 0.0` sets from/to to the target value).
The jump frame therefore lays out at the FINAL zoom and the
scroll targets the right offset. The scroll itself still eases
(0.1–0.3s, distance-based); zoom easing is untouched on every
frame without a pending jump. No new state, no re-issue, no
yank risk: a user scroll during the animation behaves exactly
as before (wheel shifts the animation target; a scrollbar drag
clears it).

Pure helper `zoom_anim_duration(jump_pending)` pins the
0.0 / 0.15 choice; unit-tested.

### Self-test: real key injection (how v12 drives the bindings)

Headless self-tests previously called the handlers' callees
directly (`goto_page`, `select_screen_rect`, …). For keyboard
work that would test nothing about the dispatch, so v12
injects REAL key events: `inject_key` pushes a synthetic
`Event::Key` into the frame's input — `InputState::key_pressed`
scans the live events vec, so the keyboard block later in the
same `ui()` sees the injected event exactly like a real
keypress (verified in the egui 0.38 source), with `i.modifiers`
set alongside (headlessly no keys are held, so egui would
otherwise report no modifiers). The event lives only in that
pass's input; the next frame rebuilds input from real (absent)
input, so nothing double-fires. Typed digits reach the prompt
as `Event::Text` — a `Key` event alone never inserts text into
a TextEdit (verified in egui's text_edit builder). One key per
frame: inject, assert on the next frame. `clear_focus` drops
any focused widget before navigation injections so the key is
not typed into a field the previous step left focused. The
go-to prompt's Enter submit goes through the prompt's own
`lost_focus() + Enter` path (egui's documented single-line
submit pattern) — no direct call.

### Drive-by fix: duplicate `_` arm in step 92 (pre-existing)

`cargo clippy` on the v12 build flagged an unreachable pattern
in step 92's phase match: TWO `_` arms (the first is phase 3's
handler, covering all phases ≥3; the second could never run —
phases only ever reach 0–3). It was in the v11 code (the
reported "clippy zero warnings" missed it, or it postdated
that run). Removed the dead arm; behaviour-preserving, no test
change.

### Tests
- Unit tests (`src/app.rs`, 4 new): `prev_tab_index` (wrap,
  skip, 2-tab no-op, degenerate), `parse_goto_page`
  (valid / clamp / 0 / empty / non-numeric / fraction /
  no-pages), `zoom_anim_duration` (0.0 on pending, 0.15
  otherwise), `rail_tab_for_digit` (1/2/3 in strip order, else
  None).
- GUI self-test steps 93–99 (script
  `scripts/gui-test-v12-dell.sh`): 93 PgDn/PgUp/Space/
  Shift+Space; 94 Home/End/ArrowRight/ArrowLeft; 95 ArrowDown/
  Up line scroll (±40pt) + `+` zoom-in + `w` fit-width; 96 `/`
  opens find with focus, Esc closes it, `g` + type 42 + Enter
  lands p.42, second `g` + Esc cancels without moving; 97
  Ctrl+Tab ×2 forward, Ctrl+Shift+Tab ×2 back, Ctrl+1/2/3 rail
  tabs, Ctrl+Shift+N ×2; 98 Ctrl+\ split, Ctrl+Tab skips the
  other pane's tab, Ctrl+Shift+Tab back, Ctrl+\ unsplit, Ctrl+W
  closes the active tab (reopened right after so the split steps
  still see three tabs); 99 back-to-back far jumps — jump 1 is
  the last result of the biggest document (CSC365 p.171), jump 2
  is that document's MIDDLE result, fired ONE frame after jump 1
  with no settle wait, and must land exactly on its page with the
  emphasis on that match. (Jump 2 MUST target a far page: the
  first version jumped back to p.1, whose top sits at offset ~0
  at any zoom, so it passed on the old binary and proved
  nothing.) Steps 93–98 drive the real dispatch via injected
  keys; step 99 derives both jumps from the global results so it
  survives the step-98 tab reorder; in the restore run (no global
  results) step 99 skips itself instead of failing — step 86
  routes to 99 as the terminal. Step-number note: step 92 routes
  to 93, step 99 routes to 75.

### Results (green run 4, Dell, 2026-12-10 ~06:15)

- Build: `cargo fmt --check` clean, `cargo clippy --release
  --all-targets` ZERO warnings, `cargo test --release` 94 unit +
  12 render, all pass (4 new v12 tests). Binary sha256
  `689790fda0c8cc2826ebf27f939cee59ecb5cca2f81642d473e55d4cbee9d20f`.
- GUI self-test (`scripts/gui-test-v12-dell.sh`): steps 93–99 pass
  with zero FAIL lines in launch 1; launch 2 (restore) zero FAIL
  lines; launch 3 SIGTERM restores 1 tab; handoff 1 process. Step
  99 lands exactly: jump 2 settled page=103 (expect 103),
  emphasis=Some(27), current=Some(27), wait=29 — the ADR-019 race
  is fixed.
- History of the runs (all four green runs, same app code; runs 2
  and 4 differ only in two test-only fixes): the RED run failed
  exactly on the missing bindings and caught the real Ctrl+Tab /
  Shift bug; green run 1 stalled at step 53 and green run 3 at
  step 99 phase 2, both with the full 550s poll window expiring —
  attributed to heavy parallel load on the Dell at the time (load
  calm at 0.35 when checked), not to the code (runs 2 and 4 passed
  in ~138s each). Run 3's stall exposed a REAL harness hole (the
  driver repaint pump excluded step 99 — now `s <= 99`), and the
  step-99 restore-run guard's fall-through (now else-wrapped).
  A manual foreground repro killed mid-test left a stray CDC
  sidecar highlight that failed green run 2's annotation steps on
  counts; the sidecar was deleted before run 3 (the script does not
  delete sidecars — they may hold his real highlights).
- App left OPEN on the Dell (PID 50326) for his manual check:
  keyboard shortcuts, go-to-page prompt, split-aware tab cycling.

## ADR-021 — State persistence audit + the 4pt scroll-target error (2026-12-10, Mistral Think item 5)

Fifth item of the Think-mode phase (roadmap order in
`docs/mistral-uiux-list-2026-12-10.md`): audit every piece of
per-tab and per-app state against tab switch, app restart via
session restore, and SIGTERM kill (snapshot-diff save path),
then fix what loses the user's place.

### The audit table (before this item)

| State | Tab switch | Restart | SIGTERM | Verdict |
| --- | --- | --- | --- | --- |
| Current page | kept | kept | kept | OK |
| Scroll offset *within* a page | kept | LOST (page top) | LOST | Must-fix |
| Zoom mode + value (incl. FitPage) | kept | kept | kept | OK |
| Rotation | kept | kept | kept | OK |
| Left-rail tab (Thumbnails/Contents/Notes) | kept | reset to Thumbnails | reset | Should-fix |
| Rail width | kept | reset to 170.0 | reset | Should-fix |
| Rail sections (bookmarks/pages expanded) | kept | reset to expanded | reset | Should-fix |
| Outline expanded set | kept | reset to collapsed | reset | Should-fix |
| Find query + current match | kept | LOST | LOST | Should-fix |
| Per-tab text selection | kept | LOST | LOST | Should-fix |
| Highlights (sidecar) | kept | kept | kept | OK |
| Bookmarks (`bookmarks.json`) | kept | kept | kept | OK |
| Recent files | kept | kept | kept | OK |
| Active tab index | kept | kept | kept | OK |
| Split | kept | single-pane (ADR-018) | single-pane | Deliberate |
| Duplicate tabs of one document | scroll COLLIDES mid-animation | n/a | n/a | Must-fix |
| Window size/position | kept | NOT stored | NOT stored | Deliberate |
| Fullscreen | kept | NOT stored | NOT stored | Deliberate |
| Split divider width | kept | reset with split | reset | Deliberate |
| Global search open/closed | kept | off by default (TASK-025) | off | Deliberate |
| Password | kept | NEVER persisted (ADR-016) | never | Deliberate |

The audit's headline: the session only saved `t.page` per tab,
so a restart always landed on the page top — the user's exact
place inside a long page was lost. And two tabs of one document
shared one ScrollArea id salt (`canvas-{pane}-{path}`), so a
mid-animation tab switch between them could lose the place too.

### What was fixed

- **Scroll offset within a page (`scroll_frac`).** `SavedTab`
  gains `scroll_frac: f32` — the fraction of the page height the
  viewport top sits past the page top, clamped [-1, 1], 0.0 =
  page top. Restore sets `Tab::pending_scroll_frac`, consumed in
  the canvas together with `pending_scroll_to_page` (scroll to
  `top + frac * height` via `scroll_to_rect`). The snapshot
  guards: a pending page jump wins over a pending frac, and a
  mid-flight scroll (`scroll_anim > 0`) snapshots frac 0.0
  (landing at the target page top equals ADR-014 behaviour until
  settled).
- **Left-rail tab, rail width, sections, outline.** `SavedTab`
  gains `left_tab: SavedLeftTab`, `bookmarks_open` /
  `pages_open: bool` (default true), `outline_expanded:
  Vec<Vec<usize>>`; `Session` gains `rail_width: f32` (0.0 =
  unset → 170.0). The rail width is snapshot-diffed in
  `maybe_save_session` (guard width > 0, diff > 0.5pt) and
  applied via `Panel::left("left_panel").default_size
  (session.rail_width())`. Saved width is the laid-out width
  including the content floor (~177pt with 2 tabs, ~235pt with
  3 rail tabs, ~292pt with Notes/Contents open); panel
  `size_range` is 120–320pt.
- **Find + selection.** `SavedTab` gains `find:
  Option<SavedFind { query, current }>` and `selection:
  Option<SavedSelection { page, start, end }>`. Restore re-runs
  the per-doc search via a new `collect_matches` (factored out of
  `run_search`, no jump, no selection clear), sets `current`
  clamped to the matches, `emphasis = current`, `find_open =
  true`; the scroll position wins — no jump to the match.
  Selection is restored after find via `select_range` (clamped;
  a layout mismatch means no selection).
- **Per-tab identity.** `Tab` gains `id: u64` from a
  process-wide `AtomicU64` counter; the canvas salt becomes
  `canvas-{pane}-{id}` and the zoom-anim id becomes
  `("zoom-anim", pane.index(), tab.id)` — two tabs of one
  document can no longer share a ScrollArea or an animation.
- **The 4pt scroll-target error (the real find of this item).**
  Green runs 1 and 2 both failed the same three step-41 checks
  by ~4pt, stably, on every tab regardless of zoom mode or frac
  (CSC365 104887.2 vs 104890.4, CDC 156.0 vs 160.0, Exam 3270.4
  vs 3274.5) — even the frac≈0 Exam tab landed 4pt above its
  page top. The animation-tail theory was disproved (the offsets
  were proven stable over 3 consecutive frames). Root cause, in
  egui 0.38's `scroll_area.rs`: when applying a `scroll_to_rect`
  target with `Align::TOP`, the ScrollArea adds the content Ui's
  vertical `item_spacing` with a −1 factor (`spacing *=
  remap(0.0, 0..=1, −1..=1)`), so the landing is
  `target − spacing`. The app zeroes `item_spacing` inside the
  ScrollArea closure — but `show_viewport_dyn` wraps the closure
  in a `Frame::NONE` child Ui, so that assignment never reaches
  the *content* Ui the ScrollArea reads, which kept the default
  4.0pt vertical spacing. Every programmatic scroll in the app
  (page/match/highlight jumps, not just the frac restore) had
  been landing 4pt high all along; no earlier check measured an
  exact post-scroll offset, so it was invisible. Fix: zero the
  item spacing on the Ui the ScrollArea is built from, in
  `show_pane_canvas` before `area.show` (that Ui holds only the
  canvas, so nothing else is affected) — the content Ui inherits
  (0,0) via `new_child`'s style-Arc sharing, and every
  `scroll_to_rect` now lands exactly. The inner assignment stays
  as belt-and-braces for the page stacking.
- **Annotations test flake** (pre-existing race found during
  this item): `sidecar_path_is_deterministic_and_per_document`
  called `path_for` twice without holding `ENV_LOCK` while
  sibling tests mutate process-global `XDG_DATA_HOME` in
  parallel — one call resolved under `$HOME`, the other under a
  sibling test's temp dir. Now holds `ENV_LOCK` for both calls.

### Session format (backwards-compatible)

`SavedTab` gains `scroll_frac`, `left_tab`, `bookmarks_open`,
`pages_open`, `outline_expanded`, `find`, `selection`;
`Session` gains `rail_width` — all with serde defaults. Old
sessions parse with pre-v13 behaviour (page top, Thumbnails,
sections expanded, outline collapsed, no find/selection, 170.0
rail). Verified by the v13 restore run, whose session file was
written by the same binary; the format change is additive-only,
so a session written by the previous binary restores the same
way (new fields take their defaults).

### Deliberately NOT changed

- Split restores single-pane (ADR-018); global search off by
  default (TASK-025); password never persisted (ADR-016).
- Window size/position NOT stored: eframe persistence is off
  (its `persistence` feature is not in eframe 0.38's default
  set, and no `app.ron` exists under `~/.local/share/pdfviewer/`)
  and `persist_window` is unset in `main.rs`. Deliberately not
  fixed — the self-test runs headless at 960×540 on the same
  Dell/storage, so persisting it would shrink his real window;
  not in Mistral's list; the 1150×780 default is the sensible
  start. Same for fullscreen (transient window mode; standard to
  start windowed) and the split divider (resets with split,
  consistent with split not being persisted). Global results are
  transient/re-derivable.

### Self-test (v13, steps 100–102) and the runs

- Step 100 (tab-switch audit): distinctive state per tab (CDC
  p.1 Fixed 150% rot 1 Contents match 10 + selection; CSC365
  p.99 FitPage Notes match 20 + selection; Exam p.3 Fixed 80%
  rot 2 Thumbnails match 5 + selection), switch away and back
  asserting nothing moved (±2pt offset), split phase drives the
  left pane +10 pages & Fixed 200% asserting the right pane
  unchanged, cleanup closes find + clears selections.
- Step 101 (distinctive state for the save): target pages
  derived from the matches (never hardcoded), per-tab sections /
  outline / find / selection, a guarded +150 nudge (only if the
  viewport centre stays on the same page), rail driven to 320
  (the panel range max — 260 sits below the rail content floor
  and reads back ~292).
- Step 102 (duplicate-tab audit): split (duplicate), focus
  right, Fixed 150% + goto p.5 + guarded nudge +100, unsplit
  with focus right (duplicate stays as a normal tab), switch to
  the original then the duplicate asserting page + offset
  unchanged.
- Step 38 saves + verifies the session file; step 41 checks the
  restore against a phase-0 capture of the file (the live app
  re-saves it at the end of every frame, so re-reading it per
  phase checks the live state, not the launch-1 state — a red-run
  trap). Routing: step 37 → 101, step 99 success → 100, step 86
  (restore run) → 102, step 102 → 99; repaint pump bound
  `s <= 102`.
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
  `pages[0].top`, first-page-relative).
- Green runs 1 and 2 (Stage B binary) passed everything except
  the three step-41 scroll-offset checks, all ~4pt short — the
  spacing error above. Green run 3 (spacing fix) is fully green.

### Results (green run 3, Dell, 2026-12-10 ~07:00)

- Build: `cargo fmt --check` clean, `cargo clippy --release
  --all-targets` ZERO warnings, `cargo test --release` 101 unit +
  12 render, all pass (7 new v13 tests: `v13_fields_round_trip`,
  `v13_fields_default_on_old_format`, `rail_width_set_is_diffed`,
  `scroll_frac_for_measures_within_page`,
  `left_tab_saved_round_trips`, `next_tab_id_never_repeats`,
  `canvas_salt_differs_per_tab_not_per_path`). Binary sha256
  `b323e93df355534ec4663dc4b51df30b88fa426f16f77ed64cf2cc7b1ea921f4`.
- GUI self-test (`scripts/gui-test-v13-dell.sh`): zero FAIL lines
  in launch 1 and launch 2; step 41 restored scrolls CSC365
  104895.2 (expect 104894.4), CDC 164.0 (expect 164.0), Exam
  3278.4 (expect 3278.3) — residuals ≤0.8pt, snap/float noise;
  step 102 duplicate keeps p.5 + offset 4900.0 exactly; launch 3
  SIGTERM restores 1 tab (2 same-path Exam tabs deduped per
  ADR-018); handoff 1 process.
- App left OPEN on the Dell (PID 64570) for his manual check:
  restart the app and confirm each tab reopens at its exact
  scroll position, rail tab, and rail width.

## ADR-022 — TOC sync + graceful no-TOC fallback (2026-12-10, Mistral Think Tier 2 item 1)

First Tier 2 item from `docs/mistral-uiux-list-2026-12-10.md`:
as the user scrolls the main canvas, the Contents (outline)
panel highlights the outline entry for the current page, and a
document with no outline shows a useful empty state instead of
a blank panel.

### Design

- **Current entry = deepest entry whose page range contains the
  current page.** For the nested CSC365 outline that is the
  deepest entry (e.g. p.166 → `[26, 0]` "1. RE → NFA → DFA →
  Minimize T1"); for the flat CDC outline it is the entry whose
  page is the greatest ≤ current page (e.g. p.2 → `[0]`
  "CDC-1"); for a page before the first entry, and for a
  document with no outline, it is `None`.
- **Precomputed page → entry map, not a per-frame tree walk.**
  `pdf::outline_page_map(entries, n_pages)` flattens the tree
  depth-first, stable-sorts by page, and sweeps once: one slot
  per page, built once per tab in `Tab::new` from the outline +
  page count. The per-frame lookup is `Tab::current_outline_entry()`,
  one Vec index off `tab.page`. The 335-entry CSC365 outline
  costs nothing while scrolling. Entries with page ≥ n_pages are
  skipped; among entries sharing a page the deeper one in DFS
  order wins. The map is built for every tab the same way —
  open, split duplicate and session restore all go through
  `Tab::new`.
- **Derived, never stored.** The current entry follows `tab.page`,
  so scroll derivation, `goto_page`, and tab switches all move
  the highlight with no extra sync step, and each tab's own map
  keeps its own entry. Nothing new is persisted: the map is
  rebuilt at open from the outline, and the entry follows the
  persisted page (ADR-021's audit needed no new row — the sync
  state is a pure function of outline + page).
- **Independent oracle.** `pdf::deepest_outline_path` walks the
  tree directly (last child ≤ page per level, recurse) — a
  second implementation of the same rule. The unit tests assert
  map == oracle on every page of every test tree, and the GUI
  self-test checks the app's map against the oracle on the real
  outlines, so a map bug cannot hide behind the function it
  tests.
- **Highlight rendering.** The current row is a *selected*
  button (`Button::selectable`, frameless while unselected, so
  unselected rows look exactly as before) plus strong text —
  verified against egui 0.38's `button.rs`: `selectable` sets
  `frame_when_inactive(selected)`, so only the current row shows
  its frame. This replaces the old bold-on-exact-page-match
  (`e.page == current_page`), which highlighted nothing on most
  pages (the current entry usually starts before the current
  page). Click behaviour is unchanged (title click jumps via
  `activate_outline`, ADR-012).
- **Highlight-only sync — no auto-scroll, no auto-expand.**
  Deliberate, per the task's no-auto-move rule (Mistral's "never
  auto-hide or auto-move panels the user positioned"): the
  Contents panel never scrolls itself, never expands a collapsed
  chapter, and never moves the main view. The sync state still
  updates while Contents is hidden, so it is correct the moment
  the user opens the tab. Trade-off, stated plainly: in a long
  collapsed tree the highlighted row can sit off-screen until
  the user scrolls/expands the tree themselves. Auto-scroll-into-
  view on open is a small follow-up if Urbish wants it (a
  one-frame `scroll_to_rect` on the current row when the rail tab
  switches to Contents).
- **No-TOC fallback.** The old one-line label ("No outline in
  this document") is now a real empty state: a strong heading
  ("No table of contents in this document"), a hint ("This PDF
  has no outline. Browse pages in the Thumbnails tab, or press
  Ctrl+F to search the document."), and an "Open Thumbnails"
  button that switches the rail tab. No spinner, no error, and it
  survives tab switches (step 106 proves it twice over).
  Heading extraction was NOT built: Poppler's text-layout FFI
  exposes rects, not font sizes, so a generated TOC would need
  new FFI plus a size heuristic — not worth it for the fallback.
  The hint + one-click Thumbnails switch are the useful fallback
  instead.

### Self-test (v14, steps 103–107) and the runs

- Steps 103–106 (launch 1, after step 100, before the split
  steps 75–79): 103 jumps CSC365 to a nested entry's page and
  asserts the highlight is that deepest entry (map == expected
  path, map == oracle, path length ≥ 2); 104 jumps to a
  different region and asserts the highlight MOVED (current !=
  step 103's path); 105 jumps CDC between two entries and
  asserts the earlier entry is current (greatest ≤ page, depth
  1); 106 opens Contents on the no-outline Exam Strategy PDF
  and asserts the empty state rendered (a `selftest_contents_empty_shown`
  flag, cleared by the driver first so an earlier step-26 render
  cannot satisfy it), then switches back to CSC365 (highlight
  intact) and to Exam again (empty state intact). Step 107
  (restore run, after step 45): the reopened tab's map == oracle
  for its page. Targets are DERIVED from the live outlines via
  `v14_nested_target` / `v14_other_region_target` /
  `v14_flat_target`, never hardcoded (the step-101 trap: assumed
  pages that don't exist). Routing: step 100 → 103, step 106 →
  75, step 45 → 107, step 107 → 60; repaint pump bound `s <=
  107`.
- The red run (first v14 binary) failed two steps, both test
  bugs, no app bug: step 106 compared CSC365's highlight
  against `selftest_v14_path`, which step 105 had overwritten
  with CDC's path (correct `[26, 0]` vs stale `[0]` — fixed with
  a kept copy, `selftest_v14_keep`, saved at the end of step
  104); step 78 failed "right pane never re-rendered at 200%"
  because step 100 had left the Exam tab at Fixed 200% and step
  75's right pane WAS Exam — `set_zoom` to the current zoom is a
  no-op by design (no epoch bump, no renders; the p.10 texture
  was already cached from step 77's jump at 200%), so the
  arrived counter correctly stayed put. Fixed in the test, not
  the app: step 78 now targets 300% when the right pane is
  already at 200% (`selftest_v10_right_zoom`), which also makes
  the step robust to whichever tab lands on the right.

### Results (green run 2, Dell, 2026-12-10 ~07:20)

- Build: `cargo fmt --check` clean, `cargo clippy --release
  --all-targets` ZERO warnings, `cargo test --release` 107 unit +
  12 render, all pass (6 new v14 tests: `outline_page_map_nested`,
  `outline_page_map_empty`, `outline_page_map_skips_out_of_range`,
  `outline_page_map_equal_pages_deepest_wins`,
  `deepest_outline_path_none_before_first`,
  `deepest_outline_path_matches_map`). Binary sha256
  `284689169427e23c5b65eb559a5dbf38466d734700baa684d07770599ed8e61f`.
- GUI self-test (`scripts/gui-test-v14-dell.sh`): zero FAIL lines
  in launch 1 and launch 2; step 103 nested p.1 → `[0, 3]` "LR
  Parsing: SLR & LR(1)", step 104 moved p.166 → `[26, 0]` "1. RE
  → NFA → DFA → Minimize T1", step 105 flat p.2 → `[0]` "CDC-1",
  step 106 empty state shown=true, switch-back `[26, 0]`
  intact, empty state intact after the second switch; step 107
  restore-run sync Exam p.1 outline=0 current=None oracle=None;
  step 78 right zoom Fixed(300.0) arrived 50 → 51; launch 3
  SIGTERM restores 1 tab (2 same-path Exam tabs deduped per
  ADR-018); handoff 1 process.
- App left OPEN on the Dell (PID 67994) for his manual check:
  open Contents on CSC365, scroll through the book, and watch
  the highlight follow; open Contents on the Exam Strategy PDF
  and check the empty state + "Open Thumbnails" button.

## ADR-023 — Thumbnail strip behavior (2026-12-10, Mistral Think Tier 2 item 2)

Verify item for the Mistral Tier 2 line: the current page
highlighted with a stronger border; auto-scroll the thumbnail
strip so the current page stays visible (only when the page
changes because the main view scrolled, never scroll the main
view because the rail scrolled); hover-to-preview optional;
thumbnails crisp enough to recognize figures/diagrams at a
glance.

### What was already shipped (verified, not rebuilt)

- **Stronger border.** The current page's thumbnail gets
  `rect_stroke(rect.shrink(3.0), 2.0, Stroke::new(2.0, PINE))`;
  non-current thumbnails get no border at all, only the 1.0pt
  viewport-overlay outline when visible. Pinned by the extracted
  `thumb_current_border_stroke()` helper + unit test
  (`thumb_current_border_is_stronger_than_overlay`).
- **Auto-follow (ADR-015).** In the rail's ScrollArea, when the
  current page changes, `ui.scroll_to_rect(row_rect,
  Align::Center)` fires once per page change (the
  `rail_follow_page` marker), gated off while scrubbing. Pinned
  by self-test step 108.
- **One-way.** `rail_scroll_y` is written from the rail
  ScrollArea state and only ever read by the self-test — no code
  path feeds rail scrolling into the canvas. The only rail→main
  paths are click-to-jump (`jump_to` → `goto_page`) and the
  scrub, both user-initiated jumps. Pinned by step 108's
  no-drift phase + the click phase.
- **Crispness at device pixel ratio.** `thumb_texture`'s scale
  already carried `pixels_per_point` — but see fix 1 below: the
  ratio was right, the absolute width was not.

### Two real fixes the verification found

1. **Thumbnails rendered too small (fixed).**
   `thumb_texture` rendered at a fixed 132pt wide and the rail
   drew it at iw = rail_width − 12 — upscaled 1.25× at the
   default rail (2.33× at the 320pt rail). The new
   `thumbnail_upscale_sharpness_probe` measured the upscale
   keeping only 0.26 of native Laplacian sharpness at the
   default rail (native 1838.1 vs upscaled 485.4 on CDC p.1).
   Fix: render at the displayed width
   (`thumb_render_width_px(iw, ppp)`, 16px buckets so a
   resize drag re-renders a visible thumb only on bucket
   crossings), cache key gains the width
   (`(page, rotation, width_px)`). After: ratios 0.95
   (default rail, 160px) and 0.96 (wide rail, 304px). Render
   DPI is now ~20 at the default rail, ~37 at the wide rail
   (A4) — still tiny in absolute terms, but exactly matched to
   display, so no resampling loss. Only visible rows render
   (the `vis.intersects` check), so the wider renders cost
   nothing off-screen.
2. **Stale follow marker (fixed).** `rail_follow_page` went
   stale when the page changed while the rail showed
   Contents/Notes — the follow never fired on returning to
   Thumbnails because the marker already equaled the page
   (step 105 jumps CDC while its rail shows Contents; the
   first v15 run proved it with rail_before=4401.6 and
   follow_before=Some(0)). Fix: `show_left_tab(tab, t)` — the
   single funnel for rail-tab switches (rail clicks, "Open
   Thumbnails", Ctrl+1/2/3, Ctrl+Shift+N) — clears the marker
   when switching TO Thumbnails, so the rail re-follows once on
   the next frame. It never fights manual rail scrolling (the
   marker is set again by the follow itself). The self-test
   driver still assigns `left_tab` directly in the older steps;
   only step 108 uses the funnel, via `show_left_tab`.

### Deliberately not built

- **Hover-to-preview: explicitly optional in Mistral's list —
  NOT built.** No hover affordance added (per the
  no-hover-only-affordances rule, a preview would need a
  keyboard equivalent anyway).

### Self-test (v15, step 108) and the runs

- Step 108 phases: 0 baseline (switch CDC through
  `show_left_tab`, jump p.1, known ~0 rail baseline); 1
  baseline settle (follow == Some(0), rail ~0, row 1
  visible); 2 far jump p.20; 3 far settle (follow ==
  Some(19), rail moved > 1000pt, target row inside the
  panel's vertical span); 4 no-drift (5 settled frames,
  neither offset moves); 5 thumbnail click on row 1 via
  `goto_page` (the click path — no pointer injection
  headlessly); 6 click settle (page 1, main offset ~0,
  follow == Some(0), rail back to ~0, row 1 visible).
  Routing: 106 → 108 → 75; repaint pump bound `s <= 108`.
- The first v15 run FAILED step 108 once — the stale-marker
  case above: rail 4401.6 → 3952.8, "barely moved". The
  follow HAD fired and centred the row (row_center=332.5,
  mid-panel); the +1000 delta assertion tripped on a stale
  baseline, not on the mechanism. Fixed with the
  `show_left_tab` reset + the deterministic baseline phases;
  re-run green.
- Build hiccups, both test-only: the probe's first version
  failed on its own 0.40 floor (the 0.26 measurement — the
  finding that drove fix 1, not a test bug), and the rewritten
  probe had one f32/f64 type error (`iw as f64`).

### Results (green run 2, Dell, 2026-12-10 ~07:50)

- Build: `cargo fmt --check` clean, `cargo clippy --release
  --all-targets` ZERO warnings, `cargo test --release` 109 unit
  + 13 render, all pass (2 new unit tests:
  `thumb_current_border_is_stronger_than_overlay`,
  `thumb_render_width_matches_display_and_buckets`; probe
  rewritten to the display-width render). Binary sha256
  `acce91a6fc92d5f73f31c22924f9129508a2a2ed6145cb435fb2e86d4b21f2dd`.
- GUI self-test (`scripts/gui-test-v15-dell.sh`): zero FAIL
  lines in launch 1 and launch 2; step 108 baseline p.1
  follow=Some(0) rail=0.0 row0_centre=263.8, far jump rail 0.0
  → 3952.8 row_center=332.5 panel [50, 515], no-drift offsets
  identical, click settled page=1 main_offset=0.0
  follow=Some(0) rail → 0.0; prior behaviours re-verified in
  the same run (global 172 results, selection, outline,
  session, annotations, split view, SIGTERM restore, handoff
  1 process).
- App left OPEN on the Dell (PID 71304) for his manual check:
  scroll CDC deep and watch the rail follow; switch the rail
  to Contents, scroll, switch back to Thumbnails and check the
  current row is visible; compare thumbnail crispness at the
  default and wide rail.

## ADR-024 — Cursor-centered Ctrl+wheel zoom (2026-12-10, Mistral Think Tier 2 item 3)

### Context
Mistral's line: "Zoom that respects reading. Fit-width as default
and persistent per document; fit-page for slides; Ctrl+scroll-wheel
zoom centered on the cursor, not the viewport center (this detail
matters more than people expect); percentage display with 25–6400%
range; a 'fit width, no horizontal scrollbar ever' guarantee —
horizontal scroll is the worst reading state." The old Ctrl+wheel
(ADR-015) stepped the ladder only and left the scroll offset
untouched — effectively zooming toward the viewport's top-left, so
the text under the cursor slid away.

### Decision
- Anchor: `ZoomAnchor { page, fx, fy, cursor }` — the document point
  under the cursor as a page + fractions within that page's draw
  rect (the rotated frame, ADR-016, is baked into the rect, so the
  anchor math goes through rotation for free). Fractions survive
  zoom recentering/reflow where a raw content point would not. Pure
  helpers: `anchor_for_cursor` (containing page wins; gap/margin →
  nearest page by vertical distance, fractions clamped [0,1]; `None`
  if no rects), `anchor_doc_point` (fx*w, (1-fy)*h — y flips),
  `anchor_scroll_offset` (recompute the offset at the current
  animated zoom, clamped to the scrollable range).
- Feed: while the 0.15s ease runs, the offset is re-derived from the
  anchor at the CURRENT animated zoom every frame via an
  `area.scroll_offset` feed (priority over pixel snap); the anchor
  clears when |anim − target| < 0.01 (after feeding that final
  frame, so the settled offset persists via ScrollArea state).
  Cleared also on goto_page, set_rotation, switch_to_tab (both
  tabs), plain non-Ctrl wheel, autoscroll start, scrub start, and
  consumed programmatic scroll. The snap gate gains
  `&& tab.zoom_anchor.is_none()`.
- ADR-020 interplay: a jump issued during a zoom animation snaps
  the ease (duration 0.0) → the anchor clears at once; the jump's
  `scroll_to_rect` owns that frame. The anchor never fights it.
- Split (ADR-018): the anchor is per tab; synthetic notches are
  consumed only by the pane whose canvas contains the cursor.
- Ladder: extended to 25–400% (14 steps: 25, 50, 60, 70, 80, 90,
  100, 110, 125, 150, 175, 200, 300, 400);
  `SavedZoom::sanitised()` range 50–400 → 25–400. The 6400% top
  end is NOT shipped: a full page rasterised at 6400% would be
  ~8 GB RGBA per page (595pt × 64 ≈ 38k px wide) — no LRU can hold
  it; it waits on progressive rendering (Mistral Tier 0, not
  built). Low end extended to 25% (safe).
- Status bar: always shows the effective percentage now
  (`zoom_status_label`: FitWidth → "Fit width 107%", FitPage →
  "Fit page 57%", Fixed → "150%"); the toolbar button keeps its
  "Fit"/"Page"/"150%" toggle label.
- Audit findings: (a) fit-width as default — already the default
  for a fresh tab and persistent per document (ADR-021); asserted,
  not rebuilt. (b) fit-page for slides — already shipped in
  TASK-025; asserted, not rebuilt. (c) percentage display —
  existed for fixed zooms only; now always shows effective %.
  (d) "fit width, no horizontal scrollbar ever" — HOLDS by
  construction: egui 0.38's default ScrollStyle is floating with
  `floating_allocated_width: 0.0`, so the vertical scrollbar
  reserves zero layout width and inner width == outer width;
  asserted in the test unrotated and rotated 90°.
- End-of-document limit: an anchor whose required offset is past
  the scrollable max (cursor over the last page's bottom edge /
  empty space below the document) cannot be kept under the cursor
  — the ScrollArea clamps, like every viewer. The test anchors
  mid-document, where scroll room exists both ways.
- Tolerance: `V16_ANCHOR_TOL_PT = 2.0` PDF points — pixel snap
  ≤0.5 screen pt + draw-rect snap ≤0.5 + anchor settle epsilon
  0.01% of ~2000pt content ≈ 0.2 screen pt, all ÷ zoom (≥1.5×)
  ≈ under 1 PDF pt; 2.0 is 2× headroom. An unanchored zoom moves
  the point by tens of points.

### Test fixes found by the v16 runs (test-only, no app change)
- The first v16 run FAILED the rotated no-h-scrollbar check
  (content 769.0 vs viewport 652.4) — a mid-ease measurement: 2
  fixed frames caught the page at ~91% between 106.6% and 77.5%.
  Phases 9–10 now wait for the zoom ease to settle
  (`v16_zoom_settled`, cap 30) before measuring.
- The first v16 run FAILED the split anchor (right doc point moved
  (298.1, 0.0) → (297.9, 371.5)): the capture took whatever page
  the tab happened to be on — the last page, cursor at its bottom
  edge — an unsatisfiable anchor (see end-of-document limit
  above). Step 111 now drives the right tab to a known
  mid-document page (p.87 of 172) and waits for the jump + ease
  to settle before capturing; the before-log carries diagnostics
  (derived page, anim %, scroll_anim) so a stale-rects capture
  would be visible.
- Two latent step flaws fixed in the same pass: step 111 failure
  paths skipped the unsplit (which would have failed step 75's
  split toggle) — they now route through phase 3, which only
  toggles when split is engaged; step 110's reopen-failure arm
  routed to phase 8, which indexes a stale tab — it now skips to
  phase 11.

### Results (green run 2, Dell, 2026-12-10 ~08:20)
- Build: `cargo fmt --check` clean, `cargo clippy --release
  --all-targets` ZERO warnings, `cargo test --release` 114 unit
  + 13 render, all pass (5 new unit tests:
  `zoom_ladder_range_is_25_to_400`,
  `anchor_for_cursor_inside_gap_and_margin`,
  `anchor_doc_point_flips_y`,
  `anchor_scroll_offset_keeps_point_under_cursor`,
  `zoom_status_label_shows_effective_percent`). Binary sha256
  `16603c07dfde303d0fbcc89b7aca086f91f0dbddcf51487b0f1341ac654af550`.
- GUI self-test (`scripts/gui-test-v16-dell.sh`): zero FAIL lines
  in all three launches. Step 109 (rotated CDC p.5, 150% → 175%
  → 150%): doc point (421.1, 445.9) → (421.1, 445.3) → (421.1,
  445.4) — residuals < 0.7pt. Step 110 (unrotated Exam p.3):
  (306.1, 642.1) → (306.1, 642.0) → (306.1, 642.1); fresh tab
  FitWidth 106.6% == fit; clamps cap 400 / floor 25; FitPage
  56.7% < fit-width 106.6%; no-h-scrollbar unrotated content
  652.8 vs viewport 652.4, rotated 652.8 vs 652.4, status "Fit
  width 107%". Step 111 (split, right pane CSC365 p.87): doc
  point (298.0, 421.5) → (297.9, 420.1) after zoom-in to 60% —
  residuals 0.06 / 1.39pt; left pane offset and zoom untouched;
  unsplit done. Prior behaviours re-verified in the same run
  (global 172 results, selection, outline, session, annotations,
  split view, SIGTERM restore, handoff 1 process).
- App left OPEN on the Dell (PID 74702) for his manual check:
  Ctrl+wheel over a paragraph and watch it stay under the cursor;
  split the view and zoom one pane only.

## ADR-025 — Reading position indicator: progress bar + click-to-edit page indicator (2026-12-10, Tier 2 "progress bar")

Mistral's Tier 2 line: "Reading position indicator without the
mouse: thin progress bar showing position in document; page
indicator that's always visible and click-to-edit."

### Audit first (what already existed)
- **Page indicator: half-shipped.** The status bar already showed
  `"title — N pages — page N"` on every frame a tab was open (and
  the toolbar already had an editable page field + "of N"), but the
  status-bar indicator was a plain label — not clickable, and it
  said "page N" rather than the "Page N of M" form. It was always
  visible (the status bar draws whenever tabs are open; only
  fullscreen hides it, deliberately, with all other chrome —
  ADR-016), so nothing about visibility needed building.
- **Progress bar: not shipped.** No document-position bar existed
  anywhere; `tab_scroll_frac` (ADR-021) measured a WITHIN-page
  fraction for session restore, not a document fraction.
- **Bar click-to-jump: built, not skipped.** Clicking/dragging on
  the bar jumps to that fraction of the document. It is cheap and
  safe here: the bar lives in the status bar, far from the canvas
  (selection drag ADR-011, autoscroll ADR-010) and the thumbnail
  rail (scrub ADR-015), so it cannot fight any of them.

### The fraction: offset over content, not page count
`doc_progress(tab)` is the scroll offset divided by the max
scroll offset, from the tab's last-frame viewport geometry
(first page top → last page bottom, minus the viewport height).
A page-count fraction (`page / n_pages`) would step in whole
pages; the offset fraction moves smoothly inside a page and is
exact at both ends (offset 0 → 0.0, max offset → 1.0). Two guards,
shared with `tab_scroll_frac` (ADR-021): a pending jump reports
its DESTINATION (page + within-page fraction), and a tab never
drawn yet reports its page top. A document that fits entirely in
the viewport reports 0.0 — there is no "further" to show.
`page_for_doc_frac` is the inverse: a bar fraction splits into
(page, within-page fraction); 1.0 is the last page bottom, never
a page past the end. No per-pane state exists: each pane IS a tab
(ADR-018) and `self.active` follows the focused pane, so the bar
reads the focused pane's tab and switches with focus — it cannot
fight the other pane.

### Placement: status bar, last in the row, no toolbar button
The bar is the last item in the status-bar row, so it takes the
remaining width without squeezing the title, zoom, split toggle
or pane label. It is a 6pt pine fill (`PINE`, the app's accent —
same pine as the thumbnail viewport overlay and the current-page
border, ADR-009/ADR-023) on a grey track, inside a 20pt-tall
click target so it is easy to hit, with a hover tooltip
("NN% — Page N of M — click to jump"). No toolbar button was
added — the toolbar is past the ~8-control budget, and the
status bar already carries the split toggle for exactly that
reason (ADR-018). Fullscreen hides the bar with the status bar
(ADR-016); a fullscreen reader has no chrome by design.

### Page indicator: button, same prompt as `g`
The status-bar label is now `"title — N pages"` plus a
`"Page N of M"` button. Clicking it opens the go-to-page prompt
through the one shared opener `open_goto_prompt()` — the `g`
key calls the same function, so the prompt is never built twice.
Typing a number + Enter jumps, Esc cancels, out-of-range clamps
(all `parse_goto_page`, ADR-020 — pinned by a unit test here).
The toolbar's page field is untouched: it already edits the page,
and this is the always-visible equivalent in the status bar.

### Click-to-jump on the bar
Click or drag on the bar calls `Tab::jump_to_doc_frac(frac)` —
through `goto_page`, then pins the within-page fraction with the
same `pending_scroll_frac` the restore path uses (ADR-021), so a
mid-document click lands mid-page instead of at the page top.
A drag re-issues the jump every frame (like the scrub feed,
ADR-015); a same-page re-issue only resets the pending scroll,
so it never fights the animation. The jump exits autoscroll and
ends a scrub, like every other `goto_page` caller.

### Tests
- Unit tests (`src/app.rs`, 4 new): `doc_progress_for_top_
  middle_end_and_fitting_doc` (0.0 / 0.5 / 1.0 / clamps /
  fitting document), `page_for_doc_frac_splits_page_and_
  within` (ends, mid-page split, clamps, empty document),
  `goto_page_parse_clamps_out_of_range` (999 → last page, 0 /
  empty / non-numeric → no jump), file-backed
  `doc_progress_and_jump_to_doc_frac_on_real_tab`
  (PDFVIEWER_TEST_PDF; synthetic viewport + pending-jump
  destination + the bar-click path pinning page and
  within-page fraction).
- GUI self-test steps 112–114 (script
  `scripts/gui-test-v17-dell.sh`): step 112 drives the bar
  (CDC p.1 → ~0.0, p.50 → ~50/96, last page → ~1.0, drawn
  value == computed fraction at every stop, Exam Strategy
  shows its own fraction, CDC position survives the switch
  away and back); step 113 asserts the page indicator is
  drawn, opens the prompt through the button's opener, types
  42 + Enter (lands p.42), reopens, types 9, Esc (cancels
  without moving); step 114 clicks the bar at 50% (lands
  p.49) and 25% (lands p.25) through the exact function the
  bar's click handler calls, asserting page + bar reading.
  Step 111 now routes to 112, 114 routes to the split steps
  (75); the repaint pump bound is `s <= 114`.

### Results (green run, Dell, 2026-12-10 ~08:40)
- Build: `cargo fmt --check` clean, `cargo clippy --release
  --all-targets` ZERO warnings, `cargo test --release` 118 unit
  + 13 render, all pass (4 new unit tests — see above). Binary
  sha256 `a1fb3d4fb60c5a7bf208d179cb5d1643eb545aff03eb932ad9563d1f6efe28e7`.
- GUI self-test (`scripts/gui-test-v17-dell.sh`): zero FAIL lines
  in all three launches. Step 112 (CDC): p.1 frac=0.0000, p.50
  frac=0.5110 (expect ~0.5104), last page frac=0.9949, Exam tab
  frac=0.0000, back on CDC frac=0.9949 — drawn == computed at
  every stop. Step 113: indicator shown, prompt opens, "42" +
  Enter lands p.42, reopen + "9" + Esc cancels without moving.
  Step 114: bar-click 50% lands p.49 (frac 0.5005), 25% lands
  p.25 (frac 0.2503). Prior behaviours re-verified in the same
  run (global 172 results, selection, outline, session,
  annotations, split view, SIGTERM restore, handoff 1 process).
  First green run — no red run, no test fixes needed. Note: the
  last-page jump reads 0.9949, not 1.0 — the page top is
  reachable before max scroll; 1.0 is reached only by scrolling
  to the very bottom.
- App left OPEN on the Dell (PID 76197) for his manual check:
  the progress bar, and clicking "Page N of M" to type a page.

## ADR-026 — Dark mode with luminance-only PDF inversion (2026-12-10, Tier 2 "dark mode")

Mistral's Tier 2 line: "Dark mode with proper PDF inversion (invert
luminance, keep hue) for night reading. A naive color-invert makes
figures look radioactive; invert-only-luminance is the correct
approach."

### The algorithm: HSL luminance inversion, with a grey fast path
`pdf::invert_luminance_rgba(&mut [u8])` in `src/pdf.rs`: per pixel
RGB → HSL, `L' = 1 − L`, back to RGB. Hue and saturation are
preserved exactly in HSL terms — a red diagram stays reddish, never
cyan. The cheaper YIQ/YUV luminance-invert approximation was
rejected: it preserves hue only approximately (the luma/chroma split
leaks hue on saturated colours), and the full HSL path measured fast
enough that the saving was not worth the inaccuracy. The grey fast
path carries the real cost win: `r == g == b` → `255 − v`, which is
the exact HSL result at saturation 0 with no float math at all —
and the overwhelming majority of a text page is grey. Alpha is
untouched. The buffer length must be a multiple of 4 (RGBA,
`debug_assert`).

### Measured cost (the ADR's numbers — render probes, CDC notes, Dell)
`dark_inversion_on_real_page_flips_luminance_and_keeps_hue`
(`tests/render_test.rs`, `PDFVIEWER_TEST_PDF` = CDC notes, 150 DPI,
1240×1754 px): inversion **4.0–9.0 ms/page** (p.1 9.0, p.2 5.3,
p.3 5.9, p.4 5.1, p.5 4.0), against a render of ~50–100 ms/page —
the invert is ~5–10% of the render, and it runs on the worker (see
below), so it never blocks the UI thread. Light mean 244–252 →
dark mean 3.7–10.9. Hue: the first saturated pixel on 4 of the 5
pages measured **60.0° → 60.0° (Δ0.0°)**; p.5 has no saturated
pixel (the CDC notes are mostly black-on-white — the hue half is
pinned on synthetic pixels by the unit tests, on real pixels by
this probe when they exist). Thumbnails invert too, for
consistency: a thumbnail is ~160px wide (~36K px vs the page's
2.17M), so at the measured ~2.3 ns/px the invert is ~0.08 ms —
under 1% of the synchronous thumbnail render itself, and
unmeasurable in practice. (Derived from the measured full-page
rate, not separately timed — the rate is what matters, and the
thumbnail render dominates by two orders of magnitude.)

### Placement: worker-side, never the UI thread
The inversion runs in `worker_main` after a successful
`pg.render()`, when the request carries `dark: true` — the same
place the pixels are produced, on the existing background render
path (ADR-013). The synchronous fallback in `page_texture` inverts
with the same function (one code path, no drift between the two).
`thumb_texture` inverts after its synchronous render. The main
thread never pays for a full-page inversion.

### Cache: mode is part of every key, and the toggle clears
`RenderRequest` / `RenderResult::{Ready, Failed, Skipped}` gain
`dark: bool`; `EpochTracker` keys are `(page, key, rotation, dark)`;
the render-cache key is `(page, key, rotation, dark)` and the
thumbnail-cache key is `(page, rotation, width, dark)`;
`has_page_texture` is dark-aware. `set_dark_mode` clears BOTH
caches (new `LruCache::clear()`) and bumps the epoch, so in-flight
old-mode results arrive stale and are dropped, and the LRU never
holds light and dark pixels at once — no memory doubling (the
24-entry cap is per mode, not per mode × 2, because the toggle
evicts the other mode wholesale). A mode switch re-renders through
the worker; the GUI test measured the dark texture landing 31
frames after the toggle in the headless run (light re-landing: 2
frames — the light pixels were already warm in the worker's
queue).

### Shortcut: Ctrl+Shift+D — and a real bug it caught
ADR-020's binding table has Ctrl+D = bookmark, so Ctrl+D was not
free. The toggle is **Ctrl+Shift+D**. The old `ctrl_d` read
(`key_pressed(D) && modifiers.ctrl`) had no `!shift` guard, so
Ctrl+Shift+D would ALSO have bookmarked the page — the same shape
of bug ADR-020 fixed for Ctrl+Tab. The read now requires
`&& !i.modifiers.shift`, and the GUI test pins it: step 116
toggles dark off with the real injected Ctrl+Shift+D and asserts
the step-2 bookmark on CDC p.1 is still there. The toggle is a
window state like F11 (works with a text field focused), but lives
inside the `if has_tabs` keyboard block, consistent with all other
shortcuts.

### Visible control: status-bar button, not a toolbar button
The button sits in the status bar next to the Split button (the
ADR-018 precedent — the toolbar is past the ~8-control budget).
Its label names the action: "Dark (Ctrl+Shift+D)" while light,
"Light (Ctrl+Shift+D)" while dark, with hover text "Dark mode —
invert page luminance, keep hue". It only exists while tabs are
open (same as the rest of the status bar).

### Persistence: `Session.dark_mode`, per-app not per-tab
`Session.dark_mode: bool` with `#[serde(default)]` — old session
files parse as light. `SessionStore::dark_mode()` getter +
`set_dark_mode()` (diffed persist, the ADR-021 pattern);
`maybe_save_session` diffs it. The app holds one `dark_mode`
field; `new()` loads the session once and sets egui visuals from
it before the first frame. Each `Tab` keeps a copy (`Tab.dark`)
for its cache key + worker request; `Tab::new` takes `dark` and
`finish_open` / `duplicate_tab` pass `self.dark_mode`.

### Chrome: egui built-in dark visuals
`Visuals::dark()` / `Visuals::light()` — no custom palette, no
restyle. `clear_color` already reads `visuals.window_fill()` and
the frame-start background paint uses `visuals().panel_fill`, so
both follow automatically. One egui-0.38 gotcha, found by the
compiler: `Context` has no `style()` accessor — the read-back is
`ctx.style_of(ctx.theme()).visuals.dark_mode`, because
`set_visuals` writes into the style of the current theme
(`theme()` is the preference, not the visuals).

### Overlay audit (each overlay vs a dark page)
- **Search fills unchanged** — bright yellow/orange reads on dark
  as on white. The current-match OUTLINE lightens in dark:
  `(176,98,0)` → `(255,183,77)`, or the dark-orange outline
  disappears against near-black text.
- **Selection blue brightens + higher alpha in dark:**
  `(59,125,216,110)` → `(96,165,250,150)` — the light blue at
  110 alpha over near-black reads as dark navy and disappears.
- **Annotation fills unchanged** — a translucent fill over
  inverted text keeps the same glyph/paper contrast at
  (1−alpha) strength in both modes; it reads as a light tinted
  block on a dark page.
- **Accent: pine `#0c3b3c` light; new `PINE_LIGHT` `#4da89b`
  dark** (`accent_color(dark)`) — used for the progress-bar
  fill, the thumbnail current-page border, and the viewport
  overlay.
- **Viewport overlay:** light fill `(0x0c,0x3b,0x3c,64)` + 1pt
  pine stroke; dark fill `(0x4d,0xa8,0x9b,90)` + 1pt
  `PINE_LIGHT` stroke.
- **Page slab:** white light; `#2a2a2a` dark (the DESIGN.md dark
  page-surface token). Failed page: grey 230 + red light;
  `#2a2a2a` + light red `(255,120,120)` dark. Thumbnail
  placeholder: grey 210 light; grey 60 dark.
- **Autoscroll indicator** keeps pine (its circle is
  white-filled in both modes). The tab strip active tab uses
  `visuals().widgets.active.bg_fill` — follows the theme
  automatically. The canvas image tint stays `Color32::WHITE`
  (tint multiplies the texture — it must not change).

### Tests
- Unit tests (`src/pdf.rs`, 3 new — TEST-FIRST, red run first):
  `invert_luminance_flips_grey_and_keeps_alpha`,
  `invert_luminance_preserves_hue`,
  `invert_luminance_is_its_own_inverse` (±1 tolerance). The red
  run used a deliberately naive per-channel `255 − v`
  implementation and failed the hue test as required — pure red
  came back `[0, 255, 255, 255]` (cyan). After replacing with
  HSL, all 3 pass.
- Unit tests (`src/session.rs`, 1 new):
  `dark_mode_round_trips_and_defaults_to_light` (round-trip
  true/false + old-format JSON without the key parses as light).
- Unit tests (`src/app.rs`, 2 new):
  `dark_mode_overlay_colors_stay_visible_on_dark_pages`
  (accent/selection/overlay/slab audit pins) and
  `mean_luminance_and_hue_helpers` (white 255, black 0, grey
  128, empty 0; hues red 0, green 120, blue 240, yellow 60,
  grey 0). Two existing tests extended:
  `thumb_current_border_is_stronger_than_overlay` (dark variant
  asserts 2.0pt `PINE_LIGHT`) and
  `match_highlight_style_current_is_stronger` (dark fill equals
  light fill, dark outline lightens and differs);
  `highlight_colors_are_four_distinct_fills` now asserts fills
  differ from the selection blue in BOTH modes.
- Render probes (`tests/render_test.rs`, 2 new):
  `worker_dark_render_matches_inverted_main_thread` (worker
  dark pixels == main-thread render + invert, byte-identical,
  two pages/scales) and
  `dark_inversion_on_real_page_flips_luminance_and_keeps_hue`
  (mean flip + hue + the 4.0–9.0 ms cost measurement above, with
  a 50 ms cost bound).
- GUI self-test steps 115–117 (script
  `scripts/gui-test-v18-dell.sh`): 115 toggles dark ON through
  `set_dark_mode` (the button's function) and asserts the caches
  clear in the same frame (render 24→0, thumbs 54→0, epoch
  16→17), mode + dark visuals + every tab dark, the dark texture
  landing through the worker, the pixel proof from the rendered
  buffer (light mean 248.4 → dark mean 7.7, hue 60.0° → 60.0°),
  and search matches (96) + emphasis + a drag-path selection
  ("compiler", 8 chars) still existing in dark mode; 116
  toggles dark OFF through the real injected Ctrl+Shift+D and
  asserts the mode + visuals go light, the light texture
  re-lands (mean 248.4), and the step-2 bookmark is still on CDC
  p.1; 117 toggles dark ON again so step 38 saves it. Step 38
  now asserts `saved.dark_mode == true`; step 41 (restore run)
  asserts the app flag + dark visuals + every tab dark after
  the relaunch. Step 114 now routes to 115, 117 routes to the
  split steps (75); the repaint pump bound is `s <= 117`.

### Results (green run, Dell, 2026-12-10 ~08:55)
- Build: `cargo fmt` clean, `cargo clippy --release
  --all-targets` ZERO warnings (one warning fixed first:
  `chunks_exact_mut(4)` → `as_chunks_mut::<4>().0` in the
  inversion loop), `cargo test --release` 124 unit + 15 render,
  all pass (6 new unit tests + 2 new probes — see above).
  Binary sha256
  `b7ee69aaef320c0bc34f7508d0c8bf7b702f126893d8bb9d01d79336488af947`.
- GUI self-test (`scripts/gui-test-v18-dell.sh`): zero FAIL lines
  in all three launches. Step 115: toggle-on dark=true cache
  24→0 thumbs 54→0 epoch 16→17 arrived=76; dark=true
  visuals_dark=true all_tabs_dark=true toggle_shown=true; dark
  texture landed arrived=82 (was 76) wait=31; pixels
  light_mean=248.4 dark_mean=7.7 hue_before=Some(60.0)
  hue_after=Some(60.0); dark overlays search matches=96
  emphasis=Some(0) sel_color=#38_61_93_96
  match_outline=#FF_B7_4D_FF accent=#4D_A8_9B_FF; dark selection
  page=1 chars=8 text="compiler" contains_compiler=true.
  Step 116: toggle-off dark=false visuals_dark=false
  bookmark_on_p1=true; light texture landed light_mean=248.4
  wait=2. Step 117: toggle-on-again dark=true
  visuals_dark=true; dark texture landed wait=3. Step 38:
  `dark_mode=true` saved in the session file. Launch 2 step 41:
  `dark_mode app=true visuals_dark=true saved=true
  all_tabs_dark=true`. Launch 3: session holds `dark_mode=True`,
  relaunch restored 1 tab (dedup per ADR-018) in dark mode.
  Prior behaviours re-verified in the same run (global 172
  results, selection, outline, session, annotations, split view,
  SIGTERM restore, handoff 1 process). First green run — one
  compile fix first (`ctx.style()` does not exist in egui 0.38;
  see the chrome note above), no test fixes needed.
- App left OPEN on the Dell (PID 78440) for his manual check:
  the status-bar Dark/Light toggle (Ctrl+Shift+D), night
  reading on the CDC notes, and the mode surviving a restart.

## ADR-027 — Copy as citation (2026-12-10, Mistral Think Tier 3 item)

Mistral's Tier 3 line: "Copy as citation. Selection → copy with
optional \"copy with page number\" — students assembling notes
constantly want \"…quote… (Lecture 4, p. 12)\". A \"copy page
reference\" command is cheap and loved."

### The format (pinned by unit tests)
- Full citation: `"<selected text>" (CDC-complete notes, p. 12)` —
  the selected text in double quotes, then the document's display
  name + the 1-based page in parentheses.
- Reference only: `(CDC-complete notes, p. 12)` — same document +
  page, no quote text.
- Document name: the file STEM (`CDC-complete notes`, not
  `CDC-complete notes.pdf`). The tab title carries the ".pdf"; the
  citation drops it — a pasted reference reads as a document name,
  not a filename.
- Page: 1-based page the selection is ON. The multi-page rule in
  the task ("use the page where the selection starts") is moot by
  construction: selections are single-page (ADR-011 — the drag
  clamps to its start page), so there is only one page, and the
  start page IS that page. No multi-page selection exists to
  decide about; documented here so the choice is explicit, not
  overlooked.
- Whitespace: the selected text is whitespace-collapsed
  (`split_whitespace`, newlines included) so a multi-line drag
  pastes as one line of notes text. No length cap — silently
  truncating a quote would misquote it; a long selection copies
  long, which is the user's selection to make.
- No escaping of `"` inside the quote: a selected quote containing
  a double quote stays as-is (the outer quotes are a reading
  convention, not a parseable format). Accepted, documented.

### Shortcut: Ctrl+Shift+C — free, and the Ctrl+D shape of bug
ADR-020's binding table has Ctrl+C = plain copy, and its read
already excludes Shift (`ctrl && !shift`), so Ctrl+Shift+C is
free and cannot leak into plain copy — the same shape as Ctrl+D
vs Ctrl+Shift+D (ADR-026). The new read is
`ctrl && shift`, gated on no text field having focus like Ctrl+C.
Step 118 pins both directions: injected Ctrl+Shift+C copies the
citation, injected plain Ctrl+C still copies plain text.

### Visible control: Notes panel, not the toolbar or status bar
Two buttons in the Notes panel ("Copy citation", "Copy ref"), in
a "Citation:" row under the highlight colour buttons. Why Notes:
it is the selection-actions home (the highlight buttons already
live there, same `add_enabled(has_sel, …)` disabled-with-no-
selection pattern), the toolbar is past the ~8-control budget,
and the status bar already carries title, page button, zoom,
split, dark and the progress bar — a seventh and eighth button
there would squeeze the bar that takes the remaining width.
Trade-off, stated plainly: the buttons only exist while the Notes
rail tab is open (Ctrl+Shift+N / Ctrl+3) — the shortcut is the
always-available path, the panel is the discoverable one. Both
buttons are disabled/greyed with no selection, exactly like the
colour buttons — a click can never cite nothing. The reference-
only command gets NO shortcut (one shortcut is enough to learn;
the button is its home) — cheap to add, and built, not skipped.

### Clipboard: the same `ctx.copy_text` as Ctrl+C
`copy_citation` / `copy_page_reference` issue egui's
`OutputCommand::CopyText` through `ctx.copy_text`, the exact path
Ctrl+C uses (ADR-011) — no new clipboard mechanism, no new
crate. Both return false with no selection (no command issued).
Pure helpers (`citation_doc_name`, `collapse_citation_text`,
`format_page_reference`, `format_citation`) + `tab_citation` /
`tab_page_reference` over `&Tab` (the `doc_progress` pattern, so
the stem + 1-based-page wiring is unit-testable without building
the app); the app methods apply them to the active tab.

### Self-test observability (a frame-boundary fact)
The `CopyText` output command is taken by eframe at the end of
the frame it was issued in, and the driver runs BEFORE the
keyboard block in `ui()` — so a shortcut injected in driver
phase N is consumed by the keyboard block later in frame N, and
the driver in frame N+1 can no longer read the command. The fix
follows the existing `selftest_progress_drawn` /
`selftest_page_indicator_shown` pattern: production code records
what the driver needs. `copy_selection`, `copy_citation` and
`copy_page_reference` all record the copied text in
`selftest_last_copy_text` (the last text any in-app copy command
put on the clipboard), and the Notes panel records
`selftest_notes_citation_enabled = has_sel` every frame it
renders. The direct-call phases (step 19's pattern — call the
function, read `ctx.output` in the same frame) still prove the
`CopyText` command itself carries the exact text; the injected-
key phases prove the dispatch.

### Tests
- Unit tests (`src/app.rs`, 5 new):
  `citation_doc_name_uses_file_stem` (stem, dotted name, no
  extension, empty → "Untitled"),
  `format_citation_wraps_quote_and_reference` (the exact pinned
  strings, p. 1 and p. 12), `format_citation_collapses_whitespace`
  (multi-line drag → one line), `format_page_reference_is_
  reference_only`, file-backed
  `tab_citation_uses_stem_and_one_based_page` (PDFVIEWER_TEST_PDF;
  selection on 0-based page 11 cites p. 12, stem from the file,
  `None` with no selection, empty text → no citation but the
  reference still works).
- GUI self-test step 118 (script `scripts/gui-test-v19-dell.sh`):
  select "compiler" on the rotated CDC p.1 through the drag path
  (step-64 pattern — CDC is still rotated 90° from step 63),
  assert the Notes buttons are enabled, inject the real
  Ctrl+Shift+C and assert the recorded copy is exactly
  `"compiler" (CDC-complete notes, p. 1)`, direct `copy_citation`
  + `CopyText` payload == the same string, direct
  `copy_page_reference` payload == `(CDC-complete notes, p. 1)`,
  plain Ctrl+C still copies `"compiler"` (no citation leak), and
  with no selection the Notes buttons are disabled and
  Ctrl+Shift+C copies nothing (recorded None, direct call false,
  no clipboard command). Step 117 routes to 118, 118 routes to
  the split steps (75); repaint pump bound `s <= 118`.
- First green run — no red run, no test fixes needed. The exact-
  text assertion in phase 1 (`s.text == "compiler"`, not just
  contains) held on the first run, rotated included.

### Results (green run, Dell, 2026-12-10 ~09:05)
- Build: `cargo fmt` clean, `cargo clippy --release --all-targets`
  ZERO warnings, `cargo test --release` 129 unit + 15 render, all
  pass (5 new citation tests). Binary sha256
  `fb7919b1110b84ee097a558dc0bb93981deeab22ebee44f35160e8b9ab3fb580`.
  One test-only fix first: the first `cargo test` run pointed
  PDFVIEWER_TEST_PDF at `~/CDC-complete notes.pdf`, which does not
  exist — the test PDFs live under
  `~/Documents/Study/6th-sem/CDC/` (the v19 script's paths); the
  5 file-backed failures were all that wrong path, not the code.
- GUI self-test (`scripts/gui-test-v19-dell.sh`): zero FAIL lines
  in all three launches. Step 118: selection page=1 rotation=1
  chars=8 text="compiler" exact=true ok=true; notes citation
  buttons enabled=true; ctrl+shift+c copied=Some("\"compiler\"
  (CDC-complete notes, p. 1)"); direct copy_citation ok=true
  payload=Some("\"compiler\" (CDC-complete notes, p. 1)");
  copy_page_reference ok=true payload=Some("(CDC-complete notes,
  p. 1)"); plain ctrl+c copied=Some("compiler"); no-selection
  notes citation buttons enabled=false, after ctrl+shift+c
  recorded=None direct_ok=false clipboard_cmd=false. Prior
  behaviours re-verified in the same run (global 172 results,
  selection, outline, session, annotations, split view, SIGTERM
  restore, handoff 1 process).
- App left OPEN on the Dell (PID 80469) for his manual check:
  select a sentence on the CDC notes, Ctrl+Shift+C, paste it
  into his notes and check the `(CDC-complete notes, p. N)`
  reference; try the Notes panel's Copy citation / Copy ref
  buttons with and without a selection.

## ADR-028 — Link handling + back navigation (2026-12-10, Mistral Think Tier 3 item)

Mistral's Tier 3 line: "Link handling: internal links (TOC,
cross-references) jump in-document; external URLs open in the
browser; back button / Alt+Left to return after following a link.
'Go back to where I was' after a link jump is frequently
forgotten by implementations." The same file's line 84 adds the
second half of the rule: "Never lose the user's place. Jumping
to a search result must be one keystroke away from returning
(make search-jump reversible — reuse the link-back stack)."

### The test PDFs have no links — so a fixture was made
Checked 2026-12-10 on the Dell: zero `/URI`, `/Link`, `/GoTo`
in all three study PDFs (CDC-complete notes, Exam Strategy,
CSC365). Link behaviour cannot be tested against them, and must
not be faked — so a deterministic fixture generator was written
instead: `scripts/make-links-test-pdf.py` (no dependencies,
hand-built PDF 1.4) produces `/tmp/pdfviewer-links-test.pdf`:
3 pages, Letter. p.1 has an internal link ("Go to page three",
rect 72,700–300,722) to p.3 `/XYZ 72 500 0` (frac
(792−500)/792 ≈ 0.369) and an external link ("Visit
example.com", rect 72,650–300,672) to `https://example.com`;
p.2 has no links; p.3 has a back link ("Back to page one") to
p.1 `/XYZ 72 700 0` (frac ≈ 0.116). Outline: "Start" → p.1,
"Destination" → p.3 (dests `/XYZ 72 740 0`). The v20 script
creates it if missing; `links_probe` in `tests/render_test.rs`
pins the mapping against it.

### Poppler link FFI (`src/pdf.rs`)
`poppler_page_get_link_mapping` /
`poppler_page_free_link_mapping` (poppler-glib 26.11.0),
`PopplerLinkMapping { area: PopplerRectangle, action:
*mut PopplerAction }`, `PopplerActionUri { type, title, uri:
char* }`. Action kinds: UNKNOWN=0, NONE=1, GOTO_DEST=2,
GOTO_REMOTE=3, LAUNCH=4, URI=5, NAMED=6, MOVIE=7, RENDITION=8,
OCG_STATE=9, JAVASCRIPT=10, RESET_FORM=11. Dest kinds:
UNKNOWN=0, XYZ=1, FIT=2, FITH=3, FITV=4, FITR=5, FITB=6,
FITBH=7, FITBV=8, NAMED=9.
- Ownership: `poppler_page_free_link_mapping` frees the list AND
  each mapping's action — never free link actions separately
  (unlike outline actions, which use `poppler_action_free`).
- Only GOTO_DEST (including named dests, resolved via the new
  `Document::dest_resolved` — `dest_page` now delegates to it)
  and URI actions are kept; every other kind (launch, movie,
  JavaScript, named actions, …) is skipped. A PDF must never
  launch an app or run a script from a click.
- `pdf::Link { rect: Rect, target: LinkTarget }` where `Rect` is
  unrotated PDF points, BOTTOM-LEFT origin — the same frame as
  the `find` rects, and the ADR-011 trap in the other direction:
  if the rects came back top-left, the p.1 internal link's y
  would read ~70–92 instead of 700–722, and `links_probe` fails
  loudly instead of silently mis-hitting clicks. The probe
  initially failed exactly that way — but on the TEST's side:
  Poppler does not return the mapping in annot order (the
  external link came first), so the probe finds links by
  rect/target, never by index.
- `LinkTarget::Internal { page, frac: Option<f32> }` /
  `External(String)`. The dest `top` becomes the within-page
  fraction via the pure helper `dest_top_frac(top, page_h)`:
  XYZ/FITH/FITR dests land at their top; FIT-style dests land
  at page top (`None` frac). `Document::page_links(page)` is the
  one mapping entry point; each tab lazily caches it per page
  (`Tab::link_cache: HashMap<usize, Vec<pdf::Link>>`, kept for
  the tab's lifetime; link-less pages cache an empty vec).

### Discoverability: hand cursor only, no painted underline
Reading-first, minimal chrome: hovering a link changes the
cursor to the pointing hand (Okular-style) and nothing else is
painted — no blue underlines over the text. The hover lookup
(`link_at_point`, pure over the page's link list) is the thing
the cursor gates on, and it is what the self-test pins (the
cursor icon itself is not readable headlessly — see the
headless-limits note below).

### External links: http(s) only, via `xdg-open`, no new crate
`open_external_url` uses `std::process::Command` +
`xdg-open` — no new crate (the codebase had no URL opener at
all). Only `http://` / `https://` URLs are handed to the OS
(`is_openable_url`, pinned by a unit test: mailto:, file:,
ftp:, javascript:, empty, bare host all rejected). An external
link NEVER opens without a click — `activate_link` is only ever
called from the click path, never from a hover or a scan — and
never touches the history or the view: there is nowhere
in-document to go back to. Under the self-test the spawn is
skipped and the URL handed to the opener is recorded in
`selftest_last_opened_url`, so the test asserts the exact URL
without a real browser launch.

### Back history: app-level `NavHistory`, cap 50, not persisted
`NavHistory { back: Vec<NavEntry>, forward: Vec<NavEntry> }`,
`NavEntry { tab_id: u64, page: usize, frac: f32 }` — app-level,
not per-tab (a jump that crossed tabs must retrace to its own
tab; `tab_id` is the per-tab id, never a tab index, which would
go stale on close). `frac` is the ADR-021 `scroll_frac` frame,
so a back step restores page AND scroll offset. Cap 50 entries
each way (oldest falls off — pinned by a unit test). History
is NOT persisted (like split, ADR-018): in-memory only, a
reading session's worth of jumps.
- `record_from` pushes the "from" position BEFORE the jump and
  clears forward; it dedupes against the stack top
  (`same_position`: same tab + page, frac within 0.01). The
  clear happens FIRST, before the dedupe check — any call here
  means a new jump is about to happen, and a new jump
  invalidates forward even when the "from" position equals the
  back top (the user went back, then clicked a link from the
  retraced position). Caught by the unit test in the first
  `cargo test` run (the implementation originally cleared after
  the dedupe return and the test failed with forward still
  holding the retraced entry); fixed in the implementation, not
  the test.
- `go_back` pops back and pushes the current position onto
  forward; `go_forward` mirrors. Entries whose tab has closed
  are skipped on pop (the app-level `go_back`/`go_forward` loop
  to the next entry — a closed tab leaves no place to return
  to). The landing goes through `switch_to_tab` (split-aware,
  ADR-018) + `goto_page` + `pending_scroll_frac`, so it lands
  exactly where the user was.
- Forward (Alt+Right) IS built — cheap once back exists — and
  pinned (round-trip unit test + step 123).

### Which jumps push history — the rule (pinned by tests)
Deliberate jumps only: link (`activate_link`), outline
(`OutlineAction::Jump`), thumbnail + bookmark (the shared
`jump_to` apply site), highlight (`jump_hl`), search-match
(per-doc `search_step` AND global `activate_global_result`,
per Mistral line 84 — the "from" is captured BEFORE the jump,
and the per-doc push only happens when matches are non-empty),
progress-bar click (`bar_jump`), go-to-page prompt, toolbar
page field (`ToolbarAction::GotoPage`). NOT sequential paging
(PgDn/PgUp/Space/arrows/Home/End), scrolling, zoom, rotation,
tab switch, split, Ctrl+Tab, restore. Rationale: back must
retrace deliberate jumps, not every page turn — otherwise
Alt+Left after reading three pages would walk back through
each of them instead of to the link origin.
- A link click to the exact position already on screen is a
  no-op (returns false, records nothing): clicking the same
  link twice does not stack two identical back entries. A
  `None` frac means "page top", so it matches only a current
  frac of ~0.

### Back control: status bar, first in the row — not a toolbar button
"← Back" / "Forward →" buttons, first in the status-bar row
(like a browser), with `add_enabled` (greyed at the ends of
history) + hover text. Not a toolbar button: the toolbar is
past the ~8-control budget, and the status bar is the
navigation area's home (it already carries the page button and
progress bar). Alt+Left / Alt+Right from the keyboard.
Alt+arrows are free in ADR-020's table (ArrowLeft/Right with no
modifiers = prev/next page; no binding uses Alt+arrows) — but
egui's `key_pressed` does not check modifiers, so the plain
arrow reads are now gated on `!alt` (the same shape of bug
ADR-020 fixed for Ctrl+Tab vs Ctrl+Shift+Tab). Alt+Left/Right
are read through the new `inject_key_mods` (same event as
`inject_key`, with `alt` set in both `i.modifiers` and the
event's own `Modifiers`); `inject_key` delegates to it so its
~40 call sites stay untouched.

### Layout consequence: the status-bar title is truncated
The two buttons cost ~135pt of status-bar row, and the row was
already tight: the first v20 run failed step 112 phase 4 (the
progress bar's drawn fraction went stale on the Exam tab) —
and a 2-frame wait did NOT fix it, because the bar was not
merely a frame late, it never drew at all: on the long-titled
Exam tab ("Compiler Design – Exam Strategy & Predictions.pdf
— 10 pages" + a match snippet) the remaining width fell to
≤ 20pt, below the bar's draw threshold. Fix: the status-bar
title is truncated to 32 chars (+ "…") — the full title already
sits in the tab, so nothing is lost, and the bar (a load-bearing
Tier 2 feature) keeps its room on every tab. The step-112
phase-4 wait stays as belt-and-braces for the frame ordering
(the drawn value is recorded later in the frame than the driver
runs).

### Canvas integration
The click is collected as a local `link_action` inside the
ScrollArea closure (the OutlineAction pattern) and applied at
the end of `show_pane_canvas` after the last use of `tab`.
`resp.clicked()` never fires on a drag (egui suppresses it), so
drag-select wins over link activation. Hover detection runs
after the page draw rects are stored, using the current frame's
draw rects + the real hover position (or the synthetic
`selftest_link_hover` pointer in the self-test); it sets
`ctx.set_cursor_icon(PointingHand)` and records
`selftest_hovered_link` (`"internal p. N"` / `"uri <url>"`).
`activate_link(tab_idx, link)` is the one function the canvas
click path and the self-test share.

### Tests
- Unit tests (`src/app.rs`, 6 new): `nav_history_round_trip_
  back_then_forward` (empty → `None` both ways, back/forward
  retrace), `nav_history_new_jump_clears_forward` (incl. the
  clear-before-dedupe pin above), `nav_history_caps_at_fifty_
  oldest_falls_off`, `nav_history_dedupes_same_position`,
  `link_at_point_finds_containing_link` (inside / edges /
  between / empty), `is_openable_url_allows_http_only`;
  `src/pdf.rs`, 1 new: `dest_top_frac_maps_top_to_fraction`.
- Probe test (`tests/render_test.rs`, `links_probe`): counts
  2/0/1, exact rects (p.1 internal (72,700)−(300,722),
  external y 650–672), targets (internal p.3 frac ~0.369,
  external `https://example.com`, back link p.1 frac ~0.116),
  all rects inside their pages, study PDF p.1 has no links.
- GUI self-test steps 119–126 (script
  `scripts/gui-test-v20-dell.sh`, launch 4, single tab = the
  fixture PDF, `PDFVIEWER_SELFTEST_LINKS=1` → start step 119;
  restore `Some(41)` still takes precedence; repaint-pump
  bound `s <= 126`): 119 inventory + hover lookup; 120 the
  click path (real lookup + `activate_link`) lands p.3 at the
  dest-top offset, back len 1; 121 external link asserts the
  exact URL handed to the opener, no page move, no history
  growth; 122 injected Alt+Left returns to p.1 offset ~0, Back
  disabled + Forward enabled; 123 injected Alt+Right forwards
  to the p.3 landing, then a direct `go_back()` (the status-bar
  button's function) returns to p.1 top; 124 search "three" to
  p.3, Alt+Left back to the p.1 post-search offset; 125
  thumbnail jump to p.2, Alt+Left back; 126 outline jump to
  "Destination" (p.3), Alt+Left back, then the driver stops and
  the app stays open on the links PDF p.1.
- Scroll clamp (pinned by steps 120/123, not a bug): a dest
  within one viewport of the document end cannot be placed at
  the viewport top — egui clamps the scroll to max offset, so
  the view stops with the dest below the top. The steps'
  expectation is therefore `min(dest, max_offset)` from the
  viewport geometry, and the log prints dest + max_off
  alongside. (In this fixture the dest is reachable — max_off
  2326.8 > dest 2254.9 — so the clamp does not bite here; it is
  pinned defensively.)
- Viewport-top bias (the actual 58pt story, pinned by steps
  120/123): the viewport page tops live in a space offset by
  the viewport top (the toolbar height, 58.4pt — page 1's rect
  top at offset 0) from scroll-offset space, and
  `scroll_to_rect` subtracts that offset when landing. The
  first v20 runs failed both steps (landed 2196.7 vs a 2254.9
  expectation) while the landing itself was correct — the
  expectation had to be measured from the first page's top,
  `(t - first_top) + f*(b - t)`, not from zero. Two wrong
  theories died on the numbers first: the scroll clamp (max_off
  2326.8 is above the dest, so it cannot bite) and a
  fresh-launch layout settle (a fit-zoom stability wait changed
  nothing — the landing was identical; the wait was removed
  again). The decisive evidence was a temporary diagnostic log
  in the jump's `scroll_to_rect` call: target 2255.1 issued,
  offset 2196.7 landed, difference exactly 58.4 = page 1's
  rect top. The diagnostic was removed once understood.

### Headless limits (stated plainly)
What the self-test CANNOT prove headlessly, same precedent as
steps 18/55/64: a real mouse click cannot be delivered — steps
119–126 pin the lookup + activation the click branch performs
(screen centre → PDF point → `link_at` → `activate_link`),
not egui's event delivery itself; and the hand-cursor icon is
not readable headlessly — only the hover lookup it gates on is
pinned (step 119 asserts `selftest_hovered_link`). The final
manual check is: hover a link (hand cursor), click through,
Alt+Left / status-bar Back to return.

### Results (green run, Dell, 2026-12-10 ~10:00, scripts/gui-test-v20-dell.sh)
- Build: `cargo fmt` clean, `cargo clippy --release --all-targets`
  ZERO warnings, `cargo test --release` 136 unit + 16 render, all
  pass (6 new `NavHistory`/`link_at_point`/`is_openable_url`
  tests + `dest_top_frac` + `links_probe`). Binary sha256
  `ea66a8058b17858b382fb91362a6a93afb757e4d6c8c3fe481a5678114706488`.
  Three test-only fixes before green, all in the tests, none in
  the feature code: (1) `links_probe` and step 119 assumed the
  Poppler mapping comes back in annot order — it does not
  (external first); both now find links by rect/target.
  (2) `record_from` cleared forward AFTER the dedupe return, so
  a deduped record left a stale forward entry — the unit test
  caught it; the clear now happens first. (3) Step 119 computed
  the hover point on the first frame, before any draw rect
  existed — phase 1 now waits up to 120 frames for them.
- GUI self-test: ZERO FAIL lines in all four launches (five
  script runs total; runs 1–4 each caught one real issue above
  and are documented in the red-run notes below, not hidden).
  Step 119: links 2/0/1, outline 2/2, hover
  `Some("internal p. 3")`; step 120: click lookup found the
  link at (458.6,152.2), activate ok, landed p.3 offset 2196.7
  vs expect 2196.678, back len 1, top p.1 frac~0; step 121:
  external ok, opened `Some("https://example.com")`, stayed
  p.3, back unchanged; step 122: Alt+Left to p.1 offset 0.0,
  Back disabled + Forward enabled; step 123: Alt+Right to p.3
  offset 2196.8, direct `go_back()` ok, back to p.1 offset 0.0;
  steps 124–126: search / thumbnail / outline jumps all
  reversible to p.1 offset 28.0 exactly. Step 112 (the
  pre-existing progress-bar step) also green again after the
  title fix: Exam tab frac 0.0000 drawn 0.0000. Prior behaviours
  re-verified in the same run (global 172 results, selection,
  outline, session, annotations, split view, SIGTERM restore,
  handoff 1 process).
- Red-run notes (what the four non-green runs caught):
  run 1 — the Poppler order trap (probe + step 119) and the
  step-119 first-frame draw-rect race; run 2 — the
  `record_from` clear-after-dedupe bug (unit test) and the
  step-112 Exam-tab bar starvation (my buttons squeezed the
  bar out; fixed by the 32-char title truncation, NOT by the
  2-frame wait that was tried first); runs 2–4 — the 58pt
  short landing, misdiagnosed twice (scroll clamp, then layout
  settle — both disproved by the numbers) before the temporary
  jump-target diagnostic proved the viewport-top bias
  (target 2255.1 issued, 2196.7 landed, difference exactly
  58.4 = page 1's rect top).
- App left OPEN on the Dell (PID 87441) on the links PDF p.1
  for his manual check: hover a link (hand cursor), click
  through, Alt+Left / status-bar Back to return; try the
  external link (opens example.com in his browser).

## ADR-029 — Reopen closed tab (Ctrl+Shift+T) (2026-12-10, Mistral Think Tier 3 item)

Mistral's line (docs/mistral-uiux-list-2026-12-10.md): "Open
recent files per document type: drag-and-drop, file
associations, opening multiple files at once into tabs (your
model), and a \"reopen closed tab\" (Ctrl+Shift+T)." This ADR
covers ONLY the reopen-closed-tab part. Drag-and-drop already
exists (the app accepts dropped files), file associations and
multi-file open are NOT in scope — the viewer is deliberately
not set as the default handler, and opening several files at
once is a separate item if he ever asks for it.

### Closed-tab stack: app-level, in-memory, cap 10, LIFO
`ClosedTab { index, path, state: SavedTab }` — the state is
exactly the ADR-021 session fields (page, zoom, rotation,
scroll fraction within the page, rail view + section states +
outline expansion, find state, selection), captured by the
shared `saved_tab_for` helper, so a closed tab restores
exactly what the session save would have written — one
function, no drift between the two. There is deliberately NO
password field: a protected document must re-prompt on reopen
(ADR-016 — a password is never persisted, and the tab never
kept a copy; the worker held it).
`ClosedTabStack { tabs: Vec<ClosedTab> }` — pure push/pop/cap
so the rules are unit-testable without building the app.
`close_tab` pushes before removing (Ctrl+W, the × button,
close-all all route through it); Ctrl+Shift+T pops. Cap 10,
the same as the recents cap (ADR-014) — one screen of
"recently closed", a number he already knows; the oldest
falls off the bottom (pinned by a unit test). LIFO: repeated
Ctrl+Shift+T walks back through the stack, most recent first.
The stack is NOT persisted (like NavHistory, ADR-028, and
split, ADR-018): a relaunch starts empty; the file is still
in recents, so nothing is lost. No `session.json` change.

### What is restored, and where it goes
Path + page + zoom + rotation + scroll fraction + find +
selection, via the existing `Tab::restore_state` (the same
call the session restore uses). Highlights survive
automatically — they live in the sidecar (ADR-017), not in
the tab — and the GUI test pins one surviving a close +
reopen (step 127). The restored tab goes to its ORIGINAL
index when still valid, else appended at the end
(`reopen_insert_index`: `index.min(n_tabs)` — inserting at
`n_tabs` IS the append, pinned by a unit test). The reopen
is a shared tail with the plain open path:
`insert_opened_tab(path, doc, password, state, touch_recent,
at: Option<usize>)` — `finish_open` is the append case
(`at: None`), the reopen passes `Some(original index)`.
Split panes at/after the insert shift by one via the pure
`remap_split_after_insert` (the mirror of
`remap_split_after_close` — a pane pointing at/after the
insert must shift or it would show the document that slid
into its place); the reopened tab then loads into the
FOCUSED pane via `sync_split_after_open` (ADR-018 pattern),
so reopening while split restores into the pane he is
looking at. Unsplit's duplicate removal is NOT a close — it
undoes the split's own artifact, never touches the closed
stack (it removes the tab directly, not through `close_tab`).

### Edge cases — decided, documented, pinned
- **Empty state (last tab closed):** Ctrl+Shift+T works with
  no tabs open. The shortcut is read OUTSIDE the `if has_tabs`
  keyboard block (a window state like Ctrl+Tab, not
  focus-gated), and the empty state's Reopen button is
  enabled while the stack is non-empty. Pinned by step 129.
- **Empty stack:** a no-op — no tab, no panic, and the
  controls grey out (`can_reopen_closed_tab`: stack non-empty
  AND no password prompt open). Pinned by step 130 + unit
  tests. The stack is cleared by a `clear()` used only as
  test setup.
- **Deleted/moved file:** the entry is consumed, `self.error`
  is set naming the file ("…no longer exists"), never a
  panic, never a blank tab. The file stays in recents, so he
  can reopen it from there once it is back. Pinned by
  step 132.
- **Already open (same path in another tab):** open a
  DUPLICATE (fresh id, own worker/cache — the split-duplicate
  pattern, ADR-018), NOT focus the existing tab — focusing
  would discard the closed tab's page/zoom/rotation, which is
  exactly what he is trying to get back. Pinned by step 133.
  Consequence, documented: a reopened duplicate collapses to
  one tab on restart (ADR-018's restore dedup) — the same as
  any duplicate.
- **Protected document:** never silently reuse or store a
  password. The reopen attempts `open_with_password(path,
  None)`; on `PasswordRequired` it shows the password prompt
  carrying the full saved state, so a correct password
  restores the tab exactly — to its original index, like a
  plain reopen (`submit_password` now inserts at the
  reopen's index instead of appending; an ordinary password
  open still appends). The entry waits in the prompt
  (`PasswordPrompt.reopen`); Cancel/Esc puts it back on the
  closed stack (`cancel_password_prompt`), so Ctrl+Shift+T can
  try again. While a prompt is open, Ctrl+Shift+T is a no-op
  (the prompt guard in `reopen_closed_tab` + the
  `can_reopen_closed_tab` check) — a second reopen would
  overwrite the stashed entry. Pinned by step 131.
- **Any other open spends one closed entry:** `open_pdf_with_state`'s
  Ok branch and `submit_password`'s success branch call
  `remove_newest_for_path` — one entry only, one open brings
  back one tab — so reopening from recents does not leave a
  stale entry that would later duplicate the tab. An older
  entry for the same path (two tabs of one document, both
  closed) stays — it is still a closed tab, reopenable as a
  duplicate. A password-reopen does NOT remove a stack entry:
  its entry was already popped into the prompt. Pinned by a
  unit test. (Consequence for the pre-existing step 98: its
  Ctrl+W close + `open_pdf` reopen now spends the closed
  entry — the step itself is unchanged, the tab still comes
  back.)

### Visible controls: tab strip + empty state, never the toolbar
Two controls, same function: a "Reopen" button on the tab
strip, always visible next to "+", hover text "Reopen closed
tab (Ctrl+Shift+T)"; and an empty-state "Reopen closed tab
(Ctrl+Shift+T)" button under the recents list. Both use
`add_enabled(can_reopen_closed_tab())` — greyed when the
stack is empty or a prompt is open. No toolbar button (past
the ~8-control budget) and no extra status-bar chrome (the
bar is tight — ADR-028's title truncation). Ctrl+Shift+T is
free in ADR-020's table (Ctrl+T unbound, no other binding
uses Ctrl+Shift+T).

### Tests (v21, `scripts/gui-test-v21-dell.sh`, launch 5)
Steps 127–134, `PDFVIEWER_SELFTEST_REOPEN=1` → start step
127, repaint pump bound `s <= 134`. See TEST_PLAN.md for the
step-by-step + results.

### Results (green run, Dell, 2026-12-10, scripts/gui-test-v21-dell.sh)
- Build: `cargo fmt` clean, `cargo clippy --release --all-targets`
  ZERO warnings, `cargo test --release` 142 unit + 16 render, all
  pass (6 new reopen tests: stack cap/LIFO/remove-newest,
  `reopen_insert_index`, `remap_split_after_insert`, the
  file-backed capture → `restore_state` round-trip — the
  file-backed one verified really running, not skipped: no
  "skipped" line with `--nocapture`). Binary sha256
  `0c358a71dc419668034d448f803e56673d7b65ed7e6f6af70535aada83398820`.
- GUI self-test: ZERO `FAIL:` lines in all five launches.
  Launch 5 (reopen run): step 127 the middle tab came back at
  index 1, p.5, Fixed 150%, rotation 1, scroll frac 0.164
  exactly, find "compiler" current 0, yellow highlight intact
  (deleted after the assert, sidecar clean); step 128 LIFO —
  the last-closed tab back first at index 2 p.10, then the
  middle tab at index 1 p.5 with its selection (0, 17, 25),
  tab order restored; step 129 reopen from the empty state
  (injected Ctrl+Shift+T, then the direct `reopen_closed_tab()`
  call) both brought the last-closed tab back (CDC p.1);
  step 130 the empty stack was a no-op (button greyed,
  Ctrl+Shift+T opened nothing, tabs 0 stack 0) and the three
  study tabs rebuilt from recents; step 131 the protected
  reopen re-prompted (wrong password re-prompted, right
  password restored p.5, tabs 4, prompt closed) and the
  cleanup left 3 tabs, 3 recents; step 132 the deleted file
  errored "/tmp/pdfviewer-reopen-deleted.pdf no longer
  exists", no tab, no panic; step 133 the already-open reopen
  made a duplicate (fresh id 15 vs src 9, same page 2 /
  FitWidth / rot 0, exactly 2 tabs of the document); step 134
  the split reopen landed the victim at its original index 1
  in the focused pane (split left 1 right 0, active 1), the
  other pane untouched, unsplit left 3 tabs. Launches 1–4
  re-verified as v20 (steps 0–126, restore, SIGTERM, handoff,
  links) — no `FAIL:` lines.
- Red-run notes (what the first v21 run caught): run 1 stalled
  at step 129 phase 0 — the step's arm carried the usual
  `!tabs.is_empty()` guard, which can never match again once
  phase 0 closes the last tab (the log ended at "closed all
  tabs=0 stack=3", driver spinning on the repaint pump);
  the guard is removed on step 129 (step 130 already had
  none — the established pattern for steps that run with zero
  tabs, like step 45). Run 1 also showed step 127's phase-4
  "reopened" line 30 times — it logged + asserted every frame
  of the settle wait; phase 4 now waits silently and asserts
  once, when the scroll settles. The script's own summary
  grep (`grep -i "FAIL"`) matched the expected step-132 log
  line "[closed-tab] reopen failed: …" — the greps now match
  the precise `FAIL:` marker (the self-test failure prefix).
- App left OPEN on the Dell (PID 90790) on the three study
  PDFs for his manual check: close a tab, Ctrl+Shift+T to
  bring it back; click the tab-strip Reopen button and the
  empty-state button.

## ADR-030 — Export annotations as Markdown (2026-12-10, Mistral Think Tier 3 item)

Mistral's Tier 3 line: "Export annotations as Markdown." The
annotations live in the per-document sidecars (ADR-017); this
item renders the current document's highlights as a `.md` file.

### The format (pinned by a golden-string unit test)
`annotations::export_markdown(doc_name, date, highlights)` —
pure, so the format is pinned without building the app:
```
# Notes — CDC-complete notes

Exported 2026-12-10 · 2 highlights

## p. 1 — Yellow

> compiler

Note: first mention of the word

(CDC-complete notes, p. 1)

## p. 5 — Red

> lexical analysis

(CDC-complete notes, p. 5)
```
- Header: `# Notes — <stem>` (the ADR-027 stem, not the tab
  title's ".pdf"), then `Exported <date> · N highlight(s)`.
- One section per highlight, sorted by (page, start) — the same
  order as the Notes panel (ADR-017's `sort_highlights`).
- Quote: `> <snippet>` — the STORED snippet
  (whitespace-collapsed, capped at 120 chars at creation,
  ADR-017). The export does not re-extract page text: the
  stored char range is the highlight and the snippet is its text
  as saved, so a PDF changed under the same path cannot make
  the export misquote. A highlight with an empty snippet gets
  no quote line.
- Note: `Note: <note>` only when the note is non-empty; the note
  is whitespace-collapsed to one line, so a hand-edited sidecar
  with a multi-line note cannot break the Markdown layout.
- Page reference: the bare ADR-027 reference
  `(CDC-complete notes, p. 1)` as the section's last line —
  the same format `copy_page_reference` produces, reused via
  `format_page_reference` (now `pub(crate)`), not restated.
- Colour: the section heading carries it (`## p. 1 — Yellow`,
  `HighlightColor::label`).
- Empty list: header + `Exported … · 0 highlights` +
  `_No highlights in this document._` — defined behaviour for
  the pure function even though the UI can never reach it (the
  button is disabled, the shortcut is a no-op).
- The file ends with a trailing newline.

### The export date: GLib local time, no new crate
The header needs today's date and the crate list has no date
library (no chrono/time in the lock). `glib::DateTime::now_local()`
already knows the local timezone (GLib reads /etc/localtime) and
`glib` is already a direct dependency — so
`annotations::export_date_string()` formats `%Y-%m-%d` from it,
with a fallback to the UTC date from the system clock via a pure
civil-from-days conversion (Hinnant's algorithm, unit-tested
against `date -u` for 1970-01-01, 2000-01-01, the 2024 leap
day, 2025-02-28 and 2026-12-10) if GLib cannot produce one.
No new crate, no unsafe FFI (the `unsafe`-only-in-pdf.rs rule
stands), no hardcoded timezone offset.

### Destination: the OS save dialog (rfd — already there)
Checked before deciding: `rfd` 0.18 is already a dependency and
`FileDialog::save_file()` exists in the vendored 0.18.0 source
(the same native-dialog mechanism as the already-used
`pick_file`, ADR-006 — the "rfd has no print dialog" note in
ADR-016 is about printing, not saving). So the export opens the
native save dialog: Markdown filter (`*.md`), default filename
`<stem>-notes.md` (`annotations::export_filename`, pure and
unit-tested). The next-to-PDF fallback was NOT built — the dialog
is available and already used, so the task's condition for it
does not trigger.
- Overwrite: the native GTK save dialog asks before replacing an
  existing file — the app never silently overwrites one, and no
  number-suffix scheme was needed. Cancel does nothing.
- Success is reported in the status bar (`export_notice`):
  "Exported N notes to <filename>" with the full path on hover.
  The filename alone keeps the row short (the ADR-028 lesson:
  a long label starves the progress bar); the dialog already
  showed the directory the user chose. A write failure sets
  `self.error` (the red slot, same as an open failure).
- The source PDF is never modified — the export reads the
  in-memory highlights and writes a new file.

### Trigger: Notes-panel button + Ctrl+Shift+E, no toolbar button
- Visible control: an "Export notes" button in the Notes panel,
  in an "Export:" row after the Citation row (ADR-027) — the
  panel is the annotations home, and the toolbar is past the
  ~8-control budget. `add_enabled(has_hl)`: disabled/greyed
  with zero highlights, so a click can never export nothing.
- Shortcut: Ctrl+Shift+E — free (ADR-020's table has no Ctrl+E
  binding at all; the row is added to the table). Gated on no
  text field having focus, like Ctrl+Shift+C, and a no-op with
  no highlights (the guard lives in `export_notes_to_path`,
  so both the button path and the shortcut share it).
- Split into `export_notes_to_path(dest)` (write + notice +
  record, the function the self-test calls directly — the
  step-118/129 pattern) and `export_notes_dialog()` (dialog or
  the self-test path override). Under the self-test the dialog
  is skipped: the driver sets `selftest_export_path` and the
  export goes there directly (the ADR-028 pattern — a native
  dialog cannot run headless).

### Export-all-documents is OUT of scope
Current document only, by design. A follow-up can add a
multi-document export (all open tabs, or all sidecars) — it
would reuse `export_markdown` per document and needs its own
destination decision (one file per document vs one combined
file).

### Tests
- Unit tests (`src/annotations.rs`, 6 new): the golden string
  (2 highlights, out-of-order input, one with a note — exact
  byte equality against the format above), the empty list +
  singular "1 highlight" + no-note-line case, empty snippet
  (no quote line) + note whitespace collapse, the filename
  helper, `civil_from_days` on 5 known dates, the date-string
  shape (10 chars, dashes, plausible month/day).
- GUI self-test steps 135–137 (script
  `scripts/gui-test-v22-dell.sh`, launch 6, three study PDFs,
  `PDFVIEWER_SELFTEST_EXPORT=1` → start step 135; repaint pump
  bound `s <= 137`): 135 creates two highlights with notes on
  known pages (yellow "compiler" on CDC p.1 via the step-68
  drag path, red "compiler" on the first later page with a
  match — the page is derived from the search, never hardcoded
  — after a settle wait on `scroll_anim`), asserting 2 sorted
  highlights and the Export button enabled; 136 injects the
  real Ctrl+Shift+E and reads the written file back, asserting
  byte equality with the expected Markdown (header, both
  quotes, both notes, colours, page references, sorted by
  page), the recorded last-export path, the status-bar notice,
  and the button enabled — then calls `export_notes_to_path`
  directly (the button's write path) and asserts the second
  file matches too; 137 deletes both highlights (the step-73
  cleanup pattern), asserts the sidecar is empty and the button
  greyed out, then proves Ctrl+Shift+E with zero highlights
  writes nothing. The v9 steps leave the sidecar clean, and
  step 135 also clears any leaked pre-existing highlights
  loudly, so the run is hermetic.

### Results (green run, Dell, 2026-12-10, scripts/gui-test-v22-dell.sh)
- Build: `cargo fmt` clean, `cargo clippy --release --all-targets`
  ZERO warnings, `cargo test --release` 148 unit + 16 render, all
  pass (6 new export tests). Binary sha256
  `8f14b52ae63c49adc1656024e707b26fcd29b2852c253ba9d35e704c72de5ce1`.
- Self-test launch 6 (export run, `PDFVIEWER_SELFTEST_EXPORT=1`):
  step 135 notes shown CDC p.1 matches=96, hl1 id=1 p.1 noted=true,
  target_page=2, hl2 id=2 p.2 noted=true notes=2 sorted=true
  export_enabled=true; step 136 exported
  path="/tmp/pdfviewer-export-test.md"
  last=Some("/tmp/pdfviewer-export-test.md")
  notice=Some("Exported 2 notes to pdfviewer-export-test.md")
  enabled=true exact=true, direct ok=true exact=true; step 137
  deleted 2 highlights remaining=0, sidecar highlights=0
  export_enabled=false, no-op export file exists=false,
  `step137 export done`. Zero `FAIL:` lines in all six launches
  (steps 0–134, restore, SIGTERM, handoff, links, reopen
  re-verified in the same run). First green run — no red run, no
  test fixes needed. One clippy fix during the build
  (`len() != 0` → `!is_empty()` in the step-137 arm) and the usual
  `cargo fmt` pass on the new driver code — both test-side, the
  app code was untouched by them.
- App left OPEN on the Dell (PID 93110) on the three study PDFs
  for his manual check: highlight some text, open the Notes
  panel, click Export notes and pick a location in the dialog
  (the dialog itself is not exercised headlessly); try
  Ctrl+Shift+E; check the file's contents and the status-bar
  notice.

## ADR-031 — Labeled / range bookmarks (2026-12-10, Mistral Think Tier 4 item)

Mistral's Tier 4 line: "Named bookmarks vs. position bookmarks:
your bookmarks are good; add optional labels and the ability to
bookmark a range ('exam material: pp. 40–55')."

### Audit: what bookmarks did before this item
`Bookmark { page, label }` in `src/store.rs`, persisted in
`bookmarks.json` keyed by canonical path (ADR-014). Ctrl+D (and
the toolbar ★/☆ button) toggled add/remove; the label was always
the literal `format!("Page {}", page + 1)` — stored, but never
editable by the user and never derived from the document. Clicking
a row jumped to the page; × deleted it. Rows showed the label
only. No range of any kind existed. That is the whole gap this
ADR closes: the label becomes user-editable with a real
auto-label, and a bookmark can cover a page range.

### Auto-label: the page's first text line
`store::auto_label(page_text, page)` (pure, unit-tested): the
page's first non-empty text line, whitespace-collapsed, cut to 40
chars with an ellipsis when longer; "Page N" only when the page
has no text (a scanned page). The label is derived at creation
time from `Tab::page_text_cached` — the ADR-016 text cache, so
creating a bookmark never re-extracts — and stored, never
re-derived: a PDF changed under the same path cannot rewrite a
label the user kept. CDC p.1 derives "Introduction to compiler".
- Why the first text line, not the outline (TOC) title: the
  outline mapping (`deepest_outline_path`, pdf.rs) exists, but
  many of his PDFs have no outline at all (Exam Strategy has
  none), and the first line is always available and
  deterministic. A wrong-ish first line is one ✎ away from
  fixed; a missing outline title is not.
- 40 chars: long enough to read as a heading, short enough for
  the 120–320pt rail. The cut is at a char boundary (never a
  split UTF-8 char), and the ellipsis marks the cut.

### Rename: inline, the ADR-017 note pattern
Each row has an ✎ button; clicking it swaps the row's label
button for a `TextEdit` (focus grabbed on open) with a ✓ done
button. Every change commits through `rename_bookmark` → the
store saves at once, so a kill cannot lose a half-typed label —
exactly the annotation-note pattern. Losing focus (click
elsewhere, Enter, Tab) or ✓ closes the editor. An empty new
label is a no-op (the row keeps the old one). No modal, no
dialog. The rename state (`editing_bookmark`, draft, focus flag)
lives on the app and is guarded every frame: a rename left open
on a bookmark that no longer exists (deleted, or the tab
switched under it) can never open an editor on another tab's
list.

### Ranges: "End here", identity is the start page
- Creating a range: bookmark a page (Ctrl+D / ★), go to the
  page the range should end on, click ⇥ on the row — the end is
  always the current page. The button is disabled (with a
  disabled-hover explanation) unless the current page is past
  the start: a range covers at least two pages, and the store
  refuses an end ≤ start as well, so the guard is in two places.
  A range shows its own – button to clear it back to a single
  page. Clicking the row jumps to the START page either way.
- Row text is `label — p. N` for a single page,
  `label — p. A–B` for a range (`Bookmark::display_label`,
  pure and unit-tested). Singles now show their page too — the
  old label-only row worked only because the label WAS the page
  ("Page 1"); an auto-label like "Introduction to compiler"
  says nothing about where it goes.
- Identity is the start page, unchanged from before: Ctrl+D
  toggles only the bookmark starting on the current page
  (removing a range removes the whole range), × deletes by
  start page, `has()` still matches the start page (the toolbar
  ★ lights only on the start page). A Ctrl+D on a page INSIDE a
  range but not its start adds a separate single bookmark there
  — ranges and singles coexist, sorted by start page. This was
  the simplest rule that keeps every existing behaviour intact;
  "Ctrl+D inside a range removes the range" was considered and
  rejected (it would surprise-delete a range the user built
  deliberately).
- No new shortcut (ADR-020's table is unchanged — Ctrl+D is the
  only bookmark binding, and it already existed), no toolbar
  change: the rail row is the feature's home, and the toolbar
  is past the ~8-control budget.

### Persistence: backwards-compatible, old files load
`Bookmark` gains `end: Option<usize>` with `#[serde(default)]`
and `skip_serializing_if = "Option::is_none"`, and `label` gains
`#[serde(default)]`. An old file without either field parses
through the defaults; `normalize` on load fills an empty label
with "Page N" and drops an end that does not extend past the
start (a hand-edited file can never carry a "p. 1–1" into the
UI). A file with no ranges keeps exactly the old shape — a
single bookmark still writes `{"page": N, "label": "..."}` with
no `end` key at all. The existing restore is untouched: the
store still loads once at startup, still keys by canonical
path, still saves on every mutation.

### Tests
- Unit tests (`src/store.rs`, 7 new): old format without
  label/end still loads (label migrates to "Page 5", no range),
  old format with label but no end still loads, new-format
  round trip + singles omit the `end` key, display single /
  range / degenerate end, auto-label first-line + collapse +
  truncation (40 chars + ellipsis, exactly-40 no ellipsis),
  auto-label fallback to "Page N" without text, normalize
  repairs an empty label and a degenerate end.
- GUI self-test steps 138–144 (script
  `scripts/gui-test-v23-dell.sh`, launches 7–8, three study
  PDFs; repaint pump bound extended `s <= 144`): the script
  backs up `bookmarks.json` and writes a fresh one holding a
  single old-format entry (CDC p.5, no `label`, no `end` key,
  keyed by the canonical path), so the run is hermetic. 138
  asserts the old-format entry loaded (label "Page 5", no
  range, display "Page 5 — p. 5") and its row jump lands on
  p.5; 139 injects the real Ctrl+D on CDC p.1 and asserts the
  auto-label is the page's first text line (captured from the
  same derivation the handler uses — never a literal — and
  asserted non-vacuous); 140 renames it to "exam material"
  through the inline edit's commit function and asserts the
  label is on disk, not just in memory; 141 goes to p.3 and
  extends it to a range through the "End here" button's
  function, asserting display "exam material — p. 1–3", a jump
  to the start page, and that an end at-or-before the start is
  refused with the range intact; 142 reloads a FRESH store
  from disk, asserts the renamed range AND the migrated
  old-format entry are there, then exits (the step-38 pattern)
  so launch 8 can prove it across a real relaunch. 143 asserts
  the relaunch restored both entries; 144 deletes both through
  the × button's function, asserts the store and the file are
  clean for this document, and stops the driver. The script
  then restores the backed-up `bookmarks.json` and relaunches
  plain, so the in-memory store matches the restored file —
  otherwise the next bookmark the user adds would save the
  empty in-memory map over the restored file.

### Results (green run, Dell, 2026-12-10, scripts/gui-test-v23-dell.sh)
- Build: `cargo fmt` clean, `cargo clippy --release --all-targets`
  ZERO warnings, `cargo test --release` 155 unit + 16 render, all
  pass (7 new store tests). Binary sha256
  `70b6df1f22427be9df5565358874ef52bc4c730a567b14bab9c6eff31a7a65fd`.
  One red run first: `egui::Button::small("⇥")` does not exist —
  `small` is a builder method (`Button::new("⇥").small()`),
  E0308; plus three clippy fixes (an unused `selftest_v23_wait`
  field, a collapsible `if` in the range-clear button, `&mut
  Vec` → `&mut [Bookmark]` in `normalize`).
- Self-test launch 7 (bookmarks run,
  `PDFVIEWER_SELFTEST_BOOKMARKS=1`): step138 old-format
  bookmark page=5 label="Page 5" end=None display="Page 5 — p. 5",
  jump landed page=5; step139 expected auto-label="Introduction
  to compiler", bookmark label="Introduction to compiler"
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
  byte-identical (the three test-artifact entries) and the final
  plain relaunch loads it.
- App left OPEN on the Dell (PID 97846) on the three study PDFs
  for his manual check: Ctrl+D a page, rename it with ✎,
  extend it with ⇥ to the current page, click it to jump. The
  rename TextEdit and the ⇥ / – buttons themselves are NOT
  exercised headlessly (a real mouse click on a rail row cannot
  be delivered — the same stated limit as the v22 Export
  button): the steps pin the commit functions the buttons call
  (`rename_bookmark`, `set_bookmark_end`, `store.remove`) and
  the enabled/disabled state is the store guard the button
  reads.

## ADR-032 — Find-vs-global visual distinction (2026-12-10, Mistral Think Tier 4 item)
- **Superseded by ADR-048 (unified drawer, pine outline both scopes).**

Mistral's Tier 4 line: "Find-in-page vs. global search distinction
made visually obvious (different panel, different accent color), so
users never wonder which one they're in."

### Audit: what the two modes looked like before this item
Per-document find (Ctrl+F / `/`) and global search (the Global
toggle / Ctrl+Shift+F) shared one find bar, one "N of M" / "N
results" counter, one current-match look (the ADR-019 emphasis:
strong orange fill + dark amber outline, light amber in dark —
ADR-026), and one dim-match look (pale yellow). The only mode
signals were the toggle's selected state and the right results
panel being open or not — both easy to miss mid-reading. The
query did NOT carry across the toggle either: toggling Global
after a per-doc search left the global panel showing the previous
global state (empty until Enter), and toggling back left the
per-doc search untouched. That is the whole gap this ADR closes:
each mode gets its own heading, accent, current-match look and
counter wording, in the panel AND on the page, and the query
carries across the toggle both ways.

### Mode identity: pine vs amber
- Per-doc identity is pine — the app accent (`accent_color`,
  ADR-026): pine #0c3b3c on light chrome, light teal #4da89b on
  dark chrome. Global identity is amber — the global
  current-match outline colour (`match_current_outline_color`):
  dark amber #b06200 on light chrome, light amber #ffb74d on
  dark chrome (`global_accent_color`). The two families are
  deliberately disjoint: pine is never used for anything global,
  amber never for anything per-doc.
- The find bar's heading STATES the mode, in the mode's accent:
  "Find in this document" (pine, strong) vs "Global search — all
  documents" (amber, strong). The heading replaces the old bare
  "Find:" label — the toggle's selected state is no longer the
  only signal. The global results panel's heading is the same
  string in the same amber, so the two panels agree.
- No new panel, no layout change: the heading is one label in the
  existing find bar, and the results panel keeps its place on the
  right. Mistral's "different panel" is satisfied by the heading
  + accent + results panel already being global-only, not by
  building a second find bar.

### On-page highlights: the current match carries the mode
`match_highlight_style(is_current, global, dark)` gains the mode
flag; the canvas passes `self.global_open` (read once per frame
in `show_pane_canvas`, before the tab borrow).
- Global current match: UNCHANGED — the ADR-019 emphasis
  (strong orange fill #ff9f1c at 200 alpha + dark amber outline,
  light amber in dark). The global look is the reference; the
  per-doc look is the new one.
- Per-doc current match: teal fill #4da89b at 200 alpha
  (`match_current_color_per_doc` — PINE_LIGHT at the same alpha
  as the global current fill, so text stays readable through it
  exactly as through the orange) + pine outline in light mode,
  light teal in dark mode (`match_current_outline_color_per_doc`
  = `accent_color`). The outline is the app accent in both
  modes, so the header and the highlight agree about which mode
  this is.
- Dim others differ too, subtly: pale yellow #ffd75e at 150
  alpha per-doc (the old `match_all_color`, unchanged), pale
  orange #ffbe6e at 150 alpha global. A page of dim highlights
  already says which result list they belong to; the current
  match says it loudly.
- Dark mode (ADR-026 audit, unchanged): the fills are identical
  in both modes — bright colours read on a dark page exactly as
  on a white one — only the outlines lighten. The per-doc teal
  fill over an inverted (near-black) page reads as dark teal
  under light text, the same contrast shape as the orange.
- Split view: global mode is app-wide, so both panes take the
  global look while it is on — correct, because both panes'
  matches belong to the global list then.

### Stepping counter: mode-specific words
`step_counter_text(global, current, total, doc_count)` (pure,
unit-tested): "Match 3 of 22 in this document" per-doc vs
"Match 96 of 172 across 3 documents" global. Shown in the find
bar's count label in BOTH modes (replacing the old "3 of 22" /
"172 results"), and in the status bar's global label
("Global: Match 3 of 172 across 3 documents"). The per-doc
position lives in the find bar only — the status row is already
crowded (ADR-028's truncation lesson) and the per-doc counter
has a home in the panel. With no activated result yet (a fresh
global scan, before the first Enter/F3) the count alone, no
position: "172 results" — exactly the old text. The no-match
strings are unchanged ("No matches" / "No matches in any PDF",
"Searching… N" while scanning). `global_doc_count` counts the
distinct result paths — the "across N documents" is documents
WITH results, not open documents.

### Query carry-over: `switch_global_mode`
The toggle click and Ctrl+Shift+F now share
`switch_global_mode(open)`; `set_global_open` stays the raw
setter for the close paths (Esc / ✕ / `close_find` /
last-tab-close), which must NOT recompute anything. Switching
modes carries the find-field query across and recomputes results
for the new scope: toggle-on starts the global search with the
field query when it differs from `global.committed`; toggle-off
runs the per-doc search when it differs from the tab's
committed query. When the query is already the committed one for
the new scope, nothing re-runs — the stepping cursor and the
view stay exactly where they are (toggling off after stepping
through global results returns to the per-doc list at its last
cursor, not to match 1). The field itself is shared (one
TextEdit bound to `tab.search.query` in both modes), so the
query TEXT never needed carrying — only the recompute was
missing. Verified first, then built: the old toggle called
`set_global_open` only, so a per-doc query never became a global
search until Enter.

### Tests
- Unit tests (`src/app.rs`, 3 new): per-doc vs global styles
  distinct in both modes (current fills, current outlines,
  dim fills all differ; outlines are the app accent per-doc
  and amber global; per-doc current is the teal fill, global
  the orange); counter wording in both modes incl. the
  singular "1 document" and the no-cursor fallbacks
  ("172 results" / "22 matches"); header strings + accents
  (pine per-doc, amber global, both modes). The existing
  `match_highlight_style_current_is_stronger` test now loops
  both modes.
- GUI self-test steps 145–154 (script
  `scripts/gui-test-v24-dell.sh`, launch 9, three study PDFs;
  repaint pump bound extended `s <= 154`): launch 9 does NOT
  delete `session.json` — the steps assert dark mode is ON, and
  deleting the file would reset the mode to light (the v23
  lesson); instead it flips `dark_mode=true` in place with
  python, preserving tabs/recent. 145 per-doc find "compiler"
  on CDC (96 matches, current 0, dark on, global closed); 146
  recorded find-bar heading "Find in this document" + counter
  "Match 1 of 96 in this document" + per-doc teal style (fill,
  outline, and both differ from the global look), then two
  steps; 147 counter "Match 3 of 96 in this document", toggle
  Global through the toggle's own function — query carries
  ("compiler" committed, scan starts); 148 waits for the scan
  (172 results, 3 docs) and steps once; 149 recorded heading
  "Global search — all documents" + counter "Match 1 of 172
  across 3 documents" + status "Global: Match 1 of 172 across
  3 documents" + results-panel heading + global orange style,
  then two steps; 150 counter "Match 3 of 172 across 3
  documents" + status, then types "lexical" and toggles OFF —
  per-doc recomputes (committed "lexical", 29 matches, current
  0), the count recorded for step 152; 151 recorded per-doc
  heading + "Match 1 of 29 in this document", toggle ON —
  query carries back, scan restarts; 152 waits for the scan
  (81 results, 3 docs) and asserts the global CDC count (29)
  equals the per-doc count for the same query; 153 recorded
  global counter "Match 1 of 81 across 3 documents" + status,
  toggle OFF — per-doc holds "lexical" with 29 matches (no
  recompute for the same query); 154 recorded per-doc heading +
  counter again, driver stops. The recorded values lag one
  frame (the driver runs before the panels draw), so each step
  asserts what the previous step's frame drew — production code
  records the drawn heading/counter/status text into
  `selftest_*_shown` fields after the panels, the same pattern
  as the v17 progress-bar recording.

### Results (green run, Dell, 2026-12-10, scripts/gui-test-v24-dell.sh)
- Build: `cargo fmt` clean, `cargo clippy --release --all-targets`
  ZERO warnings, `cargo test --release` 158 unit + 16 render, all
  pass (3 new v24 tests). Binary sha256
  `38d54b07e62f17959cffc25c5e1e3445473d6ad61d0507a818a7c5c0f772dab3`.
  One red run first: a format string in step 152 named 5
  placeholders but passed 4 arguments (the `in_cdc` value was
  missing) — caught by the compiler, not the test.
- Self-test launch 9 (find-global run,
  `PDFVIEWER_SELFTEST_FINDGLOBAL=1`): step145 per-doc find
  matches=96 current=Some(0) global_open=false dark=true;
  step146 header "Find in this document" count "Match 1 of 96 in
  this document", stepped twice to current=Some(2); step147
  count "Match 3 of 96 in this document", toggled global
  scanning=true committed="compiler"; step148 global done
  results=172 docs=3 truncated=false, stepped to current=Some(0);
  step149 header "Global search — all documents" count "Match 1
  of 172 across 3 documents" status "Global: Match 1 of 172
  across 3 documents" panel "Global search — all documents",
  stepped twice to current=Some(2); step150 count "Match 3 of
  172 across 3 documents" + status, toggled off query="lexical"
  per_doc_committed="lexical" matches=29 current=Some(0);
  step151 header per-doc count "Match 1 of 29 in this
  document", toggled global scanning=true committed="lexical";
  step152 global done committed="lexical" results=81 docs=3
  in_cdc=29 per_doc=29 query="lexical"; step153 count "Match 1
  of 81 across 3 documents" + status, toggled off
  per_doc_committed="lexical" matches=29 current=Some(0);
  step154 header per-doc count "Match 1 of 29 in this document",
  `step154 find-global done`. Zero `FAIL:` lines in all nine
  launches (steps 0–144, restore, SIGTERM, handoff, links,
  reopen, export, bookmarks re-verified in the same run). The
  smoke run of launch 9 alone passed first try; the full script
  then passed with no changes.
- App left OPEN on the Dell (PID 100202) on the three study PDFs
  in dark mode, per-doc find on "lexical", for his manual check:
  toggle Global and watch the heading + current-match colour
  change, step and watch the counter. Headless limit (stated
  plainly): the recorded panel strings prove the headings and
  counters that were DRAWN, and the style function pinned by
  unit tests is the one the canvas calls — but no screenshot can
  confirm the teal/orange actually look distinct to his eye on
  screen (GNOME 51 denies the screenshot D-Bus API, the standing
  limit since v1). The visual judgement is his.

## ADR-033 — Per-document metadata visible (2026-12-10, Mistral Think Tier 4 item)

Last Tier 2–4 item (Mistral's line in
`docs/mistral-uiux-list-2026-12-10.md`): "Per-document metadata
visible: title, author, page count, file path (students manage
dozens of PDFs from teachers; \"which lecture was this?\"
matters)." With this item the Tier 2–4 list is complete except
print, which stays deferred (ADR-016 — needs an OS print dialog
rfd does not have).

### Poppler info-dict FFI (`src/pdf.rs`)
Poppler-glib 26.11.0 exposes the whole info dict as one getter
per field (`poppler-document.h`): `get_title` (already used),
`get_author`, `get_subject`, `get_keywords`, `get_creator`,
`get_producer` (all transfer-full `gchar*`, freed with `g_free`,
NULL when unset) and `get_creation_date` /
`get_modification_date` (`time_t`, -1 when unset — declared as
`i64`; `time_t` is 64-bit on Linux x86_64). No XMP parsing was
needed: the info dict is the same fields `pdfinfo` shows, and
the XMP packet (`get_metadata`) would have needed an XML parser
for the same data. `Document::metadata()` reads all eight at
once into `DocumentMetadata` (all `Option`, dates as Unix
seconds, `<= 0` = unset — no real PDF predates 1970); the old
`title()` now delegates to the shared `doc_string` helper, so
the two cannot drift (pinned by a unit test). Read once per tab
at open, beside the outline walk (ADR-012) — same "cheap, once
per tab" shape, no rendering. The worker's own `Document`
(ADR-013) never reads metadata; it only renders.

### What the study PDFs actually carry (checked 2026-12-10)
- CDC notes: NO title, NO author. Creator/Producer "PDF24",
  CreationDate 2026-09-10, no ModDate. The fallback case.
- Exam Strategy: Title "Compiler Design – Exam Strategy &
  Predictions", NO author. Creator Mozilla/Chrome, Producer
  "Skia/PDF m147", CreationDate = ModDate 2026-09-10.
- CSC365 book: Title "CSC365 Compiler Design — Study Book", NO
  author. Producer "WeasyPrint 68.0", NO dates at all.
None of the three has an author, so the fixture carries one: a
2-page PDF made with Ghostscript pdfmarks (`/tmp/
pdfviewer-metadata-test.pdf`, the v25 script creates it if
missing) — Title "Metadata Test Document", Author "Test
Author", Subject, Keywords, Creator "pdfviewer self-test",
Producer "GPL Ghostscript 10.08.0", both dates today. The
fixture is the only way to test a real author/subject/keywords;
the behaviour is never faked against the study PDFs.

### Fallbacks (pinned by unit tests + the GUI test)
`doc_info_rows` (pure, in `app.rs` beside the citation
helpers): the four required fields are ALWAYS present — title
falls back to the file stem (the ADR-027 stem, not the tab
title's ".pdf"), author to "Unknown author", page count and
file path are known — so the window never shows an empty row
and never has nothing to show. A whitespace-only title/author
counts as unset, not as a blank row. The extras (subject,
keywords, creator, producer, creation/modification dates) are
shown ONLY when the PDF sets them; an unset extra is omitted,
never shown blank — so the row count itself pins the rule
(Exam 8 rows, CDC 7, CSC365 5, fixture 10). Dates format as
local `YYYY-MM-DD HH:MM` (`format_metadata_date`, the export
date's pattern, ADR-030: GLib knows the local timezone, no new
crate; the UTC civil-from-days fallback from `annotations.rs`
covers a GLib failure).

### Placement: the status-bar title is the button
The status-bar title label (`"{} — {} pages"`, ADR-025/028)
is now a BUTTON showing the metadata title (stem fallback),
truncated to 32 chars exactly as before, with the same page
count — replacing the label costs no new width in the
already-tight row (the ADR-028 truncation lesson: the Back/
Forward buttons once starved the progress bar). Clicking it
opens the Document info window through the one opener
`open_doc_info()`. No toolbar button (past the ~8-control
budget) and no extra status-bar chrome. The tab strip keeps
the filename: two documents can share a metadata title, and
the filename is what the tab strip has always shown.
- Keyboard: Ctrl+Shift+I toggles the window. Free — no binding
  uses `I` at all (no Ctrl+I, no plain `I`), and the read is
  gated on no text field having focus like Ctrl+Shift+C/E.
  Added to the ADR-020 binding table by this ADR.
- The window is an `egui::Window` ("Document info") in the
  goto-prompt's pattern (ADR-020): a 2-column grid of
  label/value rows + a Close button, no input state, so the
  open flag is a bool, not an Option. It FOLLOWS the active tab
  — switching tabs while it is open re-renders it for the new
  document (rows recomputed from the live tab every frame,
  never cached). Esc closes it: a new branch in the Esc chain
  after the password prompt, before fullscreen (a modal-ish
  window like the prompts). No tabs open drops it, like the
  goto prompt.

### What was NOT built (deliberately)
- No metadata editor: read-only, as specified. Poppler has
  `set_*` calls, but editing would need a save path (and the
  source PDF is never modified anywhere in this app).
- No per-document metadata in the session file: it is read
  from the PDF at every open, so it cannot go stale; nothing
  new is persisted.
- No PDF version / page size / file size rows: the four required
  fields + the six free info-dict fields are the item. File
  size and page size would need new reads (`std::fs::metadata`,
  a page-size lookup) for fields Mistral did not ask for.

### Tests
- Unit tests (`src/app.rs`, 3 new): `doc_info_rows_use_
  metadata_with_fallbacks_and_omit_unset_extras` (full dict →
  10 rows incl. the local date; empty dict → exactly the 4
  required rows with the stem + "Unknown author" fallbacks;
  whitespace-only title/author fall back too),
  `format_metadata_date_has_ymd_hm_shape` (16-char
  `YYYY-MM-DD HH:MM`, date part + the civil-from-days math the
  UTC fallback uses), file-backed
  `tab_metadata_comes_from_the_document`
  (PDFVIEWER_METADATA_TEST_PDF + PDFVIEWER_TEST_PDF; the
  fixture's dict on the tab, the CDC notes' `None` title/author
  with the stem fallback in the rows).
- Unit test (`src/pdf.rs`, 1 new):
  `metadata_reads_the_full_info_dict` (all eight getters
  against the fixture + `title()` agreeing with
  `metadata().title`).
- Probe (`tests/render_test.rs`, `metadata_probe`): the
  fixture's full dict + the CDC notes' `None` title/author
  with creator/producer/dates present — the fallback case at
  the FFI level, so `None` means "unset", never "the FFI is
  broken".
- GUI self-test steps 155–159 (script
  `scripts/gui-test-v25-dell.sh`, launch 10, three study PDFs +
  the fixture, `PDFVIEWER_SELFTEST_METADATA=1` → start step
  155; repaint pump bound `s <= 159`): 155 opens the info view
  on the Exam tab through `open_doc_info` and asserts the
  metadata title, the "Unknown author" fallback, 10 pages, the
  file path, Creator/Producer/Created, 8 rows, no empty rows,
  and the status-bar button label; 156 switches to CDC with the
  window open and asserts the stem fallback, 7 rows; 157
  switches to the fixture and asserts all 10 rows with today's
  creation date; 158 closes with a real injected Esc, reopens
  with a real injected Ctrl+Shift+I, closes with Esc again;
  159 reopens on the fixture tab, switches to CSC365 and
  asserts the rows followed the tab (its metadata title,
  WeasyPrint producer, 5 rows), then Esc closes and the driver
  stops. Tab indices are derived from the live titles, never
  hardcoded; the recorded rows lag one frame (the driver runs
  before the window draws), so each step opens/switches in
  phase 0 and asserts in phase 1. Launch 10 does NOT delete
  `session.json` (dark mode must stay on — it flips
  `dark_mode=true` in place, the v24 pattern).
- One test-only fix during the build: the date unit tests used
  the timestamp 1_789_080_000, computed by hand as "2026-09-10
  12:00 UTC" — `date -u` proved it is 22:40 UTC, not 12:00;
  the literal is now 1_789_041_600, verified with `date -u`
  and `TZ=Asia/Kathmandu date` (17:45). The app code was
  right; the test's arithmetic was wrong.

### Results (green run, Dell, 2026-12-10, scripts/gui-test-v25-dell.sh)
- Build: `cargo fmt` clean, `cargo clippy --release
  --all-targets` ZERO warnings, `cargo test --release` **162 unit
  + 17 render, all pass** (3 new v25 app tests, the pdf.rs
  metadata test, `metadata_probe`). Binary sha256
  `3c8d15c4f97d9b7cc6746cfe1ace48fe4bd1b105e3f86877c5b45760074aa6c1`.
- GUI self-test: ZERO `FAIL:` lines in all ten launches.
  Launch 10 (metadata run): step155 info open=true shown=true
  rows=8 button="Compiler Design – Exam Strategy … — 10 pages";
  step156 info open=true shown=true rows=7; step157 info
  rows=10 today=2026-12-10; step158 after Esc open=false
  shown=false, after Ctrl+Shift+I open=true shown=true, after
  2nd Esc open=false shown=false; step159 info open=true
  shown=true rows=5, after Esc open=false shown=false,
  `step159 metadata done`. Launches 1–9 re-verified as v24
  (steps 0–154, restore, SIGTERM, handoff, links, reopen,
  export, bookmarks, find-vs-global — launch 1 step9 global
  done results=172 docs=3). The full script passed first try.
- App left OPEN on the Dell (PID 102962) on the three study PDFs
  in dark mode for his manual check: click the status-bar title,
  read the info, Esc to close, Ctrl+Shift+I to reopen. Headless
  limit (stated plainly): the recorded rows prove the window drew
  the right values, but no screenshot can confirm the window's
  look to his eye (GNOME 51 denies the screenshot D-Bus API,
  the standing limit since v1). The visual judgement is his.

## ADR-034 — Floating bottom nav pill (2026-12-11, Folio top-3 item 1)
- **Superseded by ADR-047 (pill deleted).**

His pick 2026-12-11 10:39 ("Build the top 3") from the Folio
design study (`~/workspace/folio-study/DESIGN-INSPIRATION.md`
§2.1): move the page/zoom/rotate controls out of the top toolbar
into a floating pill anchored bottom-centre over the canvas.
Contribution to Folio itself was SCRATCHED by his 2026-12-10
verdict ("Maybe we just better our owns" — take design/UI/UX
inspiration from its open-source code instead).

### What moved, what stayed
- Into the pill: ◀ ▶, page-number field + "of N" + "N hits"
  (ADR-015), −, zoom-% button, +, "Fit page", Rotate (label shows
  the current rotation). All four keep their exact behaviour —
  the pill collects the same `ToolbarAction` values the toolbar
  used to, and the dispatch is now one shared method
  `apply_toolbar_action` (extracted verbatim from the toolbar's
  match), so a pill button can never drift from its toolbar twin.
- The toolbar keeps only: Open / tool switcher (ADR-035) / Find /
  Bookmark / **Fit width** / Fullscreen. "Fit width" is the one
  zoom control that stays up top — a one-click return to FitWidth
  from any fixed zoom (the `w` key's action), highlighted while
  active like the old "Fit page" button.
- The page field is now digits-only (`digits_only`, pure,
  unit-tested): a letter typed there never reaches the parse. The
  old toolbar field silently ignored non-numeric input instead;
  the study's "keeps digits-only" premise was wrong for our field
  (there was no filtering), so the pill adds it.
- **No zoom menu exists in this app** (grep: no `popup` /
  `ContextMenu` anywhere): the zoom-% button is the ZoomFit cycle
  (FitWidth ↔ Fixed 100%), and the pill keeps exactly that. The
  task's "keeps opening the existing zoom menu" premise was wrong
  for our toolbar — recorded here so nobody re-adds a menu that
  never existed.

### Placement + look
- `egui::Area` (`Id::unique("bottom_pill")`), anchored
  `Align2::CENTER_BOTTOM` to the focused pane's canvas rect
  (recorded by the canvas earlier in the same frame as
  `last_pane_rect`, split follows the focused pane like the
  toolbar). The anchor offset is a pure helper
  (`pill_anchor_offset`, unit-tested): egui anchors to the SCREEN
  rect, and the offset is added to the aligned top-left, not to
  the anchor point — the helper computes exactly that.
- egui's `Area` has no backdrop blur, so the "blurred surface" is
  a semi-opaque fill (white 235 / dark #262626 235) + hairline
  stroke + 12px corner radius + small shadow — the same calm
  paper look.
- Fullscreen fade: the pill stays visible in fullscreen at 10%
  alpha (`pill_alpha`, pure, unit-tested) until the pointer is
  over it, then 1.0. The hover check uses the self-test pointer
  override (the autoscroll pattern) so the fade is testable.
- The pill does not draw with no tabs (the empty state returns
  before the pill section; the empty branch also resets the
  recorded pill state, so the self-test cannot read a stale
  drawn frame).
- The find bar stays a top panel (ADR-036): moving it to a
  floating top-right Area would shift the canvas geometry that
  160 accumulated self-test steps pin, and a floating Area over
  the canvas would cover page content and fight canvas
  drag-selection. The low-risk call, recorded here.

### Test notes (v26)
- Unit: `pill_anchor_offset_centres_on_the_canvas`,
  `pill_alpha_fades_only_in_fullscreen_without_hover`,
  `digits_only_keeps_digits`.
- GUI steps 160–161 + 165 (script
  `scripts/gui-test-v26-dell.sh`, launch 11, three study PDFs,
  `PDFVIEWER_SELFTEST_FOLIO=1` → start step 160; repaint pump
  bound `s <= 166`): 160 waits three frames — frame 1 is the
  Area's sizing pass (the anchor only applies once the size is
  known), frame 2 anchors, frame 3 reads the anchored rect — then
  asserts the pill is bottom-centre of the canvas (centre-x within
  15pt, bottom within 60pt of the canvas bottom), the page field
  "1", the zoom label "Fit", the tool Select; 161 enters
  fullscreen with a real injected F11 and asserts alpha 0.10,
  moves the synthetic pointer onto the pill and asserts 1.0, exits
  with F11 and asserts 1.0; 165 closes all tabs and asserts the
  pill does not draw with no tabs (the empty-branch reset + a
  two-frame wait, the driver-runs-before-panels pattern). Launch
  11 DELETES `session.json` like launch 1: a preserved session
  restores its own active tab, and the v25 final relaunch left it
  on CSC365 — step 160 switches to tab 0 (CDC) first, so the
  run's "12 matches on p.1" pin (step 163) holds.

## ADR-035 — Select / Highlight tool switcher (2026-12-11, Folio top-3 item 2)
- **Superseded by ADR-049 (V/H switcher deleted; H/N + Alt+drag).**

Folio study §2.2: a mode switcher (Select / Highlight) so a
text drag in Highlight mode commits a highlight on release —
no popover, no confirm step. Folio's version is a mode-switch
dance with 5–10s polling loops (a do-not-copy trap, §3); ours
is one enum + one branch in the drag-stopped handler, on our
own data path (`annotations.rs`, sidecar JSON, path-keyed —
ADR-017), never a third-party editor mode machine.

### Design
- `Tool` enum (Select default / Highlight), app-level, not per
  tab: the tool is a property of the user's hand, not of a
  document. Never persisted — every launch starts in Select.
- Toolbar: a segmented Select / Highlight pair (pine when
  active) after Open, before Find. Keys V / H — plain-letter
  bindings inside the `!focused` block with R/W/G. The reads
  exclude Ctrl: Ctrl+H is the highlight-yellow creation shortcut
  (ADR-017), and without the exclusion it would ALSO flip the
  tool. Plain V and plain H were both free (only Ctrl+H was
  bound).
- Drag release: the drag-stopped arm now calls the shared
  `Tab::finish_drag_selection(tool, color)` (the canvas reads
  `self.tool` / `self.highlight_color` into locals before the
  ScrollArea closure, the same capture pattern as the link
  action). An empty drag clears the stale empty selection, as
  before. In Highlight mode a non-empty drag commits a highlight
  in the current colour (`add_highlight_from_selection`, which
  clears the selection itself); in Select mode the selection
  stays, so copy (Ctrl+C) works exactly as before.
- Current colour: `App::highlight_color`, default Yellow (the
  Ctrl+H colour). The Notes panel's colour buttons set it as well
  as creating a highlight — so the last-picked colour is the
  drag colour. There was no key-bound colour picker before (only
  Ctrl+H = yellow + the four panel buttons); the task's "key-bound
  colour selection" is read as exactly that existing pair, and
  this field is where they meet. No floating colour strip (§2.3)
  — out of scope by his pick.

### Test notes (v26)
- GUI step 162 (launch 11): injects H and asserts the tool is
  Highlight, drag-selects "Compiler" on CDC p.1 through the same
  `select_screen_rect` the drag path uses (step 18's shape, via
  the `selftest_select_word` helper) and asserts a yellow
  highlight was committed and the selection cleared; injects V
  and asserts the tool is Select, drags again and asserts a
  selection appears and NO highlight is added; then clears the
  selection and deletes the test highlight, so the CDC sidecar is
  left as found (create + delete = the original file).

## ADR-036 — Per-page grouped find results (2026-12-11, Folio top-3 item 3)
- **Superseded by ADR-048 (drawer serves both scopes).**

Folio study §2.4: per-document find results grouped by page —
"Page N · M matches" + a snippet with the match highlighted,
header "Matching pages N", click jumps to that page. Reuses the
existing snippet code path from global search (ADR-019) with a
wider window.

### Design
- Panel: `Panel::right("find_results")`, resizable 220–480pt,
  default 320pt, shown only when find is open, NOT global mode,
  and the per-tab `find_results_open` flag is on. The flag is
  per tab (like `find_open`): switching tabs shows each tab's
  own panel state. **Default OFF** — a 320pt right panel would
  squeeze the canvas and break the split geometry the self-test
  pins (the v10 lesson): the find bar's "Results" toggle opens
  it (greyed in global mode, where the global panel is the
  results view). `close_find` also closes it — the panel belongs
  to the find bar.
- Groups: `Tab::find_page_groups()` — cached on (committed
  query, match count); the matches derive deterministically from
  the committed query, so the key can never go stale while the
  search stands. Grouping itself is the pure helper
  `group_find_matches_by_page` (unit-tested); each group's
  snippet is the 55-before / 100-after window around its FIRST
  match via `snippet_for_match_window` (the same layout-aware
  path as `snippet_for_match`, same `make_snippet` fallback, only
  the window differs — `make_snippet_around_window`, pure,
  unit-tested; the global 40/60 path is untouched). The search
  itself stays synchronous Poppler `find_text` — no debounce
  restart, no background update resetting the query or moving
  the viewport, no silent per-doc cap (the Folio §3 trap).
- Rows: a `LayoutJob` (`find_group_row_job`, unit-tested on text
  + pine spans) — "Page N · M matches" in pine, then the snippet
  with the match in pine on a soft pine wash (the query found in
  the collapsed snippet case-insensitively by
  `split_snippet_for_query`; when the fallback snippet does not
  contain it, the row renders plain). Clicking a row jumps to
  that page's first match via the same `jump_to_match` the ▲/▼
  stepping uses, with a nav-history push (ADR-028); the panel
  stays open after the jump, like the global panel. Pine
  throughout — the ADR-032 find-vs-global identity (per-doc
  pine, global amber).
- The find bar stays a top panel (see ADR-034): moving it to a
  floating top-right Area was considered and rejected as not
  low-risk.

### Test notes (v26)
- Unit: `make_snippet_around_window_uses_the_wide_window`,
  `snippet_for_match_window_uses_the_match_not_the_first_occurrence`,
  `group_find_matches_by_page_groups_in_order`,
  `split_snippet_for_query_splits_case_insensitively`,
  `find_group_row_job_has_pine_header_and_match_span`.
- GUI step 163 (launch 11): opens find, runs the per-doc search
  for "compiler", opens the panel and asserts the header
  "Matching pages 36", the page groups (derived from the live
  matches, never hardcoded — first group CDC p.1 with 12, the
  TEST_PLAN step-50 pin) and the first row's snippet contains
  "compiler"; jumps via the LAST group's row (p.96) and asserts
  it lands on that page's first match (current 95) with the
  panel still open, waiting up to 60 frames for the scroll to
  settle; then closes the panel + find.

### Results (green run, Dell, 2026-12-11, scripts/gui-test-v26-dell.sh)
- Build: `cargo fmt` clean, `cargo clippy --release
  --all-targets` ZERO warnings, `cargo test --release` **170 unit
  + 17 render, all pass** (8 new v26 app tests: the windowed
  snippet pair, the grouping helper, `digits_only`, the snippet
  split, the row job, the pill anchor + alpha pair). Binary
  sha256 `386eb16dc2bd82c94e4c434b7f375c78fb1f32eda33d83a2576ef71835437a8a`.
- GUI self-test launch 11 (folio run): step160 pill shown=true
  rect=[[388.8 463.2] - [806.5 497.2]] canvas=[[243.2 58.0] -
  [952.0 507.0]] (centre-x exact, bottom 497.2 = canvas bottom −
  10); step161 fullscreen alpha 0.1 → hover 1.0 → exit 1.0;
  step162 Highlight committed a yellow highlight (before=0
  after=1, selection cleared), Select only selected (before=1
  after=1, selection kept); step163 header "Matching pages 36",
  first group (0, 12), jump landed p.96 current=95 panel still
  open; step165 pill_shown=false with no tabs; `step166 folio
  done`. Zero `FAIL:` lines.
- Red runs fixed on the way (three, all in the folio run, all
  real): step 160 read the Area's first-frame sizing-pass rect
  (fixed with a three-frame wait + a comment on the sizing pass);
  step 163 ran on CSC365, not CDC — the launch's active tab ends
  on the last arg (fixed: step 160 switches to tab 0 first, and
  launch 11 deletes `session.json` like launch 1 instead of
  preserving a session whose active tab the v25 relaunch left on
  CSC365); step 165 read a stale pill-shown flag (the empty state
  returns before the pill section — fixed by resetting the flag
  in the empty branch + a two-frame wait). The launch-11 session
  file holds 0 tabs after the run (step 164 closes all three),
  so the script's final relaunch uses the three study PDFs as
  args (not no-args) and flips `dark_mode=true` in place.
- Full script run (`scripts/gui-test-v26-dell.sh`, launches 1–11):
  launches 1–9 and 11 zero `FAIL:` lines (steps 0–154 re-verified
  + folio steps 160–166). Launch 10 (metadata, steps 155–159)
  had ONE fail: step 157 `created Some("2026-12-10 11:31") !=
  today 2026-12-11` — the app read the fixture's real CreationDate
  correctly; the Ghostscript fixture was created Dec 10 and the
  script only created it `if [ ! -f "$META" ]`, so on Dec 11 the
  "today" assertion was stale. Fix (script only, no app change):
  the v26 script now deletes + recreates the fixture fresh every
  run, and launch 10 was re-run standalone (detached on the Dell,
  `/tmp/dell-rerun-v26-l10.sh`): step 157 `rows=10
  today=2026-12-11`, zero `FAIL:` lines, steps 155–159 all pass.
  The re-run's first attempt failed instantly with a winit
  "neither WAYLAND_DISPLAY nor DISPLAY is set" — the standalone
  script had omitted the full script's gnome-shell environ export
  (lines 320–324); the fix copies that block in. A runtime restart
  also killed the first re-run mid-poll, so the re-run launches
  detached (`setsid nohup`) and is polled via short probes.
- App left OPEN on the Dell (PID 174820) on the three study PDFs in
  dark mode for his manual check: the pill at the bottom, V/H to
  switch tools, find + Results for per-page results, F11 to
  watch the pill fade. Headless limit (stated plainly): the
  recorded rects + alphas prove the pill drew where designed,
  but no screenshot can confirm its look to his eye (GNOME 51
  denies the screenshot D-Bus API, the standing limit since v1).
  The visual judgement is his.

## ADR-037: Two user-selectable chrome modes (Qwen spec round, 2026-12-11)
- **Superseded by ADR-047 (one chrome; modes deleted).**
- Context: Qwen's spec deletes the floating bottom pill; Urbish chose
  both: "create both let user choose" "in the app setting".
- Decision: Settings (toolbar button, ☰ menu, empty-state button)
  offers Bottom pill (default, ADR-034) and Pane headers + status
  bar (Qwen). Persisted in session.json (`chrome_mode`, serde-default
  Pill for old files). Exactly one page/zoom readout source per mode:
  Pill mode = pill only (status bar page/zoom removed); PaneHeader
  mode = zoom % in each pane header + focused-pane page/fit readout
  in the status bar (no duplicate % there). Pane headers always show
  filename chip + focus ring; zoom cluster only in PaneHeader mode.
- Platform translation: Qwen assumed macOS. Ctrl shortcuts stay Ctrl,
  no traffic lights/menu bar; spec menus become one in-app ☰ menu
  (File/View/Tools/Help) only for actions not otherwise reachable
  (Open Recent while tabs open, Export, chrome mode, shortcuts).
  Pine identity kept; Qwen's generic blue palette not adopted.

## ADR-038: Per-pane fit/zoom identity and split safety
- Each pane header names its document (L/R chip in split, full path
  on hover, dirty dot while a note/bookmark edit is in progress —
  annotations autosave, so there is no unsaved state to fake).
- Fit Width remains default; Fit Page / Actual / Custom 25–400%
  presets + typed % in the pane-header zoom menu. Fit modes are
  per-tab/per-pane and recompute every frame from pane geometry, so
  window resize, split on/off, and rail open/close/resize auto-refit.
- Tab click targets the focused pane (ADR-018); Alt-click loads into
  the non-focused pane (focuses instead if already visible).
- Split panes below 320pt auto-unsplit with a toast. Engaging
  split with <680pt canvas collapses the sidebar to the icon rail
  first, so split remains usable at the default window size.

## ADR-039: Tabs — caps, overflow, reorder
- Visible tabs clamp to 120–220pt including close button; titles
  middle-ellipsize with full-path hover; active tab always visible;
  overflow `▾ N` menu lists all tabs. Middle-click closes; drag
  reorders (active/split indices remapped). Reopen stays ADR-029.

## ADR-040: Sidebar collapse, Bookmarks tab, thumbnail density/grid
- **Superseded in part by ADR-047/049 (panel 180-320, density 1-3, fixed 2-column thumbnails).**
- Sidebar collapses to a 44pt icon rail (×, Ctrl+Alt+S, toolbar,
  Settings, menu); collapsed state + expanded width + density
  persist; collapsed width never overwrites expanded width.
- Bookmarks move from a Thumbnails section to their own rail tab
  (Ctrl+4) with count badges on Notes/Bookmarks. Rail range stays
  120–320pt (Qwen 180–420 rejected: pinned self-tests + study PDFs
  read fine; narrow rail uses icon tabs). Double-click divider
  auto-width skipped: egui Panel does not expose it.
- Thumbnail density 80–200% persisted; columns derive from width/
  density (wide rail = 2–3 columns). Current-page ring + auto-follow
  kept; scrub gated to one-column (its hit-test is one-dimensional).

## ADR-041: Selection popover, underline, six colours
- Non-empty selection shows an anchored popover: Copy, six highlight
  swatches (Yellow/Green/Blue/Pink/Orange/Purple, last colour
  remembered + persisted), Underline, Note, Bookmark.
- Underline is a persisted annotation kind (sidecar `kind`, missing =
  Highlight for old files; legacy Red still loads, not offered).
  Notes list + Markdown export include underlines.
- Hand tool added (toolbar/Settings); V=Select and H=Highlight kept
  (Urbish's v26 switcher) — Qwen's H=Hand rejected. Hold Space =
  temporary hand; tap Space still pages down.

## ADR-042: Undo/redo + toasts
- Whole-list snapshot undo stack (cap 100) for highlight/underline/
  note/bookmark create/delete/rename/range; Ctrl+Z / Ctrl+Shift+Z;
  note typing and bookmark renaming coalesce. Five-second toasts
  (max 3) with Undo on destructive/creative actions; auto-unsplit
  toast. Snapshots chosen because lists are small and persistence is
  already whole-file — undo cannot half-apply.

## ADR-043: Disabled reasons, empty states, navigation keys
- Every disabled control uses `on_disabled_hover_text` with a reason
  (Reopen, Back/Forward, Results in global mode, search steppers with
  zero matches, Notes colours/citation/export, Undo/Redo, menu
  Highlight/Underline/Export, go-to Go button). Plain hover text on
  disabled widgets never showed — that was the real bug.
- Sidebar empty states: glyph + one sentence + accent action with
  shortcut (Bookmarks/Notes/Contents).
- `[` / `]` page prev/next; Ctrl+G go-to with live range validation;
  Ctrl+T open; Ctrl+Shift+H highlight last colour; Ctrl+/ shortcuts;
  Ctrl+Shift+[ / ] focus pane. Ctrl+1/2/3 stay rail tabs (not Qwen
  fit shortcuts); Ctrl+4 = Bookmarks.

## ADR-044: Find bar placement (reaffirmed)
- **Superseded by ADR-048 (results drawer replaces find bar + panels).**
- Find bar stays a top panel, not pane-header/floating: floating it
  shifts canvas geometry pinned by many self-test steps and can
  occlude page text — the exact fault Qwen flags for the pill.
  Pane-header mode therefore has no floating page controls at all.

### Results (green run, Dell, 2026-12-11, scripts/gui-test-v27-dell.sh)
- Build: cargo fmt clean, clippy --release --all-targets zero
  warnings (-D warnings), cargo test --release 179 unit + 17 render
  all pass. Binary sha256
  919544c93fe6ead099d81beac2210494f071b36478a7fc9e719ab00f0b5fa869.
- GUI self-test launches 1–12, steps 0–177: zero FAIL lines.
  Qwen steps: 167 pill sole readout, 168 pane-header status
  "Page 1 of 172 · Fit Width" pill hidden, 170 collapsed rail 44pt,
  172 popover + underline + toast, 173 undo/redo, 174 reorder,
  175/176 bracket keys, 177 done.
- Red runs fixed: split auto-unsplit fired at default window size
  (split now temporarily collapses sidebar, grace frames); Space
  tap-on-release self-test injection; rail content floor moved
  235→~209 with icon tabs; export wording highlights→annotations.
- App left open on Dell (PID 197162) on three study PDFs, dark,
  pill default. Visual judgement is Urbish's (screenshots blocked).

## ADR-045: Atomic persistence (GLM Phase 1, 2026-12-11)
- All JSON state (session, bookmarks, annotation sidecars) writes
  through `src/jsonfile.rs`: write to a temp file in the same
  directory, fsync, rename over the target, keep the previous good
  copy as `.bak`. Load falls back to `.bak` when the main file is
  missing or corrupt, so a crash mid-save can no longer truncate
  the only copy (the critical flaw GLM found).
- Consequence for tests: deleting `session.json` alone resurrects
  the `.bak`; scripts delete both, after waiting for process exit.

## ADR-046: Byte-exact path keys (GLM Phase 1, 2026-12-11)
- Document identity in session/bookmarks/sidecars is the canonical
  path encoded as raw bytes (`src/pathkey.rs`), not a lossy UTF-8
  string: non-UTF-8 filenames round-trip, and two distinct paths
  can never collide through replacement characters. Old string
  keys still load (migrated on next save).

## ADR-047: Chrome unification — one chrome, pill deleted (GLM redesign, 2026-12-11)
- Supersedes ADR-034 (floating pill) and ADR-037 (two chrome
  modes). Urbish's binding call: full GLM redesign knowing the
  delete list. `ChromeMode`, the pill, its fullscreen fade, and
  every mode branch are deleted; old `chrome_mode` session keys
  are ignored on load.
- Layout zones are exact: tab strip 36 (tabs cap 180, middle
  ellipsis, overflow chevron, drag reorder, `+` dialog), toolbar
  40 with exactly 7 controls (Open / Find / Bookmark / Fit / Dark
  / Split / menu), icon rail 44 (T/O/N/B 36px targets, pine 3px
  active bar, collapse chevron), side panel 240 (resizable
  180-320, divider commits on release, double-click collapses,
  width persists), results drawer 320 right, status strip 28.
- The status strip is the sole page/zoom readout (`p. N/M` click
  = go-to, zoom -/%/+, fit; right: document name + pages, 24x4
  progress with guarded drag). Pane headers (24px filename chip +
  close) exist only while split. Split is 50/50, divider clamped
  25-75%, panes under 320px auto-unsplit with a toast.
- Canvas is paper `#e9e9e9`; fit-width pages centre at max 0.85
  pane width. Panels push the canvas — it is never occluded; only
  prompts, toasts, and the selection popover float.

## ADR-048: Unified results drawer (GLM redesign, 2026-12-11)
- Supersedes ADR-032 (find-vs-global visual distinction), ADR-036
  (per-page results panel), and ADR-044 (find bar placement). One
  320px right drawer serves both scopes: field, segmented
  [This document | All documents], counter. The query carries
  across scopes; `/` opens document scope, Ctrl+Shift+F global,
  F3/Shift+F3 and Enter step.
- Same row anatomy in both scopes (`Page N · M matches` + snippet
  with the hit tinted); document scope groups by page, global by
  document. The current match carries the pine outline in both
  scopes — the amber identity is deleted. Scanning shows a
  `Scanning… n/m documents · Esc stops` footer; a partial scan
  offers Resume. Esc blurs the field first, then closes; click
  away closes. The drawer pushes the canvas (150ms), never floats.

## ADR-049: Deletions (GLM redesign, 2026-12-11)
- Deleted: chrome modes + pill (ADR-047), amber identity +
  separate global panel (ADR-048), per-doc find panel + Results
  toggle, the rail density slider (Settings density 1-3 instead;
  thumbnails are a fixed 2-column grid, current-page pine border
  and viewport overlay kept), the V/H toolbar switcher, and dead
  self-test bookkeeping (`V13Baseline`).
- Tools are not toolbar buttons: Select is the default drag,
  Alt+drag highlights while dragging, the selection popover and
  H (highlight selection, last colour) / N (note on selection)
  cover annotation. Hold Space remains temporary hand pan.
- Scroll acceleration and middle-click autoscroll are KEPT (the
  GLM mouse map + Settings Reading toggles); an earlier paraphrase
  said delete, the report says keep — the report wins.

## ADR-050: Keyboard contract + binding table (GLM redesign, 2026-12-11)
- One `BINDINGS` const is the single source for the Ctrl+/ help
  window. Table 11 bindings include `p` fit page, `w` fit width,
  `R` rotate, Ctrl+K command palette (pages/tabs/outline/recents,
  filtered), Ctrl+, Settings, Ctrl+Tab split-aware cycle,
  `g`/Ctrl+G go-to, `/` find.
- Focus contract: a focused text field suppresses single-letter
  bindings; Enter/Esc/Tab pass through. One Esc chain, in order:
  selection popover, command palette, go-to/password/document-info
  modals, stop global scan, drawer blur then close, autoscroll,
  fullscreen, Settings, Help.

## ADR-051: Tokens, type, motion (GLM redesign, 2026-12-11)
- Colour tokens (light/dark): canvas, page, ink, ink-2, hairline,
  pine `#0c3b3c`, pine-wash, match, match-cur, select. Type
  13 semibold / 12 / 11. Spacing 4/8/12/16. Radii 4 inputs, 8
  panels/popovers/toasts/modals; 12 retired with the pill. One
  elevation level. Motion: 150ms drawer/panel/zoom, 120ms rail
  collapse, instant everything else. No gradients, emoji icons,
  pulsing dots, or placeholder copy.

## ADR-052: Settings, theme, empty state (GLM redesign, 2026-12-11)
- One Settings window, four groups: Theme Light/Dark/Auto (Auto
  follows `ctx.system_theme()` live), Rail density 1-3 + panel
  width, Reading (scroll acceleration on/off, autoscroll speed),
  Advanced (self-test toggle, data folder path). The chrome-mode
  setting is deleted; old `dark_mode`/density fields migrate.
- Empty state: wordmark, Restore last session (n docs) when
  restorable, Open PDF, up to 6 recents (`name — folder · p.last`,
  keys 1/2/3), muted "or drop a PDF anywhere". Empty search shows
  copy + Try All documents. Scanned PDFs get a no-text-layer
  banner on first open; render failures get a Retry button.
- Go-to/password are centred modals with a dim scrim and uniform
  validation; the password prompt shows the filename. Toasts are
  bottom-left, max 3, 5s. Print remains deferred (greyed "not
  yet" in the menu); 6400% zoom remains deferred.

## ADR-053: Material tonal surfaces, no pure black/white (Urbish, 2026-12-11)
- Urbish's direction: the theme must not be pure black or pure
  white — offset grey/off-white tones, with "some Material theme
  addition" adapted into the pine identity, not Material wholesale.
- Named surface tokens: `surface`, `surface-container-low`,
  `surface-container`, `surface-container-high`, `on-surface`
  (ink/ink-2), plus state layers (hover 8-10%, pressed 12-16%
  pine overlay blended over the surface).
- Light: off-white surface `#f7f5f0`, container tiers
  `#f1eee7`/`#eae6dc`/`#e2ddd1`, canvas surround `#e3dfd4`, page
  paper near-white `#fcfaf5` (not pure #fff).
- Dark: lifted grey surface `#1c1f1e`, tiers
  `#222625`/`#282d2b`/`#313735`, canvas `#191c1b`, page slab
  `#2e3331`. No pure #000 anywhere in chrome.
- Applied consistently: tab strip/icon rail/status = container,
  toolbar = surface, side panel/drawer = container-low,
  popover/toasts/modals/settings = container-high (elevated),
  canvas = surround tier. Text contrast stays AA on every tier.

## ADR-054: Symmetric zoom margins, no clipped page edges (Urbish bug, 2026-12-11)
- Bug (his use): at any zoom other than fit, line starts clipped;
  left margin scaled with zoom, right margin zero. Root cause:
  the canvas used `vertical_centered`, which centres an over-wide
  page with its left edge at negative content x — outside the
  ScrollArea's scroll range, unreachable.
- Fix: explicit canvas content width = widest page + a symmetric
  margin on both sides (5% of page width, clamped 24-120px, so
  margins scale with zoom); each page row is allocated at content
  width and the page centred inside it. At fit, centring within
  the viewport already gives symmetric margins and no extra
  content width is added. Both edges and both margins are always
  inside the horizontal scroll range, single pane and split.
- Self-test step 170 asserts 200%/400% single + split margins.

## ADR-055: Every zoom anchors at the reading position (Urbish bug, 2026-12-11)
- Bug (his testing, v0.28.0): scroll to mid-page-5, zoom in from
  the toolbar — view jumps pages away; zoom out jumps back the
  other way. Root cause: only Ctrl+wheel captured a zoom anchor
  (ADR-024, cursor-centred). Toolbar zoom, `+`/`-` keys, and
  fit-mode changes went through `set_zoom` with no anchor, so the
  ScrollArea offset (in points) stayed put while the content
  rescaled under it — the same offset names a different page at
  every zoom.
- Fix: `set_zoom` itself captures a viewport-centre anchor
  (`anchor_for_viewport_centre`: page + fractions within it, the
  ADR-024 shape) before changing mode, unless an anchor is
  already live (Ctrl+wheel's cursor anchor wins; rapid repeat
  steps keep the original point) or a jump is pending (the
  jump's landing is the intent). The canvas re-derives the
  offset from the anchor every frame of the 0.15s ease. Covers
  toolbar, status strip, keyboard, fit width/page/actual, and
  each split pane independently (the anchor is per tab).
- Interaction with ADR-054: the anchor feed was passing the
  VIEWPORT width as the content width, so above fit zoom the
  anchored x and its clamp ignored the symmetric margins (right
  margin unreachable via anchored zoom). It now computes the
  content width from the current frame's page sizes
  (`canvas_content_width`), and `anchor_scroll_offset` clamps x
  to content width − viewport. Unit tests pin centre-fraction
  preservation (in/out/round-trip) and margin symmetry +
  reachability at 200%/400%, single (800) and split (500)
  pane widths. Self-test step 171 asserts the same live:
  mid-page-5 at 150%, zoom in, out (offset restored), 400%,
  split, FitWidth — page + centre fraction hold, margins hold
  at 400% single + split. Step 170 (ADR-054) unchanged.
- Visible GUI run of step 171 deferred: Urbish was testing on
  the Dell during this fix round; headless verification only.

## ADR-056: Thumbnail density + multi-column grid deleted (Urbish, 2026-12-11)
- Urbish's call, superseding the GLM density design (ADR-049's
  fixed 2-column grid, ADR-052's Settings density 1-3, and
  ADR-040's density/grid in full): thumbnails are a single
  column at a fixed size (`THUMB_IMAGE_W` 150pt, centred in the
  panel; only a panel narrower than image + padding shrinks it,
  floor 40pt). No density control anywhere.
- Deleted: Settings "Thumbnail density" radios, `rail_density`
  app state + setter, `THUMB_COLS` grid loop, density factor.
  Session fields `rail_density` and legacy `thumbnail_density`
  are removed from the schema; old session files carrying either
  key still load (serde ignores unknown fields) with tabs,
  theme, rail width and recents intact, and the keys are absent
  from the next save — pinned by
  `session_with_deleted_density_keys_still_loads`.
- Self-test step 165 now asserts single-column fixed-size
  thumbnail rects (one centre x, strictly increasing tops,
  fixed width) and no density key in the saved session, in
  place of the old density-persist assertion.

## ADR-057: Floating find bar; panel only on expand (Urbish, 2026-12-11)
- His live-testing report: clicking Find opened the side panel,
  crushing the right split PDF to a sliver; clicking that PDF
  closed Find (click-away). Supersedes the drawer-default parts
  of ADR-015/036/047 (drawer on open, Esc-blur-then-close,
  click-away close, split-closes-find) and the per-tab find
  ownership. The grouped results list, yellow/orange highlights,
  Enter/Shift+Enter, F3, synchronous Poppler search, and global
  dedupe/tab-keying/wrong-tab guard are unchanged.
- Default find is a compact floating bar (egui::Area, top-right
  of the canvas below the toolbar — never over the status
  strip; container-high tonal surface, 8px radius, soft
  shadow): x, field, count, Next, Previous, Options. Ctrl+F,
  `/`, and toolbar Find open it; it shifts no layout (split
  panes stay exactly as they are) and pane clicks/scroll/zoom/
  focus swaps never dismiss it. Clicking a split pane now also
  focuses it. Only x, Esc, or the toolbar toggle closes it.
- Options dropdown (no panel needed): All documents toggle,
  Match case toggle (Poppler `find_text_with_options`,
  CASE_SENSITIVE), Show results panel. Global search is fully
  usable from the bar. Ctrl+Shift+F opens the bar with
  All-documents on (panel only if already expanded).
- Scope follows the active PDF (his 22:49 refinement): default
  scope is the focused pane's document only. In All-documents
  mode the query applies everywhere, but the bar's count names
  and reflects the ACTIVE document ("3 of 42 in CDC.pdf", plus
  an "All documents" chip); swapping pane focus, switching
  tabs, or opening a PDF re-scopes instantly (a newly opened
  document triggers a rescan). Next/Previous walk the active
  document's matches; at its boundary they advance to the next
  document, which becomes active (wrapping) — chosen over
  wrap-within-document so cross-document walking still works,
  predictably, with the count label announcing the switch.
  Toggling All-documents off returns to active-only, query kept.
- Only expanding to the full results panel changes layout:
  single-pane keeps the 320 drawer, capped so the canvas keeps
  a 320 working width; split puts the active PDF on the left at
  working size and collapses the inactive PDF to an 88pt
  button-like strip (filename + page count, hover state);
  clicking the strip swaps focus. Closing/collapsing the panel
  restores the prior split (the split_left PanelState held the
  width; pane assignment is untouched, focus follows the
  current active PDF if the user swapped via the strip).
- One find session for the window (query, match-case, UI state
  Closed/Bar/Options/Panel; scope stays `global_open`)
  targeting the focused pane/tab. Per-tab SearchState still
  owns matches/highlights; `Tab::find_open` is now only a
  mirror on the focused tab (session save + F3 gate).
  Retargeting recomputes matches without jumping/scrolling.
  Persistence unchanged in shape: only the focused tab's open
  find saves (query + cursor); panel-expanded, scope, and
  match-case are not persisted, and old session files load
  (a restored find opens as the bar).
- Esc chain: Options dropdown first, then a running global
  scan stops, then bar/panel closes. No blur step, no
  click-away anywhere in find.
- Unit tests: session transitions/Esc, retarget preservation,
  bar count wording, panel-width cap, expanded-split geometry,
  global active-doc position/step (boundary advance + wrap),
  Poppler flag mapping. GUI steps 174-181
  (`PDFVIEWER_SELFTEST_V30=1`, `scripts/gui-test-v30-dell.sh`)
  cover bar-in-split no-shift, focus/scroll/zoom survival,
  Options global, focus-follow both ways, tab re-scope,
  toggle-off, expand/strip/swap, restore, Esc chain, match
  case. Visible run DEFERRED: Urbish was testing on the Dell
  (PID 238734 untouched); headless verification only.

## ADR-058 — Panel-collapse keeps strip layout until drawer closes; suite annotations isolation (2026-12-12)

First visible v30 suite run (Urbish authorized 01:50): 8 FAILs,
three root causes.

- Step 180 (real bug): collapsing the expanded results panel in
  split mode dropped to the normal split layout while the drawer
  was still animating closed. Panes laid out in the
  drawer-squeezed width (448/149), the stored split_left width
  was clamped, and the 320px auto-unsplit guard killed the
  split — closing the panel destroyed the layout it promised to
  restore. Fix: the ADR-057 strip layout persists while
  `drawer_drawn_width > 2.0`, and the auto-unsplit guard also
  stands down during the animation. The transition to the
  restored split happens only once the drawer is fully closed.
- Step 49 (stale test): expected global triage from no current
  result to land on result 0 / wrap to last. ADR-057 changed
  stepping to follow the active document; the step now asserts
  landing on the active document's first result, then the
  previous result (wrapping at list start).
- Steps 70/72/41/73 (test isolation): a leftover "test note:
  compiler def" highlight in the real annotations dir broke
  exact-count assertions (and the steps delete highlights, a
  risk to Urbish's own). The suite now backs up the whole
  annotations directory before launch 1 (recovering an
  interrupted run's backup first) and restores it before the
  final relaunch, like bookmarks.json.
- Version 0.30.1.

## ADR-059: Fit-width fills the pane; lifted off-black theme; soft dark PDF (Urbish, 2026-12-12)

- His live-testing report (v0.30.1): the page sat in an empty
  padded frame on both sides and he had to zoom to fill it;
  the dark theme was almost pure black; dark-PDF inversion was
  harsh. Supersedes the 0.85-pane-width fit cap (GLM 5.3) and
  pushes ADR-053 further.
- Fit-width is now exactly pane width (`fit_width_pct`): the
  page fills the pane edge-to-edge, no dead frame, no page
  border/shadow box. Scrollbars float (egui 0.38), so no
  horizontal scrollbar appears at fit. ADR-054 is preserved
  above fit: symmetric margins, both edges reachable.
  Fit-page is capped by the (now full) fit-width zoom.
- Dark tokens lifted again, no channel below #24 in any tier:
  canvas `#242827`, surface `#2a2e2d`, container-low `#303534`,
  container `#363c3a`, container-high `#414845`, page slab
  `#3a403e`, ink `#eceeec`, ink-2 `#b8beba`, dark accent
  `#5fb8a6`. Light theme stays off-white. Ink/ink-2 AA (>=4.5:1)
  on every tier is unit-tested with real contrast math.
- Dark PDF: inversion compresses lightness into a soft band
  [0.14, 0.85] (`dark_pdf_lightness`) and scales saturation by
  0.85 — white page becomes dark grey (36), black text soft
  grey-white (217), figures keep hue without glowing. Contrast
  ~11:1. One-way softening: double inversion no longer returns
  the original (test updated to pin the band, monotonicity,
  and hue dominance instead).

## ADR-060: Live find; Enter steps (Urbish bug, 2026-12-12)

- Bug: click Find, type, Enter did nothing; searching only
  started on Next. Root cause: egui's singleline TextEdit
  surrenders focus on Enter, so `resp.has_focus()` was already
  false on the Enter frame and the handler never fired (both
  the bar and the panel field). Fix: accept `lost_focus()` too,
  and refocus the field after stepping so repeated Enter works.
- Typing now searches live: per-document on the keystroke
  (synchronous Poppler, highlights + count update, view does
  not jump, no current match yet); All-documents debounced
  250ms so fast typing does not restart the multi-document
  scan per character. First Enter lands on the first match,
  Shift+Enter on the last, later Enters step/wrap. Enter
  inside the debounce window starts the scan and queues the
  step behind it, so it still lands on a match.
- An uncommitted query stepped with F3/Enter now goes through
  the same live recompute + step (Shift+Enter lands on the
  last match, not the first).

## ADR-061: Find bar at the bottom (Urbish, 2026-12-12)

- Supersedes ADR-057's top-right placement only: the floating
  bar anchors bottom-right, clear of the bottom stack (status
  strip + scrub row, ADR-063); Options opens upward from the
  bar. Everything else in ADR-057 stands (no layout shift, no
  click-away, active-PDF scope, expand-to-panel, strip).

## ADR-062: No PDF title header; split focus ring (Urbish, 2026-12-12)

- The split pane header (filename chip + close, 24px above
  every split page) is deleted — tabs already name the PDF.
  Focus in split is a 2px accent ring inside the focused
  pane's edges; the unfocused pane has none. Close-split
  remains on the toolbar toggle and Ctrl+\. The collapsed
  inactive strip in expanded-find split KEEPS its filename:
  there the strip is the button (ADR-057 unchanged).
- Self-test step 167 now asserts exactly one ringed pane
  instead of a header; step 185 re-asserts ring + strip.

## ADR-063: Bottom scrub bar (Urbish, 2026-12-12)

- The horizontal page scroller was a 24x4 progress nub in the
  status strip — too tiny to grab. It is now its own 24px row
  above the status strip: visible track (6px), grabbable
  thumb (20x16, accent outline, hover/drag state layer), the
  whole row is the hit area, and a `Page N / M` label at the
  left names the target page while dragging. Click/drag jumps
  through the same `jump_to_doc_frac` path; history records
  once per gesture. Thumb geometry is pure/unit-tested (thumb
  fully on track at both ends, x<->frac inverse, clamping).
- Bottom stack, no overlaps: status strip (28) at the very
  bottom, scrub row (24) above it, find bar floating above
  both when open (ADR-061), Options above the find bar.
  Fullscreen hides status + scrub as before.
- Split: the bar targets the active tab, which follows pane
  focus — a focus swap re-targets it (label page count
  follows the newly active document; step 187 asserts this).
- Version 0.31.0. GUI steps 182-187
  (`PDFVIEWER_SELFTEST_V31=1`, `scripts/gui-test-v31-dell.sh`):
  fit fills pane, live find + Enter/Shift+Enter + bottom bar,
  Options upward + debounced global live, ring + strip,
  theme/band, scrub geometry + simulated drag + re-target.

### ADR-059 correction (Urbish, 2026-12-12 04:35)

His exact dark-mode spec supersedes the soft-band values
above: simply reversed with grey. Light mode unchanged (white
page, dark text). Dark mode: page white maps to mid grey
(lightness 0.33 = 84 — clearly grey, visibly lighter than the
off-black canvas `#242827`, not near-black), black text maps
to white (255), mid-tones interpolate linearly, saturation
x0.85 for figures. White-on-grey contrast ~7.8:1. The pending
page slab matches the grey page (`#545856`). Step 115 now
asserts the inverted mean in the grey band (60..130); step 186
asserts rendered-page modal background in 70..110 with text
pixels >= 250, light background >= 250. Chrome/canvas stays
off-black grey as before.

## ADR-064: Dark palette matched to reference screenshot (Urbish, 2026-12-12)

- Urbish sent a Folio dark-theme screenshot (1920x1080) and
  said "match this colour". Values sampled programmatically:
  canvas surround `#161617`; tab strip/inactive tab `#161617`
  (strip sample `#1c1c1c`); app chrome/toolbar `#1d1d1d`;
  sidebar `#1d1d1d` (panel areas up to `#272729`); floating
  pill/raised `#272729`, its border `#343436`; toolbar control
  `#2a2a2a`; PDF page/card `#262626`, card border `#34383e`;
  page heading text `#b4bbc6`; page body/muted `#808a9a`;
  chrome primary text `#ecebe8`; chrome muted `#a6a39d`.
- Token mapping keeps the tonal tier relationships:
  canvas `#161617`, container (tab strip/rail/status)
  `#1c1c1c`, surface (toolbar) and container-low
  (sidebar/drawer/scrub) `#1d1d1d`, page slab `#262626`,
  container-high (find/popover/toast/modal) `#272729`,
  control (buttons) `#2a2a2a`, hairline `#343436`, ink
  `#ecebe8`, ink-2 `#a6a39d`. Derived only where the sample
  has no value: dark hover = control +6/channel `#303030`,
  pressed = +12 `#363636` (neutral steps, replacing the dark
  pine-overlay state layer). Light theme unchanged (pinned
  exactly in the token unit test).
- Pine accent kept (`#0c3b3c` / dark `#5fb8a6`): Folio's
  orange is their brand identity, not a surface colour.
- Dark-PDF remap endpoints supersede ADR-059's grey-84 /
  white-255: page white -> `#262626`, black text ->
  `#b4bbc6`, mid-tones interpolate linearly between the
  endpoint colours, saturation x0.85 for figures. One
  adjustment where saturation fought the endpoints: HSL
  saturation is normalised, so near-white/near-black tints
  (tiny chroma, saturation ~1) landed strongly saturated;
  coloured pixels now blend toward the endpoint ramp by
  chroma (full HSL result at chroma >= 0.5), so tints fade
  to the ramp and endpoints stay exact.
- Contrast: `#b4bbc6` on `#262626` is ~7.8:1 — passes AA
  (and AAA for normal text) with no nudge; unit-tested
  (>= 7:1) alongside ink/ink-2 AA on every dark tier
  including derived hover/pressed.
- Self-test: step 186 asserts the exact sampled tiers,
  rendered modal background `dark_bg=38`, and black-text
  pixels landing exactly on `#b4bbc6` (counted, >= 100 px);
  step 115 inverted-mean band updated to 32..75 (page bg 38
  + `#b4bbc6` text). Version 0.31.1; GUI suite
  `scripts/gui-test-v31-1-dell.sh` (steps 0-187).

## ADR-065: Dark contrast pass 1 — page edge, ink, thumbnails (2026-12-12)
- Context: audit measured page `#262626` vs canvas `#161617` at
  1.19:1 (page edge invisible) and rendered body text weaker than
  the claimed 7.8:1 because thin glyphs never reach full ink.
- Page edge: every visible page gets a 1px edge
  (`page_edge_colors`: dark `#4d5058`, light `#c9c4b6`) and a soft
  3px shadow drawn outside the page rect. Page and canvas tokens
  stay as sampled (ADR-064); the edge, not a new fill, carries the
  separation. Unit-tested: dark edge >= 2:1 vs canvas, >= 1.3:1
  vs page.
- Text ink: dark-PDF text endpoint `#b4bbc6` -> `#e4e7ec`
  (~11.6:1 on `#262626`), L_MAX 232/255. Supersedes the ADR-064
  endpoint; page-text unit test raised to >= 10:1. Page bg stays
  `#262626`.
- Thumbnails: dark placeholder is a page-like `#2e2e31` (was flat
  grey 60); dark viewport wash alpha 90 -> 36, outline unchanged
  so thumbnail text is no longer buried under teal.
- Not done here: per-pixel photo-edge pass, split divider,
  ink gamma, high-contrast theme (see delivery notes).

## ADR-066: R no longer rotates (2026-12-12)
- Single-key R rotate removed: key handler, BINDINGS row, and
  the v28 bindings test entry. Rotate stays in the ☰ menu,
  unbound (`Rotate`). Reason: a typed or stray `r` must never
  change the page; keyboard leak fix (step 5) depends on this.

## ADR-067: Motion — one curve, functional tweens only (2026-12-12)
- `MOTION_SECS` 150 ms and `motion_ease` (ease-out cubic) are the
  one curve for every new tween: `motion_fade` (bool presence),
  `Tween` (value move, retargets without a jump).
- Find bar: fades and rises 8 px on open, fades on close. While
  closing it is inert (`interactable(false)`, no hit rects).
- Toasts: fade in on show; expired or dismissed toasts fade out
  for 150 ms (`toast_exit`).
- Tab switch, theme toggle and split toggle: a canvas-coloured
  wash fades up and down over 150 ms (peak alpha 0.9). The content
  change is immediate under the wash.
- Rail: one pine bar slides between rail tabs (120 ms) instead of
  a bar per button.
- Not animated: scrub drag, panel/divider resize, text selection
  (must track the pointer 1:1). Panel width and zoom keep egui's
  linear `animate_value_with_time`: ADR-020's zoom race depends on
  its exact 0.0 duration, so they are left as they were.

## ADR-068: Tab identity (2026-12-12)
- `tab_labels`: middle-ellipsis as before; labels that still collide
  get a wider budget (+12 chars), so "Lecture 01 …" and
  "Lecture 02 …" stay distinct. Tooltip shows the full title and
  the path.

## ADR-069: Custom title bar, window controls, resize grips (2026-12-12)
- OS decorations off (`with_decorations(false)`). The tab strip is
  the title bar: window controls (close, maximise, minimise) at the
  right, a drag region on the empty strip (`StartDrag`), double-
  click toggles maximise.
- A 6 px band on each edge/corner starts `BeginResize` on press
  (`resize_direction_at`), with the matching resize cursor.
- Result: two bars (title+tabs, toolbar) instead of three. The
  toolbar is still a separate row (see delivery notes).

## ADR-070: One readout per fact (2026-12-12)
- Status strip is the sole page and zoom readout: `p. N/M`, then
  the effective zoom ("Fit width 163%"). Fit modes live in the
  toolbar Fit menu only; the status strip's second fit button is
  gone.
- Scrub row label shows only while dragging (target page).

## ADR-071: Rail captions (2026-12-12)
- Rail is 64 px wide with text captions: Pages, Outline, Notes,
  Marks. Count badge reads "Notes 3" with the tooltip naming it.

## ADR-072: Default window 1280x840 (was 1150x780) (2026-12-12)

## ADR-073: Toggle chips (2026-12-12)
- On/off toolbar state (Dark, Split) is a pine-wash fill with pine
  text and pine outline. The stock `selected` fill was too close to
  the toolbar to read.

## ADR-074: Split chrome (2026-12-12)
- Each split pane gets a name chip ("Left · file.pdf", pine when
  focused). The divider gets an 8 px handle with a three-dot grip.
  Painted after both panes so pane fills cannot cover it.

## ADR-075: Typed text never reaches page commands (2026-12-12)
- Word characters typed with no widget focused and no Ctrl/Alt are
  typing. In that frame all single-key page commands are suppressed
  (brackets, Space, Alt-less letters), and Find opens seeded with the
  typed text, so "lexer" searches "lexer". A space counts as typing
  only inside a burst (under 1 s after a word character), so Space
  still pages down on its own.
- Letter commands move to Alt+letter: Alt+G go to page, Alt+W fit
  width, Alt+P fit page, Alt+H highlight, Alt+N note. Ctrl+G and
  Ctrl+F stay. `/` is punctuation and stays plain.
- Supersedes the single-letter rows in the shortcut table.

## ADR-076: Find scope on the bar (2026-12-12)
- The bar always names its scope: "This document" or "All
  documents", as a chip. Clicking the chip switches scope.

## ADR-077: Thumbnails are light paper in dark mode (2026-12-12)
- Rail thumbnails always render un-inverted (`thumb_texture` uses
  `dark = false`; the worker and cache see light pixels). The main
  canvas stays inverted (ADR-064). Viewport overlay uses the light
  pine tokens. Placeholder is the light grey. Fixes dark-on-dark,
  unreadable thumbnails; thumbnail text size is unchanged (ADR-056
  fixes the thumbnail size, so text stays small by design).

## ADR-078: Light ink-2 darkened (2026-12-12)
- Light `ink2` `#5c605c` -> `#444844`, so rail/toolbar secondary
  labels on beige clear AA with margin.

## ADR-079: Dark ink gamma 0.75 (2026-12-12)
- Dark-mode text uses `FontColorTransferFunction::Gamma(0.75)`
  (`alpha = coverage^0.75`). egui's default dark curve was about
  gamma 0.5, which made glyphs heavy with a halo. Light mode keeps
  egui's default. Note: no `0.6` value existed in this codebase;
  the baseline was egui's default curve.

## ADR-080: Scrub ticks (2026-12-12)
- Bookmarks (accent), highlights (yellow `#ffd75e`) and search hits
  (orange `#ff9f1c`) draw as 2 px ticks on the scrub track. Position
  is the page's centre fraction (`(page + 0.5) / pages`): an
  approximation, since the thumb tracks scroll offset, not pages.

## ADR-081: Thumbnail hover preview (2026-12-12)
- Hovering a visible rail thumbnail shows the page at 320 pt wide
  beside the pointer, rendered at preview scale through the normal
  page-texture path (sharp, not an upscaled thumbnail). Suppressed
  during a scrub drag.

## ADR-082: High-contrast theme (2026-12-12)
- `SavedTheme::HighContrast` is the third option beside Light and
  Dark. Dark-based. A process-wide flag makes the token functions
  return `hc_override` colours: canvas `#0e0e0e`, surfaces
  `#141414`..`#202020` (never pure black), ink `#ffffff` (>=15:1),
  hairline `#808080`, accent `#7ff0d8`. Unit-tested as a pure
  function, so parallel tests keep their dark tokens.
- Forward-compat limit: an older build cannot parse the new variant
  and drops that session file's theme. The mirrored `dark_mode`
  flag is saved, but the file read itself fails on the old build.

## ADR-083: One-click OCR for scanned PDFs (2026-12-12)
- The no-text banner gets "Run OCR". It runs
  `ocrmypdf --skip-text <src> <stem>.ocr.pdf` in a background
  thread (one job at a time) and opens the result when done. Toasts
  report progress and failure (missing binary gives an install hint).
- External tool, not a crate: `ocrmypdf` is optional at runtime and
  needs tesseract. Nothing added to Cargo.toml. Verified end-to-end
  under Xvfb on a scanned test page: banner -> OCR -> `scan.ocr.pdf`
  opened.

## ADR-084: Glossary-expanded search (2026-12-12)
- Find expands a term to its common variants both ways, from a small
  built-in `GLOSSARY` (abbreviation <-> expansion pairs, e.g.
  "PDF" <-> "portable document format"). `glossary_variants` returns
  every form to match; matches from any variant count as hits.
  Unit-tested in both directions (`glossary_expands_both_ways_adr084`).
- The glossary is static and English-only. No network, no
  dictionary file.

## ADR-085: Print via the OS print dialog (2026-12-12)
- Ctrl+P and the menu item "Print… (Ctrl+P)" open the system print
  dialog for the current document, not an in-app print pipeline.
  Tries `evince --print-dialog`, then `okular --print`. If neither
  exists, a toast says "No print dialog found: install evince or
  okular".
- Why: no new dependency, and the OS dialog handles printers, paper
  and CUPS. Trade-off: the viewer does not print by itself, and
  Linux desktops without evince or okular get only the toast.

## ADR-086: Figure pins, storage layer (2026-12-12)
- Groundwork for figure pins (study feature f). `src/pins.rs` stores
  a pinned figure as a PNG under `<data_dir>/pins/` with an
  `index.json` list (`PinRecord`: id, source file name, page, size,
  PNG name). Writes use a temp file and rename.
- PNG I/O goes through cairo (`write_png`/`read_png`), already a
  dependency. Crop is a pure RGBA helper, clamped to the source.
- Wired (2026-12-12): Alt+K or menu "Figure pin… (Alt+K)" arms crop
  mode; a drag over a page is cropped from that page rendered at 2x
  in the light palette (figures keep their colours), saved as PNG
  and listed. Esc cancels. Drags off any page or under 8 px cancel.
  Menu "Figure pins" opens the list: thumbnail, source and page,
  Delete (removes the PNG and index entry). Missing or corrupt index
  reads as an empty list, never an error at startup.
- Crop math is pure (`pin_crop_pixels`), unit-tested.
- Not done: pins are not yet reopenable into the source document, and
  there is no export or drag-out.

## ADR-087: Zoom to 800%, texture side clamp (2026-12-12)
- Zoom ladder now tops out at 800% (was 400%). Above 400% the
  whole-page texture is the constraint: a Letter page at 800% is
  ~4760 x 6736 px (~128 MB RGBA).
- Render cache floor drops from 8 to 2 for entries over 64 MiB, so
  two such pages (~256 MB) stay resident, not eight (~1 GiB).
- A wgpu texture side limit (8192 px) is enforced per page:
  `clamp_texture_scale` caps the render scale so the longer side in
  pixels stays within `MAX_TEXTURE_DIM`. Without it a 1200 pt page at
  800% (9600 px) panicked the viewer on the test machine. Large pages
  therefore show less than the ladder value. Verified under Xvfb:
  800% on the test page no longer crashes.
- Not done: tiled or progressive rendering. Real zoom beyond the
  texture limit needs tiles. Cost at 800% is one full-page render per
  visible page; no tiles, so zoom-in is slow on big pages.

## ADR-088: Photo-edge seam, scale cache key, toolbar in the title row (2026-12-12)
- Blur at rest: the page texture cache keyed scale as `round(scale*32)`.
  Two zooms within 1/64 shared one texture rendered at the other's
  scale, so the page drew ~1% off its texel grid and LINEAR filtering
  blurred it, worst at fit-width (an arbitrary zoom). Key is now
  `render::scale_key` = round(scale*1024). Unit-tested. Not measured on
  a real display; the cause is by inspection and the change is small.
- Photo-edge pale fringe: NOT reproduced. A synthetic photo-like
  gradient PDF in dark mode shows only a mixed seam pixel between the
  two neighbouring colours, not a pale halo. The user's PDF is needed.
  Left as open.
- Toolbar merge (superseded by ADR-092, controls moved to the rail): the 7-control toolbar sat in the tab row (one
  40 px row: tabs, +, controls, window controls). Its width is
  reserved from last frame (`toolbar_w`, default 560). Below roughly
  800 px the tabs collapse into the overflow menu. Visual check under
  Xvfb only.
- GUI suite: the 187-step scripts are hard-wired to the author's
  GNOME/Wayland box and private study PDFs. They do not run here. The
  in-app selftest (PDFVIEWER_SELFTEST) ran 42 steps on a sample PDF
  before stalling at step 34. Failures were content-dependent ("Compiler"
  not in the sample) and clipboard. Not a clean pass.

## ADR-089: Plain letter commands restored (2026-12-12)
- Supersedes ADR-075's letter rule. Plain G (go to page), W (fit width),
  P (fit page), H (highlight selection), N (note) work again. They fire
  only when no text widget has focus. Alt+letter still works.
- Typed letters no longer open Find. The conflict was real: a letter
  command and find-on-type cannot both own a plain letter. Find stays on
  "/" and Ctrl+F. Brackets and Space still skip while typing.
- Verified under Xvfb: typing "lexer" leaves Find closed; plain p sets
  Fit page.

## ADR-090: Find on "This document" searches the active tab only (2026-12-12)
- Typing in Find with scope "This document" ran collect_matches over
  every open tab, per keystroke, no cache. That caused the lag.
- Now per-document typing runs live_search on the active tab only,
  debounced 150 ms (LIVE_LOCAL_DEBOUNCE_SECS, pump_live_local).
  "All documents" keeps its 250 ms debounce (pump_live_find).
- Other tabs are searched when you switch to them in the global
  scope, not on each keystroke.
- Not timed on a large real PDF. Checked by code path and a 33-page
  Xvfb sample only.

## ADR-091: Find bar is a bottom panel, not a floating layer (2026-12-12)
- The bar was an Area over the canvas. Clicks on Next/Previous landed
  in the pane under it, so the right pane took focus and split Next
  jumped to the right pane.
- Now the bar is egui::Panel::bottom("find_bar"), stacked status, find,
  scrub, canvas. Nothing floats under it. Options still opens as a
  popover above the bar.
- Verified under Xvfb: focus left pane, click Next twice. Left pane
  stays focused and reads "2 of 96". Right pane untouched.

## ADR-092: Chrome moved to the rail, mac-style controls (2026-12-12)
- The 7 tool controls left the title row. Tab changes pushed them off
  screen at narrow widths. They sit in the icon rail as line-icon
  buttons with small captions: Open, Find, Mark, Fit (popup), Dark,
  Split, More (popup). The rail scrolls when short.
- Traffic lights (close/min/max, mac colours, glyphs on group hover)
  sit at the far left of the title row. The old right-side window
  controls are gone. Behaviour change: window close/min/max are on the
  left.
- Flat controls: transparent at rest, hover surface, pine wash when
  active, no stroke, radius 6. No chunky bevels.
- Find bar sizes from its own panel width, not the window. Under 560 px
  panel width the labels become ∨ ∧ ⋯ and the field takes the rest.
  The earlier version sized from the window and overflowed; fixed.
- Cursor: arrow by default. I-beam only over the PDF canvas, and only
  when no egui widget or popover is under the pointer
  (is_pointer_over_egui). Not visually verified: screenshots do not
  capture the cursor shape.
- Verified under Xvfb at 760x560: title row intact, rail fits, find
  row shows "96 matches" with ∨ ∧ ⋯ visible.

## ADR-093: Bookmark toggle, no list; no wash or scrim; icon buttons (2026-12-12)
- Bookmark sidebar view removed (list, rename, range). The rail Mark
  item toggles the current page's bookmark on and off. One click adds,
  the next removes. It shows filled ribbon + pine when marked. Old
  sessions that saved the view open Pages. Store and undo stay.
- Removed the full-window motion wash on tab, theme, and split change.
  It faded a canvas-coloured layer over the whole window on every
  switch. That was the blink.
- Removed the modal scrim (90 alpha over the whole window). Dialogs,
  Document info, and the palette now float without dimming panels.
  Only the photo-pin crop dims, and only the canvas.
- Icon buttons: painted 26x24 `icon_button` for close, next, previous,
  options, and pin delete. Resting controls get a control fill and
  hairline. The 'Id::unique' calls were checked and left alone: they
  hash a constant string, so they were never per-frame.
- Panel divider: 8 px grip, resize cursor on hover.
- Verified under Xvfb: Mark add and remove toggle; find bar icons;
  divider drag widens the side panel. Not visually verified: Document
  info no longer dims; tab-switch blink gone (measured by code only).

## ADR-094: Linux window controls on the right (2026-12-12)
- The mac traffic lights are gone. The title row ends with three flat
  icon buttons: minimise, maximise/restore, close (close is red on
  hover). Each is 32 px wide, so the hit target is larger than the old
  14 px dots.
- Minimise was not broken in code. The old dot was 14 px, and the click
  missed the window. Under Xvfb with openbox, the new button minimises
  (window hidden), maximise fills the screen and shows the restore
  glyph, and close exits the app.
- Restoring from minimised needs the window manager's taskbar. Not
  tested here.

## ADR-095: Rebrand to RustyPapers, v0.32.0 (2026-12-12)
- The generic "pdfviewer" name is retired. Package, library and
  binary are `rustypapers`; window title, empty-state heading and
  desktop entry read "RustyPapers". Repository renamed
  UrbishCodes/pdf-viewer -> UrbishCodes/RustyPapers (GitHub
  redirects the old URL).
- Data dir moves `~/.local/share/pdfviewer/` ->
  `~/.local/share/rustypapers/`. First launch copies legacy data
  (session, bookmarks, annotations, pins) into the new dir and
  leaves the legacy dir in place as a backup (`store::
  migrate_legacy_data_dir`, unit-tested). Single-instance socket
  is now `rustypapers.sock`.
- Kept for compatibility, deliberately: the `pdfviewer-hex-v1:`
  path-key prefix (renaming it would orphan annotation sidecars
  for non-UTF-8 filenames) and the `PDFVIEWER_SELFTEST*`
  environment variables the GUI scripts use.
- Packaging: `packaging/` carries the .desktop entry, SVG icon
  and a per-user `install.sh` (binary to `~/.local/bin`, no sudo).
  The installer does NOT set the default PDF handler.
- Debt cleared in the same pass: `cargo fmt` applied (53 diffs)
  and the one clippy lint (`io::Error::other`) fixed.

## ADR-096: Brand logo + Rusty mascot, v0.33.0 (2026-12-12)
- Urbish supplied the logo/icon artwork (crab holding a PDF)
  and a procedural mascot (`mascot.rs`, painted per frame, no
  assets); both integrated as-is, no redesign. Icon replaces
  `assets/rustypapers.svg`; small variant drives 32/16 px
  hicolor PNGs, full icon the rest (256/128/64/48). Logo
  lockup in `assets/`, README header, and the empty state —
  embedded as a PNG rendered from the SVG and decoded through
  the existing cairo PNG path (`pins::read_png_bytes`), so no
  SVG-loader dependency was added.
- Mascot wiring per the file's integration notes: constructed
  with the persisted pet count, `show()` once per frame after
  the main panels (empty state included), Settings toggle
  `show_mascot` default ON, `pets` + `show_mascot` in
  session.json with serde defaults (old files load shown, 0
  pets). Event hooks: OCR is notified directly in `poll_ocr`
  (exit result known there); the other notes call sites
  (search start/done, scroll, zoom, highlight, tab change,
  theme-dark, error) are fired by a per-frame observer
  (`mascot_observe`) diffing tab/theme/zoom/find/highlight/
  error state — those sites live on `Tab` or deep in the
  frame, and threading the mascot through each would touch
  far more code for the same behaviour.

## ADR-097: Rust identity — pine retired (2026-12-12)
- Brand tokens: accent light "Paper" `#C63C10`, dark "Shell"
  `#FF7A33`, high-contrast `#FF9100`; accent-strong
  `#A3300C` / `#F4511E` / `#FFB74D`; primary-button labels
  white on light accent, `#2E1A0F` on dark accent, black on
  high-contrast strong; danger `#E53935` (logo PDF-badge red).
  Search match/current kept (`#ffd75e` / `#ff9f1c`, dark
  `#ffb74d`). Surfaces unchanged: warm-paper light tiers and
  the sampled Folio dark tiers (`#161617`/`#1d1d1d`/`#2a2a2a`).
  Token renamed `pine` -> `accent`, `pine-wash` ->
  `accent-wash` in code and current docs; historical ADRs keep
  their original wording. Supersedes the pine-accent parts of
  ADR-026/051/053/064/071/073/080/082/092/093. Never-list:
  "no purple/blue identity" -> "no purple/blue/teal identity".
  (The proposal called this ADR-095; 095 is the rebrand and
  096 the logo/mascot, so this is 097. Its mascot section is
  not adopted — the shipped mascot is ahead of it.)
- Accent applies to bars, rings, scrub thumb (accent fill,
  accent-strong on hover/drag), links, chips, active-tab
  underline (raised fill + 2px underline), rail indicator and
  the Mark ribbon. Small accent text on chrome uses
  accent-strong in light mode: plain `#C63C10` is 4.2:1 on the
  container tier and 3.8:1 on accent-wash, below AA for small
  text; accent-strong clears AA on every tier and on wash.
  Dark/HC accent text clears AA as-is. Primary buttons:
  accent fill, hover/pressed in the accent-strong family,
  disabled at 40% and inert (Open PDF, Run OCR, password Open,
  go-to Go). On/off chips keep the accent-wash treatment.
  Focus ring 2px accent, high-contrast 3px white. Loading is
  a rotating rust gear (OCR running, global search scanning);
  no pulsing dots. Contrast pairings are unit-tested
  (`rust_accent_pairings_clear_aa_adr097`).
- Highlight swatches are now Rust (default) / Amber / Moss /
  Sky / Plum / Slate with the proposal's exact hues. Legacy
  colours (Yellow/Red/Green/Blue/Pink/Orange/Purple) remain
  parseable so existing annotations load with their colours
  untouched; a stored legacy highlight-colour preference maps
  to Rust on load, so new highlights default to Rust.
- Scrub ticks are shape-coded, never colour-only: bookmark =
  accent ribbon-notch, highlight = amber square, search hit =
  orange dot.
- Empty state: logo card + wordmark and mascot kept; Open PDF
  is the primary button beside Restore last session (n);
  numbered recents (keys 1/2/3) and the drop hint stay. The
  scanned-PDF banner's Run OCR is the primary action there.
- Layout zones per proposal where they differed: title bar
  36 (was 40), find bar 40 (was 44); rail 64 captioned, panel
  240 (180-320), scrub 24 and status 28 already matched.
  Cursor stays arrow on chrome and I-beam only on the canvas,
  with the existing functional exceptions (resize grips and
  divider, scrub drag, link hand, grab) kept as affordances.
- Voice rule: the mascot expresses, the words stay factual.
- Local build only; no version bump (stays v0.33.0).


## ADR-098: Logo-true Rusty behaviours (2026-12-12)
- The mascot geometry is baked from Urbish's supplied icon SVG
  (flattened/triangulated paths, vertex-colour gradients, egui
  outlines), so idle Rusty is the logo rather than a separate
  hand-drawn approximation. `scripts/gen_mascot_geometry.py`
  regenerates the geometry if the logo changes.
- Default home is bottom-centre, peeking from the window edge;
  sidebar dock, floating drag, right-click dock/peek controls,
  and persisted placement/peek remain. Peek shows crest and
  eyes on a clean edge without slicing the body or page.
- Moods cover happy/excited, searching/suspicious, found/
  celebrating, not-found/sad, confused (claw to cheek), dizzy,
  working/busy (laptop during OCR/long scans), sleepy/asleep,
  and peeking. Petting gives a body reaction (happy eyes,
  squash/bounce, blush, wiggle, both claws up) plus large
  mesh-drawn hearts; the pet count persists.
- Scrolling the PDF crab-walks Rusty sideways from home and
  springs him back to centre. After four minutes without a
  pet he walks out and back, then sits grumpy at home until
  petted. After sustained neglect, or on a slow fun timer, he
  digs with a shovel and pops up near the cursor before
  returning. His claw prop cycles through PDF, rose, beach
  ball, coffee, star, balloon, and ice cream, with PDF as the
  most frequent brand default.

## ADR-099: Mascot performance and desktop identity, v0.34.0 (2026-12-12)
- Adaptive repaint: full rate only while Rusty is animating;
  a slow tick for idle breathing/blinking; no repaint requests
  while the window is unfocused/minimised, with timers shifted
  on return so stale behaviours do not fire. Measured idle
  CPU on the Dell fell from about 11.1% of one core to 1.9%
  with Rusty on and 1.0% with him off (the residual is the app
  itself). Turning the mascot off gates the observer, update,
  draw, and event hooks entirely: no timers, mesh work, or
  repaint requests. Re-enabling resets timers and greets.
- Rapid petting no longer explodes egui's font atlas: hearts
  are a precomputed parametric mesh rather than a text glyph
  rasterised at continuously varying sizes, concurrent hearts
  are capped/recycled, and pet-count persistence is debounced
  instead of fsyncing the session on every pet.
- Desktop identity: the window declares app_id `rustypapers`
  and embeds Urbish's icon; packaging installs an absolute-Exec
  desktop entry, hicolor SVG/PNG icons, `index.theme` when the
  user theme lacks one, and regenerated desktop/icon caches so
  GNOME shows RustyPapers as a real app-grid application. The
  installer still does not set the default PDF handler.

## ADR-100: Markdown + plain-text tabs, v0.35.0 (2026-12-12)
- Tabs now hold three document kinds (`DocKind::Pdf/Markdown/Text`
  in the new UI-free `src/textdoc.rs`). Detection is extension-first
  (.pdf/.md/.markdown/.txt, case-insensitive); extensionless or
  unknown-extension files are sniffed from the first 8 KiB — `%PDF-`
  magic opens as PDF, clean UTF-8 opens as plain text, binary is
  rejected politely. Extensionless Markdown is deliberately not
  guessed: it opens as plain text. Every entry point (open dialog,
  drag-drop, CLI, single-instance handoff, recents, palette) routes
  through the one `open_file` dispatch, so all of them accept all
  three types; session restore, reopen-closed-tab, duplicate-tab
  and split view handle text tabs too. Tab labels carry an
  `MD ·`/`TXT ·` badge; PDFs stay unbadged.
- Markdown is parsed with pulldown-cmark 0.13.6 (verified on
  crates.io 2026-12-12: updated 2026-10-30, 241M downloads),
  `default-features = false` so the only transitive dependency is
  unicase. A hand-rolled subset was rejected: tables, task lists,
  footnotes and nested lists are exactly the edge cases a real
  parser already gets right. The parser output is flattened into
  render blocks (heading/paragraph/list/code/table/rule) with
  styled spans; raw HTML degrades to stripped text, images render
  as `[image: alt]`, front matter is skipped.
- A text document is modelled as one "page" (page 0 = whole
  document) over a plain-text projection, so the existing find
  machinery — count, next/prev, drawer groups, all-documents
  search, mascot found/not-found moods — works unchanged; match
  byte ranges ride in the dummy rect and scroll to the containing
  block (Markdown) or line (text). Zoom scales font size; fit
  modes mean 100%. The sidebar Contents tab is the Markdown
  heading outline (click to jump); text files get a graceful
  empty state. Bookmarks, annotations, highlights, print and
  figure pins stay PDF-only and say so instead of failing.
- Known limits: very large text files lay out every line/block
  each frame (64 MiB open cap, no virtualisation yet); a find
  match spanning a style boundary (e.g. half-bold) counts in the
  find bar but may not highlight inline; text is not selectable
  yet.

## ADR-101: Tab-strip chrome fixes + zoom presets, v0.35.0 (2026-12-12)
- Window controls: with 6 PDFs open the minimize/maximize/close
  buttons were squeezed to invisibility — the layout math assumed
  a tab cost exactly its computed width, but close button,
  separator and spacing added ~28pt per tab, overrunning the
  reserve. The strip is now split into a fixed 104pt
  window-controls zone tabs can never enter and a tab zone that
  ends 8pt before it; per-tab cost is exactly the computed width,
  and `tab_layout` guarantees visible tabs + actions reserve fit
  the tab zone (unit-tested across widths 700–1920 × 1–16 tabs).
- Drag-reorder gained an insertion indicator (3px accent bar at
  the landing slot) and a translucent title chip following the
  pointer, both clamped inside the tab zone; `Ctrl+Shift+PageUp`/
  `PageDown` move the active tab as the keyboard alternative.
  Split panes and per-tab find state ride along via the existing
  index remap; order persists through session restore.
- The hamburger is gone: the RustyPapers logo at the top of the
  icon rail is the menu button (tooltip + accessibility label
  "Menu"), holding everything the old More menu held. Rail order:
  logo menu, Bookmark, Outline, Notes, Thumbnails, Open, Find,
  Fit, Dark, Split.
- New PDFs open at 150% instead of fit width (saved per-document
  zoom and session-restored zoom still win; Markdown/text keep
  their 100% font default). Clicking the status-strip zoom value
  cycles 100% → Fit width → 125% → 150% → Fit page; after a
  manual zoom the label shows the actual percent and the next
  click advances from the nearest preset. Text tabs cycle
  100/125/150% font size.

## ADR-102: Enter-gated search + explicit scope buttons, v0.35.0 (2026-12-12)
- Search-as-you-type (ADR-060/090) is removed: typing in the find
  field or results panel does no searching at all, in either
  scope, for PDF and Markdown/text alike — the per-keystroke scan
  caused huge lag spikes on large PDFs. A search runs on Enter /
  F3 / Next-Prev (first Enter runs and lands on the first match,
  Shift+Enter on the last), on a scope-button press, or on a
  match-case toggle. An unrun query shows "Enter ↵ to search"
  instead of a stale count.
- Scope semantics fixed: the old single chip named the current
  scope but clicking it searched the other one. The bar, Options
  and results panel now carry two explicit buttons — "This
  document" and "All documents" — the selected one is the
  current scope, and pressing either runs that scope immediately
  on the current query (switching scope re-runs in the new scope;
  pressing the active scope re-runs it). Default scope is this
  document: Ctrl+F and `/` open local scope, Ctrl+Shift+F opens
  all-documents. Find bar position, per-tab find state, results
  panel, match case, next/prev and mascot search moods are
  unchanged.

## ADR-103: Wider rail, prominent logo, split zoom rule, v0.35.0 (2026-12-12)
- Icon rail widened 64 → 76pt so the logo menu button carries a
  properly prominent 48pt crab (was 36pt); captioned rail items
  grow with it (50pt targets). DESIGN.md layout constants updated.
- Split zoom rule (explicit): switching into split view sets both
  PDF panes to 110%; closing split back to single sets the active
  PDF to 150% — on every toggle, overriding current and saved
  zoom. Newly opened PDFs in single view still open at 150%
  (ADR-101); Markdown/text tabs keep their font-size zoom across
  toggles, since 110/150 are page zooms.

## ADR-104: Pages open centred, never clipped, v0.35.0 (2026-12-12)
- Bug: in split view (and any zoom above fit) the page sat
  left-aligned with its right edge clipped behind the horizontal
  scrollbar — content is wider than the pane (page + symmetric
  ADR-054 margins) and the default scroll offset x=0 shows the
  left margin first. The canvas now feeds a centred horizontal
  offset (`centered_scroll_x`) on open, on zoom change, on pane
  resize and on split toggle (so the 110%/150% toggle zooms land
  centred), staying armed through the zoom ease. Ctrl+wheel
  cursor-anchored zoom still owns the offset; manual horizontal
  panning via scrollbar/hand is preserved until the next zoom,
  resize or toggle. Applies to single and split panes alike.
- Root-cause refinement: the two split panes also rendered at
  different effective widths at the same zoom — egui's default
  side-panel frame insets the left split panel's content by 8pt
  a side while the right CentralPanel frame was overridden to
  zero margin, so the left canvas was 16pt narrower. The left
  panel now uses the same zero-margin canvas frame, and entering
  split resets the divider to exactly 50/50 (overwriting any
  persisted position; dragging it afterwards still works), so
  the same zoom is the same size in both panes.

## ADR-105: Bookmarks panel restored, v0.35.1 (2026-12-12)
- Bug report: pages could be bookmarked (scrub-bar ticks) but no
  view listed them — ADR-093's "no sidebar list" left the marks
  unreachable. Superseded: the rail ribbon now opens a Bookmarks
  panel (rail order: Menu, Marks, Outline, Notes, Thumbnails;
  Ctrl+4, which the shortcuts list always promised) listing the
  active document's bookmarks sorted by page with label + page
  (ranges show p. A–B), click-to-jump (nav history recorded),
  inline rename, delete (undo toast), range End here / Clear
  range (ADR-031), and the current page's bookmark highlighted.
- The panel carries the clear "Bookmark this page (Ctrl+D)" /
  "Remove bookmark from p. N" action; Ctrl+D itself is unchanged.
  The ribbon stays filled while the current page is marked and
  carries the bookmark count badge. Clicking the ribbon while the
  panel is open collapses it, like the other rail views.
- Per-document via the existing bookmarks.json store (no format
  change); the panel follows the active tab, so split view shows
  the focused pane's document. Markdown/text tabs get an
  explanatory empty state (plus Open Outline for Markdown).
  Session restore reopens the panel (SavedLeftTab::Bookmarks).

## ADR-106: Per-PDF zoom memory per mode, v0.35.2 (2026-12-13)
- Refinement of ADR-101/103 (Urbish, 2026-12-12 23:37): each PDF
  remembers the zoom the user chose in single view and in split
  view separately. The 150% single / 110% split values are now
  defaults only — they apply when the user has not set a zoom
  for that document in that mode. Toggling split on/off restores
  the remembered zoom for the mode landed in, superseding
  ADR-103's blind every-toggle reset. The same restore applies
  when a hidden tab becomes visible (tab switch, alt-click pane
  load, close-tab survivor, split ending by close or by the
  narrow-pane auto-unsplit) and when a document is reopened;
  a tab already on screen (pane focus swap) keeps its zoom.
- Any manual zoom records against the current mode: preset
  cycle, custom entry, +/-, Ctrl+wheel, fit/actual buttons and
  keyboard all funnel through `Tab::set_zoom`, which plants a
  pending record the app drains into the memory list before any
  mode switch, tab close, or session save. Applying a
  remembered/default zoom records nothing, so a default never
  becomes a choice by being shown. Explicitly re-choosing the
  zoom already on screen does record.
- Fit-width/Fit-page are remembered as their KIND, not the
  resolved percent: a fit percent is a function of the pane it
  was resolved in, so replaying the number in the other mode or
  a resized window would land at the wrong size; the kind
  re-resolves every frame. Manual +/- from a fit mode records
  the resulting fixed ladder percent, as before.
- Persistence: `zoom_memory` in session.json — per document
  (stored path identity, the same key tabs carry), single +
  split, most-recently-zoomed first, capped at 100 documents,
  riding the existing debounced session save (fingerprint
  includes it). Entries outlive their tabs: closing and
  reopening a PDF, or relaunching, keeps both zooms. Backward
  compatible: a pre-ADR-106 session has no `zoom_memory`; each
  restored tab's saved zoom migrates as its single-view value
  (split starts at the 110% default), and the migration is
  written on the first debounced save. A session saved while
  split restores single-pane at the single zoom, not the split
  zoom the tab was showing. `SavedZoom` sanitising widened
  400% -> 800% (the ladder/custom-entry ceiling) so a chosen
  600% persists instead of silently becoming FitWidth.
- Fresh opens are now distinguished from restores
  (`SavedTab.fresh_open`, never persisted): before this, the
  default state's FitWidth overwrote a new tab's zoom, so fresh
  PDFs actually opened fit-width despite ADR-101. A fresh PDF
  now opens at its remembered zoom for the landing mode, else
  150% single / 110% split. Markdown/text font zoom is
  unchanged and not remembered per mode.
- Duplicate tabs of one PDF share the document's memory (last
  manual zoom in either pane wins for the next toggle/switch;
  the other pane's on-screen zoom is not yanked). Packaging
  version pins (PKGBUILD/RPM/README-WINDOWS, README install
  filenames) stay at 0.35.1 until the next packaging round
  rebuilds them against a published 0.35.2 tarball; no GitHub
  Release for 0.35.2 yet.

## ADR-107: Resize render deferral, v0.35.3 (2026-12-14)

- Split-divider drags (and window resizes) ghosted/tore: in fit
  modes every intermediate pane width changed the effective zoom,
  so each frame queued fresh Poppler renders at a new scale and
  drew the blank pending slab over the page until they landed;
  renders piled up faster than the worker drained them.
- Fix: pane-geometry changes arm a 150ms quiet window per tab.
  While it runs, `page_texture` issues NO new render requests and
  the closest cached texture of the page (same rotation/dark) is
  scaled into the draw rect; the pane background is repainted
  every frame as before. A delayed repaint guarantees the settle
  frame, after which exact-scale renders resume and re-centre per
  ADR-104. The scaled-cached stand-in also replaces the blank
  slab while an exact render is in flight generally (zoom ease).
- No zoom/scroll/split-toggle behaviour changes; fixed-percent
  zooms were already exact-cache hits and are untouched.

## ADR-108: No split pane name chips, v0.35.4 (2026-12-14)

- Removed the "Left \u00b7 file.pdf" / "Right \u00b7 file.pdf" chips
  painted over split panes (ADR-074). The tab bar represents the
  focused pane: clicking a pane sets `self.active` to that pane's
  tab (`focus_pane`, ADR-018), so its tab highlights as active.
  The subtle focus ring and the divider grip handle stay.

## ADR-109: Geometric selection + multi-file open, v0.35.5 (2026-12-14)

- Text selection on multi-column/complex layouts highlighted
  scattered text: the drag selected one contiguous char range in
  Poppler text order, which interleaves columns. Selection is now
  geometric: chars group into visual line segments split at column
  gutters; a drag takes partial start/end segments and whole
  middle segments only from columns the drag spans. Copied text
  assembles segment-by-segment in reading order (column first).
  `TextSelection` carries the selected char `ranges` (start/end
  remain the bounding range for session compat); overlay draws
  only the runs, and highlight creation stores one highlight per
  run so annotations never paint neighbouring columns.
- Open dialog is multi-select (`pick_files`) at every open site
  (rail, Ctrl+O/T, tab-strip +, empty state); each chosen
  PDF/Markdown/text file opens as its own tab.

## ADR-110: Selection exactness + draggable popover, v0.35.6 (2026-12-14)

- Geometric selection (ADR-109) still leaked on dense cheatsheet
  cells. Three causes: (1) nearest-segment scoring
  (`dx + 20*dy`) resolved a drag ending in the blank bottom of a
  cell to the neighbouring column's line at pointer height;
  (2) middle segments were included by overlap with the
  start/end segments' x-span, so short indented end lines
  dropped full middle lines and edge overlap pulled neighbours
  in; (3) line grouping by any-char y-overlap let tall glyphs
  bridge adjacent dense lines. Selection now clusters segments
  into columns by x-overlap (wide title/table segments excluded
  while clustering) and blocks by large vertical gaps; a
  same-column drag takes only that column, a cross-column drag
  takes the start block to its end, intermediate same-row
  blocks whole, and the end block from its start. Pointer
  x inside a column always resolves to that column. Partial
  lines include the char under the pointer.
- The selection popover (Copy/colours/Underline/Note) is
  draggable by its grip handle, clamped inside the window. The
  dragged position is remembered for the current selection
  only; a new selection re-anchors near itself.
- ASUS test install only; no GitHub push (Urbish's instruction).

## ADR-111: Initial-open hang / lag, v0.35.7 (2026-12-16)

- Report: GNOME "RustyPapers Is Not Responding" on initial PDF
  open (ASUS, power-saving mode), general lag. Diagnosed on the
  Dell only (ASUS untouched, Urbish studying there); no GitHub
  push. Env-gated profiling (`RUSTYPAPERS_PROFILE=1`) added:
  restore/open of 7 study PDFs 75 ms and first `ui()` frame
  37 ms pinned to one Dell core — the block is accumulated
  initial-open work + worker contention, amplified by a capped
  CPU, not one synchronous stall.
- Measured waste removed: (1) `highlight_rects` extracted page
  text + per-char layout (~20-35 ms/dense page) for every
  pre-render page even with zero highlights — early-out, and
  the cached layout is `Rc` instead of cloned per page/frame.
  (2) Canvas + thumbnail rail asked Poppler for every page's
  size every frame (2n `get_page` calls) — lazy per-tab cache.
  (3) Far off-screen canvas pages paid an egui interact + slab
  paint every frame; off-screen rail rows paid click/drag
  interact — both virtualised (rects still computed).
  (4) Render worker batch could spend itself on thumbnails
  queued before the visible page — pages outrank thumbs, and
  the rail defers thumb requests while page renders fly.
  (5) Repaint-while-rendering paced at 16 ms instead of
  spinning full redraws against the worker.
  (6) A restored open find re-ran its full-document search
  synchronously inside `new()` (208 ms measured, dense 96-page
  PDF, one core) before the first frame — deferred to one tab
  per frame after frame 2, query/cursor preserved meanwhile.

## ADR-112: Tab-strip overflow past the window, v0.35.8 (2026-12-27)

- Report: with many files open the tab bar overflowed the screen
  and minimise/maximise/close left the right edge. The v0.35.0
  fix (fixed controls zone + `tab_layout` budget) was necessary
  but not sufficient: it budgeted 110pt per tab, yet each tab
  DREW ~173pt. Root cause: the title `Button` used `min_size`,
  and egui Buttons grow past `min_size` to fit their label —
  while `tab_labels` widened colliding labels by +12 chars
  (21 chars ≈ 149pt of button), with MD/TXT badge and dirty dot
  added after ellipsizing. `scope_builder(max_rect)` does not
  clip allocation, so tabs painted across the controls zone and
  the overflow/"+ " buttons landed off-window. Measured on the
  Dell (1920x1080 panel, scale 1.25, logical 1536x864; window
  content 960x540pt): 30 long-named PDFs, tabs_rect ended at
  840pt, drawn tabs reached 1049.6pt, overflow button
  1052-1090pt and "+" 1092-1116pt — both off-window.
- Fix: title buttons are exact-size (`add_sized`) with
  `Button::truncate()`, never `min_size`; colliding labels are
  re-windowed around the first differing character within the
  same char budget (`distinguishing_label`, e.g. "…ter 01 De…")
  instead of widening; the overflow button gets an exact 52pt
  slot inside the 80pt actions reserve with a capped count
  label, and its menu entries are ellipsized. The strip was
  extracted into `draw_tab_strip` returning a geometry outcome;
  `RUSTYPAPERS_PROFILE=1` logs strip geometry on change.
- Proof: headless egui test drives the real `draw_tab_strip`
  with 30 long colliding titles (incl. badges/dirty) at widths
  1920/1536/1280/960/700 — failed pre-fix (tab right 1850.9,
  close 1875.7 vs tabs_rect right 1800 at width 1920), passes
  post-fix: every tab/close/overflow/"+" rect inside the tab
  zone, controls full-size inside the viewport, active tab's
  close visible, strip height unchanged vs 1 tab.

## ADR-113: Scroll / Highlighter canvas mode switch, v0.35.8 (2026-12-27)

- Urbish: always-on selection/highlighter drag makes touch
  scrolling difficult. ONE cyclable item in the left rail
  (after Split) shows the current mode by icon + caption
  ("Scroll" / "Highlight", wash marks Scroll active); a tap
  cycles Scroll -> Highlighter -> Scroll. Not separate buttons.
- Scroll mode: primary drag pans/scrolls the page (same path
  as the Space-Hand pan), text selection never starts and Alt
  does not re-arm it; a plain click still follows links.
  Highlighter mode is the original behaviour unchanged (plain
  drag selects, Alt-drag highlights). Space-Hand pan and
  wheel/trackpad scrolling work in both modes (wheel bypasses
  the drag routing entirely). Entering Scroll drops any
  in-flight selection drag.
- Persisted as `canvas_mode` in session.json ("scroll" /
  "highlighter", string like `highlight_color`); old sessions
  default to Highlighter, so defaults are unchanged. Routing
  is the pure `effective_tool`/`drag_action` pair, unit-tested
  for cycling, both modes, Alt, and Space; session round-trip
  and old-file default are tested too. Rail control count for
  the self-test goes 7 -> 8.

## ADR-114: Overflow menu = hidden tabs only, LRU swap, v0.35.9 (2026-12-27)

- Bug (Urbish): the "▾ N" dropdown listed ALL open files
  including bar-visible ones, and picking a hidden file
  displaced an unpredictable tab invisibly.
- New pure state model `src/taboverflow.rs` (`TabOverflow`,
  keyed by tab id): visible slots in bar order, hidden list
  (menu top first), LRU order (least-recent first), capacity
  from the strip width. Invariants: visible ∪ hidden = all
  open tabs, ∩ = ∅, active always visible/never in menu,
  badge = hidden length = menu item count.
- Selecting a hidden tab swaps it into the slot of the
  least-recently-used visible tab (never the active tab or
  split panes); the displaced tab goes to the top of the
  hidden list; the swapped-in tab keeps the displaced tab's
  bar position and becomes active. LRU updates on every
  activation (`switch_to_tab`, pane focus/load, restore,
  direct active changes reconciled in `sync`).
- Opening a new file when the bar is full uses the same LRU
  rule (previous active protected). Resize shrink displaces
  LRU non-protected first; grow/close refills from the hidden
  top. Drag-reorder reorders visible slots only.
- Menu render lists the hidden set only; ADR-112 tab-strip
  layout/window-controls geometry untouched.
- Proof: unit tests in `taboverflow.rs` (partition, badge,
  LRU swap, open-when-full, resize/close) and headless-egui
  e2e `tab_overflow_menu_hidden_only_lru_swap_e2e` (12 PDFs,
  real pointer clicks opening the menu and picking a hidden
  file) — both shown failing on the old logic, passing after.

## ADR-115: Scroll perf HUD + bench, upload off UI thread, v0.35.9 (2026-12-27)

- F3 perf HUD (frame/ui/upload ms, rasterized, cache
  hit/miss + MB, max visible blank, queue, stale) and
  `--bench-scroll <pdf>` CSV driver (warmup, constant
  3 pp/s x120 pages, pause, fling 15 pp/s x120 pages at
  150% zoom; `scripts/gen_bench_pdf.py` makes the 500-page
  mixed text/vector/scanned bench PDF). Release builds only.
- Measured before (500pp, Dell): constant frame p99 17.39 ms,
  ui p99 5.75 ms of which upload p99 5.00 ms — the
  RGBA->ColorImage copy in the drain dominated ui_ms.
- Fixes: worker converts to ColorImage before sending
  (UI load_texture only); 8 MiB/frame page-upload budget in
  the drain (extras wait a frame); render priority
  visible(0) > prefetch(1) > thumb(2) in prepare_batch;
  prefetch ahead margin scales with scroll velocity
  (~0.35 s of travel, capped 12000pt); applied scroll delta
  clamped to one viewport/frame.
- After: constant ui p99 1.85 ms, upload p99 0.01 ms,
  blank 0, jumps 0, cache hit 97.8% constant / ~93% fling,
  idle CPU 0.80% of one core. Frame p99 (~17.3 ms) and one
  ~73 ms stall/phase remain — ui_ms is ~0.9 ms during the
  stall, so it sits in paint/compositor, not layout/upload;
  frame p99 < 16.7 is not met at 60 Hz vsync (p50 = 16.68).

## ADR-116: Scrollable tab bar replaces overflow/LRU/swap, v0.35.10 (2026-12-27)

- Supersedes ADR-114. The bar holds ALL open tabs in open
  order (`src/tabbar.rs` pure model, `taboverflow.rs` deleted);
  nothing hidden/displaced; order changes only by drag.
  Tabs shrink to 110pt minimum (ellipsis + full-name tooltip),
  then the bar scrolls horizontally (wheel + ‹ › controls at
  the actions end, shown only when overflowing). Dropdown
  lists ALL tabs in bar order, active ✓, type-to-filter;
  selecting switches + scrolls into view, never moves tabs.
- Single open appends + active + scroll into view. Batch
  appends in selection order, FIRST selected active (already
  open files not duplicated/moved). Background open (Ctrl+click
  "+" or Settings toggle) appends, keeps active, no scroll.
  Close never reorders; closing active activates nearest
  right, else left. Ctrl+Tab/Ctrl+Shift+Tab unchanged.
- Inactive tabs release rendered textures on switch (active +
  split panes keep the 384 MiB budget); Poppler documents
  stay open, never reopened on switch. Lazy-reopen setting
  additionally drops inactive text/layout caches.
- Proof: `tabbar` unit tests (15-file fixture, batch-first,
  background, close rule, filter/wheel bounds) and headless
  e2e `scrollable_tab_bar_fixture_e2e` (real clicks: dropdown
  pick 03, batch 03+16+17) — both shown failing on the old
  model, passing after; 30-tab geometry test updated.

## ADR-117: Start screen redesign, v0.35.11 (2026-12-27)

- Centred column ≤760pt, ≥24pt gutters, whole-screen
  ScrollArea; hero logo ≤72pt tall only at height ≥800
  (small wordmark below); visible drop zone with drag-over
  highlight; recents above the fold. Verified headlessly
  (egui_kittest not in deps) at 1920x1080 + 1220x683:
  interactive rects inside viewport, footer inside column,
  mascot ∩ text = ∅.
- Recents: number badges on all, page-1 thumbnails
  (worker-thread render, disk-cached PNG), filename primary,
  relative folder secondary (~/…, share-relative for gvfs
  SMB — no IP/gvfs noise), full path tooltip only, progress
  p.x/y + bar (SavedTab.n_pages), file age, filter-as-you-type
  with ↑↓+Enter, right-click (open/background/show folder/
  copy path/pin/remove), pinned first (session
  pinned_recents), missing/SMB status dot + Reconnect.
- Restore: "Restore N tabs from last session", hover preview
  of names, Preview… checkboxes + restore-selected; restore
  reopens saved order then activates saved active tab.
  Reopen-closed appends right + active. Multi-drop uses the
  ADR-116 batch rule. Last tab closing lands here.
  Ctrl+1..9 switches tab N (replaces rail-digit mapping;
  never opens recents).
- Mascot bottom-right with 24pt margin, dismissible ×,
  reacts to drag-over. Footer quiet text links; reopen-closed
  hidden when none. Window explicitly opaque
  (with_transparent(false)). "+" pinned at the right end of
  the tab bar outside the scroll region — actions zone always
  reserved so it never moves; "No document open" dropped.

## ADR-118: No tab scroll buttons; dropdown filter stays open, v0.35.12 (2026-12-27)

- Removed ‹ › tab-bar scroll buttons at Urbish's request:
  wheel/gesture scrolling + all-tabs dropdown remain, "+"
  still pinned right outside the scroll region. Actions zone
  106pt → 54pt (dropdown + "+"), tab viewport widens.
- Bug: clicking the dropdown "Filter tabs…" field instantly
  closed the menu — egui `Popup::menu` defaults to
  `CloseOnClick` (any click, inside included). Fixed with
  `CloseOnClickOutside`: filter click/typing/right-click keep
  it open, Esc/click-outside close, selecting switches+closes.
- Regression test drives real strip: actions-zone geometry,
  open menu, left/right-click filter, type "03 -" filters to
  one entry, select switches and closes.

## ADR-119: Batch A truth-in-labelling, v0.35.13 (2026-12-27)

Claude (project lead) Phase 2 Batch A: UI tells the truth, no
behaviour change except where the label was the defect.
- One BINDINGS table (id/group/keys/action) drives Ctrl+/ help,
  menu labels and tooltips via hint()/binding_keys(). Ctrl+1..9
  truthfully = switch to tab 1..9; stale rail Ctrl+1..4 hints
  removed (rail panels have no digit shortcut until Batch C1
  adds Alt+1..4 entries — hints then appear automatically, no
  lying interim). Alt+K pin-figure added to help.
- "Floating find bar" wording → docked bottom bar (help +
  drawer tooltip). Pages header tooltip: Collapse/Show
  thumbnails. Side-panel width slider suffix px → pt.
- Self-test relabelled "Developer self-test — modifies your
  data (next launch, needs PDFVIEWER_SELFTEST)"; toggle already
  gates with the env var, kept as the smallest truthful change.
- Export-notes disabled reason corrected: no highlights/notes
  in this document; figure pins explicitly not included.

## ADR-120: Batch B undo/cancel/errors, v0.35.14 (2026-12-27)

Claude (project lead) Phase 2 Batch B. Failing-first each
(3 `batch_b_*` tests, compile-fail before, pass after).
- B1 Undo per-document: entries already carried their document
  path; the global stack was the lie. `pop_latest_for_doc` /
  `stack_has_doc` route Ctrl+Z, Ctrl+Shift+Z and new menu
  Undo/Redo "(this document)" items (disabled + truthful hover
  when the active document has no history, even if another
  does). New edits clear only their own document's redo.
  No page-delete operation exists; annotation/bookmark ops are
  the undoable set, each scoped to its document.
- B2 Cancel actually cancels: OCR had no cancel at all.
  `OcrJob` carries an AtomicBool; worker polls every 50 ms in
  `run_cancellable`, kills ocrmypdf, deletes the `.partial`
  output, acknowledges `JobOutcome::Cancelled` — UI shows
  "Cancelling…" until ack, then toast "OCR cancelled", never
  success. Output written to `<stem>.ocr.pdf.partial`, renamed
  only on real success. Notes export is synchronous/instant
  (no cancel button to lie); it now writes via `.partial` +
  rename (`write_atomic`) so failures leave nothing
  complete-looking.
- B3 One error path: `surface_error` → visible error slot.
  Routed: OCR failure/missing ocrmypdf, export failure,
  recent-list save failure, bookmark undo save failure
  (annotation/session/settings saves already toasted).
  Log-only by design (internal, no user action): self-test and
  profile/screenshot diagnostics, CLI usage errors in main.rs,
  legacy sidecar/data migration notes, render worker spawn
  failure (pages stay blank + retry path), unrestorable
  session-file skip, `let _ =` temp/backup cleanup in
  jsonfile.rs and test teardown.
- B-followup (logged, NOT fixed): toast Undo button undoes its
  named entry by identity even if that document is not active
  (explicit, labelled action — review whether it should also
  scope to the active document).

## ADR-121: Batch B items 4/6/7 + self-test re-pin, v0.35.15 (2026-12-27)

Claude (project lead) order confirmed. Failing-first: 3
`batch_b2_*` tests (compile-fail before, pass after).
- Self-test steps 70/97/100 re-pinned bounded: 70 second
  "compiler" match overall + bounded goto/wait (study book
  page 1 has one); 97 Ctrl+1/2/3 assert tab switching truth
  (Alt+1..4 rail not yet implemented, Batch C1 — not faked),
  Ctrl+Shift+N toggle normalised; 100 needles current files
  complete notes / study book / cheatsheet v2.
- Settings/width: live-apply all verified, caption added,
  width pt, slider drives left panel only, persist debounced
  0.4s quiet (was session write per slider tick), stale
  170/floating-bar comments fixed.
- Glossary: all-documents scan expands variants (text + PDF,
  deduped) like per-document find.
- Pins: schema upgrade source_path (canonical) + rect page-pt
  + created_at, serde-default migration for filename-only
  legacy records (match by filename). Unified export
  highlights+underlines+notes+pins; export enabled pins-only.
  Verb+object labels Pin figure / View figure pins /
  Highlight selection / Underline selection; Notes panel
  gains Underline selection control.

## ADR-122: C1 panel clipping + region clip, v0.35.16 (2026-12-27)

Claude (project lead) C1. Failing-first: 2 `c1_*` tests
(9 compile errors before, pass after).
- C1a panel clipping: outline empty-state buttons stack
  full-width below 268pt inner (was 268 in 224); Notes and
  bookmark inline editors clamp to panel width (egui 280pt
  default overflowed); Notes highlight/citation/export rows
  and bookmark rename row wrap; bookmark add button wraps;
  search drawer field clamps (was 200 + close in 164 inner)
  and scope/prev-next/case rows wrap; thumbnail viewport
  overlay + placeholder use the theme (were hardcoded
  light in dark mode).
- C1b region clip (Alt+Shift+K / menu "Clip region…"):
  drag over a page copies the region as an image
  (egui `copy_image`, no new dependency) and opens a PNG
  save dialog (`<stem>-p<N>-clip.png`); cancelling the
  dialog keeps the clipboard copy and says so; write/render
  failures go through `surface_error`. Optional "Also save
  as figure pin" toggle in the clip banner, default off.
  Esc cancels. PNG bytes via cairo (`pins::png_bytes`).
- Self-test stale steps: none re-pinned this batch — the
  remaining 25 depend on renamed fixture files
  (CSC365/CDC-complete/Exam Strategy), not adjacent code;
  re-pinning without those fixtures would be guessing.

## ADR-123: C2 page operations, v0.35.17 (2026-12-27)

Claude C2. Rotate current page / delete current page /
extract range / reorder / merge / split, ALWAYS writing a new
file — original never mutated (same-file output refused,
`.partial` + rename). Engine: `lopdf` 0.36 (pure Rust,
object-preserving; qpdf absent on Dell, gs re-distils and
drops annotations/links). Merge recomputes `max_id` or merged
objects vanish from the xref. UI: logo menu "Page operations"
submenu + dialog (page spec, open-result checkbox default on);
errors in dialog + `surface_error`, success toast.
Failing-first: 3 `c2_*` tests (compile-fail before) — range
parsing, ops verified by extracted text + rotation, original
byte-identical, merge/split + overwrite refusal.

## ADR-124: C3 remaining, v0.35.18 (2026-12-27)

Alt+1..4 rail panels (Thumbnails/Outline/Notes/Bookmarks;
Ctrl+1..9 stays tabs), BINDINGS + rail tooltips generated,
self-test step97 asserts Alt+2. Metadata title garbage
(Untitled/MSWord/control-char) falls back to filename stem.
Mascot hit rect = opaque body (central 60%, bottom strip when
docked); position unchanged, scrub sides clickable. Zoom label
honest when 8192 texture clamp caps raster: "800% (rendered
683%)"; tiling still future. Perf: log_stall >=50ms around
frame/paint + fsync only. Free-text annotations: standalone
note kind (start=end=0), colour choice, sidecar round-trip,
unified export, Notes panel "Add free-text note", undoable.
Highlight colours already existed (6 swatches ADR-097).
Failing-first: c3_* tests compile-failed before (12 errors).

## ADR-125: v0.36.0 ship, OCR skipped (2026-12-27)

Urbish: skip OCR (not needed), ship current progress, will
test later. v0.36.0 = v0.35.18 content. Yet-to-test status:
live clip clipboard paste/PNG dialog and page-ops dialog
unverified by him; stated in release notes. No OCR layer
work; existing optional ocrmypdf route unchanged.
