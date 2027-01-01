# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.15.0] - 2027-01-01

### Added

- **The map goes round.** Drag it, or press <kbd>Ctrl</kbd> or <kbd>Alt</kbd> with the left and right arrows, at any zoom. It has no edge to stop at. Before, it only moved when zoomed in.

### Changed

- **The selected place is always in the middle of the map.** The map eases over to it, the short way round, however you select it. In tall windows this replaces keeping home in view.
- Opening the ambient view turns the map on from where it was, instead of jumping to Greenwich first.

### Fixed

- Titles of pop-up boxes, such as working hours, alerts and add place, are easy to read again. In 0.14.0 they had the faint colour of the border.

## [0.14.0] - 2027-01-01

### Added

- **A framed panel under the table.** The selected place's details (work, sun, distance from home, clock changes, weather and time zone) sit on the left, and the best times to meet sit on the right, with `◆` marking the one that holds the selected time.
- **Antarctica on the map.** Tall windows show more of the far north and south, including Antarctica (in the ambient view as well), and moving a zoomed map south reaches it in any window. Antarctica has no time of its own, so it stays grey.
- **A taller overlap chart.** When the window has room, overlap grows up to three rows high, showing places at work more strongly than those only reachable in shoulder time, along with the count (`4/6 reach`).

### Changed

- **The header bar.** It now shows `ztl`, what is switched on (stock exchanges, the place in focus, map zoom, bar zoom), the selected date and time at home and in UTC, and `● Now` (formerly `Live`) or `◆ +2h from now` when moved in time. Less important parts drop out first in narrow windows.
- **Markers on the table borders.** `▼` (now) and `◆` (the time moved to) sit on the top border so their lines no longer cover the hours. `▲` on the bottom border has the selected time next to it and labels it `now`, `ideal`, `feasible` or `fallback` when it is one; `◆` is green in an ideal time to meet and amber in a feasible or fallback one.
- **The map fills tall windows.** After showing more of the far north and south, it zooms in, up to 3× (keeping at least a third of the world in view), framing the selected place, home if it fits, and as many others as it can. Press <kbd>-</kbd> to zoom out to the whole world, and <kbd>+</kbd> or <kbd>0</kbd> to go back.
- **`midnight` no longer shows the terminal's own background.** The default theme now paints its own dark background, like the other themes, so the whole window has one look. This needs 24-bit colour; without it nothing changes.
- Renamed the `vs home` column to `From Home` in the table and in the clock changes list.
- Messages now appear on the bottom line over the keys.
- Compact windows (under 76 columns or 13 rows) keep their plain lines without frames; narrow windows now show the map above them when tall enough.
- When no time suits everyone, all equally good fallback times are now listed (not just the longest one), in `ztl` as well as `--json` and `--plain`.

## [0.13.0] - 2027-01-01

### Added

