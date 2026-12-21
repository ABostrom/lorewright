---
components: [concept]
status: done
summary: Parents, children and partners, read both ways, and every relation worked out from them
area: "[[Story tools]]"
see_also:
  - "[[Family panel]]"
  - "[[Ties]]"
covers:
  - crates/plugins/ties/src/**
  - crates/plugins/lineage/src/**
verified_at: 2793690e997949c83185a6435d4d0e14761a9391
---
# Kin

## In short

Kin comes from `parents` (or `father` / `mother`), `children` and `spouse` / `partners`, read both
ways: a child that names its parents is enough. From those, Lorewright works out siblings,
cousins "once removed", in-laws and step-kin, in words ("husband's nephew").

## Details

- `friends` and `rivals` are ties too, shown beside kin.
- `lorewright build` (the lineage plugin's `kin-pairs` step) writes the missing side of one-way kin
  links; a single-value field like `spouse` is only filled when empty, so a clash is left for you.
- A secret parent goes in a `[!truth]` callout ([[Claims and truth]]).
- Siblings with no parents on record can't be linked as siblings yet.

## Examples

```
lorewright kin "Kheros Medani" --up 2 --down 1
lorewright relation "Kheros Medani" "Trelib Medani"
lorewright family "House Medani" --steps 3     # a mermaid chart to paste into a note
```
