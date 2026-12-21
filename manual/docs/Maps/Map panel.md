---
components: [panel]
status: done
summary: The world map and maps of places, with every placed note on them, and an editor
area: "[[Maps]]"
plugin: "[[Map plugin]]"
opens_with: ☰, Panels, Map; or the Map workspace
dock: centre
on_web: "yes"
commands:
  - "[[lorewright maps]]"
  - "[[lorewright trace]]"
  - "[[lorewright here]]"
covers:
  - crates/plugins/map/src/**
verified_at: f77f4377083936e36476d387503a5118ab82b652
---
# Map panel

## What it shows

The map that holds the open note, with every placed note on it: points, lines and areas, each in
its trait's colour. A key at the side groups them (Settlements, Landmarks, Regions, Rivers and
seas, Mountains, Forests and deserts...) and **Show names** / **Hide names** labels them. A place
with a map of its own wears a ring; the breadcrumb at the top goes back up to the maps that hold
this one.

## Using it

- **Move round**: the wheel zooms about the pointer; drag or Shift + wheel pans; Fit shows it all.
- **Click a place** for a card: its name, traits and opening, **Read note** and, when it has one,
  **Open its map** (double-click does the same).
- **Opening a note elsewhere** moves the map to it. A note that isn't on any map (a person, an
  event) shows the first placed note its `location`, `inside` or `province` names.
- **Edit map** turns on editing:
  - drag a place to move it; open a river, range or region to drag its corners, click the dot in
    the middle of a side to add a corner, **Delete corner** to remove one;
  - **Add a branch** / **Add another piece** for a river's tributary or a region in two parts;
  - **Follow the map** draws a line between two clicks along the painted river or road
    ([[lorewright trace]]);
  - **Fill <place> from a click** outlines a painted region from one click ([[Region fill]]);
  - a note not yet on the map gets **Place <note> as a point / line / area**; **Take off the
    map** removes one;
  - **Give <place> a map…** starts a map of its own from a picture ([[Give a place its own map]]);
  - **Save** writes the map file and redraws the moved places' [[Place maps]]. **Undo** /
    **Redo** work while editing.

Places a generator makes inside a town that has a map are pinned on it when you lock them in.
