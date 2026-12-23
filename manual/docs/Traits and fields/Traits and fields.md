---
components: [area]
status: done
summary: Teaching Lorewright what your notes are
order: 3
pages:
  - "[[Add a trait to many notes]]"
  - "[[Common fields]]"
  - "[[Design your own traits]]"
  - "[[Field types]]"
  - "[[Fields]]"
  - "[[Templates]]"
  - "[[Traits]]"
  - "[[Transactions]]"
  - "[[Two-way links]]"
  - "[[Types folder]]"
  - "[[Views for a type]]"
---
# Traits and fields

## Overview

A **trait** is a kind of note: settlement, character, war, spell. A vault's traits are TOML files
in its `.types/` folder. Each brings **fields** (with types: a link to a region, a size from a list,
a date) and the **sections** its notes usually have. A note says which traits it has in
`components:`; it can have several. Traits are what turn a folder of Markdown into a database
you can query, check and generate from, without the notes ever stopping being Markdown.

## Start here

- Ideas: [[Traits]], [[Fields]], [[Field types]], [[Two-way links]], [[Common fields]],
  [[Templates]], [[Transactions]].
- The file: [[Types folder]].
- Jobs: [[Design your own traits]], [[Add a trait to many notes]],
  [[Views for a type]].
- No traits yet? The [[RPG world pack]] brings a full set for a tabletop world.
