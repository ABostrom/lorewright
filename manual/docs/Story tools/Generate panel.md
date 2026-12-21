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
verified_at: 2793690e997949c83185a6435d4d0e14761a9391
---
# Generate panel

## What it shows

The vault's pipelines and generators that fit the open note, as **Generate <name>** buttons. After
a run: the draft as a tree of notes with their fields, **Conflicts** with their fixers, and **Gaps
in the lore**.

## Using it

1. Open the note it should belong to (a province for a village, a house for a person), or click a
   spot on the [[Map panel]] and use **Make it at the map point**.
2. **Generate <name>**. Read the draft.
3. **Reroll** a piece, or **Reroll everything**. **Name it** to give a name of your own (**Use this
   name**). Switch optional stages off.
4. **Lock it in** writes every note as one change; **Discard** drops the draft.
