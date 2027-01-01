<p align="center">
  <img src="https://raw.githubusercontent.com/findyourexit/zonetimeline-tui/main/assets/ztl-header.png" alt="Zone Timeline TUI" />
</p>

# Zone Timeline (TUI)

[![CI Status](https://github.com/findyourexit/zonetimeline-tui/workflows/CI/badge.svg)](https://github.com/findyourexit/zonetimeline-tui/actions)
[![Release](https://img.shields.io/github/v/release/findyourexit/zonetimeline-tui)](https://github.com/findyourexit/zonetimeline-tui/releases)
[![License](https://img.shields.io/github/license/findyourexit/zonetimeline-tui)](https://opensource.org/licenses/MIT)

A terminal tool for visually comparing time zones — built for distributed teams.

See at a glance where working hours overlap across zones, find meeting slots without mental arithmetic, and manage your zone list interactively. Ships as a single binary with both a rich TUI and a plain-text mode for scripts and pipes.

<p align="center">
  <img src="https://raw.githubusercontent.com/findyourexit/zonetimeline-tui/main/assets/demo.gif" alt="Zone Timeline TUI — a guided tour of the live timeline ribbons and the world map view, driven by the shared cursor and day/night terminator" width="800" />
</p>

## Quick Start

### Install It

<details>
<summary><strong>Homebrew (macOS)</strong></summary>

```bash
brew tap findyourexit/tap
brew install ztl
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

### Source Build
Requires Rust 1.88 or newer.

```bash
cargo install --locked --git https://github.com/findyourexit/zonetimeline-tui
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
| `--map`           | Launch the TUI on the world map view    |
| `--plain`         | Render a text timeline and exit         |
| `--reset`         | Restore the default places and settings |
| `list`            | Print supported timezone names and exit |

- A place is a city (`Naples`, `"Portland, Maine"`), a timezone (`Europe/London`) or an offset (`UTC+5:30`). Put a name of your own in front with `=`. `--zones` and `--zone` accept the same.
- `--time` is interpreted in UTC and accepts both `HH` and `HH:MM`.
- An explicit time is applied to the current UTC date. The TUI opens there, and <kbd>n</kbd> returns to now.
- `--nhours` shows that many hours centred on the time you are looking at. Without it, the TUI shows the whole day at home and `--plain` shows 24 hours.
- `--width` sets the plain-text output width in columns.
- `--shoulder-hours` controls how many hours outside the work window are marked as shoulder time (default: 1).

### The Timeline View

<p align="center">
  <img src="https://raw.githubusercontent.com/findyourexit/zonetimeline-tui/main/assets/timeline.gif" alt="Moving the 30-minute cursor updates the At-cursor inspector; ▼ marks now" width="800" />
</p>

Each zone is shown as a continuous **availability ribbon** rather than a grid of numbers:

- Every minute is one of three states: **Core** work hours, **shoulder** time (±`--shoulder-hours`), or **Off**-hours, each with its own colour (and a distinct shade character in monochrome). A one-line **legend** in the header spells out the colours and markers, so nothing needs memorising.
- An **Overlap** strip beneath the ribbons shows when people are mutually available, drawn as a braille histogram whose dot height reflects how many zones are reachable. A summary line names the best meeting window inline, including its time at home, length, reach (e.g. `4/6`), and tier (*ideal* / *feasible* / *fallback*).
- The hour axis is in **home** time and covers the whole day there. Home is this computer's time zone until you press <kbd>*</kbd> on a place to choose another.
- A movable **cursor** (`◆`) drives the **At cursor** inspector, which lists the exact local day, time and status for every place at that instant. It follows the live clock until you move it; a `▼` marker then tracks **now**, and the title shows how far away you are.
- Move by 15 minutes, an hour or a day, or press <kbd>g</kbd> and type a time (`15:30`, `3pm`, `15:30z`), an offset (`+2h`, `-1d`) or a date (`2027-03-28 09:00`).

Rendering adapts to your terminal's colour support: 24-bit truecolour, falling back to 16-colour, then to monochrome block shading.

### Responsive Layout

The timeline **scales to fill the available width** — widen the pane and each column covers a finer slice of time (the hour axis gains detail); narrow it and each column covers more. At typical widths a column spans well under 30 minutes. When there are more zones than vertical space, the rows **scroll** and a scrollbar appears.

Below **80×24** the tool shows a resize prompt — that is the minimum size for a legible render.

### The World Map View

Press <kbd>m</kbd> to swap the timeline for a **world map** — every configured zone plotted on a Unicode-braille Mercator projection of the globe, shaded by a day/night terminator that tracks the instant under the cursor.

<p align="center">
  <img src="https://raw.githubusercontent.com/findyourexit/zonetimeline-tui/main/assets/map.gif" alt="Zone Timeline TUI — world map with day/night terminator, availability-coloured markers and the focused zone highlighted" width="800" />
</p>

- Each zone is a marker at its real location, coloured by the same **Core / Shoulder / Off** availability as the timeline. The focused zone is highlighted (`◉`) and its local time and status are spelled out on a line beneath the map.
- A shaded **night hemisphere** and terminator curve track the instant under the cursor, so a glance shows who is awake. Moving the cursor (<kbd>h</kbd>/<kbd>l</kbd>) sweeps day and night across the globe; <kbd>n</kbd> snaps back to now.
- Zones with no real location (`UTC` and fixed `UTC±HH:MM` offsets, for example) sit on the equator at their offset longitude, drawn with a hollow `○` marker.
- The map keeps its proportions at any size: it reflows to fill the terminal, **tiles horizontally** to fill a wide pane (the world wraps like a cylinder) and letterboxes any surplus vertical space, and adapts to your terminal's colour support (truecolour → 16-colour → monochrome) just like the timeline.

> [!NOTE]
> The coastlines (provided by [Natural Earth](https://www.naturalearthdata.com/) – `ne_110m_coastline`) and per-zone coordinates (from the [IANA time zone database](https://www.iana.org/time-zones) – `zone1970.tab`, `zone.tab` and `backward`) are both vendored into `src/tui/map/` as generated tables so the build stays offline. Regenerate them from pinned upstream revisions with `cargo xtask gen-map-data`. CI re-runs the generator and fails on any drift.

### Adding a Place

Press <kbd>a</kbd> and type a city, country, state or time zone. About 12,000 cities are built in, so search works offline. Accents don't matter (`sao paulo`), other names work (`napoli`, `bombay`, `nyc`), and extra words narrow it down (`portland maine`). Type `Mum=naples` to use a name of your own.

The list covers cities of 50,000 people or more, plus capitals. For anywhere smaller, pick a larger city nearby.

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
| <kbd>Up</kbd> / <kbd>Down</kbd>, <kbd>j</kbd> / <kbd>k</kbd>    | Select a place              |
| <kbd>*</kbd>                                                    | Set or clear home           |
| <kbd>m</kbd>                                                    | Toggle world map view       |
| <kbd>a</kbd>                                                    | Add a city or time zone     |
| <kbd>x</kbd>                                                    | Remove zone                 |
| <kbd>J</kbd> / <kbd>K</kbd>                                     | Reorder (Manual sort)       |
| <kbd>e</kbd>                                                    | Edit working hours and days |
| <kbd>o</kbd>                                                    | Cycle sort mode             |
| <kbd>Enter</kbd>                                                | Submit modal input          |
| <kbd>Esc</kbd>                                                  | Cancel modal input          |
| <kbd>Tab</kbd>                                                  | Switch pane (in edit modal) |
| <kbd>1</kbd> to <kbd>7</kbd>                                    | Toggle a day (edit modal)   |
| <kbd>s</kbd>                                                    | Keep this list and view     |
| <kbd>?</kbd>                                                    | Help                        |
| <kbd>q</kbd>                                                    | Quit                        |

## Configuration

The primary config path is `<platform-config-dir>/zonetimeline-tui/config.toml`. A legacy fallback at `<platform-config-dir>/zonetimeline/config` is also supported.

Config discovery is asymmetric by design:

- Reads check the new config first, then fall back to the legacy path.
- Writes always target the new config unless `--config PATH` is specified.
- `--config PATH` acts as both the load override and the save target.
- Changes to your places, home and sort order are saved as you make them. Your comments and layout in the file are kept.
- Places given on the command line are for that session. Press <kbd>s</kbd> to keep them.
- If the file has an error, the TUI opens with the defaults and never overwrites it.
- `--reset` restores the defaults and keeps the old file as `config.toml.bak`.

If no places are provided via CLI or config, a default set is used: `UTC`, `local`, `America/New_York`, `Europe/London`.

- `ztl PLACE...` and `--zones` show only the places you list.
- `--zone` adds to your saved places, or to that list if you give both.

The TUI opens on the timeline by default. Set `default_view = "map"` in the `[general]` section — or pass `--map` — to open on the world map instead. Pressing <kbd>s</kbd> saves whichever view you are in as the default.

### Example configuration

```toml
version = 2

[general]
step_minutes = 15
sort_mode = "utc_offset_asc"
default_view = "timeline"

[overlap]
default_window = "09:00-17:00"
default_days = "Mon-Fri"
shoulder_hours = 1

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

- **Places** need a `zone`: an IANA name, `local`, `UTC`, or an offset such as `UTC+5:30`. `name` is optional, and lets two places share a zone. `location` is an optional `[latitude, longitude]` for the map; adding a city fills it in. Unset `hours` and `days` follow the `[overlap]` defaults.
- **Hours** are `HH:MM-HH:MM` in local time and may cross midnight. An overnight shift belongs to the day it starts, so `22:00-06:00` on `Mon-Fri` runs into Saturday morning.
- **Days** are a range (`Mon-Fri`, `Sun-Thu`), a list (`Mon,Wed`), `daily` or `none`.
- Other `[general]` fields are `nhours`, `anchor_time` (`HH:MM` in UTC), `width` (plain-text output only) and `plain`. `sort_mode` is one of `utc_offset_asc`, `utc_offset_desc`, `label_asc`, `label_desc` or `manual`.

### Upgrading from 0.4

Configs from 0.4 and earlier are converted when read. The first change you make saves the new format and keeps the original as `config.toml.bak`. Earlier versions of `ztl` can't read the new format and will show their default zones; to go back, restore the backup.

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
vhs tapes/timeline.tape  # timeline view   -> assets/timeline.gif
vhs tapes/map.tape       # world map       -> assets/map.gif
vhs tapes/manage.tape    # zone management -> assets/manage.gif
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for more details.

## Motivation

This tool was born out of a practical need: managing a distributed team of engineers spread across distinct time zones around the globe. Finding good mutual time slots for meetings and synchronous work shouldn't require mental arithmetic or a web app – it should be a quick terminal command away.

No existing CLI tool quite fit the bill. The closest was the original [`zonetimeline`](https://github.com/jvrsantacruz/zonetimeline) by [@jvrsantacruz](https://github.com/jvrsantacruz), a Python utility for comparing time zones on the command line. It was a great starting point, but I wanted something more portable, more powerful, and crucially, with the option of a rich interactive TUI. I also prefer Rust for CLI/TUI tools these days.

`zonetimeline-tui` is intended as a spiritual successor to that project, offering a superset of the original's features and functions in a single, self-contained binary.

## Acknowledgments

This project was inspired by [zonetimeline](https://github.com/jvrsantacruz/zonetimeline) by [Javier Santacruz](https://github.com/jvrsantacruz). Thank you for the original idea and implementation.

City names, locations and populations come from [GeoNames](https://www.geonames.org/), licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The bundled list, `src/core/cities.txt`, is filtered and simplified from the original. Refresh it with `cargo xtask gen-cities`.

The map feature bundles two public-domain datasets:

- Coastlines from [Natural Earth](https://www.naturalearthdata.com/) (`ne_110m_coastline`).
- Per-zone coordinates from the [IANA time zone database](https://www.iana.org/time-zones) (`zone1970.tab`, `zone.tab` and `backward`).

## License

[MIT](LICENSE)
