# RustyPapers — Product notes

Synced 2026-12-12 to the GLM redesign (ADR-047..052), v29 fix
round (ADR-054..056), find rework (ADR-057), v31 design
fix round (ADR-059..063), and the v31.1 colour-match round
(ADR-064: dark palette sampled from Urbish's reference
screenshot — canvas `#161617`, chrome `#1d1d1d`, page
`#262626`, page text `#b4bbc6`; light theme unchanged).

## Who
Urbish, studying for 6th-semester exams (Dec 10–27). Reads PDF notes daily.

## Jobs
- **Read:** open a PDF and read it sharp, page by page, at comfortable zoom.
  Zooming never loses your place: every zoom keeps the content
  you were reading centred (ADR-055).
- **Switch:** jump between several open PDFs without losing place or windows.
- **Find:** locate a term in one document or across all of them.
- **Return:** mark pages and come back to them later, across restarts.
- **Browse:** scan thumbnails/outline to find a page by sight.

## Screens (one screen, fixed zones)
1. **Tab strip (36)** — switch/close/reorder; tabs cap 180.
2. **Toolbar (40, 7 controls)** — Open, Find, Bookmark, Fit, Dark,
   Split, menu. Nothing else earns a permanent button.
3. **Icon rail (44) + side panel (240)** — Thumbnails (single
   column, fixed size — no density setting, ADR-056), Outline,
   Notes, Bookmarks; collapses to the rail.
4. **Canvas** — read. Paper background; fit-width fills the
   pane edge-to-edge (no padded frame); split focus is an
   accent ring, no title header above the page.
5. **Floating find bar** — browser-style at the window bottom,
   live search as you type, Enter steps matches; active-PDF
   scope by default; All documents + Match case in Options
   (opens upward), count follows the active document. Expands
   to the 320 results panel on demand (split: inactive PDF
   becomes a clickable strip).
6. **Scrub bar (24) + status strip (28)** — scrub row above
   the strip: drag the thumb to jump pages (`Page N / M`
   label, target page while dragging; targets the focused
   split pane). Status strip: page, zoom, fit, document —
   the only page/zoom readout.

## Design for the job
The canvas is the product; find floats so searching never
crushes a split pane. If a
control doesn't serve read / switch / find / return / browse, it
lives in the menu, the palette (Ctrl+K), or Settings — not on the
toolbar. Print and 6400% zoom are deferred, named as such.
