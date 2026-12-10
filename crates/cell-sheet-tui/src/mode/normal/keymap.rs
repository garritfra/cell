//! Normal-mode keymap. Each binding carries its own help entry, so a key
//! cannot be added without documenting it.

use super::{Count, Key};
use crate::action::{Action, CaseOp, Direction, Mode, SearchDirection};
use crate::app::App;
use cell_sheet_core::help::{HelpCategory, HelpEntry};
use crossterm::event::KeyCode;

pub enum Run {
    /// Runs as soon as the key sequence is complete.
    Now(fn(&App, Count) -> Action),
    /// Waits for one more key and passes its character (`ma`, `fx`).
    WithArg(fn(&App, char) -> Action),
}

pub struct Binding {
    /// Key sequences in help-tag notation, e.g. `"gg"`, `"Ctrl+O"`, `"Left"`.
    /// Each one must also be a tag of `help`.
    pub keys: &'static [&'static str],
    pub run: Run,
    pub help: HelpEntry,
}

/// Parse a key sequence written in help-tag notation.
pub fn parse_keys(spec: &str) -> Option<Vec<Key>> {
    let named = match spec {
        "Enter" => Some(KeyCode::Enter),
        "Tab" => Some(KeyCode::Tab),
        "Left" => Some(KeyCode::Left),
        "Right" => Some(KeyCode::Right),
        "Up" => Some(KeyCode::Up),
        "Down" => Some(KeyCode::Down),
        _ => None,
    };
    if let Some(code) = named {
        return Some(vec![Key::Code(code)]);
    }
    if let Some(rest) = spec.strip_prefix("Ctrl+") {
        let mut chars = rest.chars();
        return match (chars.next(), chars.next()) {
            (Some(c), None) if c.is_ascii_alphabetic() => {
                Some(vec![Key::Ctrl(c.to_ascii_lowercase())])
            }
            _ => None,
        };
    }
    if spec.is_empty() {
        return None;
    }
    Some(spec.chars().map(Key::Char).collect())
}

fn mark_arg(c: char) -> Option<char> {
    c.is_ascii_lowercase().then_some(c)
}

/// Digits are handled by the input engine, not by a binding, so the count
/// prefix has its own help entry.
pub static COUNT_HELP: HelpEntry = HelpEntry {
    tags: &["count", "[count]", "N"],
    category: HelpCategory::Normal,
    summary: "Numeric count prefix",
    detail: "Type digits before a motion or operator to repeat or scale it,\n\
             vim-style. Examples: 5j moves 5 rows down, 10G jumps to row 10,\n\
             3dd deletes 3 rows, 4yy yanks 4 rows, 2w hops 2 non-empty cells.\n\
             The count is shown in the status line as you type.\n\n\
             0 alone goes to the first column; only after a non-zero digit\n\
             does 0 extend the count (so 10j really moves 10 rows).\n\n\
             Esc cancels a partially-typed count. Counts apply to:\n\
             h j k l, Up/Down/Left/Right, w b, gg G, dd yy.\n\n\
             Operator-pending counts: you can also place a count between the\n\
             operator and the motion (e.g. d3j, y2k). If both an outer count\n\
             and an inner motion count are given they multiply: 5d2j clears\n\
             10 rows downward from the cursor.",
};

