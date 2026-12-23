gpui: Monochrome SVGs that are wider than tall keep their bottom edge. A partial
last row of pixels was cut off, and an icon thinner than one pixel, such as a
100 by 1 line in a 16 pixel box, was not drawn at all.
