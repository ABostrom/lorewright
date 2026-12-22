---
components: [guide]
status: done
summary: Create a note with a trait, fill its fields and watch the links go both ways
area: "[[Getting started]]"
audience: everyone
uses:
  - "[[New note dialog]]"
  - "[[Details]]"
  - "[[Two-way links]]"
next: "[[Design your own traits]]"
---
# Make your first typed note

## Before you start

The vault needs traits: kinds of note, such as `settlement` and `region`. The example world has them,
and so does a new world made with **New vault…** ([[Open a vault]]). The steps use the example world.

## Steps

1. Open a region: **Ctrl K**, then `Greyfen`.
2. Press **Ctrl N**. The [[New note dialog]] lists the traits that fit beside the open note first:
   pick **settlement**, give it a name, and leave **Fill in from** on the region.
3. The new note opens ready to type. In [[Details]], `province` already names the region. Pick a `size` from its list.
4. Go back to the region (**Alt Left**). Its `settlements` list now holds the new town: the link
   was written on both notes, in one change ([[Two-way links]]).
5. Change your mind? **Ctrl Alt Z** takes the whole thing back, both notes at once.

The same from the command line:

```
lorewright new settlement "Ashwick" --from "Greyfen"
lorewright set Ashwick size village
lorewright get Greyfen --fields settlements
```

## What next

[[Design your own traits]] to type your own kinds of note.
