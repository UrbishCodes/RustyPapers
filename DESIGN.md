# PDF Viewer — Design

## Brief (Phase 1 inferences)
- **Product:** a minimal PDF viewer — one window, tabs, sharp pages.
- **Audience:** one user (Urbish), studying — many course PDFs, fast switching.
- **Mood:** calm, precise, paper-like. Quiet chrome, the page is the hero.
- **Motion:** subtle only. Tab switches are instant; no decorative animation.
  (v2: functional motion only — zoom eases 0.15s, scroll/jumps animate via
  egui's built-in smooth scrolling; see ADR-009. Still no bouncy/elastic or
  decorative effects.)
- **Layout family:** document reader — tab strip, thin toolbar, thumbnail rail,
  page canvas, status bar.
- **Platform & theme:** Linux desktop, GNOME Wayland. Light chrome by default
  (paper reader); the page canvas stays paper-white. Dark mode shipped
  2026-12-10 (ADR-026): egui built-in dark visuals + luminance-only page
  inversion (HSL, hue preserved), status-bar toggle + Ctrl+Shift+D,
  persisted per-app in session.json.

## References (what good looks like)
- **Okular** — thumbnail rail + Poppler-crisp rendering (the quality bar).
- **Evince** — minimal chrome; the toolbar gets out of the way.
- **VS Code** — tab-strip behaviour: click to switch, × to close, Ctrl+W,
  Ctrl+Tab to cycle.

## Tokens
- Canvas (page area): light `#e9e9e9`, dark `#1e1e1e`
- Page surface: white `#ffffff` (light) / `#2a2a2a` (dark), soft shadow
- Text: `#1a1a1a` / `#e8e8e8`; secondary `#6b6b6b` / `#9a9a9a`
- Accent (active tab underline, primary buttons): pine `#0c3b3c`
  (light) / `#4da89b` `PINE_LIGHT` (dark, ADR-026 — progress-bar fill,
  thumb current border, viewport overlay)
- Search highlight: all matches `#ffd75e` at ~55% alpha (per-doc);
  current match `#ff9f1c` (fill unchanged in dark; current-match outline lightens to `#ffb74d` in dark,
  ADR-026); selection `#3b7dd8` at 110 alpha (light) / `#60a5fa` at 150 alpha (dark)
- Find vs global (ADR-032): per-doc identity is pine (heading "Find in this document",
  current match teal `#4da89b` fill + pine outline, dim matches `#ffd75e`); global identity is
  amber (heading "Global search — all documents", current match orange `#ff9f1c` + amber outline,
  dim matches pale orange `#ffbe6e`). Stepping counter: "Match N of M in this document" vs
  "Match N of M across D documents" (find bar both modes, status bar global). The query carries
  across the Global toggle both ways and recomputes for the new scope.
- Type: egui default fonts, default scale. Tab labels 13px-equivalent default.
- Spacing: 4 / 8 / 12 px scale. Radii: 4px on inputs, 0 on the page itself.
- Motion: none decorative. Instant state changes only, except functional
  motion (v2, ADR-009): zoom ease 0.15s, scroll/jump easing, viewport
  indicator tracking. No bouncy/elastic motion.

## Component inventory
- Tab strip: filename label, × close button, active tab = pine underline.
  `+` button opens the file dialog.
- Toolbar: Open, Select / Highlight tool switcher (V / H, ADR-035),
  Find (Ctrl+F), Bookmark (Ctrl+D), Fit width, Fullscreen.
  Page / zoom / rotate live in the bottom pill (ADR-034), not here.
- Bottom nav pill (ADR-034): floating pill anchored bottom-centre
  over the canvas — ◀ ▶, page-number field (digits only) + "of N"
  + "N hits", zoom − / % / +, Fit page, Rotate. Semi-opaque fill +
  hairline + 12px radius + shadow (no backdrop blur in egui). In
  fullscreen it fades to 10% alpha until the pointer is over it.
- Search bar (appears under toolbar on Ctrl+F): mode heading ("Find in this document" in pine /
  "Global search — all documents" in amber, ADR-032), text field, mode-specific stepping counter
  ("Match N of M in this document" / "Match N of M across D documents"), prev/next buttons, Esc closes.
  "Results" toggle (ADR-036, per-doc only — greyed in global mode) opens the per-page results panel.
- Per-doc find results (ADR-036): right panel, "Matching pages N",
  one row per page — "Page N · M matches" in pine + the 55/100
  snippet around the page's first match, the match in pine on a
  soft pine wash. Click jumps to that page's first match. Default
  OFF (the panel would squeeze the canvas); the find bar's
  "Results" toggle opens it.
- Global search (v2): "Global" toggle in the search bar + Ctrl+Shift+F;
  right results panel grouped by document, "p. N — snippet" rows, click
  jumps to the match in that document. Toggling carries the query across
  and recomputes for the new scope (ADR-032); the status bar shows
  "Global: Match N of M across D documents" while stepping.
- Thumbnail rail: 110px-wide page images, current page outlined in pine,
  page number under each. Viewport indicator (v2): translucent pine overlay
  on the visible fraction of each thumbnail, tracking mid-page scroll.
- Bookmarks: collapsible section in the Thumbnails rail (ADR-015):
  "Bookmarks (n)" header, each row "label — p. N" (single) or
  "label — p. A–B" (range), click jumps to the start page, ✎ renames
  inline, ⇥ extends the range to the current page, – clears the
  range, × removes (ADR-031).
- Status bar: file name, page count, zoom %, render scale note.
  (v17: progress bar + click-to-edit "Page N of M" button, last in the row.
  v18: Dark/Light toggle button next to Split, Ctrl+Shift+D.)
- Empty state: centred "Open a PDF to start" + Open button. No placeholder art.

## Never list
- No gradients, no purple/blue identity colour, no italic-serif display type.
- No emoji icons — text labels and plain glyphs only (×, +, ←, →).
- No pulsing dots, no card-grid dashboard, no lorem ipsum.
- No second toolbar, no ribbon, no feature-tour popups.

## Qwen round additions (2026-12-11, ADR-037–044)
- Two chrome modes, one readout each: Bottom pill (default) or Pane
  headers + status bar. Pine accent unchanged; Qwen blue rejected.
- Grouped toolbar (menu/file, tools, navigate, view), 8px radii,
  two-tone panels, accent selection. Pane filename chips + focus
  ring. Sidebar icon rail 44pt; Bookmarks rail tab; density grid.
- Selection popover + toasts: window-fill surface, hairline, 8px
  radius, soft shadow. No gradients/emoji/pulsing dots.
