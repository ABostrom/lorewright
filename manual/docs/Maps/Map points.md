---
components: [concept]
status: done
summary: What the map says about any point, for generators and for you
area: "[[Maps]]"
see_also:
  - "[[lorewright here]]"
  - "[[Generators]]"
covers:
  - crates/gen/src/**
verified_at: f77f4377083936e36476d387503a5118ab82b652
---
# Map points

## In short

`lorewright here 0.42,0.61` reads the map at a point: the region drawn round it (or the one most
nearby places belong to), rivers and lakes within reach, mountains near enough to see, towns close
by, the kinds of ground it sits in (forest, coast, estuary...) and whether it's on water.

## Details

A generator started at a point gets the same facts as `here.*` ([[Generators]]), so a village made
on a river knows the river and its region. In the app: click the map, then **Make it at the map
point** in the Generate panel.
