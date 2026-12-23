---
components: [panel]
status: done
summary: Make a note of the right kind, in the right folder, filled in from where you are
area: "[[Writing notes]]"
opens_with: Ctrl N
dock: window
on_web: no
commands:
  - "[[lorewright new]]"
covers:
  - crates/app/src/new_note.rs
  - crates/app/src/switcher.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# New note dialog

## What it shows

A name box, the traits to choose from, and **Copy fields from**.

## Using it

1. **Ctrl N**. Traits that fit beside the open note come first: from a region, settlements and
   features; from a house, characters.
2. Type the name. Names with characters files can't hold are refused as you type ([[Note names]]).
3. Leave **Copy fields from** on the open note to start the new one in context: a character made from a
   house gets `house` and `affiliation`; a settlement from a region gets `province` and the region's
   `continent`; a landmark from a city gets `inside`. The note is filed where that kind of note
   already lives beside its source.
4. The note opens ready to type, with its trait's sections waiting.

**Quick new note** in the [[Command palette]] is the older, faster way: type `settlement: Ashwick`.
[[Go to note]] does the same when nothing matches what you typed.
