pub use cell_sheet_core::formula::adjust::adjust_formula;

#[derive(Debug, Clone)]
pub enum Register {
    Cell(String),
    Row(Vec<String>),
    /// Line-wise multi-row register produced by `[count]dd` / `[count]yy`
    /// when count > 1. Pastes line-wise (below for `p`, above for `P`),
    /// like vim's linewise register.
    Rows(Vec<Vec<String>>),
    Block(Vec<Vec<String>>),
}
