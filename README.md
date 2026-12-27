<p align="center">
  <img src="assets/rustypapers-logo.svg" alt="RustyPapers logo — Rusty the crab holding a PDF" width="420">
</p>

# RustyPapers

A fast, native PDF, Markdown and plain-text viewer for Linux —
one window, many documents.
Built with Rust, [egui](https://github.com/emilk/egui)/eframe, and
Poppler (via hand-written FFI to `libpoppler-glib`, the same rendering
family as Okular, so pages are crisp).

It exists because the usual Linux viewers each miss something:
some open a new window per PDF, some render blurry, some are
heavyweight. This one keeps every document in tabs in a single
window, renders sharply, and searches across all open documents
at once.

## Features

- **Tabs in one window** — single-instance: opening another file
  hands it to the running window as a new tab. Tab width caps
  (180), overflow menu, middle-click close, drag-reorder (with
  insertion indicator; `Ctrl+Shift+PageUp`/`PageDown` too),
  reopen closed tab (`Ctrl+Shift+T`), session restore. The
  window controls keep a fixed reserved zone tabs can never
  crowd out, however many tabs are open.
- **Markdown + plain text** — `.md`/`.markdown` open as a rendered
  preview (headings, lists incl. task lists, code blocks, tables,
  blockquotes, clickable links, heading outline in the sidebar);
  `.txt` opens as monospace plain text with line numbers. Both
  get find, all-documents search, scrub-bar hit ticks, and zoom
  as font size. Bookmarks/annotations stay PDF-only. Tabs carry
  an `MD ·` / `TXT ·` badge so types are obvious at a glance.
- **Single calm chrome** — the RustyPapers logo at the top of
  the icon rail is the menu (shortcuts, settings, print, pins…),
  followed by Bookmark, Outline, Notes, Thumbnails, Open, Find,
  Fit, Dark, Split; side panel + a status strip that is the only
  page/zoom readout. Clicking the zoom value cycles presets
  (100% → Fit width → 125% → 150% → Fit page). Each PDF
  remembers the zoom you chose in single view and in split view
  separately (persisted across sessions; the 150% single /
  110% split defaults apply only until you set a zoom for that
  document in that mode), so toggling split restores your zoom
  instead of resetting it.
- **Split view** — two documents side by side (`Ctrl+\`), each
  pane with its own zoom, fit mode, and scroll; the focused
  pane carries an accent ring (no title header — tabs already
  name each PDF). Entering split restores each PDF's remembered
  split zoom; leaving restores the active PDF's single zoom.
- **Docked find bar** — `Ctrl+F` / `/` searches the active
  document from a compact browser-style bar at the bottom of
  the window that never shifts the layout (split panes stay
  put, pane clicks never dismiss it). Typing never searches
  (no lag spikes); `Enter` runs the search and jumps to the
  next match, `Shift+Enter` to the previous. Explicit
  **This document** / **All documents** scope buttons run that
  scope immediately (default: this document; `Ctrl+Shift+F`
  opens all-documents). Options carries Match case and Show
  results panel; in
  All-documents mode the count always names and reflects the
  active document, following pane/tab focus. The expanded panel
  groups results by page or by document; in split view the
  inactive PDF collapses to a clickable strip.
- **Rust identity** — the crab carries the brand: rust accent
  (`#C63C10` light, `#FF7A33` dark) on quiet warm-paper / Folio
  dark surfaces, shape-coded scrub ticks, gear loading spinner.
- **Annotations** — highlights (6 colours, Rust by default),
  underlines, notes,
  bookmarks (Bookmarks panel, rail ribbon or Ctrl+4: click to
  jump, rename/delete inline; Ctrl+D marks the current page);
  selection popover, `H` highlight / `N` note /
  `Alt`+drag highlight; undo/redo; export notes to Markdown.
  Stored as sidecar JSON, never modifying the PDF; all state
  writes are atomic with a `.bak` fallback.
- **Bottom scrub bar** — drag the thumb on the row above the
  status strip to scrub from the first page to the last, with
  a `Page N / M` label naming the target while you drag; in
  split view it targets the focused pane.
- **Reading comfort** — fit-width fills the pane edge-to-edge;
  the dark theme matches a sampled reference palette (canvas
  `#161617`, chrome `#1d1d1d`, controls `#2a2a2a`) and
  dark-mode pages remap white to `#262626` and black text to
  `#b4bbc6`, figures keeping their hue without glowing. Zoom anchors at your reading
  position
  (toolbar, keyboard, and fit changes keep the same content
  centred; Ctrl+wheel zooms at the cursor), continuous scrolling
  with lazy rendering,
  scroll acceleration, middle-click autoscroll, outline auto-sync,
  theme Light/Dark/Auto, fullscreen, rotate, password prompt,
  internal links with back-navigation, scanned-PDF banner.
- **Keyboard-first** — `Ctrl+K` command palette (pages, tabs,
  outline, recents), `w`/`p` fit width/page, `[`/`]` page keys,
  `Ctrl+G` go-to, `Ctrl+P` print, `Ctrl+,` Settings, `Ctrl+/`
  shortcut list generated from the one binding table.
- **Page operations** — rotate, delete, extract, reorder,
  merge and split pages, always writing a new file; the
  original is never modified.
- **Region clip** — `Alt+Shift+K`, drag over a page to copy
  the region as an image and save it as PNG.
- **Study tools** — glossary-expanded search (including
  across all open documents), figure pins (`Alt+K`) with
  unified export of highlights, notes and pins, free-text
  notes, per-document undo, and zoom to 800%. Rail panels
  switch with `Alt+1`..`Alt+4`; `Ctrl+1`..`Ctrl+9` switch tabs.
- **Rusty the crab** — a logo-true procedural mascot pet (no
  sprites) who docks at the bottom centre or sidebar, peeks when
  idle, crab-walks sideways as you scroll, reacts to search,
  highlighting, OCR, errors and zoom, cycles through small props,
  gets grumpy when neglected, occasionally digs over to visit the
  cursor, sleeps when idle, and counts pets when clicked. Toggle
  in Settings → Reading; turning him off disables his timers,
  hooks, and repaint requests entirely.

## Install

Prebuilt x86_64 Linux packages are attached to each
[GitHub release](https://github.com/UrbishCodes/RustyPapers/releases).
None of them changes your default handler for PDF, Markdown or
text files — they only register the app and its icons; pick
RustyPapers as default in your system settings if you want it.

**AppImage** (any distro, Poppler bundled):

```sh
chmod +x RustyPapers-0.36.0-x86_64.AppImage
./RustyPapers-0.36.0-x86_64.AppImage [file.pdf ...]
```

**Debian / Ubuntu** (`.deb`):

```sh
sudo apt install ./rustypapers_0.36.0_amd64.deb
```

**Arch / CachyOS** (`.pkg.tar.zst`, or build from
`packaging/arch/PKGBUILD`):

```sh
sudo pacman -U rustypapers-bin-0.36.0-1-x86_64.pkg.tar.zst
```

**Fedora / RHEL** (`.rpm`):

```sh
sudo dnf install ./rustypapers-0.36.0-1.x86_64.rpm
```

**Tarball** (per-user install, no sudo — binary, app-grid entry
and icons into `~/.local`):

```sh
tar -xzf rustypapers-0.36.0-x86_64.tar.gz
cd rustypapers-0.36.0-x86_64 && ./install.sh
```

The `.deb`, Arch, RPM and tarball builds use your system's
`libpoppler-glib`, glib2 and cairo; the AppImage bundles Poppler.
All packages are built from the release binary by
`packaging/build-linux-packages.sh`.

## Build & run

Requirements: Rust (stable), `libpoppler-glib` development files
(e.g. `poppler-glib` on Arch/CachyOS, `libpoppler-glib-dev` on
Debian/Ubuntu), a Wayland or X11 desktop.

```sh
cargo build --release
./target/release/rustypapers [file.pdf|file.md|file.txt ...]
```

CLI helpers: `--pages <file>`, `--dump-page <file> <page> <dpi> <out.png>`,
`--help`.

## Testing

- `cargo test --release` — 282 library tests + 4 binary tests +
  17 render tests + 1 single-instance handoff test.
- A scripted GUI self-test driver is built into the app
  (env-gated: `PDFVIEWER_SELFTEST=1`). The newest scripted suite
  is `scripts/gui-test-v31-1-dell.sh` (steps 0-187); it predates
  the later chrome/mascot work and needs a refresh before it can
  serve as a release gate again. See `TEST_PLAN.md`.
  `PDFVIEWER_SELFTEST_DELAY_MS=500` paces the steps so a human
  can watch the run.

## Project docs

Design and decision history live in the repo: `PRD.md`,
`ARCHITECTURE.md`, `DESIGN.md`, `PRODUCT.md`, `DECISIONS.md`
(106 ADRs), `DEPENDENCIES.md`, `TEST_PLAN.md`, `TASKS.md`.

## Status

Daily-driver quality on GNOME Wayland. Known gaps: print is
delegated to the OS print dialog (evince/okular), zoom tops out
at 800% with whole-page rendering rather than tiling, figure pins
cannot yet be reopened/exported, and the scripted GUI suite needs
refreshing for the current chrome and mascot.
