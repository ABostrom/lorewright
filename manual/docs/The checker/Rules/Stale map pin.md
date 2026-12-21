---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: stale-map-pin
level: warning
plugin: "[[Map plugin]]"
fixers:
  - relink-pin
covers:
  - crates/plugins/map/src/rename.rs
verified_at: f8aaf07c0661b9f0b2d9de80780cddcb3698b6cd
---
# Stale map pin

## What it finds

A place on a map whose note has been renamed or deleted since, so the pin opens nothing. Renaming a
note in Lorewright moves its pins along; one is left behind when the rename was made with the
[[Map plugin]] off, or in another app. Lorewright knows it from:

- the journal, for renames and deletes made on this computer;
- an alias: the pin's name is one note's alias;
- a close spelling, as a "did you mean".

A place that never had a note isn't reported: `lorewright build --steps map-report` lists those.

## Fixing it

`relink-pin` puts the note's present name on the map: `lorewright fix <id>`, or **Relink its map
pin** in the command palette with the note open. `lorewright fix --all` does it for renames and
aliases, but leaves the "did you mean" ones for you to pick. Where the note is on the map under both
names, or was deleted, take the old place off in the map's edit mode.
