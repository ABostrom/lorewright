---
components: [concept]
status: done
summary: Outline a painted region from one click
area: "[[Maps]]"
see_also:
  - "[[lorewright maps]]"
covers:
  - crates/plugins/map/src/fill.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Region fill

## In short

Click inside a painted region and Lorewright traces its outline: it stops at the sea, at borders,
at rivers and at other colours, and gives the outline as an area's corners.

## Details

- In the [[Map panel]]'s edit mode: **Fill <place> from a click**. **Stop at smaller changes of
  colour** tightens it when a region bleeds into its neighbour.
- On the command line: `lorewright maps fill 0.19,0.69 [--map <place>] [--spread 30] [--save
  "<Region>"]`. `--spread` is how different a colour may be and still count as the same region;
  `--save` writes the outline as that note's area.
- The sea is read as the colour round the picture's edge, plus anything clearly blue.
