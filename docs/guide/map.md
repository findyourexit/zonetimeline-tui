# The Map

![The world map alone, with land coloured by place and night falling as time moves on](https://raw.githubusercontent.com/findyourexit/zonetimeline-tui/main/assets/map.gif)

- Land has the colour of one of your places when **clocks there show the same time**, following real time zone borders. Other land is grey, including Antarctica (which has no time of its own), or set `land_color = "closest"` to give it a dimmed colour from the place closest in time.
- The night side is darker, and moves as you move through time. Press <kbd>N</kbd> to change how dark it is, from off to 100%.
- Labels show the local time. Press <kbd>L</kbd> for the time zone and its offset instead.
- Press <kbd>+</kbd> to zoom in, up to 12×, and <kbd>-</kbd> to zoom out. The map follows the place you select; <kbd>Ctrl</kbd> or <kbd>Alt</kbd> with the arrow keys moves it freely, including south to Antarctica in any window. <kbd>0</kbd> resets the map and bar zooms.
- In tall windows, the map fills the height by showing more of the far north and south, including Antarctica (as in the [ambient view](ambient.md)), then zooms in, up to 3× (keeping at least a third of the world in view), framing the selected place, home if it fits, and as many others as it can. Press <kbd>-</kbd> to zoom out to the whole world, and <kbd>+</kbd> or <kbd>0</kbd> to go back.
- The selected place is `◉`. Places with no real location, such as `UTC+5:30`, are a hollow `○` on the equator.

Press <kbd>m</kbd> until the map fills the window, or start with `ztl --map`.
