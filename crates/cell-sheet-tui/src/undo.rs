use cell_sheet_core::model::CellPos;

#[derive(Debug, Clone)]
pub enum UndoEntry {
    CellEdit {
        pos: CellPos,
        old_raw: String,
        new_raw: String,
    },
    /// A group of cell edits applied atomically (e.g. `dd` deleting a row,
    /// visual-mode `d` clearing a range, or `p`/`P` pasting a register).
    /// Each tuple is `(pos, old_raw, new_raw)`.
    MultiCellEdit {
        changes: Vec<(CellPos, String, String)>,
    },
    ColumnWidth {
        col: usize,
        old_width: u16,
        new_width: u16,
    },
}

pub struct UndoStack {
    undo: Vec<UndoEntry>,
    redo: Vec<UndoEntry>,
}

impl UndoStack {
    pub fn new() -> Self {
        UndoStack {
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }
    pub fn push(&mut self, entry: UndoEntry) {
        self.undo.push(entry);
        self.redo.clear();
    }
    pub fn undo(&mut self) -> Option<UndoEntry> {
        let entry = self.undo.pop()?;
        self.redo.push(entry.clone());
        Some(entry)
    }
    pub fn redo(&mut self) -> Option<UndoEntry> {
        let entry = self.redo.pop()?;
        self.undo.push(entry.clone());
        Some(entry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell_edit(pos: CellPos, old_raw: &str, new_raw: &str) -> UndoEntry {
        UndoEntry::CellEdit {
            pos,
            old_raw: old_raw.to_string(),
            new_raw: new_raw.to_string(),
        }
    }

    fn assert_cell_edit(entry: Option<UndoEntry>, expected: (CellPos, &str, &str)) {
        let Some(UndoEntry::CellEdit {
            pos,
            old_raw,
            new_raw,
        }) = entry
        else {
            panic!("expected a cell edit, got {entry:?}");
        };
        assert_eq!((pos, old_raw.as_str(), new_raw.as_str()), expected);
    }

    #[test]
    fn undo_empty_returns_none() {
        assert!(UndoStack::new().undo().is_none());
    }

    #[test]
    fn redo_empty_returns_none() {
        assert!(UndoStack::new().redo().is_none());
    }

    #[test]
    fn push_clears_redo() {
        let mut stack = UndoStack::new();
        stack.push(cell_edit((0, 0), "", "first"));
        stack.push(cell_edit((0, 0), "first", "second"));
        assert_cell_edit(stack.undo(), ((0, 0), "first", "second"));
        assert_cell_edit(stack.undo(), ((0, 0), "", "first"));

        stack.push(cell_edit((1, 2), "old", "replacement"));

        assert!(stack.redo().is_none());
        assert_cell_edit(stack.undo(), ((1, 2), "old", "replacement"));
        assert!(stack.undo().is_none());
        assert_cell_edit(stack.redo(), ((1, 2), "old", "replacement"));
        assert!(stack.redo().is_none());
    }

    #[test]
    fn undo_redo_roundtrip() {
        let mut stack = UndoStack::new();
        let edits = [
            ((0, 0), "", "42"),
            ((1, 2), "text", "=A1+1"),
            ((0, 0), "42", "100"),
        ];
        for &(pos, old_raw, new_raw) in &edits {
            stack.push(cell_edit(pos, old_raw, new_raw));
        }

        for _ in 0..2 {
            for &expected in edits.iter().rev() {
                assert_cell_edit(stack.undo(), expected);
            }
            assert!(stack.undo().is_none());

            for &expected in &edits {
                assert_cell_edit(stack.redo(), expected);
            }
            assert!(stack.redo().is_none());
        }
    }

    #[test]
    fn multi_cell_edit_roundtrip() {
        let mut stack = UndoStack::new();
        let changes = vec![
            ((0, 0), "42".to_string(), String::new()),
            ((1, 2), "=A1+1".to_string(), String::new()),
        ];
        stack.push(UndoEntry::MultiCellEdit {
            changes: changes.clone(),
        });

        for entry in [stack.undo(), stack.redo(), stack.undo()] {
            let Some(UndoEntry::MultiCellEdit { changes: actual }) = entry else {
                panic!("expected a multi-cell edit, got {entry:?}");
            };
            assert_eq!(actual, changes);
        }
        assert!(stack.undo().is_none());
    }
}
