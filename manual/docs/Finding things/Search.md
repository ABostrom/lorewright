---
components: [panel]
status: done
summary: Find words inside every note, fields included
area: "[[Finding things]]"
opens_with: Ctrl Shift F
dock: window
on_web: "no"
covers:
  - crates/app/src/search.rs
  - crates/core/src/search.rs
verified_at: f77f4377083936e36476d387503a5118ab82b652
---
# Search

## What it shows

Every line that holds what you typed, in note text and fields alike, grouped by note, with the
words in bold.

## Using it

Click a hit to open the note at that line. Case and apostrophes don't matter. For structured
questions ("towns in Vasir with no ruler") use [[Queries]] instead.
