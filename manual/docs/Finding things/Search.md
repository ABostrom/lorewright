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
verified_at: 2793690e997949c83185a6435d4d0e14761a9391
---
# Search

## What it shows

Every line that holds what you typed, in note text and fields alike, grouped by note, with the
words in bold.

## Using it

Click a hit to open the note at that line. Case and apostrophes don't matter. For structured
questions ("towns in Vasir with no ruler") use [[Queries]] instead.
