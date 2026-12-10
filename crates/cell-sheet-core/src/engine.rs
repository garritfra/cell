use crate::formula::adjust::adjust_formula;
use crate::formula::deps::{mark_dirty, recalculate, set_formula, DepGraph};
use crate::model::{CellPos, Sheet};

/// Coordinates sheet mutations with dependency graph maintenance.
///
/// `Sheet` remains the storage type and `DepGraph` remains the graph type, but
/// callers that mutate raw cell contents should go through this wrapper so
/// formula edges, dirty marking, and recalculation stay in sync.
pub struct SheetEngine<'a> {
    sheet: &'a mut Sheet,
    deps: &'a mut DepGraph,
}

impl<'a> SheetEngine<'a> {
    pub fn new(sheet: &'a mut Sheet, deps: &'a mut DepGraph) -> Self {
        Self { sheet, deps }
    }

    pub fn set_cell_raw(&mut self, pos: CellPos, raw: &str) {
        if raw.starts_with('=') {
            set_formula(self.sheet, self.deps, pos, raw);
        } else {
            self.sheet.set_cell(pos, raw);
            self.deps.remove(pos);
        }
        mark_dirty(self.sheet, self.deps, pos);
    }

    pub fn clear_cell(&mut self, pos: CellPos) {
        self.sheet.clear_cell(pos);
        self.deps.remove(pos);
        mark_dirty(self.sheet, self.deps, pos);
    }

    pub fn write_cell_raw(&mut self, pos: CellPos, raw: &str) {
        if raw.is_empty() {
            self.clear_cell(pos);
        } else {
            self.set_cell_raw(pos, raw);
        }
    }

    pub fn write_cell_raw_and_recalculate(&mut self, pos: CellPos, raw: &str) {
        self.write_cell_raw(pos, raw);
        self.recalculate();
    }

    pub fn set_cell_raw_and_recalculate(&mut self, pos: CellPos, raw: &str) {
        self.set_cell_raw(pos, raw);
        self.recalculate();
    }

    pub fn recalculate(&mut self) {
        recalculate(self.sheet, self.deps);
    }

    /// Copy `source` across an inclusive rectangle, in either direction.
    /// Relative references shift by each destination's offset from `source`.
    /// Values repeat unchanged. An empty source clears the destinations.
    /// Non-empty writes extend the sheet. The source itself stays unchanged.
    ///
    /// Returns changed cells as `(position, old_raw, new_raw)` for undo.
    /// Call `recalculate` after the fill or after a larger batch of edits.
    pub fn fill_range(
        &mut self,
        source: CellPos,
        start: CellPos,
        end: CellPos,
    ) -> Vec<(CellPos, String, String)> {
        let raw = self
            .sheet
            .get_cell(source)
            .map(|cell| cell.raw.clone())
            .unwrap_or_default();
        let mut changes = Vec::new();
        for row in start.0.min(end.0)..=start.0.max(end.0) {
            for col in start.1.min(end.1)..=start.1.max(end.1) {
                let pos = (row, col);
                if pos == source {
                    continue;
                }
                let new_raw = adjust_formula(
                    &raw,
                    row as isize - source.0 as isize,
                    col as isize - source.1 as isize,
                );
                let old_raw = self
                    .sheet
                    .get_cell(pos)
                    .map(|cell| cell.raw.clone())
                    .unwrap_or_default();
                if old_raw != new_raw {
                    self.write_cell_raw(pos, &new_raw);
                    changes.push((pos, old_raw, new_raw));
                }
            }
        }
        changes
    }

    pub fn sort_by_column_and_recalculate(&mut self, col: usize, ascending: bool) {
        self.sheet.sort_by_column(col, ascending);
        self.rebuild_formulas_and_recalculate();
    }

