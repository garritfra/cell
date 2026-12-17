# General overview of cell, shown at the top of the README.
#
# From the repository root:
#   cargo build --release --bin cell
#   vhs assets/demo/overview.tape
#
# Only the GIF is committed; the MP4 goes to the ignored target/ directory.
Require target/release/cell

Output target/demo/cell-overview.mp4
Output assets/demo/cell-overview.gif

Source assets/demo/settings.tape
# Slightly smaller than the release video so every column of the budget fits.
Set FontSize 20

Hide
Type "export PS1='' PATH=$PWD/target/release:$PATH card=$PWD/assets/demo/card.sh; cd $(mktemp -d); cp $OLDPWD/examples/demo.cell budget.cell; printf 'city,visits\nBerlin,120\nLisbon,85\nOslo,42\n' > visits.csv; stty -echo; clear"
Enter
Sleep 300ms

# --- Intro -----------------------------------------------------------------
Type "$card 'open source' 'cell' 'A terminal spreadsheet editor with Vim keybindings' 'formulas|charts|vim|csv|scripting'"
Enter
Sleep 300ms
Show
Sleep 3s

# --- Live formulas -----------------------------------------------------------
Hide
Type "$card 'formulas' 'Live formulas' 'Change a number - everything that depends on it recalculates' '=SUM|=AVERAGE|=IF|=ROUND'"
Enter
Sleep 300ms
Show
Sleep 2.2s
Hide
Type "clear; cell budget.cell"
Enter
Wait+Screen /NORMAL/
Show
Sleep 2.5s

Type "/Groc"
Sleep 400ms
Enter
Sleep 400ms
Type "l"
Sleep 700ms
Type "c"
Type "950"
Sleep 400ms
Escape
Sleep 1.5s

# Total row, then the Status row that just flipped to OVER.
Type@250ms "6j"
Sleep 1.3s
Type@250ms "3j"
Sleep 1.8s

# --- Inline charts -----------------------------------------------------------
Hide
Type ":q!"
Enter
Type "$card 'charts' 'Inline charts' 'Sparklines and bars are formulas that live inside a cell' '=SPARKLINE()|=BAR()'"
Enter
Sleep 300ms
Show
Sleep 2.2s
Hide
Type "clear; cell budget.cell"
Enter
Wait+Screen /NORMAL/
Type "5j9l"
Show
Sleep 1.5s
Type "l"
Sleep 1.2s

# Bump the June value and watch the sparkline and bar follow.
Type@200ms "4h"
Sleep 600ms
Type "100"
Ctrl+A
Sleep 900ms
Type "100"
Ctrl+A
Sleep 900ms
Type "100"
Ctrl+A
Sleep 2s

# --- Vim -------------------------------------------------------------------------
Hide
Type ":q!"
Enter
Type "$card 'vim' 'If you know Vim, you know cell' 'Modes, motions, counts, visual selections, undo' 'hjkl|v|Ctrl+V|r{char}|u|:help'"
Enter
Sleep 300ms
Show
Sleep 2.2s
Hide
Type "clear; cell budget.cell"
Enter
Wait+Screen /NORMAL/
Show
Sleep 800ms

Type@200ms "4jl"
Sleep 500ms
Ctrl+V
Sleep 300ms
Type@150ms "4j5l"
Sleep 900ms
Type@300ms "r0"
Sleep 1.8s
Type "u"
Sleep 1.8s

# --- Headless mode -----------------------------------------------------------
Hide
Type ":q!"
Enter
Type "$card 'scripting' 'Headless mode' 'Read, write, and evaluate sheets from scripts and pipes' '--read|--write|--eval'"
Enter
Sleep 300ms
Show
Sleep 2.2s
Hide
Type `PS1=$'\[\e[38;2;203;166;247m\]❯\[\e[0m\] '; stty echo; clear`
Enter
Sleep 300ms
Show
Sleep 600ms

Type@45ms "cell budget.cell --read A13:G13"
Sleep 300ms
Enter
Sleep 1.5s
Type@45ms "cell budget.cell --write B5 950 --read B13:B14"
Sleep 300ms
Enter
Sleep 1.5s
Type@45ms "cat visits.csv | cell --eval '=SUM(B2:B4)'"
Sleep 300ms
Enter
Sleep 2.2s

# --- Outro -------------------------------------------------------------------
Hide
Type "PS1=''; stty -echo; clear"
Enter
Type "$card 'get it' 'cell' 'cargo install cell-sheet-tui' 'github.com/garritfra/cell'"
Enter
Sleep 300ms
Show
Sleep 4s
