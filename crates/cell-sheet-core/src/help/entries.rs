use super::{HelpCategory, HelpEntry};

pub static INSERT_ENTRIES: &[HelpEntry] = &[
    HelpEntry {
        tags: &["Esc"],
        category: HelpCategory::Insert,
        summary: "Confirm edit, return to Normal",
        detail: "Saves the current cell content and returns to Normal mode.",
    },
    HelpEntry {
        tags: &["Enter-insert"],
        category: HelpCategory::Insert,
        summary: "Confirm edit and move down",
        detail: "Saves the current cell content and returns to Normal mode.\nIn Insert mode, Enter confirms the edit (same as Esc).",
    },
    HelpEntry {
        tags: &["Backspace"],
        category: HelpCategory::Insert,
        summary: "Delete character before cursor",
        detail: "Deletes the character to the left of the cursor in the cell\nedit buffer.",
    },
    HelpEntry {
        tags: &["Delete"],
        category: HelpCategory::Insert,
        summary: "Delete character at cursor",
        detail: "Deletes the character at the cursor position in the cell\nedit buffer.",
    },
    HelpEntry {
        tags: &["Left-insert", "Right-insert"],
        category: HelpCategory::Insert,
        summary: "Move cursor within cell",
        detail: "Arrow keys move the cursor left/right within the cell edit\nbuffer during Insert mode.",
    },
    HelpEntry {
        tags: &["Home"],
        category: HelpCategory::Insert,
        summary: "Move to start of cell",
        detail: "Move the cursor to the beginning of the cell edit buffer.",
    },
    HelpEntry {
        tags: &["End"],
        category: HelpCategory::Insert,
        summary: "Move to end of cell",
        detail: "Move the cursor to the end of the cell edit buffer.",
    },
];

pub static VISUAL_ENTRIES: &[HelpEntry] = &[
    HelpEntry {
        tags: &["v-visual"],
        category: HelpCategory::Visual,
        summary: "Enter Visual mode",
        detail: "Start visual selection from Normal mode. The anchor is set at\nthe current cursor position.",
    },
    HelpEntry {
        tags: &["Ctrl+V-visual"],
        category: HelpCategory::Visual,
        summary: "Enter Visual Block mode",
        detail: "Start rectangular block selection from Normal mode.",
    },
    HelpEntry {
        tags: &["count-visual", "[count]-visual"],
        category: HelpCategory::Visual,
        summary: "Count prefix in Visual mode ([count]motion)",
        detail: "Type digits before a motion key (h j k l) to extend the\n\
                 selection by that many cells. For example, v then 3l selects\n\
                 the current cell plus 3 more to the right; 5j extends the\n\
                 selection 5 rows down.",
    },
    HelpEntry {
        tags: &["c-visual"],
        category: HelpCategory::Visual,
        summary: "Change selection",
        detail: "Clear all cells in the visual selection and enter Insert mode\n\
                 on the cursor cell to type new content. Unlike d, the cleared\n\
                 contents are not stored in the register. The clear is a single\n\
                 undo step.",
    },
    HelpEntry {
        tags: &["d-visual"],
        category: HelpCategory::Visual,
        summary: "Delete selection",
        detail: "Clear all cells in the visual selection. The contents are\nstored in the register. Returns to Normal mode.",
    },
    HelpEntry {
        tags: &["y-visual"],
        category: HelpCategory::Visual,
        summary: "Yank selection",
        detail: "Copy all cells in the visual selection to the register.\nReturns to Normal mode.",
    },
    HelpEntry {
        tags: &[":-visual"],
        category: HelpCategory::Visual,
        summary: "Enter a command for the selection",
        detail: "Open the command prompt and keep the selection for :fill.\n\
                 Type fill and press Enter to fill from the anchor cell.\n\
                 Press Esc to cancel without changes.",
    },
    HelpEntry {
        tags: &["r-visual"],
        category: HelpCategory::Visual,
        summary: "Replace selection with one character (r{char})",
        detail: "After r, the next keypress is written into every selected cell,\n\
                 replacing its content (r0 zeroes the selection). Numbers are\n\
                 detected as with normal edits. Esc after r cancels and keeps\n\
                 the selection. One undo step; returns to Normal mode.\n\
                 To copy the anchor cell across the selection, use :fill.",
    },
    HelpEntry {
        tags: &["Esc-visual"],
        category: HelpCategory::Visual,
        summary: "Cancel selection",
        detail: "Exit Visual mode and return to Normal mode without\nmodifying any cells.",
    },
    HelpEntry {
        tags: &["u-visual"],
        category: HelpCategory::Visual,
        summary: "Lowercase selection",
        detail: "Convert every character in every selected cell to lowercase.\n\
                 Formula cells in the selection are skipped. Undoable with u\n\
                 after returning to Normal mode.",
    },
    HelpEntry {
        tags: &["U-visual"],
        category: HelpCategory::Visual,
        summary: "Uppercase selection",
        detail: "Convert every character in every selected cell to uppercase.\n\
                 Formula cells in the selection are skipped. Undoable with u\n\
                 after returning to Normal mode.",
    },
    HelpEntry {
        tags: &["~-visual"],
        category: HelpCategory::Visual,
        summary: "Toggle case of selection",
        detail: "Toggle the case of every character in every selected cell\n\
                 (uppercase ↔ lowercase). Formula cells in the selection are\n\
                 skipped. Undoable with u after returning to Normal mode.",
    },
];

