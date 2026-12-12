# RustyPapers — Product Requirements Document

> Historical: the original v1 requirements. The current product
> is defined by DESIGN.md / PRODUCT.md and DECISIONS.md (ADR-052
> is the latest); where this file disagrees, those win.

## Product
**rustypapers** — a minimal, fast PDF viewer for Linux. One window, every PDF a tab.

## Problem
Every PDF viewer Urbish tried breaks his one core rule: each PDF must open as a
tab in ONE window. MuPDF and Papers open a new window per PDF (deal-breaker).
qpdfview does tabs but renders blurry/low-quality (removed the same day). Okular
renders crisply but is a heavyweight KDE app; he wants his own light tool that
does exactly the few things he needs and nothing else.

## Target Users
Urbish, B.Sc. CSIT student. Opens many course PDFs (CDC, E-Com, E-Gov, NET,
SE, Technical Writing), jumps between them while studying, searches inside
documents, marks pages to return to.

## Goal
Open any PDF, read it sharp, find text, bookmark pages, switch between many
open PDFs — all in one light window that starts fast.

## Core Features (v1)
1. **Tabs** — multiple PDFs as tabs in a single window. Opening a new PDF while
   the app runs adds a tab to the existing window, never a new window
   (single-instance + handoff socket).
2. **Search** — Ctrl+F in-document search, match count, jump next/previous,
   all matches highlighted on the page, current match distinct.
3. **Bookmarks** — add/remove per-document bookmarks (Ctrl+D), jump to them,
   persisted across restarts. Each bookmark carries a user-editable
   label (auto-label: the page's first text line) and can cover a
   page range ("exam material — p. 1–3", ADR-031).
4. **Thumbnails** — sidebar showing a thumbnail of every page, click to jump.
5. **Crisp rendering** — pages rendered sharp at full quality (proper DPI
   scaling, device-pixel-ratio aware). Verified visually against Okular on the
   same PDF before handover.
6. **Minimal UI** — viewer first, no clutter. Fast startup, light on resources.

## MVP
Items 1–6 above. Nothing else.

## v2 (requested 2026-12-09 17:55, after testing the scroll/zoom fix)
7. **Global search** — search one term across ALL open PDFs at once
   (toggle in the search bar + Ctrl+Shift+F). Results grouped by document
   with page + snippet; click jumps to the match in that document and
   highlights it. Incremental scan (results stream in, "searching…" state)
   so the UI never freezes, even with 5+ PDFs open. Per-document Ctrl+F
   unchanged.
8. **Smooth scrolling** — wheel scrolling glides (egui built-in smooth
   scroll), neighbouring pages pre-rendered ahead so scrolling never waits
   on a fresh render.
9. **Thumbnail viewport indicator** — translucent overlay on the
   thumbnail(s) showing exactly which part of the page is in view,
   including mid-page positions, tracking smoothly as the user scrolls.
10. **Snappy animations** — zoom eases briefly (0.15s), tab switches and
    jumps animate the scroll. Calm only: no bouncy/elastic/decorative
    motion.

## v2.1 (requested 2026-12-10 00:25, after testing v2 on the Dell)
11. **Scroll acceleration (smooth curve)** — a single wheel notch stays
    slow and precise; sustained/fast wheel input ramps the speed smoothly
    up to ~6x (2x for trackpads), with a smooth decay back when input
    stops. No sudden jumps, no overshoot past the document end.
12. **Middle-click autoscroll** — press the middle mouse button on the
    canvas to scroll hands-free: speed follows the pointer's distance
    from the press point (small dead zone = stopped), up scrolls up,
    down scrolls down. A small on-canvas indicator marks the anchor.
    Exits on a second middle click, a left click, Esc, or any jump.

## Out of Scope (v1)
- Annotations, form filling, editing, signing
- Printing
- Text selection / copy (nice later, not v1)
- Split view, side-by-side pages
- Outline/TOC sidebar (thumbnails only in v1)
- Password-protected PDF support beyond a plain prompt (open fails gracefully)
- Setting as system default handler (explicitly NOT v1 — he tries it first)

## Success Criteria
A user should be able to:
1. Launch the app (or open a PDF from Files) and see the PDF sharp on screen.
2. Open a second PDF and see it appear as a second tab in the SAME window.
3. Ctrl+F, type a word, see "n of m", jump between matches with highlights.
4. Bookmark a page, restart the app, reopen the PDF, jump back via the bookmark.
5. Click any thumbnail and land on that page.
6. Zoom in to 200% and still see crisp text, no blur.
