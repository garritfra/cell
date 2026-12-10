# From the repository root:
# cargo build --bin cell
# vhs assets/screenshot.tape -o "${TMPDIR:-/tmp}/cell-preview.gif"
# VHS needs a video output to write the PNG screenshot.
Require target/debug/cell

Set Shell "bash"
Set Width 1720
Set Height 870
Set FontSize 22
Set FontFamily "Menlo"
Set LineHeight 1.3
Set Theme "Catppuccin Mocha"
Set Padding 24
Set Margin 24
Set MarginFill "#313053"
Set BorderRadius 12
Set WindowBar Colorful
Set CursorBlink false
Set TypingSpeed 0

Hide
Type "target/debug/cell examples/demo.cell"
Enter
Wait+Screen /Groceries/
Type "13j4l"
Wait+Screen /=IF\(E11/
Show
Sleep 500ms
Screenshot assets/cell.png
Hide
Type ":q!"
Enter
