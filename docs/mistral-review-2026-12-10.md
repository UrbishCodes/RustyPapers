# Mistral review of the PDF viewer — full text (2026-12-10 00:30–00:44 NPT)

Chat: https://chat.mistral.ai/work/c4e37c3c-a589-44a3-90ac-b7d698f37627

> NOTE (restored 2026-12-10 ~02:50): this file was accidentally truncated
> to 0 bytes and deleted by the item-4 worker during a mirror/Dell sync
> check. Restored verbatim from the browser-task handoff record — this is
> the review as Mistral returned it, not a re-run and not a reconstruction
> from memory. A condensed version also lives in MEMORY.md under
> 'External review'.

## Model used
"Fast" — the default mode. Mistral Medium was NOT offered: the current Le
Chat ("Vibe") model picker only offers two modes, "Fast" (default,
selected) and "Think". There is no Mistral Medium option to select, and
the classic chat URL (chat.mistral.ai/chat) redirects to the same Vibe
interface.

## Files attached
5 of 6 — PRD.md, DESIGN.md, ARCHITECTURE.md, src/pdf.rs, TASKS.md.
src/app.rs (the main UI source, ~73 KB) FAILED to upload twice with an
"input_grant_size_mismatch" error on its file grant; retrying gave the
same error. The browser task told Mistral this in the message itself,
asked it to review code mainly from pdf.rs and the docs, and to say where
app.rs would be needed. It did (see "Where app.rs is needed" below). The
review's code-quality rating therefore rests mostly on pdf.rs, not app.rs.

## Mistral's reply in full

### Ratings
- Overall: 6.5/10 — "a genuinely focused tool that nails its core promise (tabs-in-one-window, crisp Poppler rendering) but is still missing things you yourself use daily as a student."
- Features: 6/10 — "The v1+v2 set is coherent, but a viewer you can't select/copy text from, can't print from, and can't highlight in is incomplete for actual study work."
- UI/UX: 6/10 — "Calm, restrained design with real taste (the Never-list is good), but the interaction model has gaps: no TOC navigation, global search lacks keyboard-driven triage, bookmarks are buried at the top of the thumbnail rail."
- Performance: 6/10 — "Everything Poppler-touching runs on the main thread by design; global search of 5+ PDFs streams 4 pages/frame which is clever, but a cache-miss render (a 200-DPI full page + the per-pixel BGRA loop) will hitch the frame, and an 8-entry LRU is thin for 1800pt of pre-render margin."
- Code quality: 7/10 — "pdf.rs is genuinely well-written: all unsafe isolated, correct GList/GError/ownership handling, documented conventions, defensive unpremultiply. The docs (PRD/DESIGN/ARCHITECTURE/TASKS) are far above hobby-project standard."

