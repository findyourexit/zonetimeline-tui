# Themes GIF (-> assets/themes.gif): every theme in turn.
#
# Regenerate from the repo root:
#   cargo build --release && tapes/record.sh themes
# Requires vhs, ttyd and ffmpeg on PATH. Changing the theme saves it, so this runs
# on a copy of tapes/demo.toml.

Output assets/themes.gif

Set Shell "bash"
Set FontSize 16
Set Width 1100
Set Height 800
Set Padding 15
Set Theme "Catppuccin Mocha"
Set TypingSpeed 55ms
Set Framerate 12

Hide
Type `export PATH="$PWD/target/release:$PATH"`
Enter
Type "unset NO_COLOR; export COLORTERM=truecolor"
Enter
Type `D=$(mktemp -d); cp tapes/demo.toml "$D"; clear`
Enter
Type `ztl -c "$D/demo.toml"`
Enter
Sleep 2s
Show

Sleep 1.5s
Type@1.6s "TTTTTTT"
Sleep 1.5s

Hide
Type "q"
Sleep 400ms
