---
components: [guide]
status: done
summary: From a painted picture to every town, river and region placed
area: "[[Maps]]"
audience: writer
uses:
  - "[[Map panel]]"
  - "[[Map files]]"
  - "[[Region fill]]"
  - "[[lorewright maps]]"
  - "[[lorewright build]]"
next: "[[Give a place its own map]]"
---
# Put your world on a map

## Before you start

A picture of the world, in `images/maps/` (JPEG or PNG). Notes for the places you want on it:
anything not yet written can be placed later.

## Steps

1. **Start the map file**: `maps/world.json` with the picture and no features:

   ```json
   { "image": "../images/maps/world.jpg", "features": {} }
   ```

2. **Open the [[Map panel]]** (☰, Panels, Map), open a town's note, and press **Edit map**.
3. **Place it**: **Place <town> as a point**, then click where it is. Rivers and ranges are lines
   (click each corner; **Follow the map** traces a painted river between two clicks); regions,
   forests and seas are areas (**Fill <region> from a click**).
4. **Save.** The file is written and each moved place's [[Place maps]] redrawn.
5. **From the command line**, for many at once:

   ```
   lorewright maps place world "Ashwick" --near 0.42,0.61   # a free spot on dry land near there
   lorewright maps fill 0.19,0.69 --save "Greyfen"
   lorewright build                                         # every place map, the World Map note
   ```

6. **Check it**: `lorewright build --steps map-report` lists places on the map with no note, and
   notes whose `province` disagrees with the region the map puts them in.

## What next

[[Give a place its own map]].
