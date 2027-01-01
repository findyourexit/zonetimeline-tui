# The Map

![The world map alone, with land coloured by place and night falling as time moves on](https://raw.githubusercontent.com/findyourexit/zonetimeline-tui/main/assets/map.gif)

- Land has the colour of one of your places when **clocks there show the same time**, following real time zone borders. Other land is grey, including Antarctica (which has no time of its own), or set `land_color = "closest"` to give it a dimmed colour from the place closest in time.
- The night side is darker, and moves as you move through time. Press <kbd>N</kbd> to change how dark it is, from off to 100%.
- Labels show the local time. Press <kbd>L</kbd> for the time zone and its offset instead.
- The place you select is always in the middle. The map turns to it, the short way round.
- To look elsewhere, drag the map, or press <kbd>Ctrl</kbd> or <kbd>Alt</kbd> with the arrow keys. It goes round and round. In a wide window the world carries on past once round to fill the sides, with each place marked once. Zoomed in, it moves up and down too, as far as Antarctica. It stays where you leave it until you select a place, or press <kbd>Enter</kbd> to focus on one.
- Press <kbd>+</kbd> to zoom in, up to 12×, and <kbd>-</kbd> to zoom out. <kbd>0</kbd> resets the map and bar zooms, with the selected place back in the middle.
- In tall windows, the map fills the height by showing more of the far north and south, including Antarctica (as in the [ambient view](ambient.md)), then zooms in, up to 3× (keeping at least a third of the world in view). Press <kbd>-</kbd> to zoom out to the whole world, and <kbd>+</kbd> or <kbd>0</kbd> to go back.
- The selected place is `◉`. Places with no real location, such as `UTC+5:30`, are a hollow `○` on the equator.

Press <kbd>m</kbd> until the map fills the window, or start with `ztl --map`.
