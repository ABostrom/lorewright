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
   name**).
4. Click a field to choose its value from everything it could be, or type your own. It is then
   **pinned**: rerolls leave it alone until you unpin it. The dice beside a field rerolls only that
   field.
5. **Use existing note** puts somebody or somewhere you already have in that place, and the rest is made
   round them. The note only gains links; where it says something else, a conflict offers to change it.
6. **Create notes** writes every note as one change, and puts places on the map (never people or factions);
   **Discard** drops the draft.

**Advanced** changes what the run makes, a row for each of its stages. Untick a stage to leave it out, and
click its row for the rest:

- **Count**: how many to make. The new ones come beside those already there.
- **Existing notes**: notes of yours to use in place of new ones.
- **Shared surnames**: whether somebody new may have the surname of people they aren't related to.
- **Add field**: limit what a field may be, such as an age from 20 to 40, or two trades out of thirty. A
  field that is sometimes empty can be **Never** or **Always** filled.
- For a stage of feuds or friendships, **Between** says who it is between.

What already fits stays as it is. **Save preset** keeps all of it by name for another run, and **Reset
all** goes back to what the generator says.

Open a village and run the generator that would make one, and it adds what the village is missing. The same goes
for a person and the generator of a household. **Already there** lists who and what it found, and
**Changes to existing notes** lists every change to a note you have. If a new note would take somebody's
place, as a second husband would, the run can't be written until you allow it.

A field that came out empty is shown as **Empty**, so that you can choose for it too.

## Moving somebody

A person you use in a new place stays where they live, and a conflict says so. **Move** takes them there, and a
card shows what that means:

- **Household**: the partner, young children and lone parent who live with them, ticked. Untick any who stay.
- **Other family**: grown children, and those who live elsewhere. Tick any who come too.
- **Left behind**: a workplace or a post that names them. **Leave empty**, **Keep** it theirs, or give it to
  somebody who stays.

**Stay in** puts everything back. Nothing moves until you choose **Create notes**, and one undo takes it all back.

## Loose threads

What the notes round the open one leave unsettled, such as somebody with another person in their way. The vault
says what counts, in its [[Generator files|threads files]]. Where a run can start from one, a button starts it with
those people in it.

## Lists

**Lists** shows the vault's lists on their own: read one, **Roll** on it, or copy an entry. Nothing is
drafted.

A draft is kept while the panel is shut, and is made again when the vault changes, so
that what you see is what would be written.
