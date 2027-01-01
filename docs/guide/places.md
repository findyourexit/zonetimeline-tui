# Places

![Adding a place, focusing on it, editing its working hours and removing it](https://raw.githubusercontent.com/findyourexit/zonetimeline-tui/main/assets/manage.gif)

## Adding a Place

Press <kbd>a</kbd> and type a city, country, state or time zone. About 12,000 cities are built in, so search works offline. Accents don't matter (`sao paulo`), other names work (`napoli`, `bombay`, `nyc`), and extra words narrow it down (`portland maine`). Type `Mum=naples` to use a name of your own.

The list covers cities of 50,000 people or more, plus capitals. For anywhere smaller, press <kbd>Tab</kbd> to [search online](online.md) for what you have typed. Add a comma to say where it is: `hobart, oklahoma`.

On the command line and in the config, a place can also be a time zone (`Europe/London`) or an offset (`UTC+5:30`).

## Home

Hours run along the top in home time, and gaps are measured from it. Home is this computer's time zone until you press <kbd>*</kbd> on a place to choose another. Press it again to go back.

## Working Hours

Press <kbd>e</kbd> to edit the working hours and days of the selected place. <kbd>Tab</kbd> switches between start and end, and <kbd>1</kbd> to <kbd>7</kbd> turn days on and off.

Press <kbd>w</kbd> to switch the default hours to the next preset. Places with hours of their own keep them.

Breaks and presets are set in the [config](../reference/configuration.md#hours-and-days).

## Order

<kbd>o</kbd> changes how the list is sorted. In the manual order, <kbd>J</kbd> and <kbd>K</kbd> move the selected place down and up.

## Stock Exchanges

Press <kbd>M</kbd> to swap your places for ten major stock exchanges and their trading hours, and <kbd>M</kbd> again to go back. Tokyo, Hong Kong and Shanghai close for lunch, and the bars show it. `--exchanges` starts there, and also works with `--line`, `--json` and the other output modes.

These are regular hours only: **public holidays, half days and auctions are not included.**
