# The Main Screen

![Moving through the day updates the map, the table and the bars together](https://raw.githubusercontent.com/findyourexit/zonetimeline-tui/main/assets/timeline.gif)

A world map sits above a table of your places. Everything shows the same instant: now, or whatever time you move to.

- **Header.** The top bar shows `ztl`, what is switched on (stock exchanges, the place in focus, map zoom, bar zoom), the selected date and time at home and in UTC, and `● Now`, or `◆ +2h from now` after moving in time.
- **Table.** Each row has the local day and time, whether it is day (`☼`) or night (`☾`) there, the time zone, the gap `From Home`, and a bar for the day. A day that differs from the one at home is highlighted.
- **Bars.** A bar is in its place's colour: bright in working hours, dimmer in shoulder time (±`--shoulder-hours`), and faint otherwise. Set `bar_color = "status"` in the [config](../reference/configuration.md) for green, amber and grey instead.
- **Hours** run along the top in **home** time and cover the whole day there. Home is this computer's time zone until you press <kbd>*</kbd> on a place to choose another.
- **Markers.** `▼` (now) and `◆` (the time you have moved to) sit on the table's top border, so their lines no longer cover the hours. `▲` on the bottom border has the selected time next to it and says `now`, `ideal`, `feasible` or `fallback` when it is one. `◆` is green in an ideal time to meet and amber in a feasible or fallback one.
- **Overlap** shows how many places can be reached through the day: the taller the dots, the more there are. When the window has room it grows up to three rows high, showing places at work more strongly than those only reachable in shoulder time, alongside the count (such as `4/6 reach`).
- **Details and best times.** A framed panel under the table shows the selected place on the left (work, sun, distance from home, clock changes, weather and time zone) and the best times to meet on the right, with their length, how many places they suit and how well (*ideal*, *feasible* or *fallback*). `◆` marks the one that holds the selected time. Messages appear on the bottom line over the keys.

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

Press <kbd>D</kbd> for the next clock change in every place, and what it does to the `From Home` gap. Changes within 30 days stand out. A gap that moves means a regular meeting moves too, for one of you.

## The Mouse

- **Click** a row, a dot or a label to select that place, the bars to go to that time, or `● Now` / the offset at the top right to return to now.
- **Drag** the bars to move through time, or a zoomed map to move it.
- **Scroll** over the map or the bars to zoom, and anywhere else to change the selection.

While `ztl` uses the mouse, most terminals need <kbd>Shift</kbd> or <kbd>Option</kbd> held down to select text. Start it with `--no-mouse`, or set `mouse = false`, to leave the mouse to the terminal.

## Small Windows and Limited Colour

Less important parts of the header and table drop out as the window narrows. Below 76 columns or 13 rows the screen turns compact, with plain lines and no frames, and works down to 24 columns by 4 rows. Narrow windows still show the map above the list when they are tall enough; below 13 rows only the map view has one.

Colours adapt to your terminal: 24-bit, then 16 colours, then none. Without 24-bit colour, bars show working hours in green, amber and grey or in shades. Nothing relies on colour alone.
