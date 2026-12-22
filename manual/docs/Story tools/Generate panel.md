---
components: [panel]
status: done
summary: Draft from the open note or a map point, reroll, name, then lock it in
area: "[[Story tools]]"
plugin: "[[Generate plugin]]"
opens_with: ☰, Panels, Generate
dock: right
on_web: "no"
commands:
  - "[[lorewright gen]]"
  - "[[lorewright here]]"
covers:
  - crates/plugins/generate/src/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Generate panel

## What it shows

The vault's pipelines and generators that fit the open note, a button each, then those that need
another note open. After a run: a card for each note it would make, with its fields, **Conflicts** with their fixers, and **Gaps
in the lore**.

## Using it

1. Open the note it should belong to (a province for a village, a house for a person), or click a
   spot on the [[Map panel]] and use **Make it at the map point**.
2. Press a generator. Read the draft.
3. **Reroll** a piece, or **Reroll everything**. **Name it** to give a name of your own (**Use this
   name**). Switch optional stages off.
4. **Lock it in** writes every note as one change, and places on the map what belongs there;
   **Discard** drops the draft.

In the 2.0 panel a draft is kept while the panel is shut, and is made again when the vault changes, so
that what you see is what would be written.
