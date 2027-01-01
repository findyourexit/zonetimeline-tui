<p align="center">
  <img src="https://raw.githubusercontent.com/findyourexit/zonetimeline-tui/main/assets/ztl-header.png" alt="Zone Timeline TUI" />
</p>

# Zone Timeline (TUI)

[![CI Status](https://github.com/findyourexit/zonetimeline-tui/workflows/CI/badge.svg)](https://github.com/findyourexit/zonetimeline-tui/actions)
[![Release](https://img.shields.io/github/v/release/findyourexit/zonetimeline-tui)](https://github.com/findyourexit/zonetimeline-tui/releases)
[![License](https://img.shields.io/github/license/findyourexit/zonetimeline-tui)](https://opensource.org/licenses/MIT)

A world clock for the terminal that finds the best times to meet.

See what time it is for everyone, on a map and in a table, and where your working hours overlap. Move to any time or date, set alerts, or leave a big clock on a spare screen. `ztl` is a single program that works offline, with output for scripts and status bars.

<p align="center">
  <img src="https://raw.githubusercontent.com/findyourexit/zonetimeline-tui/main/assets/demo.gif" alt="Zone Timeline TUI — a world map above a table of places, each with its local time and working hours" width="800" />
</p>

## Quick Start

### Install It

<details>
<summary><strong>Homebrew (macOS and Linux)</strong></summary>

```bash
brew install findyourexit/tap/ztl
```

</details>

<details>
<summary><strong>Pre-Built Binaries</strong></summary>

Download the latest release for your platform from the [GitHub Releases](https://github.com/findyourexit/zonetimeline-tui/releases) page.

Archives are provided for:
- macOS (Apple Silicon and Intel)
- Linux (`x86_64` and `aarch64`)
- Windows (`x86_64`)

</details>

<details>
<summary><strong>Build It Yourself</strong></summary>

Requires Rust 1.88 or newer.

### From crates.io

```bash
cargo install --locked zonetimeline-tui
```

### Local Build

```bash
git clone https://github.com/findyourexit/zonetimeline-tui.git
cd zonetimeline-tui
cargo build --release
# Binary is at target/release/ztl
```

</details>

### Run It

```bash
# Launch the TUI
ztl

# Plain text output
ztl --plain --zones Europe/London,America/New_York --time 07:30 --nhours 12

# Look at a few places without touching your saved list
ztl Tokyo "San Francisco" "Mum=Naples"

# List supported timezone names
ztl list
```

## Modes

| Flag / subcommand | Behaviour                               |
|-------------------|-----------------------------------------|
| *(none)*          | Launch the interactive TUI              |
| `PLACE...`        | Show only these places for this session |
| `--map`           | Launch the TUI with the map alone       |
| `--theme NAME`    | Use a theme for this session            |
| `--plain`         | Render a text timeline and exit         |
| `--line`          | Print every time on one line and exit   |
| `--tmux`          | The same, with tmux colour codes        |
| `--watch`         | The same, updating every minute         |
| `--json`          | Print times and best times as JSON      |
| `--once`          | Print the main screen and exit          |
| `--exchanges`     | Show stock exchanges, not your places   |
| `--ambient`       | Open the ambient view                   |
| `--no-mouse`      | Leave the mouse to the terminal         |
| `--reset`         | Restore the default places and settings |
| `list`            | Print supported timezone names and exit |
| `completions`     | Print completions for your shell        |

- A place is a city (`Naples`, `"Portland, Maine"`), a timezone (`Europe/London`) or an offset (`UTC+5:30`). Put a name of your own in front with `=`. `--zones` and `--zone` accept the same.
- `--time` is interpreted in UTC and accepts both `HH` and `HH:MM`.
- An explicit time is applied to the current UTC date. The TUI opens there, and <kbd>n</kbd> returns to now.
- `--nhours` shows that many hours centred on the time you are looking at. Without it, the TUI shows the whole day at home and `--plain` shows 24 hours.
- `--width` sets the plain-text output width in columns.
- `--shoulder-hours` controls how many hours before and after work are marked as shoulder time, up to 24 (default: 1).

### The Main Screen

<p align="center">
  <img src="https://raw.githubusercontent.com/findyourexit/zonetimeline-tui/main/assets/timeline.gif" alt="Moving through the day updates the map, the table and the bars together; ▼ marks now and ◆ the time being looked at" width="800" />
</p>

A world map sits above a table of your places. Everything shows the same instant: the live clock, or whatever time you move to.

- **Table.** Each row has the local day and time, whether it is day (`☼`) or night (`☾`) there, the time zone, the gap to home, and a bar for the day. A day that differs from the one at home is highlighted.
- **Bars.** A bar is in its place's colour: bright in working hours, dimmer in shoulder time (±`--shoulder-hours`), and faint otherwise. Set `bar_color = "status"` for green, amber and grey instead.
- **Hours** run along the top in **home** time and cover the whole day there. Home is this computer's time zone until you press <kbd>*</kbd> on a place to choose another.
- **Markers.** `▼` is now. `◆` is the time you have moved to, and the top line says how far away that is.
- **Overlap** shows how many places can be reached through the day: the taller the dots, the more there are. **Best** lists the best times to meet, with their length, how many places they suit and how well (*ideal*, *feasible* or *fallback*).
- **Details** at the bottom cover the selected place: when work starts or ends, sunrise and sunset, the next clock change, and any coming change in its gap to home.

Move by 15 minutes, an hour or a day, or press <kbd>g</kbd> and type a time (`15:30`, `3pm`, `15:30z`), an offset (`+2h`, `-1d`) or a date (`2027-03-28 09:00`).

Press <kbd>b</kbd> to jump to the next good time to meet, or <kbd>B</kbd> for the one before. They look up to two weeks away, so they pass over weekends, and settle for a fallback only if no time suits everyone.

Press <kbd>]</kbd> to zoom in on the bars, down to a single hour, and <kbd>[</kbd> to zoom out. Zoomed in, the time you are looking at stays in the middle.

Press <kbd>m</kbd> to switch between the map and table together, the map alone, and the table alone.

### The Map

<p align="center">
  <img src="https://raw.githubusercontent.com/findyourexit/zonetimeline-tui/main/assets/map.gif" alt="The world map alone, with land coloured by place and night falling as time moves on" width="800" />
</p>

- Land has the colour of one of your places when **clocks there show the same time**, following real time zone borders. Other land is grey, or set `land_color = "closest"` to give it a dimmed colour from the place closest in time.
- The night side is darker, and moves as you move through time. Press <kbd>N</kbd> to change how dark it is, from off to 100%.
- Labels show the local time. Press <kbd>L</kbd> for the time zone and its offset instead.
- Press <kbd>+</kbd> to zoom in, up to 12×, and <kbd>-</kbd> to zoom out. The map follows the place you select; <kbd>Ctrl</kbd> or <kbd>Alt</kbd> with the arrow keys moves it freely. <kbd>0</kbd> shows the whole map and the whole day again.
- The selected place is `◉`. Places with no real location, such as `UTC+5:30`, are a hollow `○` on the equator.

### Focus

Press <kbd>Enter</kbd> to focus on the selected place: the others fade on the map and in the table, and land is coloured only where clocks show the same time as it. The focus follows as you select other places. Press <kbd>Enter</kbd> again or <kbd>Esc</kbd> to leave it.

### Clock Changes

Press <kbd>D</kbd> for the next clock change in every place, and what it does to the gap to home. Changes within 30 days stand out. A gap that moves means a regular meeting moves too, for one of you.

### Stock Exchanges

Press <kbd>M</kbd> to swap your places for ten major stock exchanges and their trading hours, and <kbd>M</kbd> again to go back. Tokyo, Hong Kong and Shanghai close for lunch, and the bars show it. `--exchanges` starts there, and also works with `--line`, `--json` and the other output modes.

These are regular hours only: **public holidays, half days and auctions are not included.**

### Alerts

Press <kbd>A</kbd> for your alerts, then <kbd>n</kbd> to add one:

| Type             | Goes off                                  |
|------------------|-------------------------------------------|
| `9am Tokyo`      | Every day at 09:00 in Tokyo               |
| `open New York`  | When working hours start there            |
| `close NYSE`     | When that exchange closes, for lunch too  |
| `in 25m`, `2h`   | Once, as a timer                          |

Without a place, the selected one is meant. An alert shows a message in `ztl` until you press a key, rings the terminal's bell and shows a desktop notification. **Alerts only go off while `ztl` is open.** All but timers are saved.

Desktop notifications are only confirmed to work on macOS so far. They should also work on Windows, and on Linux with `notify-send` installed.

### The Ambient View

<p align="center">
  <img src="https://raw.githubusercontent.com/findyourexit/zonetimeline-tui/main/assets/ambient.gif" alt="A big clock below the world map, which turns to each place in turn" width="800" />
</p>

Press <kbd>V</kbd>, or start with `--ambient`, for a big clock to leave on a spare screen. It shows home for 30 seconds, then each place for 12, and the map turns to each of them. <kbd>Left</kbd> and <kbd>Right</kbd> hold a place, and <kbd>Space</kbd> goes back to taking turns.

<kbd>m</kbd> changes what the map does, and your choice is saved:

- `drift`: turn to each place, then drift slowly west.
- `still`: stay where it is.
- `follow`: keep the places where it is a certain time by the sun in the middle, so the map goes round once a day. That is noon until you press <kbd>g</kbd> and type another.

### The Weather

Press <kbd>W</kbd> for the weather in each place: in °C, then °F, then off again. It is off until you do, and your choice is saved. It shows in the table where there is room, in the details of the selected place, and beside the big clock.

The weather is always that of now, even while you look at another time. See [Going Online](#going-online) for what this sends.

### The Mouse

- **Click** a row, a dot or a label to select that place, the bars to go to that time, or the clock at the top right to return to now.
- **Drag** the bars to move through time, or a zoomed map to move it.
- **Scroll** over the map or the bars to zoom, and anywhere else to change the selection.

While `ztl` uses the mouse, most terminals need <kbd>Shift</kbd> or <kbd>Option</kbd> held down to select text. Start it with `--no-mouse`, or set `mouse = false`, to leave the mouse to the terminal.

### Small Windows and Limited Colour

Columns drop out in order of importance as the window narrows. Below 76 columns or 13 rows the screen turns compact, with one line per place, and works down to 24 columns by 4 rows.

Colours adapt to your terminal: 24-bit, then 16 colours, then none. Without 24-bit colour, bars show working hours in green, amber and grey or in shades. Nothing relies on colour alone.

### Themes

<p align="center">
  <img src="https://raw.githubusercontent.com/findyourexit/zonetimeline-tui/main/assets/themes.gif" alt="Switching through the seven themes, from midnight to catppuccin" width="800" />
</p>

Press <kbd>T</kbd> to switch themes: `midnight`, `light`, `colorblind`, `nord`, `gruvbox`, `dracula` and `catppuccin`. Your choice is saved. `--theme nord` uses one for a single session.

`midnight` is the default and keeps your terminal's own background, which should be dark. The others paint the whole window. Choose `light` for a light terminal, or `colorblind` if red and green look alike to you. Themes need 24-bit colour.

### Adding a Place

Press <kbd>a</kbd> and type a city, country, state or time zone. About 12,000 cities are built in, so search works offline. Accents don't matter (`sao paulo`), other names work (`napoli`, `bombay`, `nyc`), and extra words narrow it down (`portland maine`). Type `Mum=naples` to use a name of your own.

The list covers cities of 50,000 people or more, plus capitals. For anywhere smaller, press <kbd>Tab</kbd> to search online for what you have typed. Add a comma to say where it is: `hobart, oklahoma`.

### Going Online

`ztl` stays offline unless you turn on the weather or press <kbd>Tab</kbd> to search for a city. Both use [Open-Meteo](https://open-meteo.com/):

- The weather sends the position of each place, to a tenth of a degree (about 10 km), at most every 15 minutes while `ztl` is open.
- A search sends what you typed, without a name of your own in front.
- Open-Meteo also sees your IP address. Its [terms](https://open-meteo.com/en/terms) allow free use for **non-commercial purposes only**.

Set `ZTL_OFFLINE=1` to block both. `--line`, `--json` and the other output modes never go online.

`ztl` makes requests with `curl`, which comes with macOS and Windows 10 or newer. To leave these features out of the program altogether, build it with `--no-default-features`.

Weather data and search by [Open-Meteo.com](https://open-meteo.com/) under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), with place names from [GeoNames](https://www.geonames.org/).

## TUI Controls

<p align="center">
  <img src="https://raw.githubusercontent.com/findyourexit/zonetimeline-tui/main/assets/manage.gif" alt="Adding a zone, focusing it, editing its work window, and removing it" width="800" />
</p>

| Key                                                             | Action                      |
|-----------------------------------------------------------------|-----------------------------|
| <kbd>Left</kbd> / <kbd>Right</kbd>, <kbd>h</kbd> / <kbd>l</kbd> | Move by 15 minutes          |
| <kbd>Shift</kbd> + <kbd>Left</kbd> / <kbd>Right</kbd>           | Move by one hour            |
| <kbd>PgUp</kbd> / <kbd>PgDn</kbd>                               | Move by one day             |
| <kbd>g</kbd>                                                    | Go to a time or date        |
| <kbd>n</kbd>                                                    | Back to now                 |
| <kbd>b</kbd> / <kbd>B</kbd>                                     | Next / previous best time   |
| <kbd>[</kbd> / <kbd>]</kbd>                                     | Zoom the bars out / in      |
| <kbd>Up</kbd> / <kbd>Down</kbd>, <kbd>j</kbd> / <kbd>k</kbd>    | Select a place              |
| <kbd>Enter</kbd>                                                | Focus on a place, or stop   |
| <kbd>*</kbd>                                                    | Set or clear home           |
| <kbd>D</kbd>                                                    | Clock changes ahead         |
| <kbd>A</kbd>                                                    | Alerts and timers           |
| <kbd>M</kbd>                                                    | Stock exchanges, or places  |
| <kbd>V</kbd>                                                    | Ambient view                |
| <kbd>W</kbd>                                                    | Weather: °C, °F or off      |
| <kbd>m</kbd>                                                    | Map and table, map, table   |
| <kbd>-</kbd> / <kbd>+</kbd>                                     | Zoom the map out / in       |
| <kbd>Ctrl</kbd> or <kbd>Alt</kbd> + arrows                      | Move a zoomed map           |
| <kbd>0</kbd>                                                    | Reset both zooms            |
| <kbd>t</kbd>                                                    | 12-hour or 24-hour clock    |
| <kbd>L</kbd>                                                    | Map labels: time or zone    |
| <kbd>T</kbd>                                                    | Next theme                  |
| <kbd>N</kbd>                                                    | Night shading on the map    |
| <kbd>O</kbd>                                                    | Show or hide overlap row    |
| <kbd>a</kbd>                                                    | Add a city or time zone     |
| <kbd>x</kbd>                                                    | Remove zone                 |
| <kbd>J</kbd> / <kbd>K</kbd>                                     | Reorder (Manual sort)       |
| <kbd>e</kbd>                                                    | Edit working hours and days |
| <kbd>w</kbd>                                                    | Next working-hours preset   |
| <kbd>o</kbd>                                                    | Cycle sort mode             |
| <kbd>s</kbd>                                                    | Keep this list and view     |
| <kbd>?</kbd>                                                    | Help                        |
| <kbd>q</kbd>                                                    | Quit                        |

In a dialog, <kbd>Enter</kbd> accepts and <kbd>Esc</kbd> cancels. When editing working hours, <kbd>Tab</kbd> switches between start and end, and <kbd>1</kbd> to <kbd>7</kbd> turn days on and off. In a short window, <kbd>Space</kbd> turns the pages of the help.

## Scripts and Status Bars

These print and exit, and none of them needs a terminal. Colour is used only on a terminal.

### One Line

```console
$ ztl --line "New York" London Tokyo
NYC 08:30  LON 13:30  TYO 21:30
```

Names are shortened to a usual code, initials or their first letters. Names of up to four characters stay as they are, so `"Mum=Naples"` shows as `Mum`. The day appears where it is not the same day as at home. In colour, places outside their working hours are faint.

`--watch` keeps the line up to date until you press <kbd>Ctrl</kbd> + <kbd>C</kbd>. When piped, it prints a new line each minute.

For tmux, add this to `~/.tmux.conf`:

```tmux
set -g status-style bg=default
set -g status-right-length 120
set -g status-right '#(ztl --tmux)'
```

### JSON

```bash
# Who is at work now?
ztl --json | jq -r '.places[] | select(.status == "core") | .name'

# The best time to meet that is still to come today
ztl --json | jq '.time as $now | [.best_times[] | select(.start > $now)][0]'
```

```json
{
  "format": 1,
  "time": "2026-04-01T12:30:00Z",
  "home": {
    "name": "London",
    "zone": "Europe/London",
    "local_time": "2026-04-01T13:30:00+01:00",
    "utc_offset_minutes": 60
  },
  "places": [
    {
      "name": "New York",
      "zone": "America/New_York",
      "abbreviation": "EDT",
      "local_time": "2026-04-01T08:30:00-04:00",
      "utc_offset_minutes": -240,
      "minutes_from_home": -300,
      "status": "shoulder",
      "working_hours": "09:00-17:00",
      "working_days": "Mon-Fri",
      "daylight": true,
      "location": [40.71, -74.01],
      "next_clock_change": {
        "time": "2026-11-01T06:00:00Z",
        "utc_offset_minutes": -300
      }
    }
  ],
  "range": {
    "start": "2026-03-31T23:00:00Z",
    "end": "2026-04-01T23:00:00Z"
  },
  "best_times": [
    {
      "start": "2026-04-01T13:00:00Z",
      "end": "2026-04-01T21:00:00Z",
      "minutes": 480,
      "quality": "ideal",
      "places": 1,
      "of": 1
    }
  ]
}
```

- `places` are in the order the table shows them. `status` is `core`, `shoulder` or `off`. `working_hours` has commas between parts if there are breaks.
- `best_times` has the best first, within `range`: the whole day at home, or what `--nhours` sets. `quality` is `ideal`, `feasible` or `fallback`. `places` is how many it suits, out of `of`.
- `zone`, `abbreviation`, `location` and `next_clock_change` are `null` where there is none to give, as for `UTC+5:30`.
- New fields may appear. `format` changes if anything else does.

### The Whole Screen

`ztl --once` prints the main screen as it is now. It fills the terminal, or 120 columns by 40 rows when piped. `--size 100x30` sets a size of your own, and `--map` prints the map alone.

### Shell Completions

Homebrew installs these for you. Otherwise, pick your shell:

```bash
# zsh, in a folder listed in $fpath
ztl completions zsh > "${fpath[1]}/_ztl"

# bash
ztl completions bash > ~/.local/share/bash-completion/completions/ztl

# fish
ztl completions fish > ~/.config/fish/completions/ztl.fish
```

`elvish` and `powershell` work too.

## Configuration

The primary config path is `<platform-config-dir>/zonetimeline-tui/config.toml`. A legacy fallback at `<platform-config-dir>/zonetimeline/config` is also supported.

Config discovery is asymmetric by design:

- Reads check the new config first, then fall back to the legacy path.
- Writes always target the new config unless `--config PATH` is specified.
- `--config PATH` acts as both the load override and the save target.
- Changes to your places, home, sort order, default working hours, clock, theme, map labels, alerts, ambient map, weather, night shading and overlap row are saved as you make them. Your comments and layout in the file are kept.
- Places given on the command line are for that session. Press <kbd>s</kbd> to keep them.
- If the file has an error, the TUI opens with the defaults and never overwrites it.
- Settings that `ztl` doesn't know are ignored and kept, with a warning in case one is misspelled.
- `--reset` restores the defaults and keeps the old file as `config.toml.bak`.

If no places are provided via CLI or config, a default set is used: `UTC`, `local`, `America/New_York`, `Europe/London`.

- `ztl PLACE...` and `--zones` show only the places you list.
- `--zone` adds to your saved places, or to that list if you give both.

The TUI opens with the map and table. Set `default_view` to `map` or `table` in the `[general]` section to open with one alone, or pass `--map`. Pressing <kbd>s</kbd> saves the view you are in as the default.

### Example configuration

```toml
version = 2

[general]
step_minutes = 15
sort_mode = "utc_offset_asc"
default_view = "both"
bar_color = "city"
land_color = "neutral"
clock = "24h"
map_labels = "time"
night_shade = 100
overlap_row = true
mouse = true
theme = "midnight"
ambient_map = "drift"
ambient_follow = "12:00"
weather = "off"

[overlap]
default_window = "09:00-17:00"
default_days = "Mon-Fri"
shoulder_hours = 1
hours_presets = ["09:00-17:00", "08:00-18:00", "10:00-19:00", "07:00-15:00"]

[alerts]
list = ["09:00 Tokyo", "open New York", "close NYSE"]
bell = true
desktop = true

[home]
zone = "Europe/London"

[[places]]
name = "San Francisco"
zone = "America/Los_Angeles"
location = [37.77, -122.42]

[[places]]
zone = "Asia/Dubai"
hours = "08:00-16:00"
days = "Sun-Thu"
```

- **Places** need a `zone`: an IANA name, `local`, `UTC`, or an offset such as `UTC+5:30`. `name` is optional, and lets two places share a zone. `location` is an optional `[latitude, longitude]` for the map; adding a city fills it in. Unset `hours` and `days` follow the `[overlap]` defaults. `color` is a number from 1 to 10, chosen for you when unset.
- **Hours** are `HH:MM-HH:MM` in local time and may cross midnight. An overnight shift belongs to the day it starts, so `22:00-06:00` on `Mon-Fri` runs into Saturday morning. For breaks, list each part: `09:00-12:00,13:00-17:00`. Editing with <kbd>e</kbd> changes the start and end and keeps the breaks.
- **Presets**: <kbd>w</kbd> switches `default_window` to the next of `hours_presets`. Places with their own `hours` keep them.
- **Days** are a range (`Mon-Fri`, `Sun-Thu`), a list (`Mon,Wed`), `daily` or `none`.
- **Colours**: `bar_color` is `city` or `status`, and `land_color` is `neutral` or `closest`. `theme` is one of those under [Themes](#themes).
- **Display**: `clock` is `24h` or `12h` (`--plain` always uses 24 hours), `map_labels` is `time` or `zone`, and `night_shade` is a percentage from 0 to 100.
- **Ambient view**: `ambient_map` is `drift`, `still` or `follow`, and `ambient_follow` is the time that `follow` keeps in the middle.
- **Weather**: `weather` is `off`, `c` or `f`.
- **Alerts** are written as you would type them. `bell` and `desktop` turn off those two ways of telling you.
- Other `[general]` fields are `nhours`, `anchor_time` (`HH:MM` in UTC), `width` (plain-text output only) and `plain`. `sort_mode` is one of `utc_offset_asc`, `utc_offset_desc`, `label_asc`, `label_desc` or `manual`.

### Upgrading from 0.4

Configs from 0.4 and earlier are converted when read. The first change you make saves the new format and keeps the original as `config.toml.bak`. Earlier versions of `ztl` can't read the new format and will show their default zones; to go back, restore the backup.

## What Stays the Same

From version 1.0, these keep working until 2.0:

- **Command-line options** and what they mean.
- **Your config file.** Settings keep their names and meanings, and files from before 0.5.0 are still converted.
- **`--json`.** Fields may be added. `format` changes if anything else does.
- **Keys.** New ones may appear; those listed above keep what they do.

Use `--json` in scripts: the layout of the screen and of the other output may change. So may the Rust library inside the package, which is only there for `ztl` itself. A newer version may need a newer Rust to build.

## Development

```bash
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
```

### Regenerating the demo GIFs

The demo GIFs are recorded with [VHS](https://github.com/charmbracelet/vhs) from the tapes in [`tapes/`](tapes). With `vhs`, `ttyd` and `ffmpeg` on your PATH, run from the repo root:

```bash
cargo build --release
vhs tapes/demo.tape      # hero            -> assets/demo.gif
vhs tapes/timeline.tape  # main screen     -> assets/timeline.gif
vhs tapes/map.tape       # world map       -> assets/map.gif
vhs tapes/manage.tape    # zone management -> assets/manage.gif
vhs tapes/themes.tape    # themes          -> assets/themes.gif
vhs tapes/ambient.tape   # ambient view    -> assets/ambient.gif
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for more details.

## Motivation

This tool was born out of a practical need: managing a distributed team of engineers spread across distinct time zones around the globe. Finding good mutual time slots for meetings and synchronous work shouldn't require mental arithmetic or a web app – it should be a quick terminal command away.

No existing CLI tool quite fit the bill. The closest was the original [`zonetimeline`](https://github.com/jvrsantacruz/zonetimeline) by [@jvrsantacruz](https://github.com/jvrsantacruz), a Python utility for comparing time zones on the command line. It was a great starting point, but I wanted something more portable, more powerful, and crucially, with the option of a rich interactive TUI. I also prefer Rust for CLI/TUI tools these days.

`zonetimeline-tui` is intended as a spiritual successor to that project, offering a superset of the original's features and functions in a single, self-contained binary.

## Acknowledgments

This project was inspired by [zonetimeline](https://github.com/jvrsantacruz/zonetimeline) by [Javier Santacruz](https://github.com/jvrsantacruz). Thank you for the original idea and implementation.

City names, locations and populations come from [GeoNames](https://www.geonames.org/), licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The bundled list, `src/core/cities.txt`, is filtered and simplified from the original. Refresh it with `cargo xtask gen-cities`.

Time zone borders come from [timezone-boundary-builder](https://github.com/evansiroky/timezone-boundary-builder), which contains information from [OpenStreetMap](https://www.openstreetmap.org/copyright). The bundled grid made from them, `src/tui/map/zone_grid.bin`, is available under the [Open Database License 1.0](https://opendatacommons.org/licenses/odbl/1-0/). Refresh it with `cargo xtask gen-zone-grid`.

The map also uses two public-domain datasets:

- Land from [Natural Earth](https://www.naturalearthdata.com/) (`ne_50m_land`).
- Per-zone coordinates from the [IANA time zone database](https://www.iana.org/time-zones) (`zone1970.tab`, `zone.tab` and `backward`).

## License

[MIT](LICENSE) for the code. The bundled city list and time zone grid have their own licences, described above.
