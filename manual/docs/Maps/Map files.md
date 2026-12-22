---
components: [file]
status: done
summary: "maps/*.json: where every place is, as fractions of the picture"
area: "[[Maps]]"
path: maps/
format: json
plugin: "[[Map plugin]]"
written_by: both
covers:
  - crates/plugins/map/data/src/map.rs
  - crates/plugins/map/data/src/atlas.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Map files

## What it holds

- **The world map**: the one file in `maps/` with no `of` (or the file `.lorewright/build.toml`
  names, [[Build file]]).
- **A place's map**: `maps/<Note>.json` with `"of": "<Note>"`. It sits inside whichever map has
  that place on it ([[Nested maps]]).

Keys are note names. Renaming a note renames its key in every map file (while the Map
plugin is on; [[Stale map pin]] finds the ones left behind).

## Format

```json
{
  "of": Harrowmouth,
  "image": "../images/maps/Harrowmouth.jpg",
  "features": {
    "Old Gate":   { "kind": "point", "at": [0.41, 0.63] },
    "Silver Run": { "kind": "line",  "parts": [[[0.10, 0.20], [0.15, 0.25]]] },
    "Low Town":   { "kind": "area",  "parts": [[[0.2, 0.2], [0.4, 0.2], [0.3, 0.5]]] }
  }
}
```

- `image` is relative to the JSON file.
- `at` is `[x, y]`: x from the left edge, y from the top, both 0 to 1.
- `parts` is a list of pieces (a river's branches, a region's islands), each a list of corners.
- A line or area may have `label`: where its name sits, if not in the middle.

Feature order and key order are kept when Lorewright saves, so diffs stay small.
