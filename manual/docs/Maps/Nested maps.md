---
components: [concept]
status: done
summary: A city's map inside the world map, a district's inside the city's
area: "[[Maps]]"
see_also:
  - "[[Give a place its own map]]"
covers:
  - crates/plugins/map/data/src/atlas.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Nested maps

## In short

Any placed note can have a map of its own (`maps/<Note>.json`). That map sits under the map that
has the note on it: the world holds Harrowmouth, Harrowmouth's map holds its districts, a
district's map holds its buildings.

## Details

- `lorewright maps list` prints the tree.
- In the [[Map panel]], a place with its own map wears a ring; double-click it (or **Open its
  map**) to go in, and the breadcrumb takes you back out.
- Opening a note shows the most detailed map it is on; `lorewright build` crops each note's
  [[Place maps]] from that map too.
- `lorewright maps find "Old Gate"` says which maps a place is on.
- The website has the same rings and breadcrumb, at `#/map?m=<n>`.
