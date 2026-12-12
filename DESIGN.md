# RustyPapers — Design

Synced 2026-12-12 to the GLM redesign (ADR-047..052), v29 fix
round (ADR-054..056), find rework (ADR-057), v31 design
fix round (ADR-059..063), v31.1 colour match (ADR-064), dark
contrast (ADR-065), R-rotate removal (ADR-066), motion (ADR-067),
tab identity (ADR-068), custom title bar (ADR-069), readouts
(ADR-070), rail captions (ADR-071), window size (ADR-072), chips
(ADR-073), split chrome (ADR-074), typed-text routing (ADR-075),
find scope chip (ADR-076), rust identity (ADR-097).
One chrome;
the pill and chrome modes are deleted.

## Brief
- **Product:** a minimal PDF viewer — one window, tabs, sharp pages.
- **Audience:** one user (Urbish), studying — many course PDFs, fast switching.
- **Mood:** calm, precise, paper-like. Quiet chrome, the page is the hero.
- **Motion:** functional only, one curve (ADR-067): 150ms fades,
  toasts, wash, panel/zoom; 120ms rail collapse and rail slide.
  Scrub, divider resize and text selection never animate.
- **Platform:** Linux, GNOME Wayland. Theme Light/Dark/Auto (Auto
  follows the system); dark mode inverts page luminance only.

## Layout zones (exact)
- Title bar = tab strip 36 (ADR-069): tabs cap 180, collision-
  aware middle ellipsis (ADR-068), overflow chevron, drag reorder,
  `+` opens the file dialog. Window controls sit at the right end
  (ADR-094): minimise, maximise/restore, close; close turns red on
  hover. The empty strip between them drags the window.
  Edges and corners resize (6 px grips).
- Title row (36 px, ADR-097): tabs, +. The 7 tool controls
  moved to the icon rail (ADR-092) so tab changes cannot push them
  out of frame: Open / Find / Fit / Dark / Split / More
  (Rotate, Export notes, Document info, Shortcuts, Settings, Print,
  Figure pin, Figure pins). Dark and Split show on/off as an accent-wash
  chip (ADR-073). Tools are not toolbar buttons: Select is
  the default drag, Alt+drag highlights, H highlights the selection,
  N notes it (ADR-089).
  Rotate has no key (ADR-066).
- Icon rail 76 (ADR-103, widened from 64): the RustyPapers logo
  menu button (48pt crab, "Menu" caption) first, then Bookmark,
  Outline, Notes, Thumbnails, a divider, then Open, Find, Fit,
  Dark, Split (line icons with small captions, ADR-092). One
  accent 3px bar slides to the active tab (ADR-067/071). Collapse
  chevron at the bottom. The rail scrolls when the window is
  short, so nothing is clipped.
- Side panel 240, collapsible to the rail, resizable 180-320
  (divider commits on release, double-click collapses), width
  persists. Outline auto-syncs and scrolls into view; Notes group
  by page. Thumbnails are a single
  column at a fixed size (150pt, ADR-056 — no density setting),
  current page accent border + viewport overlay.
- Find (40 px, ADR-097; ADR-057/060/061/076/090/091/092): scope chip "This document"
  / "All documents", then a field, count, Next/Previous, Options
  (All documents / Match case / Show results panel). The bar is a
  bottom panel between the status strip and the scrub row, not a
  floating layer, so pane clicks and Next/Previous never reach the
  canvas beneath it (ADR-091). It fades on open (ADR-067). Under
  900 px the labels collapse to ∨ ∧ ⋯ and the field takes the rest
  of the width. Typing searches live. "This document" searches only
  the active tab, debounced 150 ms (ADR-090). "All documents" is
  debounced 250 ms. Enter = next match, Shift+Enter = previous.
  Next and Previous follow the focused split pane. It survives
  scroll and zoom and closes only via x/Esc/Ctrl+F. Default
  scope is the active PDF; All-documents count names and
  reflects the active document and follows focus. The expanded
  results panel (320 right, capped so the canvas keeps 320)
  keeps per-page/per-document groups; in split view the active
  PDF takes the left working position and the inactive PDF is
  an 88pt clickable strip (filename + pages) that swaps focus.
  Closing the panel restores the prior split. Esc: Options,
  then scan-stop, then close. No click-away.
- Bottom scrub bar 24 (ADR-063), its own row above the status
  strip: target page label while dragging (ADR-070),
  visible track + 20x16 thumb, whole row is the hit area;
  click/drag jumps pages, history once per gesture. Targets
  the active pane in split, re-targets on focus swap.
