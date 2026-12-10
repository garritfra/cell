use std::collections::{HashMap, HashSet, VecDeque};

use crate::formula::ast::*;
use crate::formula::eval;
use crate::formula::interval::RangeIndex;
use crate::formula::parser;
use crate::model::{CellError, CellPos, CellValue, Sheet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DepKey {
    Cell(CellPos),
    Range {
        top_left: CellPos,
        bottom_right: CellPos,
    },
}

#[derive(Debug, Clone)]
pub struct DepGraph {
    /// Reverse edges for individual cell references. Use `dependents_of` to
    /// include range references as well.
    pub dependents: HashMap<CellPos, HashSet<CellPos>>,
    pub dependencies: HashMap<CellPos, HashSet<DepKey>>,
    range_dependents: RangeIndex,
}

impl Default for DepGraph {
    fn default() -> Self {
        Self::new()
    }
}

impl DepGraph {
    pub fn new() -> Self {
        DepGraph {
            dependents: HashMap::new(),
            dependencies: HashMap::new(),
            range_dependents: RangeIndex::default(),
        }
    }

    pub fn set_dependencies(&mut self, cell: CellPos, deps: Vec<DepKey>) {
        self.remove(cell);
        let dep_set: HashSet<DepKey> = deps
            .into_iter()
            .map(|dep| match dep {
                DepKey::Range {
                    top_left,
                    bottom_right,
                } => DepKey::Range {
                    top_left: (
                        top_left.0.min(bottom_right.0),
                        top_left.1.min(bottom_right.1),
                    ),
                    bottom_right: (
                        top_left.0.max(bottom_right.0),
                        top_left.1.max(bottom_right.1),
                    ),
                },
                dep => dep,
            })
            .collect();
        for dep in &dep_set {
            match *dep {
                DepKey::Cell(pos) => {
                    self.dependents.entry(pos).or_default().insert(cell);
                }
                DepKey::Range {
                    top_left,
                    bottom_right,
                } => {
                    self.range_dependents.insert(top_left, bottom_right, cell);
                }
            }
        }
        self.dependencies.insert(cell, dep_set);
    }

    /// Direct and range references to the same cell count as one graph edge.
    pub fn dependents_of(&self, cell: CellPos) -> HashSet<CellPos> {
        let mut result = self.dependents.get(&cell).cloned().unwrap_or_default();
        self.range_dependents.query(cell, &mut result);
        result
    }

    /// Drop `cell` from the graph: removes its outgoing dependency edges and
    /// any reverse-edge bookkeeping. Use when the cell is cleared or rewritten
    /// as a non-formula value so stale entries don't accumulate.
    pub fn remove(&mut self, cell: CellPos) {
        if let Some(old_deps) = self.dependencies.remove(&cell) {
            for dep in &old_deps {
                match *dep {
                    DepKey::Cell(pos) => {
                        if let Some(set) = self.dependents.get_mut(&pos) {
                            set.remove(&cell);
                            if set.is_empty() {
                                self.dependents.remove(&pos);
                            }
                        }
                    }
                    DepKey::Range {
                        top_left,
                        bottom_right,
                    } => {
                        self.range_dependents.remove(top_left, bottom_right, cell);
                    }
                }
            }
        }
    }
}

pub fn extract_deps(formula: &str) -> Vec<DepKey> {
    let expr = match parser::parse(formula) {
        Ok(e) => e,
        Err(_) => return vec![],
    };
    let mut deps = Vec::new();
    collect_refs(&expr, (0, 0), &mut deps);
    deps
}

fn collect_refs(expr: &Expr, home: CellPos, out: &mut Vec<DepKey>) {
    match expr {
        Expr::CellRef(r) => {
            out.push(DepKey::Cell(r.position(home)));
        }
        Expr::Range { start, end } => {
            let start = start.position(home);
            let end = end.position(home);
            out.push(DepKey::Range {
                top_left: (start.0.min(end.0), start.1.min(end.1)),
                bottom_right: (start.0.max(end.0), start.1.max(end.1)),
            });
        }
        Expr::BinaryOp { left, right, .. } => {
            collect_refs(left, home, out);
            collect_refs(right, home, out);
        }
        Expr::UnaryNeg(inner) => collect_refs(inner, home, out),
        Expr::FnCall { args, .. } => {
            for arg in args {
                collect_refs(arg, home, out);
            }
        }
        _ => {}
    }
}

pub fn set_formula(sheet: &mut Sheet, deps: &mut DepGraph, pos: CellPos, raw: &str) {
    sheet.set_cell(pos, raw);
    let mut dep_list = Vec::new();
    if let Ok(expr) = sheet.formula_expr(pos) {
        collect_refs(&expr.0, pos, &mut dep_list);
    }
    deps.set_dependencies(pos, dep_list);
}

pub fn mark_dirty(sheet: &mut Sheet, deps: &DepGraph, pos: CellPos) {
    let mut queue = VecDeque::new();
    queue.push_back(pos);
    while let Some(cell) = queue.pop_front() {
        for dep in deps.dependents_of(cell) {
            if let Some(c) = sheet.cells.get_mut(&dep) {
                if !c.dirty {
                    c.dirty = true;
                    queue.push_back(dep);
                }
            }
        }
    }
}

pub fn recalculate(sheet: &mut Sheet, deps: &DepGraph) {
    sheet.prune_formula_cache();
    let formula_cells: Vec<CellPos> = sheet
        .cells
        .iter()
        .filter(|(_, cell)| cell.raw.starts_with('='))
        .map(|(pos, _)| *pos)
        .collect();

    let mut in_degree: HashMap<CellPos, usize> =
        formula_cells.iter().map(|&pos| (pos, 0)).collect();
    // Query only occupied formula positions, never the cells inside a range.
    for &cell in &formula_cells {
        for dep in deps.dependents_of(cell) {
            if let Some(degree) = in_degree.get_mut(&dep) {
                *degree += 1;
            }
        }
    }

    let mut queue: VecDeque<CellPos> = in_degree
        .iter()
        .filter(|(_, &deg)| deg == 0)
        .map(|(&pos, _)| pos)
        .collect();

    let mut order = Vec::new();

    while let Some(cell) = queue.pop_front() {
        order.push(cell);
        for dep in deps.dependents_of(cell) {
            if let Some(deg) = in_degree.get_mut(&dep) {
                *deg -= 1;
                if *deg == 0 {
                    queue.push_back(dep);
                }
            }
        }
    }

    let ordered_set: HashSet<CellPos> = order.iter().cloned().collect();
    for &cell in &formula_cells {
        if !ordered_set.contains(&cell) {
            if let Some(c) = sheet.cells.get_mut(&cell) {
                c.value = CellValue::Error(CellError::Circ);
                c.dirty = false;
            }
        }
    }

    for pos in order {
        let value = match sheet.formula_expr(pos) {
            Ok(expr) => eval::eval_expr_at(&expr.0, sheet, pos),
            Err(error) => CellValue::Error(error),
        };
        if let Some(cell) = sheet.cells.get_mut(&pos) {
            cell.value = value;
            cell.dirty = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{CellValue, Sheet};

    #[test]
    fn extract_deps_cell_ref() {
        let deps = extract_deps("A1+B1");
        assert_eq!(deps, vec![DepKey::Cell((0, 0)), DepKey::Cell((0, 1))]);
    }

    #[test]
    fn extract_deps_range() {
        let deps = extract_deps("SUM(A1:A3)");
        assert_eq!(
            deps,
            vec![DepKey::Range {
                top_left: (0, 0),
                bottom_right: (2, 0)
            }]
        );
    }

    #[test]
    fn extract_deps_no_refs() {
        let deps = extract_deps("1+2");
        assert!(deps.is_empty());
    }

    #[test]
    fn extract_normalizes_ranges_and_preserves_nested_refs() {
        assert_eq!(
            extract_deps("IF(A1>0,-SUM($D$5:B2),C3)"),
            vec![
                DepKey::Cell((0, 0)),
                DepKey::Range {
                    top_left: (1, 1),
                    bottom_right: (4, 3)
                },
                DepKey::Cell((2, 2)),
            ]
        );
        assert!(extract_deps("SUM(").is_empty());
    }

    #[test]
    fn huge_rectangular_range_is_one_edge() {
        let mut deps = DepGraph::new();
        let owner = (0, 26);
        deps.set_dependencies(owner, extract_deps("SUM(A1:ZZZ1000000)"));
        assert_eq!(deps.dependencies[&owner].len(), 1);
        assert!(deps.dependents.is_empty());
        assert_eq!(
            deps.dependents_of((999_999, 18_277)),
            HashSet::from([owner])
        );
        assert!(deps.dependents_of((1_000_000, 0)).is_empty());
        assert!(deps.dependents_of((0, 18_278)).is_empty());
    }

    #[test]
    fn range_queries_include_boundaries_and_deduplicate_overlaps() {
        let mut deps = DepGraph::new();
        let owner = (10, 10);
        deps.set_dependencies(owner, extract_deps("SUM(B2:D4,C3:E5)+C3"));
        for pos in [(1, 1), (1, 3), (3, 1), (3, 3), (2, 2), (4, 4)] {
            assert_eq!(deps.dependents_of(pos), HashSet::from([owner]));
        }
        for pos in [(0, 1), (1, 0), (1, 4), (4, 1), (5, 4)] {
            assert!(deps.dependents_of(pos).is_empty());
        }
    }

    #[test]
    fn replacing_and_removing_ranges_preserves_other_owners() {
        let mut deps = DepGraph::new();
        deps.set_dependencies((0, 5), extract_deps("SUM(A1:B3)+A1"));
        deps.set_dependencies((0, 6), extract_deps("SUM(A1:B3)"));
        deps.set_dependencies((0, 5), extract_deps("SUM(C1:D3)"));
        assert_eq!(deps.dependents_of((0, 0)), HashSet::from([(0, 6)]));
        assert_eq!(deps.dependents_of((2, 3)), HashSet::from([(0, 5)]));
        deps.remove((0, 6));
        deps.remove((0, 6));
        assert!(deps.dependents_of((0, 0)).is_empty());
        deps.remove((0, 5));
        assert!(deps.dependents_of((2, 3)).is_empty());
        assert!(deps.dependencies.is_empty());
        assert!(deps.dependents.is_empty());
    }

    #[test]
    fn range_dirty_propagation_includes_empty_cells_and_transitive_dependents() {
        let mut sheet = Sheet::new();
        let mut deps = DepGraph::new();
        set_formula(&mut sheet, &mut deps, (0, 5), "=SUM(B2:D4)");
        set_formula(&mut sheet, &mut deps, (0, 6), "=F1+1");
        set_formula(&mut sheet, &mut deps, (0, 7), "=SUM(A6:B7)");
        recalculate(&mut sheet, &deps);
        mark_dirty(&mut sheet, &deps, (0, 1));
        assert!(!sheet.cells[&(0, 5)].dirty);
        mark_dirty(&mut sheet, &deps, (2, 2));
        assert!(sheet.cells[&(0, 5)].dirty);
        assert!(sheet.cells[&(0, 6)].dirty);
        assert!(!sheet.cells[&(0, 7)].dirty);
        sheet.set_cell((2, 2), "4");
        recalculate(&mut sheet, &deps);
        assert_eq!(sheet.cells[&(0, 6)].value, CellValue::Number(5.0));
    }

    #[test]
    fn overlapping_ranges_and_direct_refs_have_consistent_topological_edges() {
        let mut sheet = Sheet::new();
        let mut deps = DepGraph::new();
        sheet.set_cell((0, 0), "2");
        set_formula(&mut sheet, &mut deps, (0, 1), "=A1*3");
        set_formula(&mut sheet, &mut deps, (0, 2), "=SUM(A1:B2,B1:B3)+B1");
        set_formula(&mut sheet, &mut deps, (0, 3), "=SUM(C1:C2)");
        for value in 2..12 {
            sheet.set_cell((0, 0), &value.to_string());
            mark_dirty(&mut sheet, &deps, (0, 0));
            recalculate(&mut sheet, &deps);
            assert_eq!(
                sheet.cells[&(0, 3)].value,
                CellValue::Number((value * 10) as f64)
            );
        }
    }

    #[test]
    fn range_cycles_and_their_dependents_are_circular() {
        for formula in ["=SUM(A1:A2)", "=SUM(B1:B2)"] {
            let mut sheet = Sheet::new();
            let mut deps = DepGraph::new();
            set_formula(&mut sheet, &mut deps, (0, 0), formula);
            set_formula(&mut sheet, &mut deps, (0, 1), "=SUM(A1:A2)");
            set_formula(&mut sheet, &mut deps, (0, 2), "=B1+1");
            for _ in 0..2 {
                mark_dirty(&mut sheet, &deps, (1, 0));
                recalculate(&mut sheet, &deps);
                for col in 0..3 {
                    assert_eq!(
                        sheet.cells[&(0, col)].value,
                        CellValue::Error(CellError::Circ)
                    );
                    assert!(!sheet.cells[&(0, col)].dirty);
                }
            }
        }
    }

    #[test]
    fn range_edges_follow_engine_rewrites_and_clears() {
        use crate::engine::SheetEngine;

        let mut sheet = Sheet::new();
        let mut deps = DepGraph::new();
        {
            let mut engine = SheetEngine::new(&mut sheet, &mut deps);
            engine.set_cell_raw((0, 0), "3");
            engine.set_cell_raw((0, 1), "=SUM(A1:A3)");
            engine.set_cell_raw_and_recalculate((0, 2), "=SUM(B1:B3)");
            engine.clear_cell((0, 0));
            engine.recalculate();
        }
        assert_eq!(sheet.cells[&(0, 2)].value, CellValue::Number(0.0));
        SheetEngine::new(&mut sheet, &mut deps).set_cell_raw_and_recalculate((0, 1), "7");
        assert!(deps.dependents_of((0, 0)).is_empty());
        assert_eq!(deps.dependents_of((0, 1)), HashSet::from([(0, 2)]));
        assert_eq!(sheet.cells[&(0, 2)].value, CellValue::Number(7.0));
        SheetEngine::new(&mut sheet, &mut deps).clear_cell((0, 2));
        assert!(deps.dependents_of((0, 1)).is_empty());
    }

    #[test]
    fn recalc_simple() {
        let mut sheet = Sheet::new();
        let mut deps = DepGraph::new();
        sheet.set_cell((0, 0), "10");
        set_formula(&mut sheet, &mut deps, (0, 1), "=A1+5");
        recalculate(&mut sheet, &deps);
        assert_eq!(
            sheet.get_cell((0, 1)).unwrap().value,
            CellValue::Number(15.0)
        );
    }

    #[test]
    fn recalc_chain() {
        let mut sheet = Sheet::new();
        let mut deps = DepGraph::new();
        sheet.set_cell((0, 0), "10");
        set_formula(&mut sheet, &mut deps, (0, 1), "=A1*2");
        set_formula(&mut sheet, &mut deps, (0, 2), "=B1+1");
        recalculate(&mut sheet, &deps);
        assert_eq!(
            sheet.get_cell((0, 1)).unwrap().value,
            CellValue::Number(20.0)
        );
        assert_eq!(
            sheet.get_cell((0, 2)).unwrap().value,
            CellValue::Number(21.0)
        );
    }

    #[test]
    fn recalc_circular_reference() {
        let mut sheet = Sheet::new();
        let mut deps = DepGraph::new();
        set_formula(&mut sheet, &mut deps, (0, 0), "=B1");
        set_formula(&mut sheet, &mut deps, (0, 1), "=A1");
        recalculate(&mut sheet, &deps);
        assert_eq!(
            sheet.get_cell((0, 0)).unwrap().value,
            CellValue::Error(CellError::Circ)
        );
        assert_eq!(
            sheet.get_cell((0, 1)).unwrap().value,
            CellValue::Error(CellError::Circ)
        );
    }

    #[test]
    fn recalc_after_value_change() {
        let mut sheet = Sheet::new();
        let mut deps = DepGraph::new();
        sheet.set_cell((0, 0), "10");
        set_formula(&mut sheet, &mut deps, (0, 1), "=A1+5");
        recalculate(&mut sheet, &deps);
        assert_eq!(
            sheet.get_cell((0, 1)).unwrap().value,
            CellValue::Number(15.0)
        );

        sheet.set_cell((0, 0), "20");
        mark_dirty(&mut sheet, &deps, (0, 0));
        recalculate(&mut sheet, &deps);
        assert_eq!(
            sheet.get_cell((0, 1)).unwrap().value,
            CellValue::Number(25.0)
        );
    }

    #[test]
    fn remove_drops_edges() {
        let mut sheet = Sheet::new();
        let mut deps = DepGraph::new();
        sheet.set_cell((0, 0), "10");
        set_formula(&mut sheet, &mut deps, (0, 1), "=A1+5");
        assert!(deps.dependencies.contains_key(&(0, 1)));
        assert!(deps.dependents.get(&(0, 0)).unwrap().contains(&(0, 1)));

        deps.remove((0, 1));

        assert!(!deps.dependencies.contains_key(&(0, 1)));
        assert!(!deps
            .dependents
            .get(&(0, 0))
            .map(|s| s.contains(&(0, 1)))
            .unwrap_or(false));
    }

    #[test]
    fn self_reference_is_circular() {
        let mut sheet = Sheet::new();
        let mut deps = DepGraph::new();
        set_formula(&mut sheet, &mut deps, (0, 0), "=A1+1");
        recalculate(&mut sheet, &deps);
        assert_eq!(
            sheet.get_cell((0, 0)).unwrap().value,
            CellValue::Error(CellError::Circ)
        );
    }

    #[test]
    fn shared_formulas_use_their_own_home_and_dependencies() {
        let mut sheet = Sheet::new();
        let mut deps = DepGraph::new();
        for row in 0..3 {
            sheet.set_cell((row, 0), &(row + 2).to_string());
            sheet.set_cell((row, 1), &(row + 3).to_string());
            let raw = format!("=A{}*B{}", row + 1, row + 1);
            set_formula(&mut sheet, &mut deps, (row, 2), &raw);
            assert_eq!(
                deps.dependencies[&(row, 2)],
                HashSet::from([DepKey::Cell((row, 0)), DepKey::Cell((row, 1))])
            );
            assert_eq!(sheet.get_cell((row, 2)).unwrap().raw, raw);
        }
        let first = sheet.formula_expr((0, 2)).unwrap();
        for row in 1..3 {
            assert!(std::sync::Arc::ptr_eq(
                &first,
                &sheet.formula_expr((row, 2)).unwrap()
            ));
        }
        recalculate(&mut sheet, &deps);
        for (row, expected) in [6.0, 12.0, 20.0].into_iter().enumerate() {
            assert_eq!(
                sheet.get_cell((row, 2)).unwrap().value,
                CellValue::Number(expected)
            );
        }
        sheet.set_cell((1, 0), "10");
        mark_dirty(&mut sheet, &deps, (1, 0));
        recalculate(&mut sheet, &deps);
        assert_eq!(
            sheet.get_cell((1, 2)).unwrap().value,
            CellValue::Number(40.0)
        );
        assert!(std::sync::Arc::ptr_eq(
            &first,
            &sheet.formula_expr((0, 2)).unwrap()
        ));
    }

    #[test]
    fn cached_ranges_mixed_refs_and_lazy_branches_match_direct_evaluation() {
        let mut sheet = Sheet::new();
        let mut deps = DepGraph::new();
        for row in 0..5 {
            sheet.set_cell((row, 0), &(row + 1).to_string());
            sheet.set_cell((row, 1), &(row + 2).to_string());
        }
        for (pos, raw) in [
            ((0, 2), "=IF(A1>0,SUM(A1:B2)+$A1+A$1+$A$1,1/0)"),
            ((1, 2), "=IF(A2>0,SUM(A2:B3)+$A2+A$1+$A$1,1/0)"),
            ((2, 2), "=IF(A3>0,SUM(B4:A3)+$A3+A$1+$A$1,1/0)"),
            ((3, 2), "=-A4+ROUND(B4/3,2)"),
        ] {
            let expected = eval::evaluate(&raw[1..], &sheet);
            set_formula(&mut sheet, &mut deps, pos, raw);
            recalculate(&mut sheet, &deps);
            assert_eq!(sheet.get_cell(pos).unwrap().value, expected, "{raw}");
        }
        assert_eq!(
            deps.dependencies[&(1, 2)],
            HashSet::from([
                DepKey::Cell((0, 0)),
                DepKey::Cell((1, 0)),
                DepKey::Range {
                    top_left: (1, 0),
                    bottom_right: (2, 1),
                },
            ])
        );
    }

    #[test]
    fn shared_ranges_keep_compact_edges_and_formula_predecessors() {
        let mut sheet = Sheet::new();
        let mut deps = DepGraph::new();
        sheet.set_cell((0, 0), "2");
        sheet.set_cell((2, 0), "4");
        set_formula(&mut sheet, &mut deps, (1, 0), "=A1*3");
        set_formula(&mut sheet, &mut deps, (0, 2), "=SUM(A1:A2)");
        set_formula(&mut sheet, &mut deps, (1, 2), "=SUM(A2:A3)");
        assert!(std::sync::Arc::ptr_eq(
            &sheet.formula_expr((0, 2)).unwrap(),
            &sheet.formula_expr((1, 2)).unwrap(),
        ));
        for row in 0..2 {
            assert_eq!(
                deps.dependencies[&(row, 2)],
                HashSet::from([DepKey::Range {
                    top_left: (row, 0),
                    bottom_right: (row + 1, 0),
                }]),
            );
        }
        recalculate(&mut sheet, &deps);
        assert_eq!(sheet.cells[&(0, 2)].value, CellValue::Number(8.0));
        assert_eq!(sheet.cells[&(1, 2)].value, CellValue::Number(10.0));
        sheet.set_cell((0, 0), "3");
        mark_dirty(&mut sheet, &deps, (0, 0));
        assert!(sheet.cells[&(0, 2)].dirty);
        assert!(sheet.cells[&(1, 2)].dirty);
        recalculate(&mut sheet, &deps);
        assert_eq!(sheet.cells[&(0, 2)].value, CellValue::Number(12.0));
        assert_eq!(sheet.cells[&(1, 2)].value, CellValue::Number(13.0));
    }

    #[test]
    fn cache_tracks_replacement_clear_clone_and_sort() {
        let mut sheet = Sheet::new();
        let mut deps = DepGraph::new();
        sheet.set_cell((0, 0), "2");
        sheet.set_cell((1, 0), "1");
        set_formula(&mut sheet, &mut deps, (0, 1), "=A1+1");
        set_formula(&mut sheet, &mut deps, (1, 1), "=A2+1");
        let mut cloned = sheet.clone();
        set_formula(&mut cloned, &mut deps, (0, 1), "=A1+5");
        recalculate(&mut cloned, &deps);
        assert_eq!(
            cloned.get_cell((0, 1)).unwrap().value,
            CellValue::Number(7.0)
        );
        recalculate(&mut sheet, &deps);
        assert_eq!(
            sheet.get_cell((0, 1)).unwrap().value,
            CellValue::Number(3.0)
        );
        sheet.sort_by_column(0, true);
        recalculate(&mut sheet, &deps);
        assert_eq!(sheet.get_cell((0, 1)).unwrap().raw, "=A1+1");
        assert_eq!(
            sheet.get_cell((0, 1)).unwrap().value,
            CellValue::Number(2.0)
        );

        set_formula(&mut sheet, &mut deps, (0, 1), "=A1+");
        recalculate(&mut sheet, &deps);
        assert_eq!(
            sheet.get_cell((0, 1)).unwrap().value,
            CellValue::Error(CellError::Parse { col: 5 })
        );
        sheet.set_cell((0, 1), "9");
        deps.remove((0, 1));
        recalculate(&mut sheet, &deps);
        assert_eq!(
            sheet.get_cell((0, 1)).unwrap().value,
            CellValue::Number(9.0)
        );
        sheet.clear_cell((0, 1));
        set_formula(&mut sheet, &mut deps, (0, 1), "=A1+2");
        recalculate(&mut sheet, &deps);
        assert_eq!(
            sheet.get_cell((0, 1)).unwrap().value,
            CellValue::Number(3.0)
        );
    }

    #[test]
    fn cache_checks_public_raw_edits_and_cell_moves() {
        let mut sheet = Sheet::new();
        let deps = DepGraph::new();
        sheet.set_cell((0, 0), "5");
        sheet.set_cell((1, 0), "10");
        sheet.set_cell((0, 1), "=A1+1");
        recalculate(&mut sheet, &deps);
        sheet.cells.get_mut(&(0, 1)).unwrap().raw = "=A1+2".to_owned();
        recalculate(&mut sheet, &deps);
        assert_eq!(
            sheet.get_cell((0, 1)).unwrap().value,
            CellValue::Number(7.0)
        );
        let cell = sheet.cells.remove(&(0, 1)).unwrap();
        sheet.cells.insert((1, 1), cell);
        recalculate(&mut sheet, &deps);
        assert_eq!(
            sheet.get_cell((1, 1)).unwrap().value,
            CellValue::Number(7.0)
        );
    }
}
