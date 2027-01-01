<p align="center">
  <img src="https://raw.githubusercontent.com/findyourexit/zonetimeline-tui/main/assets/ztl-header.png" alt="Zone Timeline TUI" />
</p>

# Zone Timeline (TUI)

[![CI](https://github.com/findyourexit/zonetimeline-tui/actions/workflows/ci.yml/badge.svg)](https://github.com/findyourexit/zonetimeline-tui/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/findyourexit/zonetimeline-tui)](https://github.com/findyourexit/zonetimeline-tui/releases)
[![crates.io](https://img.shields.io/crates/v/zonetimeline-tui)](https://crates.io/crates/zonetimeline-tui)
[![License](https://img.shields.io/github/license/findyourexit/zonetimeline-tui)](LICENSE)
[![Mentioned in Awesome Ratatui](https://awesome.re/mentioned-badge.svg)](https://github.com/ratatui/awesome-ratatui)

<a href="https://terminaltrove.com/zonetimeline-tui/"><img src="https://raw.githubusercontent.com/findyourexit/zonetimeline-tui/main/docs/assets/terminal-trove-tool-of-the-week.svg" alt="Terminal Trove Tool of The Week" width="240" /></a>

**A world clock for the terminal that finds the best times to meet.**

See what time it is for everyone, on a map and in a table, and where your working hours overlap.

<p align="center">
  <img src="https://raw.githubusercontent.com/findyourexit/zonetimeline-tui/main/assets/demo.gif" alt="A world map above a table of places, each with its local time and working hours" width="800" />
</p>

**Used `ztl` before 2027?** See [what's new](https://tomlarcher.com/zonetimeline-tui/whats-new/) and [how to upgrade](https://tomlarcher.com/zonetimeline-tui/getting-started/#upgrading): `brew upgrade` may skip it without saying so.

## Features

- **[Best times to meet](https://tomlarcher.com/zonetimeline-tui/guide/main-screen/#finding-a-time-to-meet)**, ranked, and a key to jump to the next one.
- **[A world map](https://tomlarcher.com/zonetimeline-tui/guide/map/)** with night and day, coloured by who shares the same time.
- **[12,000 cities](https://tomlarcher.com/zonetimeline-tui/guide/places/)** built in, with working hours and breaks for each place.
- **[Alerts](https://tomlarcher.com/zonetimeline-tui/guide/alerts/)** for a time somewhere, the start or end of work, and timers.
- **[Stock exchanges](https://tomlarcher.com/zonetimeline-tui/guide/places/#stock-exchanges)**, **[clock changes](https://tomlarcher.com/zonetimeline-tui/guide/main-screen/#clock-changes)** and the **[weather](https://tomlarcher.com/zonetimeline-tui/guide/online/)**.
- **[An ambient view](https://tomlarcher.com/zonetimeline-tui/guide/ambient/)**: a big clock for a spare screen.
- **[Output for scripts](https://tomlarcher.com/zonetimeline-tui/scripts/)**: JSON, one line, or your tmux status bar.
- **[Seven themes](https://tomlarcher.com/zonetimeline-tui/guide/themes/)**, including light and colour-blind friendly ones.

It is a single program, and works offline until you ask for the weather or an online search.

## Install

```bash
# Homebrew, on macOS and Linux
brew install findyourexit/tap/ztl

# Cargo, with Rust 1.88 or newer
cargo install --locked zonetimeline-tui
```

Or download a binary for macOS, Linux or Windows from [Releases](https://github.com/findyourexit/zonetimeline-tui/releases).

## Use

```bash
# Open it
ztl

# Look at a few places without touching your saved list
ztl Tokyo "San Francisco" "Mum=Naples"

# Print the time in each place
ztl --line
```

| Key                                | Action                              |
|------------------------------------|-------------------------------------|
| <kbd>a</kbd> / <kbd>x</kbd>        | Add / remove a place                |
| <kbd>e</kbd>                       | Edit its working hours              |
| <kbd>Left</kbd> / <kbd>Right</kbd> | Move through time                   |
| <kbd>g</kbd> / <kbd>n</kbd>        | Go to a time or date / back to now  |
| <kbd>b</kbd>                       | Jump to the next good time to meet  |
| <kbd>m</kbd>                       | Map and table, map alone, or table  |
| <kbd>?</kbd>                       | [Every other key](https://tomlarcher.com/zonetimeline-tui/reference/keys/) |

What you change is saved as you go.

## Documentation

**[tomlarcher.com/zonetimeline-tui](https://tomlarcher.com/zonetimeline-tui/)** has the full guide. Good places to start:

- [Getting Started](https://tomlarcher.com/zonetimeline-tui/getting-started/)
- [Configuration](https://tomlarcher.com/zonetimeline-tui/reference/configuration/)
- [Scripts and Status Bars](https://tomlarcher.com/zonetimeline-tui/scripts/), with the JSON format
- [What Stays the Same](https://tomlarcher.com/zonetimeline-tui/reference/stability/) between versions

To work on `ztl` itself, see [CONTRIBUTING.md](CONTRIBUTING.md).

## Credits

Inspired by [zonetimeline](https://github.com/jvrsantacruz/zonetimeline) by [Javier Santacruz](https://github.com/jvrsantacruz), and [built](https://tomlarcher.com/zonetimeline-tui/credits/) for a team spread across the globe.

- Cities: [GeoNames](https://www.geonames.org/), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), filtered and simplified.
- Time zone borders: [timezone-boundary-builder](https://github.com/evansiroky/timezone-boundary-builder), with data from [OpenStreetMap](https://www.openstreetmap.org/copyright), [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/).
- Land: [Natural Earth](https://www.naturalearthdata.com/). Zone coordinates: [IANA](https://www.iana.org/time-zones).
- Weather and online search: [Open-Meteo.com](https://open-meteo.com/), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), **for non-commercial use only**.

## License

[MIT](LICENSE) for the code. The bundled city list and time zone borders keep their own licences, as above.