pub static COMMAND_ENTRIES: &[HelpEntry] = &[
    HelpEntry {
        tags: &[":fill", "fill"],
        category: HelpCategory::Command,
        summary: "Fill a range with a value or formula",
        detail: "Usage: :fill <range>\n\
                 Example: :fill B2:D5\n\n\
                 Copy the current cell across the target rectangle.\n\
                 From Visual mode, :fill uses the selection and its anchor.\n\
                 An explicit range overrides the selection, but keeps its anchor.\n\
                 Visual Line mode fills all used columns in the selected rows.\n\n\
                 Relative formula references shift in both directions.\n\
                 Absolute ($) reference components stay fixed.\n\
                 Numbers and text repeat unchanged. An empty source clears\n\
                 the target range. Non-empty fills can extend the sheet.\n\
                 The source stays unchanged. The register stays unchanged.\n\
                 The fill is one undo step and returns to Normal mode.",
    },
    HelpEntry {
        tags: &[":w", ":write"],
        category: HelpCategory::Command,
        summary: "Save file",
        detail: "Write the current sheet to disk. If no filename has been set,\nuse :w <path> to specify one.\n\nIf the sheet contains formulas and you save as CSV/TSV,\nCell will warn you. Use :w file.cell to preserve formulas,\nor :w! to force save as CSV (formulas become values).\n\nIf the active delimiter (see :set delimiter) does not match\nthe file extension convention, Cell will also warn you.\nUse :w! to override.",
    },
    HelpEntry {
        tags: &[":w!"],
        category: HelpCategory::Command,
        summary: "Force save",
        detail: "Write the current sheet to disk, bypassing both the\nformula-flatten warning and the non-standard-delimiter warning.",
    },
    HelpEntry {
        tags: &[":q", ":quit"],
        category: HelpCategory::Command,
        summary: "Quit",
        detail: "Exit Cell. Fails if there are unsaved changes.\nUse :q! to discard changes, or :wq to save and quit.",
    },
    HelpEntry {
        tags: &[":q!"],
        category: HelpCategory::Command,
        summary: "Force quit",
        detail: "Exit Cell without saving. All unsaved changes are discarded.",
    },
    HelpEntry {
        tags: &[":wq"],
        category: HelpCategory::Command,
        summary: "Save and quit",
        detail: "Write the current sheet to disk, then exit Cell.",
    },
    HelpEntry {
        tags: &[":e", ":edit"],
        category: HelpCategory::Command,
        summary: "Open file",
        detail: "Open a file for editing.\nUsage: :e <path>\n\nSupported formats: CSV, TSV, .cell (native format).",
    },
    HelpEntry {
        tags: &[":sort"],
        category: HelpCategory::Command,
        summary: "Sort by column",
        detail: "Sort all rows by the values in a column.\nUsage: :sort <column> [asc|desc]\n\nExamples:\n  :sort A        Sort by column A ascending\n  :sort B desc   Sort by column B descending",
    },
    HelpEntry {
        tags: &[":set delimiter", "--delimiter", "delimiter"],
        category: HelpCategory::Command,
        summary: "Set the field delimiter",
        detail: "Set the delimiter character used when reading or saving\nCSV/TSV files.\n\nUsage (ex-command):  :set delimiter=|\n                     :set delimiter=;\nUsage (CLI flag):    cell data.psv --delimiter '|'\n\nValid delimiters: any single printable ASCII character that\nis not a letter, digit, or double-quote (e.g. | ; , \\t).\n\nThe delimiter is auto-detected from file content on open\nwhen the --delimiter flag is not provided and the extension\nis not .tsv. Use --delimiter to override detection.\n\n:set delimiter only affects the next save — it does not\nre-parse the currently loaded file. To reload with a new\ndelimiter, close and reopen the file with --delimiter.",
    },
    HelpEntry {
        tags: &[":set width", "width", ":set width=auto", "autofit"],
        category: HelpCategory::Command,
        summary: "Set the current column's width",
        detail: "Set the width of the cursor's column.\nUsage: :set width=N\n       :set width=auto\n\nN must be a whole number from 1 to 200. An invalid value leaves\nthe width unchanged and shows an error.\n\nauto fits the column to its widest displayed value (formula\nresults, not formula text) and its column label. Charts adapt to\nany width, so auto ignores them. A column with no other values\ngets the default width of 10. The result can shrink the column.\n\nThe width applies to the whole column. Undo with u. Widths are\nsaved in .cell files; CSV/TSV files do not store widths.\n\nSee also: > and < to widen or narrow by steps, mouse-resize.",
    },
    HelpEntry {
        tags: &[":help"],
        category: HelpCategory::Command,
        summary: "Open help",
        detail: "Show this help screen.\nUsage: :help [topic]\n\n:help          Show table of contents\n:help dd       Show help for the dd command\n:help :w       Show help for the :w command\n:help SUM      Show help for the SUM formula",
    },
];

