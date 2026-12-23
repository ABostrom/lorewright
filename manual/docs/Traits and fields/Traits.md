---
components: [concept]
status: done
summary: What kind of note this is; a note can be several kinds at once
area: "[[Traits and fields]]"
see_also:
  - "[[Types folder]]"
  - "[[Design your own traits]]"
aliases:
  - Components
  - Trait
covers:
  - crates/core/src/types.rs
  - crates/core/src/note.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Traits

## In short

`components: [settlement]` in a note's frontmatter says it is a settlement. The trait
`settlement` is defined in `.types/settlement.toml`: its fields, their types, the sections its
notes have, and which links go both ways.

## Details

- **Several at once.** A note that is two things gets both: `components: [region, feature]` for a
  province that is also a forest. Its fields are the union of both traits' fields. Don't make two
  notes with one name for one thing; give the one note both traits.
- **The first trait** decides where a new note is filed and what colour it wears in lists.
- **Changing traits**: **+ trait** in [[Details]], or `lorewright retype <note> --add landmark
  --drop feature`. Adding a trait brings its fields, empty.
- **Unknown traits** are reported by the checker ([[Unknown component]]); a note with no
  `components:` at all is reported too ([[No components]]), unless the vault switches that rule
  off.
- **Plugins bring traits** too: the knowledge plugin brings `claim` and `account`, and the
  [[RPG world pack]] brings a whole set. A vault's own `.types` file for the same trait always wins.
- **What uses them**: [[Details]] builds its form from them; [[Go to note]] and the
  [[Content Browser]] filter by them; [[Queries]] test them (`settlement && size >= town`); the
  checker checks link targets against them; generators make notes of them.

## Examples

```yaml
components: [region, feature]
kind: [forest]
part_of: "[[The Saltreach]]"
```