- Status strip 28: sole page/zoom readout — `p. N/M` (click =
  go-to), zoom -/"Fit width 163%"/+; right: document name + pages
  (ADR-070).
- Split 50/50 (Ctrl+\), divider 25-75% with a visible 8 px handle
  and a "Left · name" / "Right · name" chip on each pane (ADR-074),
  panes under 320px
  auto-unsplit with a toast; NO title header above split
  pages (tabs name the PDF) — focus is a 2px accent ring
  inside the focused pane (ADR-062). The collapsed strip in
  expanded-find split keeps its filename (it is the button).
- Canvas grey surround (ADR-053/059); fit-width fills the pane
  edge-to-edge, no padded frame; above fit, symmetric margins
  scaling with zoom, both
  edges always reachable (ADR-054). Every zoom anchors at the
  reading position — viewport centre, or the cursor for
  Ctrl+wheel (ADR-055). Only prompts, toasts, and the selection
  popover float. At most 8 always-visible controls.
- Bookmarks (ADR-105, supersedes ADR-093's no-list rule): the
  rail's Marks item opens the Bookmarks panel — this document's
  bookmarks sorted by page, click to jump, rename/delete inline,
  current page highlighted, with a "Bookmark this page (Ctrl+D)"
  action at the top. Filled ribbon + count badge on the rail;
  Ctrl+D toggles the current page from anywhere.
- Icon buttons (ADR-093): controls with an icon only (close, next,
  previous, options, pin delete) use the painted 26x24 icon button
  with a resting fill and hairline. Text buttons keep the same
  fill and hairline, so they read as controls.
- No full-window dimming (ADR-093): dialogs and the palette float
  without a scrim. Only the photo-pin crop dims the canvas.
- Cursor (ADR-092): arrow everywhere. The I-beam shows only over
  the PDF canvas, and never over an egui widget or popover.

## Tokens
- Colour (light/dark, ADR-097 rust identity): canvas, page, ink,
  ink-2, hairline, accent — light "Paper" `#C63C10`, dark "Shell"
  `#FF7A33`, high-contrast `#FF9100` — accent-strong
  `#A3300C`/`#F4511E`/`#FFB74D`, accent-wash, danger `#E53935`,
  match `#ffd75e`, match-cur `#ff9f1c`/`#ffb74d`, select.
  Accent applies to bars, rings, scrub thumb, links, chips,
  active-tab underline, rail indicator and the Mark ribbon.
  Small accent text on chrome uses accent-strong in light mode
  so it clears AA on the beige tiers and on accent-wash
  (unit-tested); primary buttons are accent fill with white
  (light) / `#2E1A0F` (dark) / black on strong (high-contrast)
  labels, hover in the accent-strong family, disabled at 40%.
  Focus ring 2px accent (high-contrast 3px white). Loading is a
  rotating rust gear, never pulsing dots.
- Tonal surfaces (ADR-053, Urbish): never pure black/white.
  Material-style tiers — `surface`,
  `surface-container-low/-container/-high`, `on-surface`, state
  layers. Light (unchanged): off-white `#f7f5f0` with grey
  tiers `#f1eee7`/`#eae6dc`/`#e2ddd1`, canvas `#e3dfd4`, page
  paper `#fcfaf5`, hover/pressed accent overlay 8%/12%.
  Dark (ADR-064): sampled programmatically from Urbish's
  Folio dark-theme reference screenshot (1920x1080, "match
  this colour", 2026-12-12). Surfaces stay sampled-neutral;
  the rust accent (ADR-097) is our brand, not a surface colour.

  | Sampled zone | Hex | Token / use |
  |---|---|---|
  | Canvas surround | `#161617` | canvas |
  | Tab strip / inactive tab | `#161617`, strip `#1c1c1c` | container `#1c1c1c` (rail/status too) |
  | App chrome / toolbar | `#1d1d1d` | surface |
  | Sidebar | `#1d1d1d` (panel areas to `#272729`) | container-low (drawer/scrub too) |
  | Floating pill / raised | `#272729`, border `#343436` | container-high; hairline `#343436` |
  | Toolbar control | `#2a2a2a` | control; derived hover `#303030` (+6), pressed `#363636` (+12) |
  | PDF page / card | `#262626`, card border `#34383e` | page slab + dark-PDF white endpoint |
  | Page heading text | `#e4e7ec` | dark-PDF black endpoint (~11.6:1 on page, ADR-065) |
  | Page body/muted text | `#808a9a` | reference only (mid-tones interpolate to it) |
  | Chrome primary text | `#ecebe8` | ink |
  | Chrome muted text | `#a6a39d` | ink-2 |

  Dark PDF: page white -> `#262626`, black text -> `#e4e7ec` (ADR-065),
  mid-tones interpolated between the endpoints, saturation
  x0.85 for figures with a chroma fade so near-grey tints land
  on the endpoint ramp. Supersedes ADR-059's grey-84/white.
  Tab strip/rail/status = container, toolbar = surface, panel/
  drawer = container-low, find bar/popover/toasts/modals =
  container-high, buttons = control.
  AA text contrast on every tier (unit-tested).
- Type: 13 semibold / 12 / 11. Spacing 4/8/12/16.
- Radii: 4 inputs, 8 panels/popovers/toasts/modals. 12 retired.
- One elevation level.

## Components
- Selection popover: 6 swatches (Rust default, Amber, Moss,
  Sky, Plum, Slate; legacy annotation colours still load),
  Underline, Note (N), Copy, Bookmark. Toasts bottom-left,
  max 3, 5s, Undo where relevant.
- On/off chips: accent-wash fill, accent outline, accent text.
  Active tab: raised fill + 2px accent underline. Scrub ticks
  are shape-coded, never colour-only: bookmark = accent
  ribbon-notch, highlight = amber square, search hit = orange
  dot; the scrub thumb is accent-filled.
- Go-to/password: centred modals, dim scrim, uniform validation;
  password shows the filename.
- Empty state: logo card + wordmark (mascot present), Open PDF
  primary beside Restore last session (n), numbered recents
  (`name — folder · p.last`, keys 1/2/3), muted "or drop a PDF
  anywhere". A scanned PDF's banner offers one-click Run OCR
  as the primary action.
- Settings: one window — Theme, Rail, Reading (scroll
  acceleration, autoscroll speed), Advanced.
- Keyboard: one binding table generates Ctrl+/ help; Ctrl+K
  command palette. Plain letters are commands again (G, W, P, H, N,
  ADR-089), except while a text field has focus; Alt+letter also
  works. Typed letters do not open Find (ADR-075 reversed).

## Never list
- No gradients, no purple/blue/teal identity colour, no italic-serif
  display type, no emoji icons, no pulsing dots, no card-grid
  dashboard, no placeholder copy, no second toolbar.

## Page edge (ADR-065)
Pages carry a 1px edge + soft shadow (dark edge `#4d5058`, light
`#c9c4b6`) so they separate from the canvas. Dark thumbnail
placeholder `#2e2e31`; dark viewport wash alpha 36.


## Recent additions (ADR-077..086)
- Thumbnails stay on light paper in dark mode (ADR-077). Light
  ink-2 is darker (#444844) for contrast (ADR-078).
- Ink gamma 0.75 for dark text rendering (ADR-079).
- Scrub track ticks: bookmarks, highlights, hits (ADR-080),
  shape-coded per ADR-097. Hovering a thumbnail shows a 320 pt preview
  (ADR-081).
- High-contrast theme: third option, dark-based, pure white ink
  and no pure black surfaces (ADR-082).
- One-click OCR on the scanned-page banner, via ocrmypdf (ADR-083).
- Find expands glossary abbreviations both ways (ADR-084).
- Ctrl+P opens the OS print dialog (evince or okular) (ADR-085).
- Figure pins: Alt+K (or menu) crops a dragged figure to a PNG;
  "Figure pins" lists them with Delete (ADR-086).
- Zoom ladder tops out at 800%; large pages clamp to the GPU
  texture limit (ADR-087).

## Brand + mascot (ADR-096/098/099)
- Logo/icon: Urbish's crab-holding-a-PDF artwork as supplied
  (`assets/rustypapers-logo.svg`, `assets/rustypapers-icon.svg`,
  small-size variant for ≤32 px). README header carries the
  lockup; the empty state shows it on an off-white card (the
  "Papers" half is dark brown and would vanish on dark canvas).
- Rusty the crab mascot (`src/mascot.rs`): logo-true procedural
  geometry, painted with egui. Default home is bottom-centre,
  peeking from the window edge; sidebar dock and floating drag
  remain available. He crab-walks sideways with PDF scrolling,
  reacts to search, highlighting, OCR, errors and zoom, cycles
  through props, gets grumpy when neglected, occasionally digs
  over to the cursor, sleeps when idle, and counts pets.
  Settings → Reading toggles him; default on. Adaptive repaint
  keeps idle cost low, and turning him off disables timers,
  hooks, observer work, and repaint requests entirely. He is
  the one deliberate exception to the calm-chrome rule — brand,
  not UI.
- Voice rule (ADR-097): the mascot expresses, the words stay
  factual — "Restored 3 tabs", "0 matches", never cutesy copy.
