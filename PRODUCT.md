# PDF Viewer — Product notes

## Who
Urbish, studying for 6th-semester exams (Dec 10–27). Reads PDF notes daily.

## Jobs
- **Read:** open a PDF and read it sharp, page by page, at comfortable zoom.
- **Switch:** jump between several open PDFs without losing place or windows.
- **Find:** locate a term inside a document and jump between occurrences.
- **Return:** mark pages and come back to them later, across restarts.
- **Browse:** scan thumbnails to find a page by sight.

## Screens (one screen, five regions)
1. **Tab strip** — job: switch/close. One row, filename per tab.
2. **Toolbar** — job: operate. Open, tool switcher (Select / Highlight, V/H), find, bookmark, fit width, fullscreen.
3. **Thumbnail rail** — job: browse + bookmarks. Left side, scrollable.
4. **Page canvas** — job: read. The single point of view of the whole app.
5. **Status bar** — job: orient. File, page count, zoom.
6. **Bottom nav pill** (ADR-034) — job: navigate + zoom without leaving the page. Floating, bottom-centre over the canvas: prev/next page, page field, zoom, fit page, rotate.

## Design for the job
The canvas is the product; everything else is 40px tall or a narrow rail.
If a control doesn't serve read / switch / find / return / browse, it doesn't
ship in v1.

## Qwen round (2026-12-11)
Settings now chooses page/zoom chrome: floating bottom pill
(default) or pane headers + status bar. Sidebar collapses to an
icon rail; Bookmarks has its own rail tab; selections get a popover
(copy/highlight/underline/note/bookmark); annotations/bookmarks are
undoable with toasts.
