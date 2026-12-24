---
components: [concept]
status: done
summary: A child names its parent; the parent's list is kept in step
area: "[[Traits and fields]]"
see_also:
  - "[[One-way link]]"
  - "[[Transactions]]"
aliases:
  - Relations
covers:
  - crates/core/src/ops.rs
  - crates/core/src/types.rs
verified_at: 41063f88b6a3cfb474625111c105da96c676bedf
---
# Two-way links

## In short

When a settlement says `province: "[[Greyfen]]"`, Greyfen's `settlements:` list should hold the
settlement. A trait declares that pairing in `[relations]`, and from then on every change keeps
both sides in step.

## Details

```toml
# .types/settlement.toml
[relations]
province = { inverse = "region.settlements" }
continent = { inverse = "continent.cities" }
```

A field that links to notes of several kinds names the other side of each:

```toml
# .types/ruling.toml
[fields]
affects = { type = "list<link>", to = ["settlement", "region"] }
[relations]
affects = { inverse = ["settlement.rulings", "region.rulings"] }
```

- **Setting** the child's field adds it to the new parent's list and takes it out of the old one's,
  in the same change: in [[Details]], with `lorewright set`, from a generator, anywhere.
- **Renaming** either side rewrites both.
- **The checker** reports any pair that only goes one way ([[One-way link]]), and `lorewright fix`
  can mend it either way: list the child on the parent (`list-it`), give the child its parent
  (`link-back`) or drop the stray list item (`unlist`).
- Kin works both ways too (`spouse` with `spouse`, `parents` with `children`), through the lineage
  plugin's build step rather than relations ([[Lineage]]).

## Examples

This manual's own: a guide's `area` is listed in its area's `pages`, and a command's `plugin` in
that plugin's `commands`. See [[Types folder]].
