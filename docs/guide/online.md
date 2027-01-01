# Weather and Going Online

`ztl` is offline until you ask for something that needs the network. Two things do: the weather, and searching for a city that isn't built in.

## The Weather

Press <kbd>W</kbd> for the weather in each place: in °C, then °F, then off again. It is off until you do, and your choice is saved. It shows in the table where there is room, in the details of the selected place, and beside the big clock.

The weather is always that of now, even while you look at another time.

## Searching for a City

About 12,000 cities are built in. For anywhere smaller, press <kbd>a</kbd>, type its name and press <kbd>Tab</kbd> to search online. Add a comma to say where it is: `hobart, oklahoma`.

## What Is Sent

Both use [Open-Meteo](https://open-meteo.com/):

- The weather sends the position of each place, to a tenth of a degree (about 10 km), at most every 15 minutes while `ztl` is open.
- A search sends what you typed, without a name of your own in front.
- Open-Meteo also sees your IP address. Its [terms](https://open-meteo.com/en/terms) allow free use for **non-commercial purposes only**.

## Staying Offline

Set `ZTL_OFFLINE=1` to block both. `--line`, `--json` and the other output modes never go online.

`ztl` makes requests with `curl`, which comes with macOS and Windows 10 or newer. To leave these features out of the program altogether, build it with `cargo install --locked --no-default-features zonetimeline-tui`.

## Credit

Weather data and search by [Open-Meteo.com](https://open-meteo.com/) under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), with place names from [GeoNames](https://www.geonames.org/).
