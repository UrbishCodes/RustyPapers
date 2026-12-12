# RustyPapers — Dependencies (verified 2026-12-09; renderer corrected 2026-12-11)

Every crate below was checked on crates.io before building. Purpose is one
line each. No filler.

| Crate | Version | Verified | Purpose |
|---|---|---|---|
| `eframe` | 0.38.0 | updated 2026-12-01, 28M downloads | app window + Wayland/X11 + glow (OpenGL) renderer |
| `egui` | 0.38.0 | updated 2026-12-01, 35M downloads | immediate-mode GUI (comes with eframe; listed explicitly for API use) |
| `cairo-rs` | 0.22.11 | updated 2026-11-14, 58M downloads, gtk-rs | Cairo image surface + context Poppler renders into |
| `glib` | 0.22 | gtk-rs, pairs with cairo-rs 0.22 | `ToGlibPtr` for passing the Cairo context to Poppler's C render call |
| `serde` | 1.0.230 | updated 2026-12-08, 1.8B downloads | bookmark JSON (derive) |
| `serde_json` | 1.0.x | maintained, ubiquitous | bookmark JSON read/write |
| `rfd` | 0.18.0 | updated 2026-11-07, 54M downloads | native Open-file dialog |
| `directories` | 6.0.0 | updated 2025-01-12, 89M downloads | XDG data dir for bookmarks + socket |
| `pulldown-cmark` | 0.13.6 | updated 2026-10-30, 241M downloads, verified 2026-12-12 | Markdown parsing for rendered .md preview (ADR-100); `default-features = false`, so its only transitive dep is `unicase` 2.10.0 |

System libraries (not crates — already installed on the ASUS):
- `libpoppler-glib` 26.11.0 — PDF rendering + text search (same engine as Okular)
- `libcairo` 1.18.6 — raster surface Poppler draws into

Deliberately NOT used:
- `poppler` (poppler-rs) 0.6.0 — 39 stars, Dec 2024, no find_text, pinned old
  cairo/glib, leaking get_text. Replaced by own FFI (ADR-001).
- `pdfium-render` 0.9.7 — good crate, but needs a downloaded Pdfium binary
  blob; Poppler is already installed and is the crispness reference.
- `egui_dock` / tab crates — tab strip is hand-rolled (~60 lines).
- `egui-file-dialog` — fallback only if rfd misbehaves (ADR-006).
- `lopdf` — parser only, no rendering.
