#!/usr/bin/env bash
# Records the demo GIFs: every tape, or the ones named.
#
#   cargo build --release
#   tapes/record.sh            # all of them
#   tapes/record.sh map demo   # some of them
#
# Requires vhs, ttyd and ffmpeg on PATH.
#
# VHS only captures the frames here. The GIFs it makes itself can have washed-out
# colours and dithering, whose noise makes them about three times the size.
set -euo pipefail
cd "$(dirname "$0")/.."

if [ $# -eq 0 ]; then
  set -- demo timeline map manage themes ambient
fi

# Frames go in the system's temporary folder: VHS can't move them to another disk.
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

for name in "$@"; do
  tape="tapes/$name.tape"
  setting() { awk -v key="$1" '$1 == "Set" && $2 == key { print $3 }' "$tape"; }
  rate=$(setting Framerate)

  sed "s|^Output .*|Output \"$work/$name/\"|" "$tape" > "$work/$name.tape"
  vhs "$work/$name.tape"

  # The frames can be a little smaller than the space for them, so centre them.
  # 0x1e1e2e is the background of the tapes' theme, Catppuccin Mocha.
  ffmpeg -v error -y \
    -framerate "$rate" -i "$work/$name/frame-text-%05d.png" \
    -framerate "$rate" -i "$work/$name/frame-cursor-%05d.png" \
    -filter_complex "[0][1]overlay=format=auto,pad=$(setting Width):$(setting Height):(ow-iw)/2:(oh-ih)/2:color=0x1e1e2e,split[a][b];[a]palettegen[p];[b][p]paletteuse=dither=none:diff_mode=rectangle" \
    "assets/$name.gif"
done
