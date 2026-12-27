
## 2026-12-27 — Highlighter / Scroll mode switch (Urbish)
Switch between Highlighter mode and Normal Scroll mode. Currently always in highlighter/selection mode, making touch-display scrolling difficult (drag selects instead of scrolls). Need an obvious toggle (rail/status), scroll mode = touch drag scrolls page, no selection; highlighter mode = current selection/highlight behaviour. Remember per session.
UI (Urbish, 2026-12-27): mode switch lives in the SIDEBAR as ONE cyclable menu item — tap to cycle modes (Scroll → Highlighter → …), icon/label shows current mode. Not separate buttons.

Done 2026-12-27 (ADR-113, v0.35.8): cyclable Scroll/Highlight rail item, persisted in session.json, default Highlighter.

## 2026-12-27 — Saved tab sessions / groups (Urbish)
Save current open tabs as a named group/session, close everything, restore the group later (browser session-restore style). Motivated by testing: study tabs open, need close all for dummy-PDF test, restore study set after. UI: save current session with name, list saved sessions, restore (replace or add), delete. Persist in data dir.
