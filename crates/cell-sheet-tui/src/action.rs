use cell_sheet_core::model::CellPos;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CaseOp {
    ToLower,
    ToUpper,
    /// Toggle every character's case.
    ToggleAll,
    /// Toggle only the first character's case; the handler also advances the
    /// cursor right by one column (vim `~` semantics).
    ToggleFirst,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SearchDirection {
    Forward,
    Backward,
}

/// Discriminator for the prompt rendered in `Mode::Command`.
///
/// `:` parses ex-style commands. `/` and `?` parse a search pattern that
/// is dispatched as `Action::Search` with the corresponding direction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CommandKind {
    Colon,
    Slash,
    Question,
}

impl CommandKind {
    pub fn prefix(self) -> char {
        match self {
            CommandKind::Colon => ':',
            CommandKind::Slash => '/',
            CommandKind::Question => '?',
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Noop,
    /// Move the cursor `count` cells in `dir`. Count of 1 is the default
    /// single-step move; counts above 1 implement vim's `[count]hjkl`
    /// semantics. The handler clamps to grid bounds with saturating
    /// arithmetic and updates the viewport once at the end.
    MoveCursor(Direction, usize),
    #[allow(dead_code)]
    MoveCursorTo(CellPos),
    EditCell(CellPos, String),
    ClearCell(CellPos),
    ClearRange {
        start: CellPos,
        end: CellPos,
    },
    /// Write `raw` into every cell of the inclusive range `[start, end]`
    /// (visual `r{char}`). One undo entry, one recalculation.
    ReplaceRange {
        start: CellPos,
        end: CellPos,
        raw: String,
    },
    ChangeCell(CellPos),
    ChangeRange {
        start: CellPos,
        end: CellPos,
    },
    #[allow(dead_code)]
    YankCell(CellPos),
    YankRange {
        start: CellPos,
        end: CellPos,
    },
    FillRange {
        source: CellPos,
        start: CellPos,
        end: CellPos,
    },
    /// Fill the explicit range, or the selection saved on command entry.
    Fill(Option<(CellPos, CellPos)>),
    EnterVisualCommand {
        source: CellPos,
        start: CellPos,
        end: CellPos,
    },
    Paste(CellPos),
    PasteBefore(CellPos),
    Undo,
    Redo,
    ChangeMode(Mode),
    Save(Option<PathBuf>),
    ForceSave(Option<PathBuf>),
    Open(PathBuf),
    Quit {
        force: bool,
    },
    Sort {
        col: usize,
        ascending: bool,
    },
    Search {
        pattern: String,
        direction: SearchDirection,
    },
    SearchNext,
    SearchPrev,
    /// Switch to `Mode::Command` with a search prompt (`/` or `?`).
    /// Saves the current cursor as the search origin so Esc can restore it.
    EnterSearch(SearchDirection),
    /// Re-run the search from the saved origin as the user types in the
    /// `/` or `?` prompt (vim's `incsearch`). Empty pattern restores the
    /// cursor to the origin without committing a pattern.
    SearchIncremental {
        pattern: String,
        direction: SearchDirection,
    },
    /// Esc out of a `/` or `?` prompt: restore the cursor to the saved
    /// search origin and clear it.
    CancelSearch,
    /// Move the cursor to the next non-empty cell in the current row whose
    /// displayed value starts with `ch` (case-insensitive). `forward = false`
    /// scans left. `inclusive = true` lands on the match (`f`/`F`).
    FindCharInRow {
        ch: char,
        forward: bool,
        inclusive: bool,
    },
    /// Repeat the last `f`/`F` find. When `reversed`, flip the direction
    /// (i.e. vim's `,`).
    RepeatFind {
        reversed: bool,
    },
    #[allow(dead_code)]
    Resize,
    PageDown,
    PageUp,
    HalfPageDown,
    HalfPageUp,
    GotoFirstRow,
    GotoLastRow,
    /// Jump to a specific 1-indexed row, vim's `[count]G` / `[count]gg`.
    /// The handler clamps to `[1, row_count]`.
    GotoRow(usize),
    GotoFirstCol,
    GotoLastCol,
    NextNonEmpty(usize),
    PrevNonEmpty(usize),
    DeleteRow {
        start: usize,
        count: usize,
    },
    YankRow {
        start: usize,
        count: usize,
    },
    ShowHelp(Option<String>),
    ScrollCursorTop,
    ScrollCursorCenter,
    ScrollCursorBottom,
    CursorToViewportTop,
    CursorToViewportMiddle,
    CursorToViewportBottom,
    ScrollLineDown,
    ScrollLineUp,
    SetMark(char),
    JumpToMark {
        name: char,
        line_wise: bool,
    },
    JumpBack,
    JumpForward,
    BlockJumpDown,
    BlockJumpUp,
    SearchCellValue {
        backward: bool,
    },
    ReselectLastVisual,
    SetDelimiter(u8),
    /// Toggle the mouse-enabled flag. The actual `Enable/DisableMouseCapture`
    /// syscall is issued by `run_loop` after observing the flag change.
    SetMouse(bool),
    /// Flip `App.mouse_enabled` to its opposite. Distinct from
    /// `SetMouse(b)` so the parser doesn't need to know the current
    /// state.
    ToggleMouse,
    MouseClickCell(CellPos),
    /// Drag in progress: extend the cursor to `pos`. The Visual selection
    /// is set up by `run_loop` on the first drag event after the
    /// originating `Down(Left)`; subsequent drags just move the cursor and
    /// the existing `VisualState` re-derives the selection.
    MouseDragTo(CellPos),
    /// Anchor (or extend) a whole-column selection. The corresponding
    /// VisualBlock setup happens in `run_loop` parallel to the existing
    /// keyboard `v` flow.
    MouseSelectColumn(usize),
    /// Anchor (or extend) a whole-row selection. The corresponding
    /// VisualBlock setup happens in `run_loop`.
    MouseSelectRow(usize),
    /// Scroll the viewport. `dy > 0` scrolls toward higher row indices
    /// (content moves up, viewport reveals rows further down). `dx > 0`
    /// scrolls right. The cursor is NOT moved (matches Vim's mouse
    /// behaviour).
    MouseScroll {
        dx: i32,
        dy: i32,
    },
    SetStatus(String),
    /// Re-apply the last recorded cell-mutating operation at the current cursor.
    RepeatLastChange,
    /// Apply a case transformation to a single cell. `ToggleFirst` also
    /// advances the cursor right by one column after the edit.
    CaseOpCell {
        pos: CellPos,
        op: CaseOp,
    },
    /// Apply a case transformation to every non-formula cell in the range
    /// `[start, end]` (inclusive). Formula cells in the range are skipped.
    CaseOpRange {
        start: CellPos,
        end: CellPos,
        op: CaseOp,
    },
    /// Increment (`delta > 0`) or decrement (`delta < 0`) the numeric value
    /// of a cell by `delta`. No-op on formula cells (sets a status message)
    /// and on non-numeric / empty cells.
    AdjustNumber {
        pos: CellPos,
        delta: i64,
    },
    /// Set the width of `col`, or of the cursor column when `col` is
    /// `None` (`:set width=N`). Out-of-range widths are rejected.
    SetColumnWidth {
        col: Option<usize>,
        width: u16,
    },
    /// Fit `col` (or the cursor column when `None`) to its widest displayed
    /// value and its header label (`:set width=auto`).
    AutoFitColumnWidth {
        col: Option<usize>,
    },
    /// Widen (`delta > 0`) or narrow (`delta < 0`) `col`, clamped to the
    /// width limits (`>` / `<`).
    AdjustColumnWidth {
        col: usize,
        delta: i32,
    },
    /// Live width update while dragging a column-header border. The first
    /// drag event of a gesture remembers the old width; `ResizeColumnEnd`
    /// records the whole gesture as one undo step.
    ResizeColumnDrag {
        col: usize,
        width: u16,
    },
    ResizeColumnEnd,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mode {
    Normal,
    Insert,
    Visual,
    VisualLine,
    VisualBlock,
    Command,
    Help,
}
