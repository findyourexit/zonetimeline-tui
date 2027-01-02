# Ambient GIF (-> assets/ambient.gif): the big clock, and the map turning.
#
# Regenerate from the repo root:
#   cargo build --release && tapes/record.sh ambient
# Requires vhs, ttyd and ffmpeg on PATH. Runs on a copy of tapes/demo.toml.

Output assets/ambient.gif

Set Shell "bash"
Set FontSize 16
Set Width 1100
Set Height 800
Set Padding 15
Set Theme "Catppuccin Mocha"
Set TypingSpeed 55ms
Set Framerate 20

Hide
Type `export PATH="$PWD/target/release:$PATH"`
Enter
Type "unset NO_COLOR; export COLORTERM=truecolor"
Enter
Type `D=$(mktemp -d); cp tapes/demo.toml "$D"; clear`
Enter
Type `ztl -c "$D/demo.toml" --ambient`
Enter
Sleep 2s
Show

# Home first, then hold one place after another; the map eases over to each.
Sleep 2.5s
Right
Sleep 3.5s
Right
Sleep 3.5s
Right 2
Sleep 3.5s
Left 4
Sleep 3s

Hide
Type "q"
Sleep 400ms
