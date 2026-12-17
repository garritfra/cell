# Demo of the features that shipped in cell 0.6.0.
#
# From the repository root:
#   cargo build --release --bin cell
#   vhs assets/demo/release-0.6.0.tape
#
# The output goes to the ignored target/ directory. Attach it to the GitHub
# release instead of committing it.
Require target/release/cell

Output target/demo/cell-0.6.0.mp4
Output target/demo/cell-0.6.0.gif

Source assets/demo/settings.tape

Hide
Type "export PS1='' PATH=$PWD/target/release:$PATH; D=$(mktemp -d); cp assets/demo/sales.cell $D/; card=assets/demo/card.sh; stty -echo; clear"
Enter
Sleep 300ms

# --- Intro -----------------------------------------------------------------
Type "$card 'release' 'cell 0.6.0' 'A terminal spreadsheet with Vim keybindings'"
Enter
Sleep 300ms
Show
Sleep 3s

# --- Inline charts -----------------------------------------------------------
Hide
Type "$card 'new' 'Inline charts' 'Bars and sparklines are just formulas' '=BAR()|=SPARKLINE()'"
Enter
Sleep 300ms
Show
Sleep 2.5s
Hide
Type "clear; cell $D/sales.cell"
Enter
Wait+Screen /NORMAL/
Show
Sleep 1.2s

Type@150ms "2j7l"
Sleep 600ms
Type "i"
Type `=SPARKLINE(B3:G3)`
Sleep 500ms
Escape
Sleep 1.2s

Type@150ms "ll"
Sleep 400ms
Type "i"
Type "=BAR(I3,$I$8)"
Sleep 500ms
Escape
Sleep 2s

# --- :fill -------------------------------------------------------------------
Hide
Type ":w"
Enter
Type ":q"
Enter
Type "$card 'new' ':fill' 'Fill a range, relative references follow along' 'v|:fill'"
Enter
Sleep 300ms
Show
Sleep 2.5s
Hide
Type "clear; cell $D/sales.cell"
Enter
Wait+Screen /NORMAL/
Type "2j7l"
Show
Sleep 1s

Type@200ms "v5j"
Sleep 700ms
Type ":fill"
Sleep 500ms
Enter
Sleep 1.2s

Type@200ms "5k2l"
Sleep 400ms
Type@200ms "v4j"
Sleep 600ms
Type ":fill"
Sleep 400ms
Enter
Sleep 1s

# Walk down to show the formula bar following each row.
Type@350ms "kkk"
Sleep 500ms
Type@350ms "hh"
Sleep 1.5s

# --- Column widths -----------------------------------------------------------
Hide
Type ":w"
Enter
Type ":q"
Enter
Type "$card 'new' 'Resizable columns' 'Keyboard, mouse, or :set width - charts redraw to fit' '>|<|:set width=auto'"
Enter
Sleep 300ms
Show
Sleep 2.5s
Hide
Type "clear; cell $D/sales.cell"
Enter
Wait+Screen /NORMAL/
Type "3j7l"
Show
Sleep 1s

Type@120ms ">>>>>>>>>>"
Sleep 1s
Type@120ms "<<<<"
Sleep 1s

Type@200ms "ll"
Sleep 300ms
Type "6>"
Sleep 1.2s

Type@200ms "0"
Sleep 300ms
Type ":set width=auto"
Sleep 500ms
Enter
Sleep 1.5s
Type "u"
Sleep 1.5s

# --- r{char} -----------------------------------------------------------------
Hide
Type ":q!"
Enter
Type "$card 'new' 'Replace with r' 'Overwrite a cell - or a whole selection - in one keystroke' 'r{char}|v + r{char}'"
Enter
Sleep 300ms
Show
Sleep 2.5s
Hide
Type "clear; cell $D/sales.cell"
Enter
Wait+Screen /NORMAL/
Type "2j$h"
Show
Sleep 1s

Type@300ms "rx"
Sleep 1.2s
Type@200ms "jv3j"
Sleep 700ms
Type@300ms "rx"
Sleep 1.5s
Type "u"
Sleep 1.2s
Ctrl+R
Sleep 1.5s

# --- Parse error columns -----------------------------------------------------
Hide
Type ":w"
Enter
Type ":q"
Enter
Type "$card 'new' 'Better parse errors' 'Formula errors point at the exact column' '#PARSE! at col 13'"
Enter
Sleep 300ms
Show
Sleep 2.5s
Hide
Type "clear; cell $D/sales.cell"
Enter
Wait+Screen /NORMAL/
Type "9jl"
Show
Sleep 1s

Type "i"
Type "=ROUND(I8/6))"
Sleep 500ms
Escape
Sleep 2.5s
Type "i"
Sleep 300ms
Backspace
Sleep 500ms
Escape
Sleep 2s

# --- Help ----------------------------------------------------------------------
Hide
Type ":w"
Enter
Type ":q"
Enter
Type "$card 'also' 'Help for every key' 'Every keybinding ships with an entry in :help' ':help charts'"
Enter
Sleep 300ms
Show
Sleep 2.5s
Hide
Type "clear; cell $D/sales.cell"
Enter
Wait+Screen /NORMAL/
Show
Sleep 800ms
Type ":help charts"
Sleep 500ms
Enter
Sleep 3.5s
Type "q"
Sleep 800ms

# --- Outro -------------------------------------------------------------------
Hide
Type ":q!"
Enter
Type "$card 'get it' 'cell 0.6.0' 'cargo install cell-sheet-tui' 'github.com/garritfra/cell'"
Enter
Sleep 300ms
Show
Sleep 4s
