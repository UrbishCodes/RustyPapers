# User feedback — 2026-12-10 ~02:22 NPT (from his own testing on the Dell)

> **DONE — built in TASK-025 (ADR-015), verified 2026-12-10 ~03:10
> NPT, binary `c7bcac7e…`. All four items: (1) black bar — fixed,
> root cause eframe's near-black default clear color + no root
> background paint (step 54: seam exactly 8.0 at 177/260/176.7);
> (2) global off by default — fixed, only Global toggle /
> Ctrl+Shift+F open it, restore never touches it (steps 46, 60–62);
> (3) long-press-drag scrub — built, arms at 0.35s / ≤12pt
> (step 55: p.1 → p.41); (4) rail auto-follow — built,
> `scroll_to_rect` once per current-page change, gated off while
> scrubbing. Do NOT rebuild. Remaining: his eyes-on check on the
> Dell (visual confirm for the black bar + scrub feel).**

He had the current build open with 3 tabs, global search showing 172
results. Three items, folded into the Mistral round under TASK-025
(UI/UX rework) — NOT a separate effort, NOT a separate directory.
Build them with the TASK-025 worker, after TASK-024 (session restore)
lands. TEST-FIRST: reproduce each bug before fixing.

## 1. BUG — resizing the thumbnail bar leaves a black bar
When he drags the thumbnail sidebar's edge to resize it, a black
vertical bar appears. Fix the resize so the panel resizes cleanly with
no black region. (Suspect: the panel/rail background or the canvas
area behind it is not repainted/filled during the drag — check what
paints the strip the rail vacates. Verify by dragging the rail edge in
the GUI self-test, or at minimum by a headless resize + repaint check;
the visual confirm is his eyes on the Dell.)

## 2. BUG — global search must be OFF by default
Right now the global search panel opens by itself. It must stay off by
default even when he searches something — it opens only when he
searches AND then clicks Global search. (So: Ctrl+F / typing a query
is per-document search only; the Global toggle / Ctrl+Shift+F is the
only way the global panel appears. Check the startup/restore path too —
a restored session must not reopen the global panel on its own.)

## 3. FEATURE — draggable thumbnail viewport indicator
The thumbnails already show the translucent opacity layer marking
where he is in the page. Make it long-click draggable: he
long-presses/drags that overlay to scrub directly through the pages of
the PDF. (Long-press on the overlay, then drag up/down scrubs the
document — the main canvas scrolls to match the dragged position in
real time; releasing ends the scrub. Must not fight the existing
thumbnail-click-to-jump or the viewport overlay's own repaint. Add
self-test steps: synthetic long-press + drag on a thumbnail overlay,
log the page/offset before and after.)

## 4. BUG — the thumbnail sidebar does not follow the main view
When he scrolls the main PDF (say to page 9 or 10), the thumbnail rail
still shows pages 1, 2, 3 — it never scrolls to follow where he is. He
has to manually slide the thumbnail rail down before it shows his
current position with the opacity layer. Fix: the thumbnail rail should
auto-scroll to keep the current page (and the viewport indicator)
visible as he scrolls the main canvas, so the rail always follows his
position in the document. (Likely a `scroll_to_rect` on the rail's
ScrollArea for the current-page thumbnail whenever the derived current
page changes — but it must not fight the user when HE is deliberately
scrolling the rail himself to look at other pages; only auto-follow
when the main canvas moved the current page. Add self-test steps:
drive the main canvas to page 9/10, log the rail's visible range +
whether the current-page thumbnail is in view.)
