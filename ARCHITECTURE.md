# RustyPapers — Architecture

Regenerated 2026-12-11 (v0.28.0, GLM redesign). Decision history:
DECISIONS.md (ADR-001..052).

## Stack
- **Language:** Rust, edition 2021.
- **GUI:** `eframe` 0.38 / `egui` 0.38 with the **glow** renderer
  (OpenGL; the wgpu feature is not enabled — earlier docs claiming
  wgpu were wrong). Native Wayland + X11, single binary.
- **PDF:** system **Poppler** (`libpoppler-glib`, the same engine
  family as Okular) via hand-written FFI in `src/pdf.rs`
  (~2,100 lines: open, pages, render, text, search, outline,
  links, metadata). No poppler-rs crate (ADR-001).
- **Rasterisation:** `cairo-rs` 0.22 — Poppler renders into a Cairo
  image surface at `zoom × device_pixel_ratio` DPI; pixels convert
  BGRA→RGBA for egui textures. Dark mode inverts luminance only.
- **File dialog:** `rfd` 0.18. **Persistence:** `serde` +
  `serde_json`. **Paths:** `directories` 6 (XDG data/runtime dirs).

## App flow
```
CLI arg / Open / drag-drop / single-instance handoff
        → App::open_pdf(path)
        → PdfDoc::open (FFI) → page count, page sizes, outline
        → Tab { doc, page, zoom, search, caches, annotations }
        → egui frame, single chrome (ADR-047):
          tab strip 36 | toolbar 40 (7 controls) |
          icon rail 44 + side panel 240 | canvas |
          results drawer 320 (right, when searching) |
          status strip 28 (sole page/zoom readout)
```

## Folder structure
```
RustyPapers/
  Cargo.toml            # minimal deps, justified in DEPENDENCIES.md
  src/
    main.rs             # CLI args, single-instance, eframe entry
    lib.rs              # module map
    app.rs              # egui App: chrome, tabs, drawer, palette,
                        #   settings, keyboard, self-test driver
    pdf.rs              # Poppler FFI (only unsafe in the crate)
    render.rs           # render worker thread + texture caches
    session.rs          # session state + migration of old formats
    store.rs            # bookmarks JSON
    annotations.rs      # highlights/underlines/notes sidecars
    jsonfile.rs         # atomic JSON write/load with .bak (ADR-045)
    pathkey.rs          # byte-exact path identity keys (ADR-046)
    single.rs           # Unix-socket single-instance handoff
  tests/
    render_test.rs          # headless render assertions
    single_instance_test.rs # socket handoff round-trip
  scripts/              # GUI self-test drivers (Dell), build helpers
  *.md                  # PRD, DESIGN, PRODUCT, DECISIONS, TEST_PLAN,
                        #   TASKS, MEMORY, README, DEPENDENCIES, RULES
```

## Rendering and caches
- Page renders run on a **worker thread** (`render.rs`) that opens
  its own Poppler `Document`; only RGBA buffers cross the channel.
  Requests carry an epoch; stale results (zoom/jump/rotation/dark
  changed since) are dropped. Worker failure falls back to
  synchronous rendering — the viewer never hangs on the worker.
- Texture caches are **byte-budgeted** (GLM F2): a 384 MiB total
  budget, LRU capacity derived from entry size (floored at 8), a
  separate thumbnail LRU per tab. Thumbnails render lazily for the
  visible range.
- Text, search, selection, and outline stay synchronous on the
  main thread's own `Document`. Global search scans incrementally
  (pages per frame), never on a background Poppler thread.

## Persistence
- Session, bookmarks, and annotation sidecars are JSON written
  **atomically** (temp file + fsync + rename, previous copy kept
  as `.bak`; load falls back to `.bak`) — ADR-045.
- Documents are keyed by **byte-exact canonical path** (ADR-046);
  file content is never copied and PDFs are never modified.
- Old formats load and migrate: pre-v28 `chrome_mode` is ignored,
  `dark_mode` migrates to the theme, panel width clamps to
  180-320. The deleted thumbnail-density keys
  (`thumbnail_density`, `rail_density`, ADR-056) are ignored on
  load and absent from the next save.

## Rules
- One window, always. A second launch hands its path to the first
  via a 0600 Unix socket in the runtime dir (no `/tmp` fallback).
- `unsafe` lives only in `src/pdf.rs`.
- No network access, no telemetry, no bundled assets.
- Canvas is never occluded: panels and the drawer push it; only
  prompts, toasts, and the selection popover float (ADR-047).
