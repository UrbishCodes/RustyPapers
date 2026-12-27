//! Scrollable tab-bar state model (ADR-116): every open tab
//! lives in the bar in open order; nothing is hidden or
//! displaced. Pure logic over tab ids — no egui, no documents.
//!
//! Invariants:
//! - `order` equals the open-file set, in open order; it only
//!   changes by explicit drag (`move_tab`) or close/open.
//! - the active tab is in `order` and scrolled fully into view
//!   after any activation/open that asks for it.
//! - the dropdown list equals `order` (bar order), active
//!   checked, optionally type-filtered; selecting switches only.

/// Minimum tab width; below this the bar scrolls instead of
/// shrinking tabs further (ellipsis truncation in the label).
pub const MIN_TAB_W: f32 = 110.0;
/// Maximum tab width when few tabs are open.
pub const MAX_TAB_W: f32 = 180.0;
/// Gap between tabs.
pub const TAB_GAP: f32 = 2.0;

#[derive(Debug, Clone)]
pub struct TabBar {
    order: Vec<u64>,
    active: Option<u64>,
    scroll_offset: f32,
    viewport_w: f32,
    tab_w: f32,
    /// Set when activation/open wants the active tab scrolled
    /// into view at the next layout (viewport known there).
    scroll_to_active: bool,
}

impl Default for TabBar {
    fn default() -> Self {
        Self {
            order: Vec::new(),
            active: None,
            scroll_offset: 0.0,
            viewport_w: 0.0,
            tab_w: MAX_TAB_W,
            scroll_to_active: false,
        }
    }
}

impl TabBar {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn order(&self) -> &[u64] {
        &self.order
    }

    pub fn active(&self) -> Option<u64> {
        self.active
    }

    pub fn scroll_offset(&self) -> f32 {
        self.scroll_offset
    }

    pub fn tab_w(&self) -> f32 {
        self.tab_w
    }

    pub fn content_w(&self) -> f32 {
        if self.order.is_empty() {
            0.0
        } else {
            self.order.len() as f32 * (self.tab_w + TAB_GAP) - TAB_GAP
        }
    }

    pub fn max_offset(&self) -> f32 {
        (self.content_w() - self.viewport_w).max(0.0)
    }

    pub fn overflowing(&self) -> bool {
        self.max_offset() > 0.5
    }

    pub fn can_scroll_left(&self) -> bool {
        self.scroll_offset > 0.5
    }

    pub fn can_scroll_right(&self) -> bool {
        self.scroll_offset < self.max_offset() - 0.5
    }

    fn clamp_offset(&mut self) {
        self.scroll_offset = self.scroll_offset.clamp(0.0, self.max_offset());
    }

    /// Layout sync: viewport width available to tabs. Recomputes
    /// tab width (shrink to MIN_TAB_W, then scroll), clamps the
    /// offset, and honours a pending scroll-to-active.
    pub fn set_viewport(&mut self, viewport_w: f32) {
        self.viewport_w = viewport_w.max(0.0);
        let n = self.order.len();
        self.tab_w = if n == 0 {
            MAX_TAB_W
        } else {
            let ideal = (self.viewport_w + TAB_GAP) / n as f32 - TAB_GAP;
            ideal.clamp(MIN_TAB_W, MAX_TAB_W)
        };
        self.clamp_offset();
        if self.scroll_to_active {
            self.scroll_to_active = false;
            if let Some(a) = self.active {
                self.ensure_visible(a);
            }
        }
    }

    /// Scroll so `id`'s tab is fully inside the viewport.
    pub fn ensure_visible(&mut self, id: u64) {
        if let Some(idx) = self.order.iter().position(|&x| x == id) {
            let left = idx as f32 * (self.tab_w + TAB_GAP);
            let right = left + self.tab_w;
            if left < self.scroll_offset {
                self.scroll_offset = left;
            } else if right > self.scroll_offset + self.viewport_w {
                self.scroll_offset = right - self.viewport_w;
            }
            self.clamp_offset();
        }
    }

    pub fn is_fully_visible(&self, id: u64) -> bool {
        match self.order.iter().position(|&x| x == id) {
            Some(idx) => {
                let left = idx as f32 * (self.tab_w + TAB_GAP);
                left >= self.scroll_offset - 0.01
                    && left + self.tab_w <= self.scroll_offset + self.viewport_w + 0.01
            }
            None => false,
        }
    }

