---
components: [panel]
status: done
summary: "Around, References and Chains: the notes round this one and how notes are linked"
area: "[[Finding things]]"
plugin: "[[Graph]]"
opens_with: ☰, Panels, Graph; or Show in graph in the content browser
dock: centre
on_web: read-only
commands:
  - "[[lorewright refs]]"
  - "[[lorewright around]]"
  - "[[lorewright chains]]"
covers:
  - crates/plugins/graph/src/**
verified_at: f77f4377083936e36476d387503a5118ab82b652
---
# Graph panel

## What it shows

Three tabs for the open note:

- **Around**: rings of notes by how many links away they are, arrows showing which way each link
  points. Hover a note to light up its links.
- **References**: who links here, grouped by field, then each mention in text with its sentence
  and heading; up to three steps back.
- **Chains**: pick a second note to see the ways the two are linked, shortest first, going round
  the hubs.

## Using it

The **Narrow** box takes a query or a saved view: only matching notes are listed (the walk still
passes through others). The [[Content Browser]]'s **Show in graph** fills it. Click a note to open
it. See [[Trace how two notes are linked]].