pub static FORMULA_ENTRIES: &[HelpEntry] = &[
    HelpEntry {
        tags: &["BAR"],
        category: HelpCategory::Formula,
        summary: "Horizontal bar inside a cell",
        detail: "Usage: =BAR(value, [max])\n\n\
                 The maximum defaults to 1 and must be positive.\n\
                 Examples: =BAR(0.75) or =BAR(A1, 100).\n\
                 The bar uses the column width. Values outside 0..max\n\
                 show an empty or full bar without changing the value.\n\n\
                 Charts are visual values, not numbers. Arithmetic returns\n\
                 #VALUE! and aggregates ignore charts. Use the source cells\n\
                 for calculations. CSV/TSV and headless output use the\n\
                 original number. Save as .cell to preserve the chart.\n\n\
                 Edit with i, confirm with Esc, and undo with u.\n\
                 Yank/paste adjusts references as for any formula.\n\
                 See also :help SPARKLINE.",
    },
    HelpEntry {
        tags: &["SPARKLINE", "charts"],
        category: HelpCategory::Formula,
        summary: "Column, line, or win/loss chart inside a cell",
        detail: "Usage: =SPARKLINE(data, [kind], [min, max])\n\n\
                 =SPARKLINE(A1:F1)\n\
                 =SPARKLINE(A1:F1, \"line\")\n\
                 =SPARKLINE(A1:A8, \"winloss\")\n\
                 =SPARKLINE(A1:F1, \"column\", 0, 100)\n\n\
                 Kinds: column (default), line, winloss. Names ignore case.\n\
                 Data can be a range or a single numeric expression.\n\
                 Ranges use row-major order. Non-numeric cells are skipped.\n\
                 Errors propagate. Empty data and non-finite numbers return\n\
                 #VALUE!. Charts resize to fit the column. Narrow column\n\
                 charts keep the largest-magnitude value per sample group.\n\n\
                 Column and line charts scale to the data minimum and maximum.\n\
                 Constant data uses the middle height. Optional min and max\n\
                 set a shared scale. Both must be finite, with min < max.\n\
                 Out-of-scale values clip to the scale limits. Winloss shows\n\
                 positive, negative, and zero values as upper, lower, and\n\
                 middle marks. Winloss does not accept scale limits.\n\n\
                 Edit with i and confirm with Esc. Yank/paste adjusts\n\
                 references. Undo works with u. No chart mode is necessary.\n\
                 Charts are non-numeric. Arithmetic returns #VALUE! and\n\
                 aggregates ignore them. CSV/TSV and headless output use\n\
                 semicolon-separated samples. Save as .cell to keep formulas.",
    },
    HelpEntry {
        tags: &["SUM"],
        category: HelpCategory::Formula,
        summary: "Sum values in a range",
        detail: "Returns the sum of all numeric values in the range.\nNon-numeric cells are ignored.\n\nUsage: =SUM(A1:A10)\n       =SUM(B2:D5)",
    },
    HelpEntry {
        tags: &["AVERAGE"],
        category: HelpCategory::Formula,
        summary: "Average of values in a range",
        detail: "Returns the arithmetic mean of all numeric values in the range.\nNon-numeric cells are ignored. Returns #DIV/0! if no numeric\nvalues are found.\n\nUsage: =AVERAGE(A1:A10)",
    },
    HelpEntry {
        tags: &["COUNT"],
        category: HelpCategory::Formula,
        summary: "Count numeric cells in a range",
        detail: "Returns the number of cells containing numeric values in\nthe range. Non-numeric cells are not counted.\n\nUsage: =COUNT(A1:A10)",
    },
    HelpEntry {
        tags: &["MIN"],
        category: HelpCategory::Formula,
        summary: "Minimum value in a range",
        detail: "Returns the smallest numeric value in the range.\nNon-numeric cells are ignored. Returns 0 if no numeric\nvalues are found.\n\nUsage: =MIN(A1:A10)",
    },
    HelpEntry {
        tags: &["MAX"],
        category: HelpCategory::Formula,
        summary: "Maximum value in a range",
        detail: "Returns the largest numeric value in the range.\nNon-numeric cells are ignored. Returns 0 if no numeric\nvalues are found.\n\nUsage: =MAX(A1:A10)",
    },
    HelpEntry {
        tags: &["IF"],
        category: HelpCategory::Formula,
        summary: "Conditional expression",
        detail: "Returns one value if a condition is true, another if false.\n\nUsage: =IF(condition, value_if_true, value_if_false)\n\nExamples:\n  =IF(A1>10, \"big\", \"small\")\n  =IF(B2, C2, D2)",
    },
    HelpEntry {
        tags: &["ROUND"],
        category: HelpCategory::Formula,
        summary: "Round a number to a given number of digits",
        detail: "Rounds a number to the given number of decimal digits (default 0).\nHalves round away from zero. Negative digits round to tens, hundreds, etc.\n\nUsage: =ROUND(number, [digits])\n\nExamples:\n  =ROUND(A1/B1, 2)\n  =ROUND(2.5)        -> 3\n  =ROUND(1234.5, -2) -> 1200",
    },
    HelpEntry {
        tags: &["=", "<>", "equality", "comparison"],
        category: HelpCategory::Formula,
        summary: "Equality operators (`=`, `<>`)",
        detail: "Compare two values for equality (`=`) or inequality (`<>`).\n\nValues are compared within their own type:\n  - Number vs. Number: numeric comparison.\n  - Text vs. Text:    case-INSENSITIVE string comparison.\n  - Bool vs. Bool:    boolean comparison.\n  - Empty cell:       equal to another empty cell, 0, \"\" and FALSE.\n  - Mixed types:      `=` is FALSE, `<>` is TRUE (no error).\n\nOnly an empty cell matches any type: the literal \"\" is text, so \"\"=0 is FALSE.\n\nOrdering operators (`<`, `<=`, `>`, `>=`) are numeric-only.\n\nExamples:\n  =IF(A1=C3, A2, 0)         compare two text cells\n  =IF(\"foo\"=\"FOO\", 1, 0)    -> 1 (case-insensitive)\n  =1<>\"1\"                   -> TRUE (mixed types)\n  =IF(A1=\"\", \"blank\", A1)   -> \"blank\" when A1 is empty",
    },
];

