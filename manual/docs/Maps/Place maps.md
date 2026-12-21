---
components: [concept]
status: done
summary: The crop of the map at the top of every placed note, written by lorewright build
area: "[[Maps]]"
see_also:
  - "[[lorewright build]]"
covers:
  - crates/build/src/render.rs
  - crates/build/src/lib.rs
verified_at: f77f4377083936e36476d387503a5118ab82b652
---
# Place maps

## In short

`lorewright build` (or the map's **Save**) draws, for every placed note, a crop of the most
detailed map it's on with the place marked, saves it as `images/maps/places/<Note> map.jpg`, and
puts it at the top of the note between `%% map: start %%` and `%% map: end %%`.

## Details

- Never edit the block or the pictures by hand: the next build rewrites them.
- `lorewright build --steps place-maps --note "Lion's Rest"` redraws one.
- The same step writes `docs/World Map.md`, a note with a pin for every placed note, for
  Obsidian's Leaflet plugin (`world-map`), and a report of places on the map with no note and notes
  whose `province` the map disagrees with (`map-report`).
