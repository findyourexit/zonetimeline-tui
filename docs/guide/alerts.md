# Alerts

Press <kbd>A</kbd> for your alerts, then <kbd>n</kbd> to add one:

| Type             | Goes off                                  |
|------------------|-------------------------------------------|
| `9am Tokyo`      | Every day at 09:00 in Tokyo               |
| `open New York`  | When working hours start there            |
| `close NYSE`     | When that exchange closes, for lunch too  |
| `in 25m`, `2h`   | Once, as a timer                          |

Without a place, the selected one is meant. An alert shows a message in `ztl` until you press a key, rings the terminal's bell and shows a desktop notification. **Alerts only go off while `ztl` is open.** All but timers are saved.

!!! note "Desktop notifications"

    These are only confirmed to work on macOS so far. They should also work on Windows, and on Linux with `notify-send` installed.

Turn off the bell or the desktop notification in the [config](../reference/configuration.md#everything-else).
