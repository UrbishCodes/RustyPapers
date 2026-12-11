# PDF Viewer — Architecture

## Stack
- **Language:** Rust (edition 2021), rustc 1.100 on the ASUS.
- **GUI:** `eframe` 0.38 / `egui` 0.38 — immediate-mode, native Wayland + X11,
  single binary, fast startup. Default renderer wgpu (Vulkan; Intel ICDs
  present on the ASUS). Fallback if wgpu fails at runtime: `glow` feature.
- **PDF rendering:** system **Poppler** (libpoppler-glib 26.11, already
  installed — the same engine Okular uses, so crispness equals Okular by
  construction) via a small hand-written FFI module (`src/pdf.rs`, ~150 lines)
  over the stable C API. See DECISIONS.md for why no poppler-rs crate.
- **Rasterisation:** `cairo-rs` 0.22 — Poppler renders into a Cairo image
  surface at `zoom × device_pixel_ratio` DPI; pixels are converted BGRA→RGBA
  for egui textures.
- **File dialog:** `rfd` 0.18 (native dialog). Fallback if it misbehaves on
  GNOME: drag-and-drop + CLI args already work without it.
- **Persistence:** `serde` + `serde_json` — bookmarks file only.
- **Paths:** `directories` 6 — XDG data dir for bookmarks + instance socket.

## App flow
```
CLI arg / Open button / drag-drop / single-instance handoff
        → App::open_pdf(path)
        → PdfDoc::open (FFI) → page count, page sizes
        → Tab { doc, page, zoom, search state, thumb cache, render cache }
        → egui frame: tab strip | toolbar | thumbnail rail | page canvas | status bar
        (+ bottom nav pill over the canvas, ADR-034; + per-doc find-results panel, ADR-036)
```

## Folder structure
```
pdf-viewer/
  Cargo.toml            # minimal deps, each justified in DEPENDENCIES.md
  Cargo.lock            # committed
  src/
    main.rs             # CLI args, single-instance check, eframe entry
    pdf.rs              # Poppler FFI: open, pages, render, find_text
    app.rs              # egui App: tabs, toolbar, search, bookmarks, thumbs
    store.rs            # bookmarks JSON load/save
    single.rs           # Unix-socket single-instance handoff
  tests/
    render_test.rs      # headless: render page → PNG, assert size/non-blank
  docs/                 # screenshots + crispness comparison
  PRD.md ARCHITECTURE.md DESIGN.md PRODUCT.md RULES.md TASKS.md
  DECISIONS.md TEST_PLAN.md DEPENDENCIES.md MEMORY.md README.md
```

## Architectural rules
- One window, always. Second launch hands its path to the first via socket.
- Rendering is synchronous on page/zoom change; cache up to 8 page renders
  (LRU) keyed by (doc, page, zoom). Thumbnails render lazily, only for the
  visible range (+10 around), cached per doc.
- No rendering on the UI thread for thumbnails outside the visible range.
- Poppler `PopplerDocument`/`PopplerPage` are `Send` only behind a Mutex —
  keep all Poppler calls on the main thread in v1 (no worker threads touching
  Poppler). Simplicity over parallelism for v1. Global search (v2) scans
  incrementally on the main thread (4 pages/frame) for the same reason —
  never a background thread touching Poppler.
- Bookmarks keyed by canonical file path; file content is never copied.
- `unsafe` lives only in `src/pdf.rs` (FFI) — nowhere else.
- No network access, no telemetry, no bundled assets.

## v2 additions (ADR-009)
- **Global search:** `GlobalSearchState` on the app (query, committed
  query, `Vec<GlobalResult>`, current index, scanning flag, per-tab
  cursors, totals, 500-result cap). `global_scan_step()` runs once per
  frame, 4 pages per tab per frame, reusing each tab's `run_search()` so
  per-doc highlights/counts come free. Snippets from `Page::text()` only
  for hit pages. Right panel (`Panel::right("global_results")`) groups
  results by document in tab order.
- **Viewport geometry:** the canvas stores per-tab `ViewportGeom` (page
  rects in content coords + visible y-range) each frame; the left rail
  reads the previous frame's geometry and draws the translucent pine
  overlay over the visible fraction of each thumbnail.
- **Animation:** zoom target eased with
  `Context::animate_value_with_time(id, target, 0.15s)`; scroll/jump
  easing is egui's built-in `ScrollArea::animated` (default). Pre-render
  margin 1800pt (≈ 2 pages each side); pixel snap gated on velocity <
  0.05 AND no wheel delta AND no programmatic scroll in flight.

## v2.1 additions (ADR-010)
- **Wheel acceleration:** per-tab `ScrollGain` (energy 0..=1 + last gain);
  each frame the canvas reads the raw wheel events (`InputState.raw.events`,
  `Event::MouseWheel`, normalised to notches) and steps the gain, then
  scales `InputState.smooth_scroll_delta` via `input_mut` before the
  canvas `ScrollArea` consumes it — only while the pointer is over the
  canvas. egui's own wheel physics, animations and snap gate are untouched.
- **Autoscroll:** per-tab `Autoscroll { anchor }` + `autoscroll_vel` +
  `scroll_offset` (synced from the area state each frame); the offset is
  fed back via `scroll_offset` while active. `goto_page` clears it; Esc
  exits it first; starting it cancels any programmatic scroll animation.
  Indicator drawn with the panel painter (circle + up/down triangles).
- **Pre-render margin:** asymmetric in the direction of travel (previous
  frame's egui velocity): 2600pt ahead / 900pt behind while scrolling
  fast, 1800pt each side at rest.
