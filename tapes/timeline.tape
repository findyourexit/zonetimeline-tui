# "The Main Screen" GIF (-> assets/timeline.gif): moving through time in quarter
# hours, jumping between the best meeting times, and zooming in on the bars.
#
# Regenerate from the repo root:
#   cargo build --release && tapes/record.sh timeline

Output assets/timeline.gif

Set Shell "bash"
Set FontSize 16
Set Width 1100
Set Height 800
Set Padding 15
Set Theme "Catppuccin Mocha"
Set TypingSpeed 55ms
Set Framerate 24

# Launch inside the hidden block so the GIF opens on the rendered TUI. (Force
# truecolour; a parent-shell NO_COLOR would otherwise flatten the bars.)
Hide
Type `export PATH="$PWD/target/release:$PATH"`
Enter
Type "unset NO_COLOR; export COLORTERM=truecolor"
Enter
Type "clear"
Enter
Type "ztl -c tapes/demo.toml"
Enter
Sleep 2s
Show

# Open on the main screen for a beat.
Sleep 1.3s

# Slowly, then quickly.
Right@700ms 3
Sleep 900ms
Right@160ms 20
Sleep 1.4s

# Jump to the next good time to meet, then the one after.
Type "b"
Sleep 1.6s
Type "b"
Sleep 1.6s

# Zoom in on the bars, and back out.
Type@700ms "]]"
Sleep 1.6s
Type "0"
Sleep 1s

# Back to now (the ▼ marker).
Type "n"
Sleep 2.5s

# Quit hidden so the exit-to-shell frame is never captured (it would otherwise
# flash the command line when the GIF loops).
Hide
Type "q"
Sleep 400ms
