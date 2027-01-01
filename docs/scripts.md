# Scripts and Status Bars

These print and exit, and none of them needs a terminal. Colour is used only on a terminal.

## One Line

```console
$ ztl --line "New York" London Tokyo
NYC 08:30  LON 13:30  TYO 21:30
```

Names are shortened to a usual code, initials or their first letters. Names of up to four characters stay as they are, so `"Mum=Naples"` shows as `Mum`. The day appears where it is not the same day as at home. In colour, places outside their working hours are faint.

`--watch` keeps the line up to date until you press <kbd>Ctrl</kbd> + <kbd>C</kbd>. When piped, it prints a new line each minute.

### tmux

Add this to `~/.tmux.conf`:

```tmux
set -g status-style bg=default
set -g status-right-length 120
set -g status-right '#(ztl --tmux)'
```

## JSON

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

### Fields

- `places` are in the order the table shows them. `status` is `core`, `shoulder` or `off`. `working_hours` has commas between parts if there are breaks.
- `best_times` has the best first, within `range`: the whole day at home, or what `--nhours` sets. `quality` is `ideal`, `feasible` or `fallback`. `places` is how many it suits, out of `of`.
- `zone`, `abbreviation`, `location` and `next_clock_change` are `null` where there is none to give, as for `UTC+5:30`.
- New fields may appear. `format` changes if anything else does.

## The Whole Screen

`ztl --once` prints the main screen as it is now. It fills the terminal, or 120 columns by 40 rows when piped. `--size 100x30` sets a size of your own, and `--map` prints the map alone.

## A Text Timeline

```console
ztl --plain --zones Europe/London,America/New_York --time 07:30 --nhours 12
```

`--plain` prints a timeline for each place. `--width` sets how many columns it takes. Its layout may change between versions, so use `--json` for anything that reads the output.