### Missing basics (Okular baseline), ordered by daily pain
1. Text selection and copy — the single biggest omission; you compare notes across teachers and will constantly want to lift a sentence into your own notes. Currently you can find text but not touch it.
2. Outline/TOC sidebar — Okular's contents panel is the fastest way to jump around a textbook; you deferred it in the PRD, but for 100+ page course PDFs thumbnails are a poor substitute. Poppler exposes it (poppler_document_get_index / the actions API), so it's not hard.
3. Annotations — at minimum a highlighter and text note, persisted outside the PDF (a JSON sidecar keyed by path, like your bookmarks file — writing PDFs back is a rabbit hole you don't need). Highlighting is a core study action for comparing five teachers' notes, not a nice-to-have.
4. Session restore / reading position memory — reopening a PDF should return to the last page and zoom; with 5–6 study PDFs reopened daily, re-navigating from page 1 is friction. A recent-files list belongs with this.
5. Password prompt — pdf.rs hardcodes an empty password, so any password-protected PDF just fails. A one-field dialog when poppler_document_new_from_file returns a password error is cheap.
6. Rotate view — scanned lecture slides and handouts are sideways more often than you'd think.
7. Fit page / fullscreen — you have fit-width only.
8. Print — low priority for you, but in any Okular-baseline list.

### Prioritised improvement list (most impactful first)
1. Text selection + copy (highest impact). Poppler gives poppler_page_get_text_layout (rects per text fragment) and get_selected_region/get_text_for_area. Map mouse-down/drag over the canvas to PDF-point rects (you already do the inverse transform for search highlights), draw a selection overlay, copy to clipboard on Ctrl+C. Because you control the transform code already, this is the cheapest big win.
2. TOC sidebar. Add a left panel with two tabs: Thumbnails | Contents. pdf.rs needs one new FFI function walking poppler_index_iter; expand/collapse is a simple tree in egui. Clicking a leaf resolves its action's destination to a page number.
3. Background rendering thread. Your architecture rule ("keep all Poppler calls on the main thread") is the direct cause of your performance ceiling. The fix is small and keeps that rule spiritually intact: one worker thread, a Mutex<Document> (Poppler document objects are thread-safe under glib's locking when not used concurrently on the same page object — or clone via poppler_document_get_page from the worker), a request channel of (doc_id, page, scale), results back via a channel drained each frame. Cache-miss renders and thumbnail fills stop hitching the UI. This unblocks bigger LRUs (say 24–32 entries) and true instant scrolling.
4. Session restore + recent files. Persist the open-tab list (path, page, zoom) to the same XDG data dir on close, restore on launch. Roughly a day of work, changes your daily experience permanently.
5. UI/UX rework, concretely:
   - Global search needs keyboard triage. Enter/F3 should move to the next result without touching the mouse; show per-document hit counts as a column so you can see "compiler: 96, CDC: 31" at a glance and jump straight to a document's first hit. Right now clicking rows is the only navigation.
   - Restructure the left rail: bookmarks at the top of the thumbnail rail will stop scaling past ~10 entries. Make it a single panel with collapsible sections (Contents / Bookmarks / Thumbnails), or move bookmarks to a right panel next to global search results, which is where your attention already goes when cross-referencing.
   - Search bar: add a match-count-per-page (dots or "3 hits" next to the page number) so you know whether to slow down on the current page before jumping.
   - Zoom controls: support Ctrl+wheel on the canvas (almost certainly already planned, but it's not in the DESIGN component inventory) and a "Fit page" button next to Fit width.
   - Status bar is underused: put the snippet of the current search match there when the highlight is off-screen, so you don't lose your place after a cross-document jump.
6. Small pdf.rs hardening (while you're in there):
   - Check the return value of poppler_page_render — right now a Poppler render failure silently yields a white page instead of an error.
   - The unpremultiply loop runs per pixel; after your white paint, alpha is 255 essentially everywhere, so add a fast row-path when a == 255 across the row (skip the float math). On a large page at high DPI this is a measurable chunk of the render hitch.
   - Page::text() is called repeatedly during incremental scanning for snippets; cache page text per tab alongside the search state.

### Where app.rs is needed (Mistral's caveat)
"pdf.rs is the easy 20% of this codebase. For a real code-quality verdict I'd need app.rs (and store.rs/single.rs, which are small) to check the things the docs can't show: whether per-tab search state rescans on every keystroke or is debounced, how the render cache is keyed and evicted under zoom changes, whether the global-scan cursor and the Ctrl+F search share state safely across tab switches, how the viewport geometry from 'the previous frame' behaves when the window resizes (off-by-one-frame flicker), and the structure of the ~550+ line App impl (one monolithic update vs. extracted panel methods — the crash you hit at app.rs:551 suggests toolbar logic that reaches into tabs without the empty-state guard living in one place). Send it once the upload works and I'll do the second pass on code quality specifically."

## Notes
Nothing else was sent, no other site was opened, and no settings were changed. One transient incident: the first clicks on "Upload Files" opened a native file-picker dialog that froze the browser window and all its tabs were lost; Le Chat was reopened (still signed in) and the upload was completed via the upload tool directly, which is how the app.rs grant-size error surfaced. The full reply was received (generation completed at 12:43am) and the chat tab was left open.
