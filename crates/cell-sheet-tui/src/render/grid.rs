use crate::mode::mouse::GridLayout;
use crate::viewport::Viewport;
use cell_sheet_core::model::{col_index_to_label, CellPos, CellValue, Sheet};
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Style},
    text::Line,
    widgets::Widget,
};

pub struct Grid<'a> {
    pub sheet: &'a Sheet,
    pub viewport: &'a Viewport,
    pub cursor: CellPos,
    pub selection: Option<(CellPos, CellPos)>,
    pub layout_out: &'a mut Option<GridLayout>,
}

const ROW_NUM_WIDTH: u16 = 5;
const DEFAULT_COL_WIDTH: u16 = 10;

impl<'a> Grid<'a> {
    fn col_width(&self, col: usize) -> u16 {
        self.sheet
            .col_widths
            .get(col)
            .copied()
            .unwrap_or(DEFAULT_COL_WIDTH)
    }
}

impl<'a> Widget for Grid<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.height < 2 || area.width < ROW_NUM_WIDTH + 2 {
            return;
        }

        let header_style = Style::default().fg(Color::Black).bg(Color::DarkGray);
        let cursor_style = Style::default().fg(Color::Black).bg(Color::Yellow);
        let selection_style = Style::default().fg(Color::Black).bg(Color::Blue);
        let normal_style = Style::default();

        // Column headers
        let mut x = area.x + ROW_NUM_WIDTH + 1;
        let mut visible_cols = Vec::new();
        for col in self.viewport.col_offset.. {
            if x >= area.x + area.width {
                break;
            }
            let w = self.col_width(col);
            let label = col_index_to_label(col);
            let display = format!("{:^width$}", label, width = w as usize);
            let truncated = &display[..display.len().min((area.x + area.width - x) as usize)];
            buf.set_string(x, area.y, truncated, header_style);
            visible_cols.push((col, x, w));
            x += w + 1;
        }

        *self.layout_out = Some(GridLayout {
            x: area.x,
            y: area.y,
            width: area.width,
            height: area.height,
            row_num_width: ROW_NUM_WIDTH,
            header_height: 1,
            row_offset: self.viewport.row_offset,
            visible_cols: visible_cols.clone(),
        });

        // Rows
        for row_offset in 0..area.height.saturating_sub(1) {
            let row = self.viewport.row_offset + row_offset as usize;
            let y = area.y + 1 + row_offset;
            if y >= area.y + area.height {
                break;
            }

            let row_num = format!("{:>width$}", row + 1, width = ROW_NUM_WIDTH as usize);
            buf.set_string(area.x, y, &row_num, header_style);

            for &(col, col_x, col_w) in &visible_cols {
                let pos = (row, col);
                let is_cursor = pos == self.cursor;
                let is_selected = self.selection.is_some_and(|(start, end)| {
                    row >= start.0 && row <= end.0 && col >= start.1 && col <= end.1
                });
                let style = if is_cursor {
                    cursor_style
                } else if is_selected {
                    selection_style
                } else {
                    normal_style
                };

                let cell_value = self.sheet.get_cell(pos).map(|c| &c.value);
                let display_val = match cell_value {
                    Some(CellValue::Visual(visual)) => {
                        super::visual::render(visual, col_w as usize)
                    }
                    Some(value) => value.to_string(),
                    None => String::new(),
                };
                let width = col_w.min(area.x + area.width - col_x);
                for cx in 0..width {
                    buf.set_string(col_x + cx, y, " ", style);
                }
                if width == 0 {
                    continue;
                }
                let display_width = Line::from(display_val.as_str()).width();
                let padding = if matches!(cell_value, Some(CellValue::Number(_))) {
                    (col_w as usize).saturating_sub(display_width) as u16
                } else {
                    0
                };
                let overflow = display_width > col_w as usize;
                let text_width = if overflow {
                    width.min(col_w.saturating_sub(1))
                } else {
                    width
                };
                if padding < text_width {
                    buf.set_stringn(
                        col_x + padding,
                        y,
                        &display_val,
                        (text_width - padding) as usize,
                        style,
                    );
                }
                if overflow && width == col_w {
                    buf.set_string(col_x + width - 1, y, "…", style);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;

    fn render_sheet(sheet: &Sheet, width: u16) -> Buffer {
        let area = Rect::new(0, 0, width, 3);
        let mut buf = Buffer::empty(area);
        Grid {
            sheet,
            viewport: &Viewport::new(),
            cursor: (0, 0),
            selection: Some(((1, 0), (1, 0))),
            layout_out: &mut None,
        }
        .render(area, &mut buf);
        buf
    }

    #[test]
    fn charts_resize_clip_and_keep_cursor_and_selection_styles() {
        use cell_sheet_core::engine::SheetEngine;
        use cell_sheet_core::formula::deps::DepGraph;

        let mut sheet = Sheet::new();
        let mut deps = DepGraph::new();
        SheetEngine::new(&mut sheet, &mut deps).set_cell_raw_and_recalculate((0, 0), "=BAR(0.5)");
        SheetEngine::new(&mut sheet, &mut deps)
            .set_cell_raw_and_recalculate((1, 0), "=SPARKLINE(1)");
        for (width, expected) in [(4, "██  "), (8, "████    ")] {
            sheet.col_widths = vec![width];
            let buf = render_sheet(&sheet, 20);
            let text: String = (6..6 + width).map(|x| buf[(x, 1)].symbol()).collect();
            assert_eq!(text, expected);
            for x in 6..6 + width {
                assert_eq!(buf[(x, 1)].bg, Color::Yellow);
                assert_eq!(buf[(x, 2)].bg, Color::Blue);
            }
            assert_eq!(buf[(6 + width, 1)].symbol(), " ");
        }
        // Clipping at the terminal edge must not rescale the visible fragment.
        let clipped = render_sheet(&sheet, 8);
        assert_eq!(clipped[(6, 1)].symbol(), "█");
        assert_eq!(clipped[(7, 1)].symbol(), "█");
        sheet.col_widths = vec![0];
        render_sheet(&sheet, 8);
        sheet.col_widths = vec![1];
        let narrow = render_sheet(&sheet, 8);
        assert_eq!(narrow[(6, 1)].symbol(), "▌");
    }

    #[test]
    fn unicode_text_truncates_without_splitting_bytes_or_crossing_cells() {
        let mut sheet = Sheet::new();
        sheet.col_widths = vec![3, 3];
        sheet.set_cell((0, 0), "éééé");
        sheet.set_cell((0, 1), "next");
        let buf = render_sheet(&sheet, 14);
        assert_eq!(buf[(6, 1)].symbol(), "é");
        assert_eq!(buf[(7, 1)].symbol(), "é");
        assert_eq!(buf[(8, 1)].symbol(), "…");
        assert_eq!(buf[(9, 1)].symbol(), " ");
        assert_eq!(buf[(10, 1)].symbol(), "n");
        sheet.col_widths = vec![1];
        assert_eq!(render_sheet(&sheet, 7)[(6, 1)].symbol(), "…");
    }

    #[test]
    fn render_publishes_grid_layout() {
        let mut sheet = Sheet::new();
        sheet.set_cell((0, 0), "a");
        sheet.set_cell((0, 1), "b");
        let viewport = Viewport::new();
        let area = Rect::new(0, 1, 30, 5);
        let mut buf = Buffer::empty(area);
        let mut layout = None;

        Grid {
            sheet: &sheet,
            viewport: &viewport,
            cursor: (0, 0),
            selection: None,
            layout_out: &mut layout,
        }
        .render(area, &mut buf);

        let l = layout.expect("layout should be published");
        assert_eq!(l.x, 0);
        assert_eq!(l.y, 1);
        assert_eq!(l.width, 30);
        assert_eq!(l.row_num_width, ROW_NUM_WIDTH);
        assert_eq!(l.header_height, 1);
        assert!(!l.visible_cols.is_empty());
        assert_eq!(l.visible_cols[0].0, 0);
    }
}