    /// Wheel / scroll-control scrolling by pixels (positive =
    /// towards the right end of the bar).
    pub fn scroll_by(&mut self, px: f32) {
        self.scroll_offset += px;
        self.clamp_offset();
    }

    pub fn request_scroll_to_active(&mut self) {
        self.scroll_to_active = true;
    }

    /// Reconcile with the live tab set (app `tabs` vec is the
    /// truth for membership/order; drag reorder happens there
    /// and arrives here as the new order).
    pub fn sync(&mut self, all: &[u64], active: Option<u64>) {
        let mut seen = std::collections::HashSet::new();
        self.order = all.iter().copied().filter(|id| seen.insert(*id)).collect();
        if active != self.active {
            self.scroll_to_active = true;
        }
        self.active = active.filter(|a| self.order.contains(a));
        self.clamp_offset();
    }

    /// Single open: append right (or activate if already open),
    /// make active, scroll into view.
    pub fn open_single(&mut self, id: u64) {
        if !self.order.contains(&id) {
            self.order.push(id);
        }
        self.active = Some(id);
        self.scroll_to_active = true;
        self.ensure_visible(id);
    }

    /// Batch open: append new ids in selection order (already
    /// open ids are not duplicated or moved); the FIRST
    /// selected becomes active and is scrolled into view.
    pub fn open_batch(&mut self, ids: &[u64]) {
        for &id in ids {
            if !self.order.contains(&id) {
                self.order.push(id);
            }
        }
        if let Some(&first) = ids.first() {
            self.active = Some(first);
            self.scroll_to_active = true;
            self.ensure_visible(first);
        }
    }

    /// Background open: append right, keep active, do not scroll.
    pub fn open_background(&mut self, id: u64) {
        if !self.order.contains(&id) {
            self.order.push(id);
        }
        if self.active.is_none() {
            self.active = Some(id);
        }
        self.clamp_offset();
    }

    /// Switch: active + scroll fully into view. Order untouched.
    pub fn activate(&mut self, id: u64) {
        if self.order.contains(&id) {
            self.active = Some(id);
            self.scroll_to_active = true;
            self.ensure_visible(id);
        }
    }

    /// Close: order of the rest unchanged. Closing the active
    /// tab activates the nearest right, else nearest left.
    /// Returns the new active id.
    pub fn close(&mut self, id: u64) -> Option<u64> {
        let idx = self.order.iter().position(|&x| x == id)?;
        let was_active = self.active == Some(id);
        self.order.remove(idx);
        if was_active {
            self.active = self
                .order
                .get(idx)
                .copied()
                .or_else(|| self.order.last().copied());
            self.scroll_to_active = true;
            if let Some(a) = self.active {
                self.ensure_visible(a);
            }
        }
        self.clamp_offset();
        self.active
    }

    /// Explicit drag reorder — the only order change besides
    /// open/close.
    pub fn move_tab(&mut self, from: usize, to: usize) {
        if from < self.order.len() && to < self.order.len() && from != to {
            let id = self.order.remove(from);
            self.order.insert(to, id);
        }
    }

