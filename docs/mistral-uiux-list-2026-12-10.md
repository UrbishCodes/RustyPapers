# Mistral Le Chat — UI/UX approaches every PDF viewer should have
## 2026-12-10, Think mode, 02:39 NPT

Original chat (needs his signed-in Mistral session to open):
https://chat.mistral.ai/work/22810119-23c6-4d8a-a264-24951c097e2b
(Titled "PDF viewer study features checklist".)

Run in Urbish's own browser, in the session he was already signed in to.
No credentials were typed and no account was signed in or out.
Model picker set to "Think". The model thought for 9s and answered in full.

One note from the run: the composer's rich-text field would not accept
paste, so the question was typed by key presses and one keystroke was lost —
the sent message reads "for a stdent who reads" instead of "for a student
who reads". The model understood the question and answered it in full; the
message was not resent, to avoid creating a duplicate chat.

Question asked: what are the UI/UX approaches and features that every good
PDF viewer should have — the complete list, ordered by importance, for a
student who reads and studies many PDFs and compares notes on the same
topic across several documents from different teachers.

---

## Full answer, verbatim and in order

Great brief — and your context makes this easy to prioritize, because your use case (a student cross-referencing PDFs from different teachers on the same topic) has very specific needs. Here's the complete list, most important first, tailored to a study viewer built on Rust + egui + Poppler.

### Tier 0: The non-negotiables (fail here and nothing else matters)

- Zero-jank rendering. Scrolling, zooming, and tab switching must never block on rasterization. Your background thread is right; add progressive rendering — show a sharp low-res page immediately, refine to full resolution when ready. A blank page while Poppler rasterizes at 400% zoom is the #1 feel-killer.
- Pixel-sharp text at any zoom. Re-rasterize on zoom settle; never scale up an old bitmap. Students read dense academic text for hours; blurry glyphs cause real fatigue.
- State persistence everywhere. Every document must remember: scroll position, zoom level, sidebar state, last annotation, even which tab was active — across tab switches and app restarts. Losing your place in a 400-page textbook because you peeked at another PDF is disqualifying.
- Text selection that never fights the reader. Selection must be column-aware (academic PDFs are often two-column), survive scrolling within a page, and copy with proper line/paragraph handling (hyphenation joined, no hard line breaks per visual line).

### Tier 1: The core study loop (reading → finding → marking → comparing)

- Annotations: highlights, underlines, notes. This is the biggest gap in your feature list. A student who "compares notes across several documents" needs persistent highlights and margin notes. Minimum set:
  - Highlight in a few colors (yellow/red/green/blue — keep it fixed and simple, no color pickers).
  - Free-text note attached to a highlight.
  - A one-click "all my highlights/notes in this document" summary panel, sorted by page, with click-to-jump. This panel is the notes.
  - Persistence: ideally written into the PDF (Poppler supports some of this) or, more safely, a sidecar file per document so the original is never modified. Never silently mutate the user's source file.
- Split view / side-by-side comparison. For "compares notes on the same topic across several documents," tabs alone force constant flipping. A split view (same window, two panes, each independently scrollable and zoomable) transforms the workflow: teacher A's definition on the left, teacher B's on the right. Also allow the same document open twice (two different pages of one PDF side by side). This is probably the single highest-value feature for your stated user.
- Cross-document search results that land you exactly on the match. Your global search exists; the UX that makes it useful:
  - Snippet with surrounding context (not just filename + page).
  - On jump: the match highlighted, briefly pulsing or boxed so the eye catches it; all other matches on that page dimly highlighted.
  - Next/previous match navigation that continues across documents.
  - Group by document, sort within document by page, show match counts per document.
  - Keep the search panel open after jumping; Escape or click-outside closes it.
- Keyboard-first navigation. Students' hands are on the keyboard. PgUp/PgDn, arrows, space/shift-space, Home/End, g + page number to go to a page, / or Ctrl+F to search, +/- zoom, w fit-width, numbers or Ctrl+Tab to switch tabs. Every panel (TOC, thumbnails, search, annotations) must be openable/closable from the keyboard without the mouse.
- Fast page jumping. Page-number box with live validation, g command, and thumbnails clickable. Long documents (lecture notes = 300+ slides) make this daily-use.

### Tier 2: Panels and navigation polish

