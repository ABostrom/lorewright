---
components: [panel]
status: done
summary: Family tree, kin list, tensions, a house by generation, and a title's succession
area: "[[Story tools]]"
plugin: "[[Lineage]]"
opens_with: ☰, Panels, Family
dock: centre
on_web: read-only
commands:
  - "[[lorewright family]]"
  - "[[lorewright kin]]"
  - "[[lorewright relation]]"
  - "[[lorewright tensions]]"
covers:
  - crates/plugins/lineage/src/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Family panel

## What it shows

Tabs for the open note:

- **Tree**: parents above, children below, partners beside (with a partner's parents), in-laws and
  step-kin named.
- **Kin**: everyone related, with what they are to this person, plus friends and rivals.
- **Tensions**: partners, kin and friends on rival sides ([[Ties]]).
- **House**: a house's members by generation.
- **Succession**: a title's holders in order, with what each was to the one before.

## Using it

- Click anyone to open them.
- On the Kin tab, **Add a parent / child / spouse / friend** writes both notes in one undoable
  change.
- **Copy as Mermaid** gives the tree as a chart many Markdown apps draw, and Lorewright with [[Diagrams]] on (the same as `lorewright family`).
- Ties written inside a `[!truth]` callout are marked "(secret)".
