# Credits

## Why It Exists

This tool was born out of a practical need: managing a distributed team of engineers spread across distinct time zones around the globe. Finding good mutual time slots for meetings and synchronous work shouldn't require mental arithmetic or a web app – it should be a quick terminal command away.

No existing CLI tool quite fit the bill. The closest was the original [`zonetimeline`](https://github.com/jvrsantacruz/zonetimeline) by [@jvrsantacruz](https://github.com/jvrsantacruz), a Python utility for comparing time zones on the command line. It was a great starting point, but I wanted something more portable, more powerful, and crucially, with the option of a rich interactive TUI. I also prefer Rust for CLI/TUI tools these days.

`zonetimeline-tui` is intended as a spiritual successor to that project, offering a superset of the original's features and functions in a single, self-contained binary.

Thank you to [Javier Santacruz](https://github.com/jvrsantacruz) for the original idea and implementation.

## Data

City names, locations and populations come from [GeoNames](https://www.geonames.org/), licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The bundled list, `src/core/cities.txt`, is filtered and simplified from the original. Refresh it with `cargo xtask gen-cities`.

Time zone borders come from [timezone-boundary-builder](https://github.com/evansiroky/timezone-boundary-builder), which contains information from [OpenStreetMap](https://www.openstreetmap.org/copyright). The bundled grid made from them, `src/tui/map/zone_grid.bin`, is available under the [Open Database License 1.0](https://opendatacommons.org/licenses/odbl/1-0/). Refresh it with `cargo xtask gen-zone-grid`.

The map also uses two public-domain datasets:

- Land from [Natural Earth](https://www.naturalearthdata.com/) (`ne_50m_land`).
- Per-zone coordinates from the [IANA time zone database](https://www.iana.org/time-zones) (`zone1970.tab`, `zone.tab` and `backward`).

Weather and online city search come from [Open-Meteo.com](https://open-meteo.com/), licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

## License

[MIT](https://github.com/findyourexit/zonetimeline-tui/blob/main/LICENSE) for the code. The bundled city list and time zone grid have their own licences, described above.