- **What's new, after an update.** The first time a version with new features opens, `ztl` says so, and <kbd>?</kbd> starts with a link to what has changed. It doesn't use the network to do this.
- [What's New](https://tomlarcher.com/zonetimeline-tui/whats-new/) covers everything since 0.4, and [Upgrading](https://tomlarcher.com/zonetimeline-tui/getting-started/#upgrading) explains why `brew upgrade` can skip `ztl` without saying so.

## [0.12.1] - 2027-01-01

### Changed

- **A documentation website.** The full guide is now at [tomlarcher.com/zonetimeline-tui](https://tomlarcher.com/zonetimeline-tui/), and the README covers the essentials.

## [0.12.0] - 2027-01-01

Getting ready for 1.0. The README now says what will stay the same from then on.

### Added

- **Shell completions.** `ztl completions zsh` prints them, and likewise for `bash`, `fish`, `elvish` and `powershell`. Homebrew installs them for you.
- **Homebrew on Linux.** `brew install findyourexit/tap/ztl` works there too.
- A warning about settings in the config that `ztl` doesn't know, such as a misspelled one. They used to be ignored without a word.

### Changed

- Shoulder time can be at most 24 hours. Very large values used to give wrong results.

### Fixed

- `ztl list` no longer crashes when what reads it stops early, as `head` does.
- The Homebrew steps in the README. Homebrew now refuses `brew install ztl` for a tap you haven't trusted, but accepts the full name.

## [0.11.0] - 2027-01-01

### Added

- **The weather.** <kbd>W</kbd> shows it in °C or °F for each place, in the table, the details and the ambient view.
- **Searching for a city online.** When the built-in list doesn't have it, press <kbd>Tab</kbd> in the add box.
- **`ZTL_OFFLINE=1`** blocks both. `ztl` is offline until you use one of them, and building with `--no-default-features` leaves them out.

### Fixed

- `cargo install zonetimeline-tui` gets new versions again. 0.10.0 was too large for crates.io because of the demo images.

## [0.10.0] - 2027-01-01

### Added

- **Stock exchanges.** <kbd>M</kbd> or `--exchanges` swaps your places for ten major exchanges and their trading hours, lunch breaks included. Public holidays are not.
- **Alerts.** <kbd>A</kbd> adds alerts for a time somewhere (`9am Tokyo`), for opening and closing (`open New York`, `close NYSE`) and timers (`in 25m`). They show a message, ring the bell and send a desktop notification while `ztl` is open.
- **The ambient view.** <kbd>V</kbd> or `--ambient` shows a big clock that goes through your places, over a map that turns to each of them. The map can also stay still or follow a time of day.
- **Breaks in working hours**, such as `hours = "09:00-12:00,13:00-17:00"` in the config.

## [0.9.0] - 2027-01-01

### Added

- **Themes.** <kbd>T</kbd> switches between `midnight`, `light`, `colorblind`, `nord`, `gruvbox`, `dracula` and `catppuccin`, and saves your choice. `--theme NAME` uses one for a single session. They need 24-bit colour.
- **One line for status bars.** `--line` prints `NYC 08:30  LON 13:30  TYO 21:30`, `--tmux` adds tmux colours, and `--watch` keeps the line up to date.
- **JSON.** `--json` prints every place and the best times to meet, for scripts.
- `--once` prints the main screen and exits, at the size of the terminal or `--size 120x40`.

### Fixed

- `ztl --plain` no longer fails when what reads it stops early, as `head` does.

## [0.8.0] - 2027-01-01

### Added

- **The mouse.** Click a place in the table or on the map to select it, and the bars to go to that time. Drag the bars to move through time, and scroll to zoom. Use `--no-mouse` or `mouse = false` to leave the mouse to the terminal, for selecting text.
- **Jump to the best times.** <kbd>b</kbd> and <kbd>B</kbd> go to the next and previous good time to meet, across days and weekends.
- **Clock changes.** <kbd>D</kbd> lists the next clock change in every place and what it does to the gap to home.
- **Zoom.** <kbd>+</kbd> and <kbd>-</kbd> zoom the map, up to 12×, and <kbd>Ctrl</kbd> or <kbd>Alt</kbd> with the arrow keys moves it. <kbd>[</kbd> and <kbd>]</kbd> zoom the bars, down to an hour. <kbd>0</kbd> resets both.
- **Working-hours presets.** <kbd>w</kbd> switches the default working hours between four presets, or your own with `hours_presets`.

### Fixed

- The warning about a coming change in the gap to home could miss a change that followed one both places made together.

## [0.7.0] - 2027-01-01

### Added

- **A new main screen.** The map and the table now show together, and <kbd>m</kbd> switches between both, the map alone and the table alone. Each place has its own colour on the map, in the table and on its bar.
- **Real time zone borders.** Land on the map is coloured where clocks show the same time as one of your places.
- Each row shows day or night, the time zone's short name, its offset and its gap to home. A line below describes the selected place: when work starts or ends, sunrise and sunset, and the next clock change.
- A warning when the gap between a place and home is about to change because of a clock change.
- **Small windows.** The screen turns compact instead of asking for 80×24, and works down to 24×4.
- `bar_color = "status"` keeps the green, amber and grey bars. `land_color = "closest"` colours all land by the place closest in time.
- **Focus.** <kbd>Enter</kbd> fades every place but the selected one, and colours only the land that shares its time.
- <kbd>t</kbd> switches to a 12-hour clock.
- <kbd>L</kbd> switches map labels between the local time and the time zone, <kbd>N</kbd> sets how dark the night side is, and <kbd>O</kbd> hides the overlap row.
- The help turns into pages when the window is too short for it.

### Changed

- `default_view` is now `both`, `map` or `table`. `timeline`, from earlier versions, means `both`.
- The map no longer repeats sideways in wide windows.
- The screen redraws only when something changes, so an idle `ztl` uses much less processor time.

## [0.6.0] - 2027-01-01

### Added

- **City search.** <kbd>a</kbd> now finds about 12,000 cities by name, other names (`napoli`, `nyc`), state or country, with or without accents, and works offline. Each city is drawn at its own spot on the map.
- Name places on the command line: `ztl Naples "Mum=Europe/London"`. `--zones` and `--zone` accept cities too, and a near miss suggests what you may have meant.
- Name a place as you add it by typing `Mum=naples`.

## [0.5.0] - 2027-01-01

### Added

- **Home.** The timeline now covers the whole day at home, in home time. Home is this computer's time zone until you press <kbd>*</kbd> on a place to choose another.
- **Travel to any date.** <kbd>Shift</kbd> + <kbd>Left</kbd> / <kbd>Right</kbd> moves an hour, <kbd>PgUp</kbd> / <kbd>PgDn</kbd> a day, and <kbd>g</kbd> goes to a time or date you type, such as `3pm`, `+2h` or `2027-03-28 09:00`.
- **Working days.** Places work Monday to Friday unless you say otherwise. Change the days per place with <kbd>e</kbd>, or for everyone with `default_days`.
- Places can have their own `name` in the config, so two can share a time zone.
- `step_minutes` sets how far <kbd>Left</kbd> and <kbd>Right</kbd> move.
- `--reset` restores the defaults and keeps a backup.

### Changed

- <kbd>Left</kbd> and <kbd>Right</kbd> now move 15 minutes instead of 30 ([#14](https://github.com/findyourexit/zonetimeline-tui/issues/14)). Set `step_minutes = 30` for the old behaviour.
- Changes to your places, home and sort order are saved as you make them, instead of being lost unless you pressed <kbd>s</kbd>. Comments in the config file are kept.
- `--zones` now shows only the zones you list. It used to add places you had saved from the TUI. Zones given on the command line are no longer saved unless you press <kbd>s</kbd>.
- The config file has a new format. Existing files are converted, and the original is kept as `config.toml.bak`. Earlier versions of `ztl` can't read the new format.
- A config file with an error no longer stops the TUI: it opens with the defaults and leaves the file alone. `--plain` still reports the error and exits.
- Places are shown by city (`New York`) instead of by zone name. `--plain` output is unchanged.
- UTC is now an ordinary place that you can move or remove.

### Fixed

- Times were an hour out in places that changed their clock rules in 2026, including Vancouver, Edmonton, Winnipeg, Havana and Casablanca. Time zone data is now from release 2026f.
- `GMT0` was listed as a timezone but could not be used.

## [0.4.2] - 2027-01-01

### Changed

- The cursor now opens on the current time and follows it until you move it. <kbd>n</kbd> returns to the exact current minute and resumes following.
- Zone names too long for their column now drop the region first, so `America/Argentina/Buenos_Aires` shows as `Buenos_Aires` rather than losing the city.

### Fixed

- A crash when a zone name containing accented or other non-ASCII characters was typed into the add box or passed to `--zone` / `--zones`.
- A cursor you had moved jumped forward an hour each time the clock passed the hour.
- Many zones, including `Europe/Amsterdam`, `Europe/Stockholm` and `US/Pacific`, were drawn on the equator of the world map instead of at their real location.
- Status and error messages never appeared in the world map view.
- The zone picker found nothing for names typed with spaces, such as `new york`.
- <kbd>J</kbd> / <kbd>K</kbd> did nothing, without explanation, outside Manual sort. They now say why.
- The help overlay omitted <kbd>m</kbd> and cut off the zone-move description.

## [0.4.1] - 2026-09-24

### Changed

- Refreshed the project header artwork, configuration reference, contributor guidance, and reporting policies.
- Updated Rust dependencies and the GitHub Actions used by CI and releases.

### Fixed

- Release automation now regenerates the world-map demo alongside the other README GIFs.

## [0.4.0] - 2026-07-29

### Added

- A full-screen **world map** view: press `m` to toggle between the timeline and the map, or launch straight into it with `ztl --map`. Every configured zone is plotted on a Unicode-braille Web-Mercator projection that reflows with the terminal, coloured by the same core / shoulder / off availability as the timeline and driven by the shared cursor instant. A shaded day/night hemisphere with a solar terminator tracks the cursor so you can see at a glance who is awake, the focused zone is highlighted (`◉`) with its local time on a status line, and UTC / fixed-offset zones sit on the equator at their offset longitude with a distinct hollow marker. Coastlines are bundled from Natural Earth and per-zone coordinates from the IANA time zone database, so the build stays offline and dependency-free.
- The map keeps a correct aspect ratio at any terminal size, tiling the world horizontally to fill surplus width (the projection wraps like a cylinder) and letterboxing surplus height.
- A `default_view` option in the config's `[general]` section (alongside the `--map` flag) to choose whether the TUI opens on the timeline or the map; saving in the TUI (`s`) persists whichever view you are in.

## [0.3.0] - 2026-07-13

### Changed

- Refreshed all dependencies to their latest stable releases and raised the minimum supported Rust version to 1.88 to match.
- Merged the timeline's UTC reference row into the hour-axis row: the axis is itself the UTC scale, so the `UTC` label now sits in that row's gutter rather than on a separate, empty reference bar — reclaiming a row for zone ribbons.
- Polished the ribbon rendering: adjacent availability sections (core / shoulder / off) now blend into each other with a smooth multi-cell colour gradient in truecolour instead of a hard edge — each column is filled by the time-weighted mix of the states it spans, and monochrome ramps the same transition across its `░▒▓█` shades. The **Overlap** strip is now a braille reach-histogram whose dot height encodes how many zones are reachable.
- Redesigned the timeline as a width-scaling **heat-ribbon grid**: each zone is a continuous availability ribbon (core / shoulder / off) with an **Overlap** strip that plots mutual availability and a summary line naming the best meeting window inline, plus an **At cursor** inspector showing exact local times per zone.
- The timeline now scales to fill the terminal width — each column covers a slice of the visible range (well under 30 minutes at typical widths) — and adapts to terminal colour support (truecolour → 16-colour → monochrome).
- Added a one-line **legend** in the header (availability colours + now / cursor markers) so the view is self-documenting, and moved the anchor clock into the header title.
- Simplified off-hours to a single neutral tone (dropping the before/after split), removed the per-zone ○ / ● noon-midnight glyphs that cluttered each ribbon, and unified the availability vocabulary across the ribbon, inspector, and overlap strip.
- Grouped the controls bar (navigate / zones / general) and renamed the weakest meeting tier from *LeastBad* to *fallback*.

### Fixed

- The cursor caret no longer overwrites an axis hour label (previously rendered as e.g. `◆2`), and the cursor rule now overlays the ribbon instead of erasing its colour.
- Hour-aligned the live "now" timeline so work-window boundaries, axis labels and the cursor's 30-minute steps land on whole hours instead of being skewed by the current minute-of-hour; the exact "now" instant is still pinpointed by the ▼ marker. Explicit `--time` anchors remain precise to the minute.
- The ▼ "now" marker and the *jump-to-now* cursor now land on the true current instant (they were previously offset by the anchor's minute-of-hour).
- Axis hour labels now track true UTC hours even when the visible range starts mid-hour, so they no longer drift away from the ribbon's boundaries.
- Fixed a one-minute classification hole at each work-window's end: the exact closing hour (e.g. 17:00) was counted as neither core nor shoulder, which both punched a single-character "gap" between the core and shoulder bands on the ribbon (at whole hours, intermittently) and clipped overlap windows by a minute (e.g. a 60-minute window reported as `15:01–16:00 · 59m`). Shoulders are now half-open `[end, end + shoulder)`, flush against core.
- Monochrome / `NO_COLOR` rendering now covers the whole UI. The header legend, the best-windows and cursor-inspector panels, the controls bar and the help overlay previously still emitted ANSI colour; every colour decision now flows through the palette, so a monochrome terminal renders colour-free throughout.

### Added

- `n` keybinding to jump the cursor to the current time (the cursor moves in 30-minute steps). With a fixed `--time` anchor there is no live "now", so it surfaces a brief status message instead of silently doing nothing.
- VHS tapes in [`tapes/`](tapes) for recording the README demo GIFs, and a refreshed hero `assets/demo.gif` plus new `assets/timeline.gif` and `assets/manage.gif` capturing the current gradient ribbons, overlap histogram and interactive zone management.

### Removed

- Micro Mode and the fixed Compact layout — superseded by the single responsive layout that scales to fill the pane and scrolls vertically. Below 80×24 a resize prompt is shown.

## [0.2.0] - 2026-04-07

### Added

- Micro Mode! A new display mode, intended for super size-constrained terminal clients (inc. those running on mobile handsets)

### Fixed

- Broken Renovate GitHub Actions workflow

## [0.1.0] - 2026-04-05

### Added

- Interactive TUI mode with side-by-side timezone comparison
- Plain text output mode (`--plain`) for scripting and piping
- `list` subcommand to print supported IANA timezone names
- Work window highlighting with configurable shoulder hours
- Overlap detection showing ideal, feasible, and least-bad meeting windows
- Zone picker with substring filtering for adding timezones
- Reorderable zone list with manual and automatic sort modes
- Editable per-zone work windows via dual-pane time slot selector
- Persistent TOML configuration with legacy config fallback
- Homebrew tap installation support
- Cross-platform release binaries (macOS, Linux, Windows)
