# pdfviewer

A fast, native PDF viewer for Linux — one window, many documents.
Built with Rust, [egui](https://github.com/emilk/egui)/eframe, and
Poppler (via hand-written FFI to `libpoppler-glib`, the same rendering
family as Okular, so pages are crisp).

It exists because the usual Linux viewers each miss something:
some open a new window per PDF, some render blurry, some are
heavyweight. This one keeps every document in tabs in a single
window, renders sharply, and searches across all open documents
at once.

## Features

- **Tabs in one window** — single-instance: opening another PDF
  hands it to the running window as a new tab. Tab width caps,
  overflow menu, middle-click close, drag-reorder, reopen closed
  tab (`Ctrl+Shift+T`), session restore.
- **Split view** — two documents side by side, each pane with its
  own zoom, fit mode, and scroll. Per-pane filename chip and
  focus ring; `Alt`-click a tab to load it into the other pane.
- **Global search** — `Ctrl+Shift+F` searches every open PDF at
  once, grouped by document. Per-document find (`Ctrl+F`) has a
  per-page grouped results panel ("Matching pages N").
- **Two chrome modes, your choice** — a floating bottom pill
  (page / zoom / rotate) or pane headers + status bar. Switch in
  Settings; the choice persists. Exactly one page/zoom readout
  per mode.
- **Annotations** — highlights (6 colours), underlines, notes,
  bookmarks; selection popover; undo/redo (`Ctrl+Z` /
  `Ctrl+Shift+Z`); export annotations to Markdown. Stored as
  sidecar JSON next to your documents' identity, never modifying
  the PDF.
- **Reading comfort** — continuous scrolling with lazy rendering,
  scroll acceleration, middle-click autoscroll, thumbnail rail
  (resizable, collapsible to an icon rail, density slider),
  outline/TOC with auto-sync, dark mode, fullscreen, rotate,
  password prompt for encrypted PDFs, internal links with
  back-navigation.
- **Keyboard-first** — `V`/`H` Select/Highlight tools, `[`/`]`
  page keys, `Ctrl+G` go-to page, `Ctrl+D` bookmark, `Ctrl+/`
  shortcut list, and more.

## Build & run

Requirements: Rust (stable), `libpoppler-glib` development files
(e.g. `poppler-glib` on Arch/CachyOS, `libpoppler-glib-dev` on
Debian/Ubuntu), a Wayland or X11 desktop.

```sh
cargo build --release
./target/release/pdfviewer [file.pdf ...]
```

CLI helpers: `--pages <file>`, `--dump-page <file> <page> <dpi> <out.png>`,
`--help`.

## Testing

- `cargo test --release` — 179 unit tests + 17 render tests
  (render output compared against `pdftoppm`).
- A scripted GUI self-test driver is built into the app
  (env-gated: `PDFVIEWER_SELFTEST=1`). It injects real keystrokes
  and drags and asserts 178 steps across search, split view,
  annotations, chrome modes, and more — see
  `scripts/gui-test-v27-dell.sh` and `TEST_PLAN.md`.
  `PDFVIEWER_SELFTEST_DELAY_MS=500` paces the steps so a human
  can watch the run.

## Project docs

Design and decision history live in the repo: `PRD.md`,
`ARCHITECTURE.md`, `DESIGN.md`, `PRODUCT.md`, `DECISIONS.md`
(44 ADRs), `DEPENDENCIES.md`, `TEST_PLAN.md`, `TASKS.md`.

## Status

Daily-driver quality on GNOME Wayland. Known gaps: printing is
not implemented yet (needs OS print-dialog integration), and
zoom tops out at 400% (higher needs progressive rendering).
