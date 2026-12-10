use std::collections::{HashMap, HashSet, VecDeque};

use crate::formula::ast::*;
use crate::formula::eval;
use crate::formula::parser;
use crate::model::{CellError, CellPos, CellValue, Sheet};

#[derive(Debug, Clone)]
pub struct DepGraph {
    pub dependents: HashMap<CellPos, HashSet<CellPos>>,
    pub dependencies: HashMap<CellPos, HashSet<CellPos>>,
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
        }
    }

    pub fn set_dependencies(&mut self, cell: CellPos, deps: Vec<CellPos>) {
        if let Some(old_deps) = self.dependencies.remove(&cell) {
            for dep in &old_deps {
                if let Some(set) = self.dependents.get_mut(dep) {
                    set.remove(&cell);
                }
            }
        }
        let dep_set: HashSet<CellPos> = deps.into_iter().collect();
        for dep in &dep_set {
            self.dependents.entry(*dep).or_default().insert(cell);
        }
        self.dependencies.insert(cell, dep_set);
    }

    /// Drop `cell` from the graph: removes its outgoing dependency edges and
    /// any reverse-edge bookkeeping. Use when the cell is cleared or rewritten
    /// as a non-formula value so stale entries don't accumulate.
    pub fn remove(&mut self, cell: CellPos) {
        if let Some(old_deps) = self.dependencies.remove(&cell) {
            for dep in &old_deps {
                if let Some(set) = self.dependents.get_mut(dep) {
                    set.remove(&cell);
                }
            }
        }
    }
}

pub fn extract_deps(formula: &str) -> Vec<CellPos> {
    let expr = match parser::parse(formula) {
        Ok(e) => e,
        Err(_) => return vec![],
    };
    let mut deps = Vec::new();
    collect_refs(&expr, (0, 0), &mut deps);
    deps
}

fn collect_refs(expr: &Expr, home: CellPos, out: &mut Vec<CellPos>) {
    match expr {
        Expr::CellRef(r) => {
            out.push(r.position(home));
        }
        Expr::Range { start, end } => {
            let start = start.position(home);
            let end = end.position(home);
            let r1 = start.0.min(end.0);
            let r2 = start.0.max(end.0);
            let c1 = start.1.min(end.1);
            let c2 = start.1.max(end.1);
            for r in r1..=r2 {
                for c in c1..=c2 {
                    out.push((r, c));
                }
            }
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
        if let Some(dependents) = deps.dependents.get(&cell) {
            for &dep in dependents {
                if let Some(c) = sheet.cells.get_mut(&dep) {
                    if !c.dirty {
                        c.dirty = true;
                        queue.push_back(dep);
                    }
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

    let formula_set: HashSet<CellPos> = formula_cells.iter().cloned().collect();

    let mut in_degree: HashMap<CellPos, usize> = HashMap::new();
    for &cell in &formula_cells {
        let count = deps
            .dependencies
            .get(&cell)
            .map(|d| d.iter().filter(|p| formula_set.contains(p)).count())
            .unwrap_or(0);
        in_degree.insert(cell, count);
    }

    let mut queue: VecDeque<CellPos> = in_degree
        .iter()
        .filter(|(_, &deg)| deg == 0)
        .map(|(&pos, _)| pos)
        .collect();

    let mut order = Vec::new();

    while let Some(cell) = queue.pop_front() {
        order.push(cell);
        if let Some(dependents) = deps.dependents.get(&cell) {
            for &dep in dependents {
                if let Some(deg) = in_degree.get_mut(&dep) {
                    *deg -= 1;
                    if *deg == 0 {
                        queue.push_back(dep);
                    }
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
        assert_eq!(deps, vec![(0, 0), (0, 1)]);
    }

    #[test]
    fn extract_deps_range() {
        let deps = extract_deps("SUM(A1:A3)");
        assert_eq!(deps, vec![(0, 0), (1, 0), (2, 0)]);
    }

    #[test]
    fn extract_deps_no_refs() {
        let deps = extract_deps("1+2");
        assert!(deps.is_empty());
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
                HashSet::from([(row, 0), (row, 1)])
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
            HashSet::from([(0, 0), (1, 0), (1, 1), (2, 0), (2, 1)])
        );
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
            CellValue::Error(CellError::Parse)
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