pub static NORMAL_KEYMAP: &[Binding] = &[
    Binding {
        keys: &["h", "Left"],
        run: Run::Now(|_, n| Action::MoveCursor(Direction::Left, n.or_one())),
        help: HelpEntry {
            tags: &["h", "Left"],
            category: HelpCategory::Normal,
            summary: "Move cursor left ([count]h)",
            detail: "Move the cursor one column to the left. Stops at column A.\n\
                     With a count prefix, moves [count] columns.\n\
                     Alias: Left arrow",
        },
    },
    Binding {
        keys: &["j", "Down"],
        run: Run::Now(|_, n| Action::MoveCursor(Direction::Down, n.or_one())),
        help: HelpEntry {
            tags: &["j", "Down"],
            category: HelpCategory::Normal,
            summary: "Move cursor down ([count]j)",
            detail: "Move the cursor one row down. With a count prefix, moves\n\
                     [count] rows.\nAlias: Down arrow",
        },
    },
    Binding {
        keys: &["k", "Up"],
        run: Run::Now(|_, n| Action::MoveCursor(Direction::Up, n.or_one())),
        help: HelpEntry {
            tags: &["k", "Up"],
            category: HelpCategory::Normal,
            summary: "Move cursor up ([count]k)",
            detail: "Move the cursor one row up. Stops at row 1. With a count\n\
                     prefix, moves [count] rows.\nAlias: Up arrow",
        },
    },
    Binding {
        keys: &["l", "Right"],
        run: Run::Now(|_, n| Action::MoveCursor(Direction::Right, n.or_one())),
        help: HelpEntry {
            tags: &["l", "Right"],
            category: HelpCategory::Normal,
            summary: "Move cursor right ([count]l)",
            detail: "Move the cursor one column to the right. With a count prefix,\n\
                     moves [count] columns.\nAlias: Right arrow",
        },
    },
    Binding {
        keys: &["gg"],
        run: Run::Now(|_, n| n.typed().map_or(Action::GotoFirstRow, Action::GotoRow)),
        help: HelpEntry {
            tags: &["gg"],
            category: HelpCategory::Normal,
            summary: "Go to first row / row N ([count]gg)",
            detail: "Move the cursor to row 1, keeping the current column.\n\
                     With a count prefix, jumps to row [count] (1-indexed).",
        },
    },
    Binding {
        keys: &["G"],
        run: Run::Now(|_, n| n.typed().map_or(Action::GotoLastRow, Action::GotoRow)),
        help: HelpEntry {
            tags: &["G"],
            category: HelpCategory::Normal,
            summary: "Go to last row / row N ([count]G)",
            detail: "Move the cursor to the last row with data, keeping the\n\
                     current column. With a count prefix, jumps to row [count]\n\
                     (1-indexed) instead.",
        },
    },
    Binding {
        keys: &["0"],
        run: Run::Now(|_, _| Action::GotoFirstCol),
        help: HelpEntry {
            tags: &["0"],
            category: HelpCategory::Normal,
            summary: "Go to first column",
            detail: "Move the cursor to column A, keeping the current row.",
        },
    },
    Binding {
        keys: &["$"],
        run: Run::Now(|_, _| Action::GotoLastCol),
        help: HelpEntry {
            tags: &["$"],
            category: HelpCategory::Normal,
            summary: "Go to last column",
            detail: "Move the cursor to the last column with data, keeping the current row.",
        },
    },
    Binding {
        keys: &["w"],
        run: Run::Now(|_, n| Action::NextNonEmpty(n.or_one())),
        help: HelpEntry {
            tags: &["w"],
            category: HelpCategory::Normal,
            summary: "Next non-empty cell ([count]w)",
            detail: "Jump to the next non-empty cell to the right in the current\n\
                     row. With a count prefix, hops [count] non-empty cells.",
        },
    },
    Binding {
        keys: &["b"],
        run: Run::Now(|_, n| Action::PrevNonEmpty(n.or_one())),
        help: HelpEntry {
            tags: &["b"],
            category: HelpCategory::Normal,
            summary: "Previous non-empty cell ([count]b)",
            detail: "Jump to the previous non-empty cell to the left in the\n\
                     current row. With a count prefix, hops [count] non-empty\n\
                     cells back.",
        },
    },
    Binding {
        keys: &["dd"],
        run: Run::Now(|app, n| Action::DeleteRow {
            start: app.cursor.0,
            count: n.or_one(),
        }),
        help: HelpEntry {
            tags: &["dd"],
            category: HelpCategory::Normal,
            summary: "Delete current row ([count]dd)",
            detail: "Deletes all cells in the current row. With a count prefix,\n\
                     deletes [count] rows starting at the cursor; the deleted\n\
                     rows are stored line-wise in the register and can be\n\
                     pasted as a block with p (below) or P (above). Undoable\n\
                     with u.\n\n\
                     To clear a range using a motion instead of repeating the\n\
                     operator, use d{motion}: see dj, dk, dl, dh.",
        },
    },
    Binding {
        keys: &["dj"],
        run: Run::Now(|app, n| Action::ClearRange {
            start: (app.cursor.0, 0),
            end: (app.cursor.0.saturating_add(n.with_motion()), usize::MAX),
        }),
        help: HelpEntry {
            tags: &["dj", "d3j"],
            category: HelpCategory::Normal,
            summary: "Clear rows downward (d[count]j)",
            detail: "Clear the current row and [count] rows below it (content only;\n\
                     rows are not removed). Without a count, clears the current row\n\
                     and the one below. An outer count before d multiplies the motion\n\
                     count: 5d2j clears 10 rows. Undoable with u.",
        },
    },
    Binding {
        keys: &["dk"],
        run: Run::Now(|app, n| Action::ClearRange {
            start: (app.cursor.0.saturating_sub(n.with_motion()), 0),
            end: (app.cursor.0, usize::MAX),
        }),
        help: HelpEntry {
            tags: &["dk", "d2k"],
            category: HelpCategory::Normal,
            summary: "Clear rows upward (d[count]k)",
            detail: "Clear [count] rows above the cursor and the current row\n\
                     (content only; rows are not removed). Without a count, clears\n\
                     the current row and the one above. Undoable with u.",
        },
    },
    Binding {
        keys: &["dl"],
        run: Run::Now(|app, n| Action::ClearRange {
            start: app.cursor,
            end: (app.cursor.0, app.cursor.1.saturating_add(n.with_motion())),
        }),
        help: HelpEntry {
            tags: &["dl"],
            category: HelpCategory::Normal,
            summary: "Clear cells rightward (d[count]l)",
            detail: "Clear the current cell and [count] cells to the right.\n\
                     Without a count, clears the current cell and the one to its\n\
                     right. Undoable with u.",
        },
    },
    Binding {
        keys: &["dh"],
        run: Run::Now(|app, n| Action::ClearRange {
            start: (app.cursor.0, app.cursor.1.saturating_sub(n.with_motion())),
            end: app.cursor,
        }),
        help: HelpEntry {
            tags: &["dh"],
            category: HelpCategory::Normal,
            summary: "Clear cells leftward (d[count]h)",
            detail: "Clear [count] cells to the left and the current cell.\n\
                     Without a count, clears the cell to the left and the current\n\
                     cell. Undoable with u.",
        },
    },
    Binding {
        keys: &["yy"],
        run: Run::Now(|app, n| Action::YankRow {
            start: app.cursor.0,
            count: n.or_one(),
        }),
        help: HelpEntry {
            tags: &["yy"],
            category: HelpCategory::Normal,
            summary: "Yank current row ([count]yy)",
            detail: "Copies all cells in the current row to the register. With a\n\
                     count prefix, yanks [count] rows starting at the cursor.\n\
                     Paste with p (below) or P (above).\n\n\
                     To yank a range using a motion, use y{motion}: see yj, yk,\n\
                     yl, yh.",
        },
    },
    Binding {
        keys: &["yj"],
        run: Run::Now(|app, n| Action::YankRange {
            start: (app.cursor.0, 0),
            end: (app.cursor.0.saturating_add(n.with_motion()), usize::MAX),
        }),
        help: HelpEntry {
            tags: &["yj"],
            category: HelpCategory::Normal,
            summary: "Yank rows downward (y[count]j)",
            detail: "Yank the current row and [count] rows below it into the register.\n\
                     Paste with p (below) or P (above). An outer count multiplies\n\
                     the motion count: 5y2j yanks 10 rows.",
        },
    },
    Binding {
        keys: &["yk"],
        run: Run::Now(|app, n| Action::YankRange {
            start: (app.cursor.0.saturating_sub(n.with_motion()), 0),
            end: (app.cursor.0, usize::MAX),
        }),
        help: HelpEntry {
            tags: &["yk"],
            category: HelpCategory::Normal,
            summary: "Yank rows upward (y[count]k)",
            detail: "Yank [count] rows above the cursor and the current row into the\n\
                     register. Paste with p (below) or P (above).",
        },
    },
    Binding {
        keys: &["yl"],
        run: Run::Now(|app, n| Action::YankRange {
            start: app.cursor,
            end: (app.cursor.0, app.cursor.1.saturating_add(n.with_motion())),
        }),
        help: HelpEntry {
            tags: &["yl", "y3l", "y4l"],
            category: HelpCategory::Normal,
            summary: "Yank cells rightward (y[count]l)",
            detail: "Yank the current cell and [count] cells to the right into the\n\
                     register. Without a count, yanks the current cell and the one\n\
                     to its right. Paste with p.",
        },
    },
    Binding {
        keys: &["yh"],
        run: Run::Now(|app, n| Action::YankRange {
            start: (app.cursor.0, app.cursor.1.saturating_sub(n.with_motion())),
            end: app.cursor,
        }),
        help: HelpEntry {
            tags: &["yh"],
            category: HelpCategory::Normal,
            summary: "Yank cells leftward (y[count]h)",
            detail: "Yank [count] cells to the left and the current cell into the\n\
                     register. Without a count, yanks the cell to the left and the\n\
                     current cell. Paste with p.",
        },
    },
    Binding {
        keys: &["x"],
        run: Run::Now(|app, _| Action::ClearCell(app.cursor)),
        help: HelpEntry {
            tags: &["x"],
            category: HelpCategory::Normal,
            summary: "Clear current cell",
            detail: "Clears the content of the cell under the cursor. Undoable with u.",
        },
    },
    Binding {
        keys: &["r"],
        run: Run::WithArg(|app, c| Action::EditCell(app.cursor, c.to_string())),
        help: HelpEntry {
            tags: &["r", "r{char}", "replace"],
            category: HelpCategory::Normal,
            summary: "Replace cell with one character (r{char})",
            detail: "After r, the next keypress replaces the whole content of the\n\
                     current cell without entering Insert mode. Cells are atomic,\n\
                     so r5 on \"hello\" leaves just 5, stored as a number. Esc\n\
                     cancels. Undoable with u, repeatable with '.'.\n\
                     In Visual mode, r{char} fills every selected cell.",
        },
    },
    Binding {
        keys: &["p"],
        run: Run::Now(|app, _| Action::Paste(app.cursor)),
        help: HelpEntry {
            tags: &["p"],
            category: HelpCategory::Normal,
            summary: "Paste below",
            detail: "Paste the register contents below the current row (for row/block\nregisters) or into the cell below (for cell registers).\nFormula references are adjusted automatically.",
        },
    },
    Binding {
        keys: &["P"],
        run: Run::Now(|app, _| Action::PasteBefore(app.cursor)),
        help: HelpEntry {
            tags: &["P"],
            category: HelpCategory::Normal,
            summary: "Paste above",
            detail: "Paste the register contents above the current row (for row/block\nregisters) or into the current cell (for cell registers).\nFormula references are adjusted automatically.",
        },
    },
    Binding {
        keys: &["."],
        run: Run::Now(|_, _| Action::RepeatLastChange),
        help: HelpEntry {
            tags: &["."],
            category: HelpCategory::Normal,
            summary: "Repeat last change",
            detail: "Re-apply the last cell-mutating operation at the current cursor \
                     position. Works after x, dd, d (visual), p, P, and any edit committed from \
                     Insert mode (i/a/c + Esc or Enter). u and Ctrl-r do not affect \
                     the repeat register.",
        },
    },
    Binding {
        keys: &["u"],
        run: Run::Now(|_, _| Action::Undo),
        help: HelpEntry {
            tags: &["u"],
            category: HelpCategory::Normal,
            summary: "Undo",
            detail: "Undo the last cell edit. Supports multiple levels of undo.",
        },
    },
    Binding {
        keys: &["Ctrl+R"],
        run: Run::Now(|_, _| Action::Redo),
        help: HelpEntry {
            tags: &["Ctrl+R"],
            category: HelpCategory::Normal,
            summary: "Redo",
            detail: "Redo the last undone edit.",
        },
    },
    Binding {
        keys: &["Ctrl+D"],
        run: Run::Now(|_, _| Action::HalfPageDown),
        help: HelpEntry {
            tags: &["Ctrl+D"],
            category: HelpCategory::Normal,
            summary: "Half page down",
            detail: "Move the cursor down by half the visible page height.",
        },
    },
    Binding {
        keys: &["Ctrl+U"],
        run: Run::Now(|_, _| Action::HalfPageUp),
        help: HelpEntry {
            tags: &["Ctrl+U"],
            category: HelpCategory::Normal,
            summary: "Half page up",
            detail: "Move the cursor up by half the visible page height.",
        },
    },
    Binding {
        keys: &["Ctrl+F"],
        run: Run::Now(|_, _| Action::PageDown),
        help: HelpEntry {
            tags: &["Ctrl+F"],
            category: HelpCategory::Normal,
            summary: "Page down",
            detail: "Move the cursor down by one full page.",
        },
    },
    Binding {
        keys: &["Ctrl+B"],
        run: Run::Now(|_, _| Action::PageUp),
        help: HelpEntry {
            tags: &["Ctrl+B"],
            category: HelpCategory::Normal,
            summary: "Page up",
            detail: "Move the cursor up by one full page.",
        },
    },
    Binding {
        keys: &["Ctrl+E"],
        run: Run::Now(|_, _| Action::ScrollLineDown),
        help: HelpEntry {
            tags: &["Ctrl+E"],
            category: HelpCategory::Normal,
            summary: "Scroll viewport down one row",
            detail: "Scroll the viewport down one row without moving the cursor.\n\
                     If the cursor would scroll off the top, it stays pinned to\n\
                     the top visible row.",
        },
    },
    Binding {
        keys: &["Ctrl+Y"],
        run: Run::Now(|_, _| Action::ScrollLineUp),
        help: HelpEntry {
            tags: &["Ctrl+Y"],
            category: HelpCategory::Normal,
            summary: "Scroll viewport up one row",
            detail: "Scroll the viewport up one row without moving the cursor.\n\
                     If the cursor would scroll off the bottom, it stays pinned\n\
                     to the bottom visible row.",
        },
    },
    Binding {
        keys: &["zz"],
        run: Run::Now(|_, _| Action::ScrollCursorCenter),
        help: HelpEntry {
            tags: &["zz"],
            category: HelpCategory::Normal,
            summary: "Recenter viewport on cursor",
            detail: "Scroll the viewport so the cursor sits at the vertical\n\
                     center of the visible rows. Cursor position is unchanged.",
        },
    },
    Binding {
        keys: &["zt"],
        run: Run::Now(|_, _| Action::ScrollCursorTop),
        help: HelpEntry {
            tags: &["zt"],
            category: HelpCategory::Normal,
            summary: "Scroll cursor to top of viewport",
            detail: "Scroll the viewport so the cursor row becomes the top\n\
                     visible row. Cursor position is unchanged.",
        },
    },
    Binding {
        keys: &["zb"],
        run: Run::Now(|_, _| Action::ScrollCursorBottom),
        help: HelpEntry {
            tags: &["zb"],
            category: HelpCategory::Normal,
            summary: "Scroll cursor to bottom of viewport",
            detail: "Scroll the viewport so the cursor row becomes the bottom\n\
                     visible row. Cursor position is unchanged.",
        },
    },
    Binding {
        keys: &["H"],
        run: Run::Now(|_, _| Action::CursorToViewportTop),
        help: HelpEntry {
            tags: &["H"],
            category: HelpCategory::Normal,
            summary: "Cursor to top of viewport",
            detail: "Move the cursor to the topmost visible row, keeping the\n\
                     current column. Viewport is unchanged.",
        },
    },
    Binding {
        keys: &["M"],
        run: Run::Now(|_, _| Action::CursorToViewportMiddle),
        help: HelpEntry {
            tags: &["M"],
            category: HelpCategory::Normal,
            summary: "Cursor to middle of viewport",
            detail: "Move the cursor to the middle visible row, keeping the\n\
                     current column. Viewport is unchanged.",
        },
    },
    Binding {
        keys: &["L"],
        run: Run::Now(|_, _| Action::CursorToViewportBottom),
        help: HelpEntry {
            tags: &["L"],
            category: HelpCategory::Normal,
            summary: "Cursor to bottom of viewport",
            detail: "Move the cursor to the bottommost visible row, keeping the\n\
                     current column. Viewport is unchanged.",
        },
    },
    Binding {
        keys: &["m"],
        run: Run::WithArg(|_, c| mark_arg(c).map_or(Action::Noop, Action::SetMark)),
        help: HelpEntry {
            tags: &["m", "mark"],
            category: HelpCategory::Normal,
            summary: "Set mark (m{a-z})",
            detail: "After pressing m, the next lowercase letter records the\n\
                     current cursor position as a named mark. Marks are\n\
                     session-only. Jump back with '{a-z} (line-wise) or\n\
                     `{a-z} (exact cell).",
        },
    },
    Binding {
        keys: &["'"],
        run: Run::WithArg(|_, c| {
            mark_arg(c).map_or(Action::Noop, |name| Action::JumpToMark {
                name,
                line_wise: true,
            })
        }),
        help: HelpEntry {
            tags: &["'"],
            category: HelpCategory::Normal,
            summary: "Jump to mark (line-wise)",
            detail: "After pressing ', the next lowercase letter jumps the\n\
                     cursor to the row of the matching mark, at column A.\n\
                     If the mark is unset, status reports `E20: Mark not set`.",
        },
    },
    Binding {
        keys: &["`"],
        run: Run::WithArg(|_, c| {
            mark_arg(c).map_or(Action::Noop, |name| Action::JumpToMark {
                name,
                line_wise: false,
            })
        }),
        help: HelpEntry {
            tags: &["`", "backtick"],
            category: HelpCategory::Normal,
            summary: "Jump to mark (exact cell)",
            detail: "After pressing `, the next lowercase letter jumps the\n\
                     cursor to the exact cell of the matching mark.\n\
                     If the mark is unset, status reports `E20: Mark not set`.",
        },
    },
    Binding {
        keys: &["Ctrl+O"],
        run: Run::Now(|_, _| Action::JumpBack),
        help: HelpEntry {
            tags: &["Ctrl+O"],
            category: HelpCategory::Normal,
            summary: "Jump back in jump list",
            detail: "Move backward through the jump list, which records cursor\n\
                     positions across long-distance motions (gg, G, marks,\n\
                     search). Pairs with Ctrl+I / Tab to jump forward. The\n\
                     jump list is capped at 100 entries.",
        },
    },
    Binding {
        keys: &["Ctrl+I", "Tab"],
        run: Run::Now(|_, _| Action::JumpForward),
        help: HelpEntry {
            tags: &["Ctrl+I", "Tab"],
            category: HelpCategory::Normal,
            summary: "Jump forward in jump list",
            detail: "Move forward through the jump list. Pairs with Ctrl+O\n\
                     to jump back. Mid-stack jumps truncate the forward history.",
        },
    },
    Binding {
        keys: &["{"],
        run: Run::Now(|_, _| Action::BlockJumpUp),
        help: HelpEntry {
            tags: &["{"],
            category: HelpCategory::Normal,
            summary: "Block jump up in column",
            detail: "Jump to the previous block boundary in the current column,\n\
                     mirroring vim's paragraph motion. From a non-empty cell,\n\
                     lands on the first empty row above the current block;\n\
                     from an empty cell, lands on the next non-empty row above.",
        },
    },
    Binding {
        keys: &["}"],
        run: Run::Now(|_, _| Action::BlockJumpDown),
        help: HelpEntry {
            tags: &["}"],
            category: HelpCategory::Normal,
            summary: "Block jump down in column",
            detail: "Jump to the next block boundary in the current column,\n\
                     mirroring vim's paragraph motion. From a non-empty cell,\n\
                     lands on the first empty row below the current block;\n\
                     from an empty cell, lands on the next non-empty row below.",
        },
    },
    Binding {
        keys: &["*"],
        run: Run::Now(|_, _| Action::SearchCellValue { backward: false }),
        help: HelpEntry {
            tags: &["*"],
            category: HelpCategory::Normal,
            summary: "Search current cell value forward",
            detail: "Treat the current cell's displayed value as the search\n\
                     pattern and jump to the next matching cell. The pattern\n\
                     is stored, so n / N continue stepping through matches.",
        },
    },
    Binding {
        keys: &["#"],
        run: Run::Now(|_, _| Action::SearchCellValue { backward: true }),
        help: HelpEntry {
            tags: &["#"],
            category: HelpCategory::Normal,
            summary: "Search current cell value backward",
            detail: "Treat the current cell's displayed value as the search\n\
                     pattern and jump to the previous matching cell. The pattern\n\
                     is stored, so n / N continue stepping through matches.",
        },
    },
    Binding {
        keys: &["gv"],
        run: Run::Now(|_, _| Action::ReselectLastVisual),
        help: HelpEntry {
            tags: &["gv"],
            category: HelpCategory::Normal,
            summary: "Re-enter previous visual selection",
            detail: "Re-enter Visual mode with the same anchor, cursor, and\n\
                     visual kind (Character / Line / Block) as the last\n\
                     selection. No-op if no previous selection exists.",
        },
    },
    Binding {
        keys: &["c"],
        run: Run::Now(|app, _| Action::ChangeCell(app.cursor)),
        help: HelpEntry {
            tags: &["c"],
            category: HelpCategory::Normal,
            summary: "Change cell",
            detail: "Clear the current cell and enter Insert mode to type its new\n\
                     content. Equivalent to x followed by i.",
        },
    },
    Binding {
        keys: &["V"],
        run: Run::Now(|_, _| Action::ChangeMode(Mode::VisualLine)),
        help: HelpEntry {
            tags: &["V"],
            category: HelpCategory::Normal,
            summary: "Enter Visual Line mode",
            detail: "Start full-row (line-wise) visual selection from the\n\
                     current row. Use j/k to extend; press d/y/c to act on the\n\
                     selected rows.",
        },
    },
    Binding {
        keys: &["i", "a"],
        run: Run::Now(|_, _| Action::ChangeMode(Mode::Insert)),
        help: HelpEntry {
            tags: &["i", "a"],
            category: HelpCategory::Normal,
            summary: "Enter Insert mode",
            detail: "Switch to Insert mode to edit the current cell.\ni places the cursor at the end of existing content.\na behaves the same as i in Cell.",
        },
    },
    Binding {
        keys: &["o"],
        run: Run::Now(|_, _| Action::ChangeMode(Mode::Insert)),
        help: HelpEntry {
            tags: &["o"],
            category: HelpCategory::Normal,
            summary: "Enter Insert mode (new line)",
            detail: "Switch to Insert mode. In Cell, behaves the same as i\n(there are no multi-line cells).",
        },
    },
    Binding {
        keys: &["Enter"],
        run: Run::Now(|_, _| Action::ChangeMode(Mode::Insert)),
        help: HelpEntry {
            tags: &["Enter"],
            category: HelpCategory::Normal,
            summary: "Edit cell",
            detail: "Enter Insert mode to edit the current cell. Same as i.",
        },
    },
    Binding {
        keys: &["v"],
        run: Run::Now(|_, _| Action::ChangeMode(Mode::Visual)),
        help: HelpEntry {
            tags: &["v"],
            category: HelpCategory::Normal,
            summary: "Enter Visual mode",
            detail: "Start visual selection from the current cell. Use h/j/k/l to\nextend the selection. Press d to delete or y to yank.",
        },
    },
    Binding {
        keys: &["Ctrl+V"],
        run: Run::Now(|_, _| Action::ChangeMode(Mode::VisualBlock)),
        help: HelpEntry {
            tags: &["Ctrl+V"],
            category: HelpCategory::Normal,
            summary: "Enter Visual Block mode",
            detail: "Start block (rectangular) selection from the current cell.\nUse h/j/k/l to extend. Press d to delete or y to yank.",
        },
    },
    Binding {
        keys: &[":"],
        run: Run::Now(|_, _| Action::ChangeMode(Mode::Command)),
        help: HelpEntry {
            tags: &[":"],
            category: HelpCategory::Normal,
            summary: "Enter Command mode",
            detail: "Open the command prompt to type an ex-style command such as\n\
                     :w, :q, :sort, or :help. Press Enter to run it or Esc to\n\
                     cancel. Up / Down recall earlier commands.",
        },
    },
    Binding {
        keys: &["/"],
        run: Run::Now(|_, _| Action::EnterSearch(SearchDirection::Forward)),
        help: HelpEntry {
            tags: &["/"],
            category: HelpCategory::Normal,
            summary: "Search forward",
            detail: "Open the forward-search prompt. Type a pattern and press Enter to\nfind the next cell whose value contains the pattern.\nCase-insensitive. Use n / N to step through matches.",
        },
    },
    Binding {
        keys: &["?"],
        run: Run::Now(|_, _| Action::EnterSearch(SearchDirection::Backward)),
        help: HelpEntry {
            tags: &["?"],
            category: HelpCategory::Normal,
            summary: "Search backward",
            detail: "Open the backward-search prompt. Type a pattern and press Enter\nto find the previous cell whose value contains the pattern.\nCase-insensitive. Use n / N to step through matches.",
        },
    },
    Binding {
        keys: &["n"],
        run: Run::Now(|_, _| Action::SearchNext),
        help: HelpEntry {
            tags: &["n"],
            category: HelpCategory::Normal,
            summary: "Next search match",
            detail: "Jump to the next cell matching the last search pattern.",
        },
    },
    Binding {
        keys: &["N"],
        run: Run::Now(|_, _| Action::SearchPrev),
        help: HelpEntry {
            tags: &["N"],
            category: HelpCategory::Normal,
            summary: "Previous search match",
            detail: "Jump to the previous cell matching the last search pattern.",
        },
    },
    Binding {
        keys: &["f"],
        run: Run::WithArg(|_, ch| Action::FindCharInRow {
            ch,
            forward: true,
            inclusive: true,
        }),
        help: HelpEntry {
            tags: &["f"],
            category: HelpCategory::Normal,
            summary: "Find char in row (forward)",
            detail: "After f, the next keypress is the target character. The cursor\njumps to the next non-empty cell in the current row whose displayed\nvalue starts with that character (case-insensitive).\nUse ; to repeat and , to repeat reversed.",
        },
    },
    Binding {
        keys: &["F"],
        run: Run::WithArg(|_, ch| Action::FindCharInRow {
            ch,
            forward: false,
            inclusive: true,
        }),
        help: HelpEntry {
            tags: &["F"],
            category: HelpCategory::Normal,
            summary: "Find char in row (backward)",
            detail: "Like f, but searches the current row to the left of the cursor.",
        },
    },
    Binding {
        keys: &[";"],
        run: Run::Now(|_, _| Action::RepeatFind { reversed: false }),
        help: HelpEntry {
            tags: &[";"],
            category: HelpCategory::Normal,
            summary: "Repeat last find",
            detail: "Repeat the last f / F find in the same direction.",
        },
    },
    Binding {
        keys: &[","],
        run: Run::Now(|_, _| Action::RepeatFind { reversed: true }),
        help: HelpEntry {
            tags: &[","],
            category: HelpCategory::Normal,
            summary: "Repeat last find reversed",
            detail: "Repeat the last f / F find in the opposite direction.",
        },
    },
    Binding {
        keys: &["~"],
        run: Run::Now(|app, _| Action::CaseOpCell {
            pos: app.cursor,
            op: CaseOp::ToggleFirst,
        }),
        help: HelpEntry {
            tags: &["~", "tilde"],
            category: HelpCategory::Normal,
            summary: "Toggle case of first character",
            detail: "Toggle the case of the first character of the current cell's value\n\
                     and advance the cursor one column to the right (vim `~` semantics\n\
                     scoped to one cell). No-op on formula cells.",
        },
    },
    Binding {
        keys: &["guu"],
        run: Run::Now(|app, _| Action::CaseOpCell {
            pos: app.cursor,
            op: CaseOp::ToLower,
        }),
        help: HelpEntry {
            tags: &["guu"],
            category: HelpCategory::Normal,
            summary: "Lowercase entire cell",
            detail: "Convert every character in the current cell's value to lowercase.\n\
                     No-op on formula cells. Undoable with u.",
        },
    },
    Binding {
        keys: &["gUU"],
        run: Run::Now(|app, _| Action::CaseOpCell {
            pos: app.cursor,
            op: CaseOp::ToUpper,
        }),
        help: HelpEntry {
            tags: &["gUU"],
            category: HelpCategory::Normal,
            summary: "Uppercase entire cell",
            detail: "Convert every character in the current cell's value to uppercase.\n\
                     No-op on formula cells. Undoable with u.",
        },
    },
    Binding {
        keys: &["g~~"],
        run: Run::Now(|app, _| Action::CaseOpCell {
            pos: app.cursor,
            op: CaseOp::ToggleAll,
        }),
        help: HelpEntry {
            tags: &["g~~"],
            category: HelpCategory::Normal,
            summary: "Toggle case of entire cell",
            detail: "Toggle the case of every character in the current cell's value\n\
                     (uppercase ↔ lowercase). No-op on formula cells. Undoable with u.",
        },
    },
    Binding {
        keys: &["Ctrl+A"],
        run: Run::Now(|app, n| Action::AdjustNumber {
            pos: app.cursor,
            delta: n.or_one() as i64,
        }),
        help: HelpEntry {
            tags: &["Ctrl+A"],
            category: HelpCategory::Normal,
            summary: "Increment number under cursor ([count]Ctrl+A)",
            detail: "Add 1 (or [count]) to the number stored in the current cell.\n\
                     Dependent formula cells are re-evaluated automatically.\n\
                     No-op if the cell contains a formula (shows an error message)\n\
                     or non-numeric text. Repeatable with '.'.",
        },
    },
    Binding {
        keys: &["Ctrl+X"],
        run: Run::Now(|app, n| Action::AdjustNumber {
            pos: app.cursor,
            delta: -(n.or_one() as i64),
        }),
        help: HelpEntry {
            tags: &["Ctrl+X"],
            category: HelpCategory::Normal,
            summary: "Decrement number under cursor ([count]Ctrl+X)",
            detail: "Subtract 1 (or [count]) from the number stored in the current cell.\n\
                     Dependent formula cells are re-evaluated automatically.\n\
                     No-op if the cell contains a formula (shows an error message)\n\
                     or non-numeric text. Repeatable with '.'.",
        },
    },
    Binding {
        keys: &[">"],
        run: Run::Now(|app, n| Action::AdjustColumnWidth {
            col: app.cursor.1,
            delta: n.width_step(),
        }),
        help: HelpEntry {
            tags: &[">", "widen", "column-width", "resize"],
            category: HelpCategory::Normal,
            summary: "Widen current column ([count]>)",
            detail: "Make the cursor's column 1 (or [count]) characters wider.\n\
                     The width applies to the whole column and stops at 200.\n\
                     Cell values and formulas do not change; charts redraw to fit.\n\
                     Undoable with u, repeatable with '.'. Saved in .cell files.\n\
                     See also: <, :set width, mouse-resize",
        },
    },
    Binding {
        keys: &["<"],
        run: Run::Now(|app, n| Action::AdjustColumnWidth {
            col: app.cursor.1,
            delta: -n.width_step(),
        }),
        help: HelpEntry {
            tags: &["<", "narrow"],
            category: HelpCategory::Normal,
            summary: "Narrow current column ([count]<)",
            detail: "Make the cursor's column 1 (or [count]) characters narrower.\n\
                     The width applies to the whole column and stops at 1.\n\
                     Cell values and formulas do not change; charts redraw to fit.\n\
                     Undoable with u, repeatable with '.'. Saved in .cell files.\n\
                     See also: >, :set width, mouse-resize",
        },
    },
];
