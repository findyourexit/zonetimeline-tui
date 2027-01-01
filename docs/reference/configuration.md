# Configuration

Nearly everything can be set from inside `ztl`, which saves it here as you go. Edit the file for the rest: breaks, presets and a few display settings.

## Example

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

## Where It Lives

| Platform | File                                                         |
|----------|--------------------------------------------------------------|
| macOS    | `~/Library/Application Support/zonetimeline-tui/config.toml` |
| Linux    | `~/.config/zonetimeline-tui/config.toml`                     |
| Windows  | `%APPDATA%\zonetimeline-tui\config\config.toml`              |

Linux uses `$XDG_CONFIG_HOME` in place of `~/.config` when it is set.

`--config PATH` uses another file, for both reading and saving. On macOS and Linux, if there is no file above, `ztl` reads one at `zonetimeline/config` in the same folder, but never writes to it.

The last version you have run is kept apart from your settings, in a file called `last-version`, so that `ztl` can tell you once about an update. It is in the same folder on macOS, `~/.local/state/zonetimeline-tui/` on Linux and `%LOCALAPPDATA%\zonetimeline-tui\data\` on Windows.

## Places

Each `[[places]]` needs a `zone`: an IANA name, `local`, `UTC`, or an offset such as `UTC+5:30`. The rest is optional:

| Setting         | Meaning                                                                    |
|-----------------|----------------------------------------------------------------------------|
| `name`          | A name of your own. Two places with different names can share a zone.       |
| `location`      | `[latitude, longitude]` for the map. Adding a city fills it in.            |
| `hours`, `days` | Working hours and days, instead of the `[overlap]` defaults.               |
| `color`         | A number from 1 to 10. Chosen for you when unset.                          |

With no places here or on the command line, `ztl` shows `UTC`, `local`, `America/New_York` and `Europe/London`.

## Hours and Days

- **Hours** are `HH:MM-HH:MM` in local time and may cross midnight. An overnight shift belongs to the day it starts, so `22:00-06:00` on `Mon-Fri` runs into Saturday morning. For breaks, list each part: `09:00-12:00,13:00-17:00`. Editing with <kbd>e</kbd> changes the start and end and keeps the breaks.
- **Days** are a range (`Mon-Fri`, `Sun-Thu`), a list (`Mon,Wed`), `daily` or `none`.
- **Presets**: <kbd>w</kbd> switches `default_window` to the next of `hours_presets`. Places with their own `hours` keep them.
- **Shoulder time** is `shoulder_hours` before and after work, up to 24.

## Everything Else

These go in `[general]` unless marked otherwise.

| Setting                 | Values                                                                        |
|-------------------------|-------------------------------------------------------------------------------|
| `default_view`          | `both`, `map` or `table`                                                      |
| `sort_mode`             | `utc_offset_asc`, `utc_offset_desc`, `label_asc`, `label_desc` or `manual`    |
| `theme`                 | One of the [themes](../guide/themes.md)                                       |
| `bar_color`             | `city`, or `status` for green, amber and grey                                 |
| `land_color`            | `neutral`, or `closest` to colour all land by the place closest in time       |
| `clock`                 | `24h` or `12h`. `--plain` always uses 24 hours.                               |
| `map_labels`            | `time` or `zone`                                                              |
| `night_shade`           | How dark night is on the map, from 0 to 100                                   |
| `overlap_row`, `mouse`  | `true` or `false`                                                             |
| `ambient_map`           | `drift`, `still` or `follow`                                                  |
| `ambient_follow`        | The time that `follow` keeps in the middle                                    |
| `weather`               | `off`, `c` or `f`                                                             |
| `step_minutes`          | How far <kbd>Left</kbd> and <kbd>Right</kbd> move                             |
| `nhours`                | Hours to show, as for `--nhours`                                              |
| `anchor_time`           | A time to start at, `HH:MM` in UTC                                            |
| `plain`, `width`        | Always print a text timeline, and its width                                   |
| `list` in `[alerts]`    | Alerts, written as you would [type them](../guide/alerts.md)                  |
| `bell`, `desktop` in `[alerts]` | `false` turns off that way of telling you                             |
| `zone` in `[home]`      | Home, when it isn't this computer's time zone                                 |

## How It Is Saved

- Changes you make in `ztl` are saved as you make them. Your comments and layout in the file are kept.
- Pressing <kbd>s</kbd> saves the view you are in, and places given on the command line.
- If the file has an error, the TUI opens with the defaults and never overwrites it.
- Settings that `ztl` doesn't know are ignored and kept, with a warning in case one is misspelled.
- `--reset` restores the defaults and keeps the old file as `config.toml.bak`.

## Upgrading from 0.4

Configs from 0.4 and earlier are converted when read. The first change you make saves the new format and keeps the original as `config.toml.bak`. Earlier versions of `ztl` can't read the new format and will show their default zones; to go back, restore the backup.