pub static MOUSE_ENTRIES: &[HelpEntry] = &[
    HelpEntry {
        tags: &["mouse", ":set mouse"],
        category: HelpCategory::Mouse,
        summary: "Enable / disable mouse support",
        detail: "Mouse support is OFF by default. Toggle at runtime:\n\
                 \n\
                 :set mouse on        Enable mouse capture.\n\
                 :set mouse off       Disable mouse capture.\n\
                 :set mouse toggle    Flip the current state.\n\
                 \n\
                 When mouse mode is on, the terminal stops doing native\n\
                 text selection. Hold your terminal's bypass modifier to\n\
                 fall back to native selection for copy:\n\
                 \n\
                 - Linux & Windows Terminal: Shift\n\
                 - macOS Terminal.app and iTerm2: Option/Alt\n\
                 - tmux/screen: see your terminal's docs",
    },
    HelpEntry {
        tags: &["mouse-click", "click"],
        category: HelpCategory::Mouse,
        summary: "Left-click moves the cursor",
        detail: "Left-click on a grid cell moves the cursor there. From\n\
                 Insert mode the in-progress edit is committed first;\n\
                 from Command mode the prompt is cancelled; from Visual\n\
                 the selection is exited.\n\
                 \n\
                 Click on the formula bar, status bar, or padding around\n\
                 the grid is a no-op and never commits an edit.",
    },
    HelpEntry {
        tags: &["mouse-drag", "drag"],
        category: HelpCategory::Mouse,
        summary: "Click + drag selects a range",
        detail: "Drag inside the grid: enters Visual mode and extends the\n\
                 selection from the click cell to the current cell.\n\
                 \n\
                 Drag on a column header: selects whole columns.\n\
                 Drag on a row header: selects whole rows.\n\
                 \n\
                 Dragging a cell selection past the visible edge auto-\n\
                 scrolls the viewport one row/column per drag event.\n\
                 \n\
                 Drag the gap between two column headers to resize a\n\
                 column instead (see mouse-resize).",
    },
    HelpEntry {
        tags: &["mouse-resize", "resize-drag", "drag-border"],
        category: HelpCategory::Mouse,
        summary: "Drag a header border to resize a column",
        detail: "Press on the gap right of a column's header label and drag\n\
                 left or right. The column redraws as you drag. Releasing\n\
                 the button ends the resize; one drag is one undo step.\n\
                 \n\
                 Widths stay between 1 and 200. Pressing on the header\n\
                 label itself still selects the column. The viewport does\n\
                 not scroll during a resize.\n\
                 \n\
                 Requires :set mouse on. Hold the bypass modifier (Shift on\n\
                 most terminals) to use native text selection instead.",
    },
    HelpEntry {
        tags: &["mouse-scroll", "scroll-wheel", "wheel"],
        category: HelpCategory::Mouse,
        summary: "Scroll wheel scrolls the viewport",
        detail: "The scroll wheel scrolls the viewport up or down by 3\n\
                 rows. The cursor does not move, even if it scrolls out\n\
                 of view (matches Vim's mouse behaviour).\n\
                 \n\
                 Horizontal scroll (Shift+wheel on most terminals)\n\
                 scrolls the viewport left or right when the terminal\n\
                 emits ScrollLeft / ScrollRight events.",
    },
    HelpEntry {
        tags: &["mouse-double-click", "double-click", "edit-cell"],
        category: HelpCategory::Mouse,
        summary: "Double-click enters Insert mode",
        detail: "Two left-clicks on the same cell within ~400ms enter\n\
                 Insert mode on that cell. A second click on a different\n\
                 cell, or after the threshold, is treated as a fresh\n\
                 single click.",
    },
    HelpEntry {
        tags: &["mouse-bypass", "shift-click"],
        category: HelpCategory::Mouse,
        summary: "Shift+click bypasses mouse capture",
        detail: "Holding Shift while clicking is treated as a no-op by\n\
                 cell, allowing the terminal's native text selection to\n\
                 take over. Use this to copy a cell value or formula\n\
                 string out to your system clipboard. (On macOS\n\
                 Terminal.app and iTerm2 the bypass modifier is\n\
                 typically Option/Alt — check your terminal settings.)",
    },
];
