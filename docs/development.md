# Development

[CONTRIBUTING.md](https://github.com/findyourexit/zonetimeline-tui/blob/main/CONTRIBUTING.md) covers pull requests and the checks to run before one.

## Recording the Demos

The demo GIFs are recorded with [VHS](https://github.com/charmbracelet/vhs) from the tapes in [`tapes/`](https://github.com/findyourexit/zonetimeline-tui/tree/main/tapes). With `vhs`, `ttyd` and `ffmpeg` on your PATH, run from the repo root:

```bash
cargo build --release
vhs tapes/demo.tape      # hero            -> assets/demo.gif
vhs tapes/timeline.tape  # main screen     -> assets/timeline.gif
vhs tapes/map.tape       # world map       -> assets/map.gif
vhs tapes/manage.tape    # zone management -> assets/manage.gif
vhs tapes/themes.tape    # themes          -> assets/themes.gif
vhs tapes/ambient.tape   # ambient view    -> assets/ambient.gif
```

A release records them again, so this is only needed to see a change beforehand.

## Before a Release

When a version adds features, update [What's New](whats-new.md) first. `ztl` sends people there the first time they open it. Versions with only fixes, such as 0.13.1, say nothing.

## Refreshing the Map Data

```bash
cargo xtask gen-cities      # the built-in cities
cargo xtask gen-zone-grid   # time zone borders
```

See [Credits](credits.md) for where the data comes from.

## This Website

It is built with [Zensical](https://zensical.org/) from `docs/` and `zensical.toml`:

```bash
python3 -m venv target/docs-venv
target/docs-venv/bin/pip install --require-hashes -r .github/requirements-docs.txt
target/docs-venv/bin/zensical serve           # preview
target/docs-venv/bin/zensical build --strict  # what CI runs: fails on a broken link
```

Changes on `main` are published by the Documentation workflow.
