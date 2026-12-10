use std::hash::{Hash, Hasher};

use crate::model::{col_label_to_index, CellPos};

#[derive(Debug, Clone, PartialEq, Hash)]
pub struct CellRef {
    pub col: usize,
    pub row: usize,
    pub abs_col: bool,
    pub abs_row: bool,
}

impl CellRef {
    // Cached expressions encode relative offsets modulo usize. Wrapping addition
    // recovers the original coordinate, including references above/left of home.
    pub(crate) fn position(&self, home: CellPos) -> CellPos {
        (
            if self.abs_row {
                self.row
            } else {
                self.row.wrapping_add(home.0)
            },
            if self.abs_col {
                self.col
            } else {
                self.col.wrapping_add(home.1)
            },
        )
    }

    pub(crate) fn make_relative(&mut self, home: CellPos) {
        if !self.abs_row {
            self.row = self.row.wrapping_sub(home.0);
        }
        if !self.abs_col {
            self.col = self.col.wrapping_sub(home.1);
        }
    }

    /// Create from display-style strings (col="A", row="1") where row is 1-indexed.
    pub fn from_display(col: &str, row: &str, abs_col: bool, abs_row: bool) -> Option<Self> {
        let col_idx = col_label_to_index(col)?;
        let row_idx: usize = row.parse::<usize>().ok()?.checked_sub(1)?;
        Some(CellRef {
            col: col_idx,
            row: row_idx,
            abs_col,
            abs_row,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Hash)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Gt,
    Gte,
    Lt,
    Lte,
    Eq,
    Neq,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Number(f64),
    Text(String),
    Bool(bool),
    CellRef(CellRef),
    Range {
        start: CellRef,
        end: CellRef,
    },
    BinaryOp {
        op: Op,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    UnaryNeg(Box<Expr>),
    FnCall {
        name: String,
        args: Vec<Expr>,
    },
}

impl Hash for Expr {
    fn hash<H: Hasher>(&self, state: &mut H) {
        std::mem::discriminant(self).hash(state);
        match self {
            // PartialEq considers positive and negative zero equal.
            Expr::Number(n) => (if *n == 0.0 { 0.0 } else { *n }).to_bits().hash(state),
            Expr::Text(s) => s.hash(state),
            Expr::Bool(b) => b.hash(state),
            Expr::CellRef(r) => r.hash(state),
            Expr::Range { start, end } => {
                start.hash(state);
                end.hash(state);
            }
            Expr::BinaryOp { op, left, right } => {
                op.hash(state);
                left.hash(state);
                right.hash(state);
            }
            Expr::UnaryNeg(inner) => inner.hash(state),
            Expr::FnCall { name, args } => {
                name.hash(state);
                args.hash(state);
            }
        }
    }
}
