# RustyPapers — Development Rules

## General
- Reuse existing code; do not duplicate logic. Keep functions small.
- Do not modify unrelated files. One task at a time (see TASKS.md).
- `unsafe` only in `src/pdf.rs`. Every FFI call cites the C signature it
  mirrors (from the installed `/usr/include/poppler/glib/*.h`).
- No network, no telemetry, no bundled binary blobs.

## Dependencies (his explicit rule)
- Minimal Cargo.toml. Every crate verified: exists on crates.io, maintained,
  stated purpose in DEPENDENCIES.md. No filler, no kitchen-sink UI crates.
- Pin major versions; commit Cargo.lock.

## Before coding
- Read PRD / ARCHITECTURE / DESIGN / RULES / TASKS first. Plan approved, then code.
- Git from the first change; commit after every working feature.

## UI
- Follow DESIGN.md. Viewer first; empty states designed, not broken.
- Keyboard first: Ctrl+O open, Ctrl+F find, Ctrl+D bookmark, Ctrl+W close tab,
  Ctrl+Tab next tab, PgUp/PgDn page, +/- zoom, Esc closes search.

## Testing
- Test every feature yourself before handover: build, unit tests, headless
  render test, GUI smoke test on the ASUS display, crispness comparison vs
  Okular/pdftoppm. Nothing handed over untested.
- Completion report format: files changed / implemented / tests executed /
  remaining issues.

## Git
- Small commits, descriptive unique messages. Repo lives on the ASUS at
  `~/Projects/RustyPapers` (built and run there). This VM copy is the mirror.
