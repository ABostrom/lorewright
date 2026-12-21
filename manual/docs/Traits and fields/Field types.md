---
components: [concept]
status: done
summary: text, link, list<link>, list<text>, enum, number, date
area: "[[Traits and fields]]"
see_also:
  - "[[Details]]"
  - "[[Queries]]"
covers:
  - crates/core/src/types.rs
  - crates/app/src/details.rs
verified_at: 69bbf1b9acb57c3b190bd16c5923dc5f363d9502
---
# Field types

## In short

| `type` | Holds | In [[Details]] | In the file |
|---|---|---|---|
| `text` | words | a box | `climate: temperate` |
| `link` | one note | a note picker | `province: "[[Vasir]]"` |
| `list<link>` | notes | chips, + to add | one `- "[[Name]]"` a line |
| `list<text>` (or `list`) | words | chips | one `- word` a line |
| `enum` | one of `values` | a dropdown | `size: town` |
| `number` (`int`, `float`) | a number | a number box | `population: 1200` |
| `date` | a date | a box | `founded: 2A 450` (see [[Dates]]) |

## Details

- An enum with `values` and a list type is a list of choices (`kind: [peak, volcano]`).
- A `text` field that holds a link is edited as a link anyway.
- In [[Queries]], links compare by target (`province == [[Vasir]]`), numbers as numbers and enums
  in their `values` order (`size >= town`).
- `lorewright types-rust` writes typed Rust accessors for every field ([[lorewright types-rust]]).
