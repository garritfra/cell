use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Weak};

use super::ast::Expr;
use super::parser;
use crate::model::{CellError, CellPos};

/// A parsed expression whose non-absolute references are offsets from home.
#[derive(Debug, PartialEq)]
pub(crate) struct FormulaExpr(pub Expr);

impl FormulaExpr {
    fn parse(raw: &str, home: CellPos) -> Result<Self, CellError> {
        let body = raw.strip_prefix('=').ok_or(CellError::Parse { col: 1 })?;
        let mut expr = parser::parse(body).map_err(|e| e.shift_col(1))?;
        normalize(&mut expr, home);
        Ok(Self(expr))
    }
}

fn normalize(expr: &mut Expr, home: CellPos) {
    match expr {
        Expr::CellRef(r) => r.make_relative(home),
        Expr::Range { start, end } => {
            start.make_relative(home);
            end.make_relative(home);
        }
        Expr::BinaryOp { left, right, .. } => {
            normalize(left, home);
            normalize(right, home);
        }
        Expr::UnaryNeg(inner) => normalize(inner, home),
        Expr::FnCall { name, args } => {
            name.make_ascii_uppercase();
            for arg in args {
                normalize(arg, home);
            }
        }
        _ => {}
    }
}

#[derive(Debug, Clone)]
struct CachedFormula {
    raw: String,
    expr: Result<Arc<FormulaExpr>, CellError>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct FormulaCache {
    cells: HashMap<CellPos, CachedFormula>,
    shapes: HashMap<u64, Vec<Weak<FormulaExpr>>>,
    insertions: usize,
}

impl FormulaCache {
    pub fn get(&mut self, pos: CellPos, raw: &str) -> Result<Arc<FormulaExpr>, CellError> {
        if let Some(cached) = self.cells.get(&pos) {
            if cached.raw == raw {
                return cached.expr.clone();
            }
        }
        self.cells.remove(&pos);
        let expr = FormulaExpr::parse(raw, pos).map(|expr| {
            let mut hasher = DefaultHasher::new();
            expr.0.hash(&mut hasher);
            self.intern(hasher.finish(), expr)
        });
        self.cells.insert(
            pos,
            CachedFormula {
                raw: raw.to_owned(),
                expr: expr.clone(),
            },
        );
        self.insertions += 1;
        if self.insertions >= self.cells.len().max(256) {
            self.prune_shapes();
        }
        expr
    }

    fn intern(&mut self, hash: u64, expr: FormulaExpr) -> Arc<FormulaExpr> {
        let bucket = self.shapes.entry(hash).or_default();
        for candidate in bucket.iter().filter_map(Weak::upgrade) {
            if *candidate == expr {
                return candidate;
            }
        }
        let expr = Arc::new(expr);
        bucket.push(Arc::downgrade(&expr));
        expr
    }

    pub fn remove(&mut self, pos: CellPos) {
        self.cells.remove(&pos);
    }

    pub fn retain(&mut self, mut is_formula: impl FnMut(CellPos) -> bool) {
        self.cells.retain(|&pos, _| is_formula(pos));
        self.prune_shapes();
    }

