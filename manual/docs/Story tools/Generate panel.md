---
components: [panel]
status: done
summary: Draft from the open note or a map point, reroll or choose, then lock it in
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
   spot on the [[Map panel]] and use **Use the map point**. If a note is placed there, **Start from**
   it as well, or leave that off to read only the land.
2. Press a generator. Read the draft.
3. **Reroll** a piece, or **Reroll everything**. **Set name** to give a name of your own (**Use this
   name**). Switch optional stages off.
4. Click a field to choose its value from everything it could be, or type your own. It is then
   **pinned**: rerolls leave it alone until you unpin it. The dice beside a field rerolls only that
   field.
5. **Create notes** writes every note as one change, and puts places on the map (never people or factions);
   **Discard** drops the draft.

A field that came out empty is shown as **Empty**, so that you can choose for it too.

**Lists** shows the vault's lists on their own: read one, **Roll** on it, or copy an entry. Nothing is
drafted.

A draft is kept while the panel is shut, and is made again when the vault changes, so
that what you see is what would be written.
