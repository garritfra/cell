use cell_sheet_core::model::CellPos;

pub const ROW_NUM_WIDTH: u16 = 5;
pub const DEFAULT_COL_WIDTH: u16 = 10;

pub fn col_width(col_widths: &[u16], col: usize) -> u16 {
    col_widths.get(col).copied().unwrap_or(DEFAULT_COL_WIDTH)
}

pub struct Viewport {
    pub row_offset: usize,
    pub col_offset: usize,
    pub visible_rows: usize,
    /// Terminal columns available for cell data, i.e. the grid width minus
    /// the row-number gutter and its separator.
    pub visible_width: u16,
}

impl Viewport {
    pub fn new() -> Self {
        Viewport {
            row_offset: 0,
            col_offset: 0,
            visible_rows: 20,
            visible_width: 80 - ROW_NUM_WIDTH - 1,
        }
    }

    /// Sets `visible_width` from the total width of the grid area.
    pub fn set_grid_width(&mut self, grid_width: u16) {
        self.visible_width = grid_width.saturating_sub(ROW_NUM_WIDTH + 1);
    }

    pub fn ensure_visible(&mut self, cursor: CellPos, col_widths: &[u16]) {
        let (row, col) = cursor;
        if row < self.row_offset {
            self.row_offset = row;
        } else if row >= self.row_offset + self.visible_rows {
            self.row_offset = row - self.visible_rows + 1;
        }
        if col < self.col_offset {
            self.col_offset = col;
        } else if !self.col_fully_visible(col, col_widths) {
            self.col_offset = self.leftmost_offset_showing(col, col_widths);
        }
    }

    /// Whether `col` (at or right of `col_offset`) fits completely in the
    /// visible width. Each column is followed by a one-cell separator.
    fn col_fully_visible(&self, col: usize, col_widths: &[u16]) -> bool {
        let avail = self.visible_width as usize;
        let mut used = 0usize;
        for c in self.col_offset..col {
            used += col_width(col_widths, c) as usize + 1;
            if used >= avail {
                return false;
            }
        }
        used + col_width(col_widths, col) as usize <= avail
    }

    /// The smallest column offset for which `col` is still fully visible
    /// as the rightmost column. Falls back to `col` itself when it is wider
    /// than the visible area.
    fn leftmost_offset_showing(&self, col: usize, col_widths: &[u16]) -> usize {
        let avail = self.visible_width as usize;
        let mut offset = col;
        let mut used = col_width(col_widths, col) as usize;
        while offset > 0 {
            let next = used + col_width(col_widths, offset - 1) as usize + 1;
            if next > avail {
                break;
            }
            used = next;
            offset -= 1;
        }
        offset
    }

    /// Scroll so `row` is at the top of the viewport (vim `zt`).
    pub fn top_on(&mut self, row: usize) {
        self.row_offset = row;
    }

    /// Scroll so `row` is centered in the viewport (vim `zz`). Clamps to 0.
    pub fn center_on(&mut self, row: usize) {
        let half = self.visible_rows / 2;
        self.row_offset = row.saturating_sub(half);
    }

