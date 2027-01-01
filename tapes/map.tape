# "The Map" GIF (-> assets/map.gif): the map alone. Walking down the list moves the
# highlight between cities; moving through time sweeps night across the map; then
# zooming in on one place and on to the next.
#
# Regenerate from the repo root:
#   cargo build --release && vhs tapes/map.tape
# Requires vhs, ttyd and ffmpeg on PATH. Zones live in tapes/demo.toml.

Output assets/map.gif

Set Shell "bash"
Set FontSize 16
Set Width 1100
Set Height 560
Set Padding 15
Set Theme "Catppuccin Mocha"
Set TypingSpeed 55ms
Set Framerate 24

# Launch inside the hidden block so the GIF opens on the rendered map. (Force
# truecolour; a parent-shell NO_COLOR would otherwise flatten the shading.)
Hide
Type `export PATH="$PWD/target/release:$PATH"`
Enter
Type "unset NO_COLOR; export COLORTERM=truecolor"
Enter
Type "clear"
Enter
Type "ztl --map -c tapes/demo.toml"
Enter
Sleep 2s
Show

# Open on the map for a beat.
Sleep 1.6s

# Walk down the list: the ◉ highlight hops between cities.
Down@1200ms 4
Sleep 1.4s

# Move through the day: night drifts west and every local time advances.
Right@150ms 32
Sleep 1.6s

# Zoom in on the selected place, follow the selection, and back out.
Type@500ms "+++"
Sleep 1.4s
Up@1300ms 2
Sleep 1.2s
Type "0"
Sleep 1s

# Snap back to now.
Type "n"
Sleep 2s

# Quit hidden so the exit-to-shell frame is never captured.
Hide
Type "q"
Sleep 400ms
