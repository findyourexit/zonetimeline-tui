# What's New

`ztl` has grown a lot since 0.4. If that is the version you know, this is what you gain by [upgrading](getting-started.md#upgrading).

![A world map above a table of places, each with its local time and working hours](https://raw.githubusercontent.com/findyourexit/zonetimeline-tui/main/assets/demo.gif)

## Highlights

| New                                                                | What it does                                                          | Since |
|--------------------------------------------------------------------|-----------------------------------------------------------------------|-------|
| [Map and table together](guide/main-screen.md)                     | Each place has its own colour on the map, in the table and on its bar | 0.7   |
| [Best times to meet](guide/main-screen.md#finding-a-time-to-meet)  | <kbd>b</kbd> jumps to the next one, across days and weekends          | 0.8   |
| [City search](guide/places.md)                                     | About 12,000 cities, found offline by name, state or country          | 0.6   |
| [Alerts](guide/alerts.md)                                          | For a time somewhere, the start or end of work, and timers            | 0.10  |
| [Stock exchanges](guide/places.md#stock-exchanges)                 | Trading hours for ten major exchanges                                 | 0.10  |
| [The ambient view](guide/ambient.md)                               | A big clock for a spare screen                                        | 0.10  |
| [The weather](guide/online.md)                                     | In each place, once you turn it on                                    | 0.11  |
| [Themes](guide/themes.md)                                          | Seven, including light and colour-blind friendly ones                 | 0.9   |
| [Output for scripts](scripts.md)                                   | JSON, one line, or your tmux status bar                               | 0.9   |
| [A taller map with Antarctica](guide/map.md)                       | Fills tall windows, shows the far north and south, and zooms up to 3× | 0.14  |
| [Polished main screen](guide/main-screen.md)                       | New header, taller overlap, and one panel for details and best times  | 0.14  |
| [A map that turns](guide/map.md)                                   | Eases to the place you select, and goes round when you move it        | 0.15  |

From 0.13, `ztl` tells you when it has been updated: the first time it opens, press <kbd>?</kbd> for a link to this page.

You can also use the mouse, zoom the map and the bars, travel to any date, and give each place its own working days.

## What Works Differently

- **Your config is converted.** The first change you make saves it in a new format and keeps the original as `config.toml.bak`. Version 0.4 can't read the new format. See [Upgrading from 0.4](reference/configuration.md#upgrading-from-04).
- **Changes are saved as you make them.** You no longer need <kbd>s</kbd> to keep your places, home and sort order.
- **Hours are in home time**, not UTC. Home is this computer's time zone until you press <kbd>*</kbd> on a place.
- **<kbd>Left</kbd> and <kbd>Right</kbd> move 15 minutes**, not 30. Set `step_minutes = 30` for the old behaviour.
- **`--zones` shows only the zones you list**, without adding your saved ones.
- **`midnight` paints its own background.** The default theme no longer shows the terminal's own background (with 24-bit colour).
- **`vs home` is now `From Home`, and `Live` is now `Now`.**

The [changelog](https://github.com/findyourexit/zonetimeline-tui/blob/main/CHANGELOG.md) has every change in every version.