    /// Scroll so `row` is at the bottom of the viewport (vim `zb`).
    pub fn bottom_on(&mut self, row: usize) {
        self.row_offset = (row + 1).saturating_sub(self.visible_rows);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── ensure_visible ───────────────────────────────────────────────────────

    #[test]
    fn ensure_visible_cursor_within_view_does_not_scroll() {
        let mut vp = Viewport::new();
        vp.visible_rows = 10;
        vp.row_offset = 5;
        vp.ensure_visible((10, 0), &[]); // row 10 is within [5, 14]
        assert_eq!(vp.row_offset, 5);
    }

    #[test]
    fn ensure_visible_cursor_at_last_row_does_not_scroll() {
        let mut vp = Viewport::new();
        vp.visible_rows = 10;
        vp.row_offset = 0;
        vp.ensure_visible((9, 0), &[]); // row 9 is the last visible row (0-indexed)
        assert_eq!(vp.row_offset, 0);
    }

    #[test]
    fn ensure_visible_cursor_one_past_last_row_scrolls_down() {
        // Regression for issue #29: the grid widget uses 1 row for the column
        // header, so visible_rows must equal (grid_area_height - 1). If it were
        // set one too high, a cursor at row `visible_rows` would not trigger a
        // scroll even though it falls outside the rendered data area.
        let mut vp = Viewport::new();
        vp.visible_rows = 10;
        vp.row_offset = 0;
        vp.ensure_visible((10, 0), &[]); // row 10 is one past the last rendered row
        assert_eq!(vp.row_offset, 1);
    }

    #[test]
    fn ensure_visible_cursor_above_viewport_scrolls_up() {
        let mut vp = Viewport::new();
        vp.visible_rows = 10;
        vp.row_offset = 5;
        vp.ensure_visible((3, 0), &[]); // row 3 is above offset 5
        assert_eq!(vp.row_offset, 3);
    }

    #[test]
    fn ensure_visible_scrolls_right_when_cursor_enters_partially_drawn_col() {
        // 80-wide terminal: 74 data columns, default width 10 + separator
        // => columns 0..=5 fit fully (66), column 6 is only partially drawn.
        let mut vp = Viewport::new();
        vp.set_grid_width(80);
        vp.ensure_visible((0, 5), &[]);
        assert_eq!(vp.col_offset, 0);
        vp.ensure_visible((0, 6), &[]);
        assert_eq!(vp.col_offset, 1);
    }

    #[test]
    fn ensure_visible_respects_custom_col_widths() {
        let mut vp = Viewport::new();
        vp.set_grid_width(6 + 30);
        let widths = [5, 5, 20, 5];
        // 0..=2 use 6 + 6 + 20 = 32 > 30, so col 2 needs a scroll.
        vp.ensure_visible((0, 1), &widths);
        assert_eq!(vp.col_offset, 0);
        vp.ensure_visible((0, 2), &widths);
        assert_eq!(vp.col_offset, 1);
        // 2..=3 use 21 + 5 = 26; adding col 1 would need 32.
        vp.ensure_visible((0, 3), &widths);
        assert_eq!(vp.col_offset, 2);
    }

    #[test]
    fn ensure_visible_handles_col_wider_than_view() {
        let mut vp = Viewport::new();
        vp.set_grid_width(6 + 10);
        vp.ensure_visible((0, 3), &[5, 5, 5, 40]);
        assert_eq!(vp.col_offset, 3);
    }

    #[test]
    fn ensure_visible_scrolls_left() {
        let mut vp = Viewport::new();
        vp.col_offset = 5;
        vp.ensure_visible((0, 2), &[]);
        assert_eq!(vp.col_offset, 2);
    }

    // ── top_on / center_on / bottom_on ──────────────────────────────────────

    #[test]
    fn top_on_places_row_at_top() {
        let mut vp = Viewport::new();
        vp.visible_rows = 10;
        vp.top_on(50);
        assert_eq!(vp.row_offset, 50);
    }

    #[test]
    fn center_on_places_cursor_in_middle() {
        let mut vp = Viewport::new();
        vp.visible_rows = 10;
        vp.center_on(50);
        assert_eq!(vp.row_offset, 45);
    }

    #[test]
    fn center_on_clamps_to_zero_near_top() {
        let mut vp = Viewport::new();
        vp.visible_rows = 10;
        vp.center_on(2);
        assert_eq!(vp.row_offset, 0);
    }

    #[test]
    fn bottom_on_places_row_at_bottom() {
        let mut vp = Viewport::new();
        vp.visible_rows = 10;
        vp.bottom_on(50);
        // row 50 visible at bottom => offset 41 (rows 41..50 = 10 rows ending at 50)
        assert_eq!(vp.row_offset, 41);
    }

    #[test]
    fn bottom_on_clamps_to_zero_near_top() {
        let mut vp = Viewport::new();
        vp.visible_rows = 10;
        vp.bottom_on(3);
        assert_eq!(vp.row_offset, 0);
    }
}
