---
components: [guide]
status: done
summary: Who refers to a note, what's near it, and the chains between two notes
area: "[[Finding things]]"
audience: everyone
uses:
  - "[[Graph panel]]"
  - "[[lorewright refs]]"
  - "[[lorewright around]]"
  - "[[lorewright chains]]"
  - "[[lorewright ties]]"
  - "[[lorewright path]]"
---
# Trace how two notes are linked

## Before you start

Links in fields and links in text both count. A field link reads `-province->` (made by this
note's `province` field) or `<-settlements-` (made to it); a text link reads `-text->`, and the
sentence it sits in is quoted.

## Steps

1. **Who refers to it**: the Graph's **References** tab, or `lorewright refs <note>`. Grouped by
   field, then each mention in text with its sentence and the heading above it. `--depth 2` goes
   one step further back: who refers to those.
2. **What's near it**: **Around**, or `lorewright around <note> --depth 2`. Every note within n
   links, by distance and trait, with the field of each first step. `--fields province,inside`
   walks only those fields (`text` for text links).
3. **How two notes are linked**: **Chains**, or `lorewright chains <a> <b>`. Every shortest chain
   first, then longer ones through other notes, each step named.
4. **Narrow what's listed** with a query or a saved view: the Graph's Narrow box, or `--where` /
   `--view`. The walk still goes through anything; only what's *listed* is narrowed.

Notes that a big share of the vault links to (the world, a continent) would join everything to
everything, so walks go round them; `--through-hubs` lets them through.

For kin and sides there are dedicated commands: `ties`, `kin`, `relation`, `path`, `sides`,
`tensions` ([[Ties]]).