    /// Dropdown entries: all tabs in bar order, active flagged,
    /// type-to-filter (case-insensitive substring on title).
    pub fn dropdown(&self, titles: &[(u64, &str)], filter: &str) -> Vec<(u64, bool)> {
        let f = filter.trim().to_lowercase();
        self.order
            .iter()
            .filter(|id| {
                f.is_empty()
                    || titles
                        .iter()
                        .find(|(tid, _)| tid == *id)
                        .is_some_and(|(_, t)| t.to_lowercase().contains(&f))
            })
            .map(|&id| (id, self.active == Some(id)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_titles(ids: &[u64]) -> Vec<(u64, String)> {
        ids.iter()
            .map(|&i| {
                (
                    i,
                    format!(
                        "{i:02} - This Is A Very Long Dummy PDF File Name For Tab Overflow Testing.pdf"
                    ),
                )
            })
            .collect()
    }

    #[test]
    fn fixture_15_open_pick03_batch16_17() {
        // Step 1: open 01..15 in order (single opens).
        let mut bar = TabBar::new();
        bar.set_viewport(800.0);
        for i in 1..=15u64 {
            bar.open_single(i);
            bar.set_viewport(800.0);
        }
        let expect: Vec<u64> = (1..=15).collect();
        assert_eq!(bar.order(), expect.as_slice(), "bar order 01..15");
        assert_eq!(bar.active(), Some(15));
        assert!(bar.is_fully_visible(15), "active scrolled into view");
        let titles = fixture_titles(&expect);
        let title_refs: Vec<(u64, &str)> = titles.iter().map(|(i, t)| (*i, t.as_str())).collect();
        let dd = bar.dropdown(&title_refs, "");
        assert_eq!(
            dd.iter().map(|(i, _)| *i).collect::<Vec<_>>(),
            expect,
            "dropdown = bar order"
        );
        assert_eq!(
            dd.iter()
                .filter(|(_, a)| *a)
                .map(|(i, _)| *i)
                .collect::<Vec<_>>(),
            vec![15],
            "only 15 checked"
        );

        // Step 2: pick 03 from dropdown.
        bar.activate(3);
        bar.set_viewport(800.0);
        assert_eq!(bar.order(), expect.as_slice(), "bar unchanged after pick");
        assert_eq!(bar.active(), Some(3));
        assert!(bar.is_fully_visible(3), "03 scrolled into view");
        let dd = bar.dropdown(&title_refs, "");
        assert_eq!(dd.iter().map(|(i, _)| *i).collect::<Vec<_>>(), expect);
        assert_eq!(
            dd.iter()
                .filter(|(_, a)| *a)
                .map(|(i, _)| *i)
                .collect::<Vec<_>>(),
            vec![3]
        );

        // Step 3: batch open with 03 first selected, then 16, 17.
        bar.open_batch(&[3, 16, 17]);
        bar.set_viewport(800.0);
        let expect17: Vec<u64> = (1..=17).collect();
        assert_eq!(bar.order(), expect17.as_slice(), "bar 01..17, no dup/move");
        assert_eq!(bar.active(), Some(3), "first selected active");
        assert!(bar.is_fully_visible(3));
    }

    #[test]
    fn batch_first_selected_active_background_keeps_active() {
        let mut bar = TabBar::new();
        bar.set_viewport(800.0);
        bar.open_batch(&[10, 11, 12]);
        assert_eq!(bar.order(), &[10, 11, 12]);
        assert_eq!(bar.active(), Some(10), "first of batch active, not last");
        let off = bar.scroll_offset();
        bar.open_background(13);
        assert_eq!(bar.order(), &[10, 11, 12, 13]);
        assert_eq!(bar.active(), Some(10), "background keeps active");
        assert_eq!(bar.scroll_offset(), off, "background does not scroll");
    }

    #[test]
    fn close_active_nearest_right_else_left_order_kept() {
        let mut bar = TabBar::new();
        bar.set_viewport(2000.0);
        for i in 1..=5u64 {
            bar.open_single(i);
        }
        bar.activate(3);
        assert_eq!(bar.close(3), Some(4), "nearest right");
        assert_eq!(bar.order(), &[1, 2, 4, 5]);
        bar.activate(5);
        assert_eq!(bar.close(5), Some(4), "last -> nearest left");
        assert_eq!(bar.order(), &[1, 2, 4]);
        // Closing inactive keeps active + order.
        assert_eq!(bar.close(1), Some(4));
        assert_eq!(bar.order(), &[2, 4]);
    }

    #[test]
    fn dropdown_filter_and_wheel_scroll_bounds() {
        let mut bar = TabBar::new();
        bar.set_viewport(500.0);
        for i in 1..=15u64 {
            bar.open_single(i);
            bar.set_viewport(500.0);
        }
        assert!(bar.overflowing());
        assert_eq!(bar.tab_w(), MIN_TAB_W, "min width floor, then scroll");
        bar.scroll_by(-1e6);
        assert_eq!(bar.scroll_offset(), 0.0);
        assert!(!bar.can_scroll_left() && bar.can_scroll_right());
        bar.scroll_by(1e6);
        assert_eq!(bar.scroll_offset(), bar.max_offset());
        assert!(bar.can_scroll_left() && !bar.can_scroll_right());
        let titles = fixture_titles(&(1..=15).collect::<Vec<_>>());
        let refs: Vec<(u64, &str)> = titles.iter().map(|(i, t)| (*i, t.as_str())).collect();
        let dd = bar.dropdown(&refs, "03 -");
        assert_eq!(
            dd,
            vec![(3, false)],
            "type-to-filter, active 15 filtered out"
        );
        // Drag is the only reorder.
        bar.move_tab(0, 2);
        assert_eq!(&bar.order()[..3], &[2, 3, 1]);
    }
}
