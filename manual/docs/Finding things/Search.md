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
  - crates/core/src/rank.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Search

## What it shows

Every line that holds all the words you typed, in note text and fields alike, with the words in
bold. The note that matches best comes first: the one with that name, then those that say most
about it.

When there are only a few such lines, notes that come near follow, marked "near match". For those the
words can be anywhere in the note, word endings don't matter ("betrayed" finds "betrays") and
small typos are forgiven, so you can describe a note you only half remember.

## Using it

Click a hit to open the note at that line. Case and apostrophes don't matter. Put a phrase in
quotes to find it exactly as written. For structured
questions ("towns in Greyfen with no ruler") use [[Queries]] instead.
