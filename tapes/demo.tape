# Hero demo GIF for the top of the README (-> assets/demo.gif).
#
# A guided tour: the map and table together as time moves, focus on one place, then
# the map alone, the table alone, and back.
#
# Regenerate from the repo root:
#   cargo build --release && tapes/record.sh demo
# Requires vhs, ttyd and ffmpeg on PATH. Zones live in tapes/demo.toml and the
# launch runs inside the hidden setup block, so the GIF opens on the rendered
# TUI. The clock is live.

Output assets/demo.gif

Set Shell "bash"
Set FontSize 16
Set Width 1100
Set Height 800
Set Padding 15
Set Theme "Catppuccin Mocha"
Set TypingSpeed 55ms
Set Framerate 24

# Set up the environment and launch ztl inside the hidden block so the GIF
# starts on the rendered TUI, not the shell command. (Run vhs from the repo
# root; NO_COLOR in the parent shell would otherwise force monochrome.)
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

# Open on the main screen for a beat before interacting.
Sleep 1.8s

# Move through the day: night crosses the map and every local time advances.
Right@130ms 40
Sleep 1.2s

# Walk down the list; the details line follows.
Down@900ms 2
Sleep 1s

# Focus on one place, then the next, and leave.
Enter
Sleep 1.6s
Down
Sleep 1.6s
Enter
Sleep 1s

# Back to now.
Type "n"
Sleep 1.5s

# The map alone, the table alone, then both again.
Type "m"
Sleep 1.8s
Type "m"
Sleep 1.8s
Type "m"
Sleep 1.5s

# Quit inside a hidden block so the exit-to-shell frame is never captured
# (otherwise it flashes the command line when the GIF loops).
Hide
Type "q"
Sleep 400ms
