pub use cell_sheet_core::formula::adjust::adjust_formula;
use cell_sheet_core::model::CellPos;

/// Each register keeps where it was yanked from, so a pasted formula's
/// references move by the distance from there to where it is pasted.
#[derive(Debug, Clone)]
pub enum Register {
    Cell(CellPos, String),
    Row(usize, Vec<String>),
    /// Line-wise multi-row register produced by `[count]dd` / `[count]yy`
    /// when count > 1. Pastes line-wise (below for `p`, above for `P`),
    /// like vim's linewise register.
    Rows(usize, Vec<Vec<String>>),
    Block(CellPos, Vec<Vec<String>>),
}