- TOC sidebar behavior: synced with the current page (the open section is highlighted and auto-scrolls into view as you read), click to jump, collapsible chapters, resizable panel, remembered open/closed state per document. Fall back gracefully when a PDF has no TOC: offer a generated one from headings if detectable, otherwise show page thumbnails only — don't show an empty panel.
- Thumbnail sidebar behavior: your viewport indicator is good. Add: current page highlighted with a stronger border; auto-scroll the thumbnail strip so the current page stays visible (but only when the page changes because you scrolled the main view, never scroll the main view because you clicked a thumbnail); hover-to-preview optional; thumbnails crisp enough to recognize figures/diagrams at a glance.
- Zoom that respects reading. Fit-width as default and persistent per document; fit-page for slides; Ctrl+scroll-wheel zoom centered on the cursor, not the viewport center (this detail matters more than people expect); percentage display with 25–6400% range; a "fit width, no horizontal scrollbar ever" guarantee — horizontal scroll is the worst reading state.
- Continuous scroll as default (pages flowing with gaps), with page break indicators. Single-page mode should exist as an option (some prefer it for slides). Scrolling between pages should feel continuous, not step through discrete pages.
- Reading position indicator without the mouse: thin progress bar showing position in document; page indicator that's always visible and click-to-edit.
- Recently opened + reopen last session. Launch → everything from yesterday is back. For a study tool this is expected behavior, not a bonus.
- Rotation and page manipulation (read-only ops): rotate a page or all pages 90°, for scanned documents photographed sideways. Rotation should persist per document.

### Tier 3: Comfort and accessibility

- Dark mode with proper PDF inversion (invert luminance, keep hue) for night reading. A naive color-invert makes figures look radioactive; invert-only-luminance is the correct approach.
- Copy as citation. Selection → copy with optional "copy with page number" — students assembling notes constantly want "…quote… (Lecture 4, p. 12)". A "copy page reference" command is cheap and loved.
- Link handling: internal links (TOC, cross-references) jump in-document; external URLs open in the browser; back button / Alt+Left to return after following a link. "Go back to where I was" after a link jump is frequently forgotten by implementations.
- Open recent files per document type: drag-and-drop, file associations, opening multiple files at once into tabs (your model), and a "reopen closed tab" (Ctrl+Shift+T).
- Accessibility: keyboard access to everything, readable default font sizes in UI chrome, high-contrast selection color, respect OS font scaling. Screen-reader PDF support is largely the PDF's own tagging problem, but your UI must not add barriers.

### Tier 4: Nice to have, in order

- Export annotations (highlights + notes as Markdown or text file) — a student's final deliverable is often their notes in their own system.
- Named bookmarks vs. position bookmarks: your bookmarks are good; add optional labels and the ability to bookmark a range ("exam material: pp. 40–55").
- Find-in-page vs. global search distinction made visually obvious (different panel, different accent color), so users never wonder which one they're in.
- Per-document metadata visible: title, author, page count, file path (students manage dozens of PDFs from teachers; "which lecture was this?" matters).
- Print / export current selection — low priority for study use, but occasionally needed.
- Fullscreen / distraction-free mode (hide all panels, keep only the page and a minimal overlay on mouse move).

### What the interface should NOT do

- Never block the UI on I/O or rendering. No modal dialogs except for genuinely destructive confirmations ("discard unsaved notes?").
- Never reset zoom, scroll, or selection on tab switch. Each tab is sacred, frozen state.
- Never lose the user's place. Jumping to a search result must be one keystroke away from returning (make search-jump reversible — reuse the link-back stack).
- Never auto-hide or auto-move panels the user positioned, and never resize the reading area without user action.
- Never modify the source PDF silently. Annotations go to the PDF only if explicitly requested; sidecar by default.
- No animation that delays reading. 150ms panel transitions are fine; 500ms page-turn animations are wrong for study use. Snap, don't waltz.
- No mouse-only or hover-only affordances. If a feature exists, it has a shortcut and a visible control.
- No silent failures: if a PDF is encrypted, corrupt, or has no text layer (scanned), say so clearly in the empty state and offer what still works (viewing, rotation — and consider a note that search won't work on scans).
- Don't overload the toolbar. Students need maybe 8 visible controls: open, zoom, page number, search, TOC toggle, thumbnails toggle, annotations toggle, split view. Everything else lives behind shortcuts and menus.
- Don't differentiate per-document state you don't persist. A preference the app forgets is worse than no preference, because it teaches the user not to customize.

### One architectural suggestion

For a student tool, I'd rank your roadmap explicitly as: (1) annotations + notes summary, (2) split view, (3) search-result UX polish, (4) keyboard coverage, (5) state persistence audit — in that order. Annotations and split view directly serve the "compare notes across documents" workflow you're built for; everything else in tiers 2–4 is refinement of an already-solid base. Your existing feature set (global search with grouped results, viewport indicator on thumbnails, background rendering) is genuinely good groundwork — the gap is that a study viewer without persistent marks isn't yet a study tool.