    pub fn rebuild_formulas_and_recalculate(&mut self) {
        *self.deps = DepGraph::new();
        let formula_cells: Vec<_> = self
            .sheet
            .cells
            .iter()
            .filter(|(_, cell)| cell.raw.starts_with('='))
            .map(|(pos, cell)| (*pos, cell.raw.clone()))
            .collect();
        for (pos, raw) in formula_cells {
            set_formula(self.sheet, self.deps, pos, &raw);
        }
        self.recalculate();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::CellValue;

    #[test]
    fn fill_shifts_mixed_references_across_both_axes() {
        let mut sheet = Sheet::new();
        let mut deps = DepGraph::new();
        let raw = "= $A2 + B$1 + $A$1 + SUM(A1:$B$2)";
        sheet.set_cell((1, 1), raw);

        let changes = SheetEngine::new(&mut sheet, &mut deps).fill_range((1, 1), (1, 1), (3, 3));

        assert_eq!(changes.len(), 8);
        assert_eq!(sheet.get_cell((1, 1)).unwrap().raw, raw);
        assert_eq!(
            sheet.get_cell((2, 2)).unwrap().raw,
            "=$A3+C$1+$A$1+SUM(B2:$B$2)"
        );
        assert_eq!(
            sheet.get_cell((3, 3)).unwrap().raw,
            "=$A4+D$1+$A$1+SUM(C3:$B$2)"
        );
        assert_eq!((sheet.row_count, sheet.col_count), (4, 4));
        assert!(deps.dependencies.contains_key(&(2, 2)));
    }

    #[test]
    fn fill_up_and_left_uses_original_source_and_normalizes_range() {
        let mut sheet = Sheet::new();
        let mut deps = DepGraph::new();
        sheet.set_cell((3, 3), "=$A4+D$1+SUM(C3:D4)");

        SheetEngine::new(&mut sheet, &mut deps).fill_range((3, 3), (3, 3), (1, 1));

        assert_eq!(sheet.get_cell((1, 1)).unwrap().raw, "=$A2+B$1+SUM(A1:B2)");
        assert_eq!(sheet.get_cell((2, 2)).unwrap().raw, "=$A3+C$1+SUM(B2:C3)");
        assert_eq!(sheet.get_cell((3, 3)).unwrap().raw, "=$A4+D$1+SUM(C3:D4)");
    }

    #[test]
    fn fill_repeats_values_without_series_and_skips_unchanged_cells() {
        for raw in ["42", "A1 is text"] {
            let mut sheet = Sheet::new();
            let mut deps = DepGraph::new();
            sheet.set_cell((0, 0), raw);
            sheet.set_cell((0, 1), raw);
            let changes =
                SheetEngine::new(&mut sheet, &mut deps).fill_range((0, 0), (0, 0), (0, 2));
            assert_eq!(changes, vec![((0, 2), String::new(), raw.into())]);
            for col in 0..3 {
                assert_eq!(sheet.get_cell((0, col)).unwrap().raw, raw);
            }
            assert!(SheetEngine::new(&mut sheet, &mut deps)
                .fill_range((0, 0), (0, 0), (0, 2))
                .is_empty());
        }
    }

    #[test]
    fn fill_empty_source_clears_formulas_and_updates_dependents() {
        let mut sheet = Sheet::new();
        let mut deps = DepGraph::new();
        let mut engine = SheetEngine::new(&mut sheet, &mut deps);
        engine.set_cell_raw((0, 1), "=D1+10");
        engine.set_cell_raw((0, 2), "=B1+5");
        let changes = engine.fill_range((0, 0), (0, 0), (0, 1));
        engine.recalculate();

        assert_eq!(changes, vec![((0, 1), "=D1+10".into(), String::new())]);
        assert!(sheet.get_cell((0, 1)).is_none());
        assert!(!deps.dependencies.contains_key(&(0, 1)));
        assert_eq!(
            sheet.get_cell((0, 2)).unwrap().value,
            CellValue::Number(5.0)
        );
        assert!(SheetEngine::new(&mut sheet, &mut deps)
            .fill_range((9, 9), (5, 5), (6, 6))
            .is_empty());
        assert_eq!((sheet.row_count, sheet.col_count), (1, 3));
    }

    #[test]
    fn fill_calculates_table_and_tracks_later_input_changes() {
        let mut sheet = Sheet::new();
        let mut deps = DepGraph::new();
        let mut engine = SheetEngine::new(&mut sheet, &mut deps);
        for index in 1..=3 {
            engine.set_cell_raw((index, 0), &index.to_string());
            engine.set_cell_raw((0, index), &(index * 10).to_string());
        }
        engine.set_cell_raw((1, 1), "=$A2*B$1");
        engine.fill_range((1, 1), (1, 1), (3, 3));
        engine.recalculate();
        for row in 1..=3 {
            for col in 1..=3 {
                assert_eq!(
                    sheet.get_cell((row, col)).unwrap().value,
                    CellValue::Number((row * col * 10) as f64)
                );
            }
        }
        SheetEngine::new(&mut sheet, &mut deps).set_cell_raw_and_recalculate((0, 3), "100");
        assert_eq!(
            sheet.get_cell((3, 3)).unwrap().value,
            CellValue::Number(300.0)
        );
    }

    #[test]
    fn write_value_updates_dependents() {
        let mut sheet = Sheet::new();
        let mut deps = DepGraph::new();
        SheetEngine::new(&mut sheet, &mut deps).set_cell_raw((0, 0), "10");
        SheetEngine::new(&mut sheet, &mut deps).write_cell_raw_and_recalculate((0, 1), "=A1+5");

        assert_eq!(
            sheet.get_cell((0, 1)).unwrap().value,
            CellValue::Number(15.0)
        );

        SheetEngine::new(&mut sheet, &mut deps).write_cell_raw_and_recalculate((0, 0), "20");

        assert_eq!(
            sheet.get_cell((0, 1)).unwrap().value,
            CellValue::Number(25.0)
        );
    }

    #[test]
    fn rewriting_formula_as_value_drops_edges() {
        let mut sheet = Sheet::new();
        let mut deps = DepGraph::new();
        SheetEngine::new(&mut sheet, &mut deps).set_cell_raw((0, 0), "10");
        SheetEngine::new(&mut sheet, &mut deps).write_cell_raw_and_recalculate((0, 1), "=A1+5");

        assert!(deps.dependencies.contains_key(&(0, 1)));

        SheetEngine::new(&mut sheet, &mut deps).write_cell_raw_and_recalculate((0, 1), "plain");

        assert!(!deps.dependencies.contains_key(&(0, 1)));
        assert!(!deps
            .dependents
            .get(&(0, 0))
            .map(|set| set.contains(&(0, 1)))
            .unwrap_or(false));
    }

    #[test]
    fn set_empty_cell_preserves_extent() {
        let mut sheet = Sheet::new();
        let mut deps = DepGraph::new();

        SheetEngine::new(&mut sheet, &mut deps).set_cell_raw((1, 1), "");

        assert_eq!(sheet.row_count, 2);
        assert_eq!(sheet.col_count, 2);
        assert!(sheet.get_cell((1, 1)).is_some());
    }

    #[test]
    fn clear_cell_removes_cell_and_updates_dependents() {
        let mut sheet = Sheet::new();
        let mut deps = DepGraph::new();
        SheetEngine::new(&mut sheet, &mut deps).set_cell_raw((0, 0), "10");
        SheetEngine::new(&mut sheet, &mut deps).write_cell_raw_and_recalculate((0, 1), "=A1+5");

        SheetEngine::new(&mut sheet, &mut deps).write_cell_raw_and_recalculate((0, 0), "");

        assert!(sheet.get_cell((0, 0)).is_none());
        assert_eq!(
            sheet.get_cell((0, 1)).unwrap().value,
            CellValue::Number(5.0)
        );
    }

    #[test]
    fn sort_rebuilds_formula_graph() {
        let mut sheet = Sheet::new();
        let mut deps = DepGraph::new();
        SheetEngine::new(&mut sheet, &mut deps).set_cell_raw((0, 0), "2");
        SheetEngine::new(&mut sheet, &mut deps).set_cell_raw((1, 0), "1");
        SheetEngine::new(&mut sheet, &mut deps).write_cell_raw_and_recalculate((0, 1), "=A1*10");

        SheetEngine::new(&mut sheet, &mut deps).sort_by_column_and_recalculate(0, true);
        // The formula moved to B2 with its row, so it now reads A2.
        SheetEngine::new(&mut sheet, &mut deps).set_cell_raw_and_recalculate((1, 0), "3");

        assert_eq!(
            sheet.get_cell((1, 1)).unwrap().value,
            CellValue::Number(30.0)
        );
    }

    #[test]
    fn sort_keeps_formulas_on_their_rows() {
        let mut sheet = Sheet::new();
        let mut deps = DepGraph::new();
        for (row, (name, qty, price)) in
            [("Pear", "3", "2"), ("Apple", "1", "10"), ("Fig", "2", "5")]
                .into_iter()
                .enumerate()
        {
            sheet.set_cell((row, 0), name);
            sheet.set_cell((row, 1), qty);
            sheet.set_cell((row, 2), price);
            sheet.set_cell((row, 3), &format!("=B{}*C{}", row + 1, row + 1));
        }
        SheetEngine::new(&mut sheet, &mut deps).rebuild_formulas_and_recalculate();

        SheetEngine::new(&mut sheet, &mut deps).sort_by_column_and_recalculate(0, true);

        let totals: Vec<_> = (0..3)
            .map(|row| sheet.get_cell((row, 3)).unwrap().value.clone())
            .collect();
        assert_eq!(
            totals,
            vec![
                CellValue::Number(10.0),
                CellValue::Number(10.0),
                CellValue::Number(6.0)
            ]
        );
        assert_eq!(sheet.get_cell((2, 3)).unwrap().raw, "=B3*C3");
    }

    #[test]
    fn rebuilds_formula_graph_for_loaded_sheet() {
        let mut sheet = Sheet::new();
        sheet.set_cell((0, 0), "10");
        sheet.set_cell((0, 1), "=A1+5");
        let mut deps = DepGraph::new();

        SheetEngine::new(&mut sheet, &mut deps).rebuild_formulas_and_recalculate();

        assert!(deps.dependencies.contains_key(&(0, 1)));
        assert_eq!(
            sheet.get_cell((0, 1)).unwrap().value,
            CellValue::Number(15.0)
        );
    }
}
