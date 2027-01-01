# Commands

```console
ztl [OPTIONS] [PLACE]... [COMMAND]
```

`ztl --help` lists every option with its short form.

## Ways to Run It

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

`--plain`, `--line`, `--tmux`, `--watch`, `--json` and `--once` are covered in [Scripts and Status Bars](../scripts.md).

## Choosing Places

- A place is a city (`Naples`, `"Portland, Maine"`), a timezone (`Europe/London`) or an offset (`UTC+5:30`). Put a name of your own in front with `=`.
- `ztl PLACE...` and `--zones A,B` show only the places you list.
- `--zone` adds to your saved places, or to that list if you give both.
- Places given this way are for that session. Press <kbd>s</kbd> to keep them.

## Time and Hours

- `--time` is in **UTC**, as `HH` or `HH:MM`, on the current UTC date. The TUI opens there, and <kbd>n</kbd> returns to now.
- `--nhours` shows that many hours centred on the time you are looking at. Without it, the TUI shows the whole day at home and `--plain` shows 24 hours.
- `--shoulder-hours` sets how many hours before and after work count as shoulder time, up to 24 (default: 1).
- `--width` sets the width of `--plain` in columns, and `--size 120x40` the size of `--once`.

## Files and the Network

- `--config PATH` reads that file, and saves to it.
- `--reset` restores the default places and settings, and keeps the old file as `config.toml.bak`.
- `ZTL_OFFLINE=1` stops `ztl` from [going online](../guide/online.md).