    fn prune_shapes(&mut self) {
        self.shapes.retain(|_, bucket| {
            bucket.retain(|expr| expr.strong_count() > 0);
            !bucket.is_empty()
        });
        self.insertions = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translated_formulas_share_a_shape() {
        let mut cache = FormulaCache::default();
        let first = cache.get((0, 2), "=A1*B1").unwrap();
        let second = cache.get((1, 2), "= a2 * (b2)").unwrap();
        let third = cache.get((2, 3), "=B3*C3").unwrap();
        assert!(Arc::ptr_eq(&first, &second));
        assert!(Arc::ptr_eq(&first, &third));
        assert!(!Arc::ptr_eq(&first, &cache.get((1, 3), "=A2*B2").unwrap()));
    }

    #[test]
    fn ranges_mixed_refs_and_functions_are_normalized() {
        let mut cache = FormulaCache::default();
        let first = cache.get((0, 2), "=if(TRUE,SUM($A1:B$5),$A$1)").unwrap();
        let second = cache.get((1, 3), "=IF(TRUE,sum($A2:C$5),$A$1)").unwrap();
        assert!(Arc::ptr_eq(&first, &second));
        for raw in [
            "=IF(TRUE,SUM($B2:C$5),$A$1)",
            "=IF(TRUE,SUM($A2:C$6),$A$1)",
            "=IF(FALSE,SUM($A2:C$5),$A$1)",
        ] {
            assert!(!Arc::ptr_eq(&first, &cache.get((1, 3), raw).unwrap()));
        }
    }

    #[test]
    fn hash_collisions_do_not_alias_expressions() {
        let mut cache = FormulaCache::default();
        let first = cache.intern(0, FormulaExpr::parse("=1", (0, 0)).unwrap());
        let other = cache.intern(0, FormulaExpr::parse("=2", (0, 0)).unwrap());
        let same = cache.intern(0, FormulaExpr::parse("=1.0", (0, 0)).unwrap());
        assert!(!Arc::ptr_eq(&first, &other));
        assert!(Arc::ptr_eq(&first, &same));
    }

    #[test]
    fn edits_errors_and_cleanup() {
        let mut cache = FormulaCache::default();
        let first = cache.get((0, 0), "=1").unwrap();
        assert!(Arc::ptr_eq(&first, &cache.get((0, 0), "=1").unwrap()));
        let weak = Arc::downgrade(&first);
        drop(first);
        assert_eq!(cache.get((0, 0), "=1+"), Err(CellError::Parse { col: 4 }));
        assert_eq!(
            cache.get((0, 0), "=SUM(A1 B1)"),
            Err(CellError::Parse { col: 9 })
        );
        assert_eq!(cache.get((0, 0), "=A0"), Err(CellError::Ref));
        assert!(weak.upgrade().is_none());
        cache.get((0, 0), "=2").unwrap();
        cache.remove((0, 0));
        cache.prune_shapes();
        assert!(cache.cells.is_empty());
        assert!(cache.shapes.is_empty());
    }

    #[test]
    fn a_copied_column_retains_one_ast() {
        let mut cache = FormulaCache::default();
        for row in 0..10_000 {
            cache
                .get((row, 2), &format!("=A{}*B{}", row + 1, row + 1))
                .unwrap();
        }
        assert_eq!(cache.cells.len(), 10_000);
        assert_eq!(cache.shapes.len(), 1);
        assert_eq!(cache.shapes.values().next().unwrap().len(), 1);
    }

    #[test]
    fn literals_operators_and_reference_flags_distinguish_shapes() {
        let mut cache = FormulaCache::default();
        for (row, raw) in [
            "=1+2", "=1-2", "=2+2", "=\"one\"", "=\"ONE\"", "=TRUE", "=FALSE", "=A1", "=$A1",
            "=A$1", "=$A$1",
        ]
        .into_iter()
        .enumerate()
        {
            cache.get((row, 1), raw).unwrap();
        }
        assert_eq!(cache.shapes.len(), 11);
    }

    #[test]
    fn equal_signed_zeros_have_equal_hashes() {
        let mut positive = DefaultHasher::new();
        let mut negative = DefaultHasher::new();
        Expr::Number(0.0).hash(&mut positive);
        Expr::Number(-0.0).hash(&mut negative);
        assert_eq!(positive.finish(), negative.finish());
    }

    #[test]
    fn editing_one_cell_does_not_retain_all_old_shapes() {
        let mut cache = FormulaCache::default();
        for number in 0..1_000 {
            cache.get((0, 0), &format!("={number}")).unwrap();
        }
        assert!(cache.shapes.len() <= 256);
        cache.prune_shapes();
        assert_eq!(cache.shapes.len(), 1);
    }
}
