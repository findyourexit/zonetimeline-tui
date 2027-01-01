# The Main Screen

![Moving through the day updates the map, the table and the bars together](https://raw.githubusercontent.com/findyourexit/zonetimeline-tui/main/assets/timeline.gif)

A world map sits above a table of your places. Everything shows the same instant: the live clock, or whatever time you move to.

- **Table.** Each row has the local day and time, whether it is day (`☼`) or night (`☾`) there, the time zone, the gap to home, and a bar for the day. A day that differs from the one at home is highlighted.
- **Bars.** A bar is in its place's colour: bright in working hours, dimmer in shoulder time (±`--shoulder-hours`), and faint otherwise. Set `bar_color = "status"` in the [config](../reference/configuration.md) for green, amber and grey instead.
- **Hours** run along the top in **home** time and cover the whole day there. Home is this computer's time zone until you press <kbd>*</kbd> on a place to choose another.
- **Markers.** `▼` is now. `◆` is the time you have moved to, and the top line says how far away that is.
- **Overlap** shows how many places can be reached through the day: the taller the dots, the more there are. **Best** lists the best times to meet, with their length, how many places they suit and how well (*ideal*, *feasible* or *fallback*).
- **Details** at the bottom cover the selected place: when work starts or ends, sunrise and sunset, the next clock change, and any coming change in its gap to home.

## Moving Through Time

Move by 15 minutes, an hour or a day, or press <kbd>g</kbd> and type where to go:

| Type                     | For                      |
|--------------------------|--------------------------|
| `15:30`, `3pm`           | A time at home           |
| `15:30z`                 | A time in UTC            |
| `+2h`, `-1d`             | That far from here       |
| `2027-03-28 09:00`       | A date, and a time there |

<kbd>n</kbd> returns to now.

Press <kbd>]</kbd> to zoom in on the bars, down to a single hour, and <kbd>[</kbd> to zoom out. Zoomed in, the time you are looking at stays in the middle.

## Finding a Time to Meet

Press <kbd>b</kbd> to jump to the next good time to meet, or <kbd>B</kbd> for the one before. They look up to two weeks away, so they pass over weekends, and settle for a fallback only if no time suits everyone.

## Changing the View

Press <kbd>m</kbd> to switch between the map and table together, [the map](map.md) alone, and the table alone. <kbd>s</kbd> makes the view you are in the one `ztl` opens with.

### Focus

Press <kbd>Enter</kbd> to focus on the selected place: the others fade on the map and in the table, and land is coloured only where clocks show the same time as it. The focus follows as you select other places. Press <kbd>Enter</kbd> again or <kbd>Esc</kbd> to leave it.

### Clock Changes

Press <kbd>D</kbd> for the next clock change in every place, and what it does to the gap to home. Changes within 30 days stand out. A gap that moves means a regular meeting moves too, for one of you.

## The Mouse

- **Click** a row, a dot or a label to select that place, the bars to go to that time, or the clock at the top right to return to now.
- **Drag** the bars to move through time, or a zoomed map to move it.
- **Scroll** over the map or the bars to zoom, and anywhere else to change the selection.

While `ztl` uses the mouse, most terminals need <kbd>Shift</kbd> or <kbd>Option</kbd> held down to select text. Start it with `--no-mouse`, or set `mouse = false`, to leave the mouse to the terminal.

## Small Windows and Limited Colour

Columns drop out in order of importance as the window narrows. Below 76 columns or 13 rows the screen turns compact, with one line per place, and works down to 24 columns by 4 rows.

Colours adapt to your terminal: 24-bit, then 16 colours, then none. Without 24-bit colour, bars show working hours in green, amber and grey or in shades. Nothing relies on colour alone.
