---
components: [file]
status: done
summary: ".lorewright/browse.toml: the content browser's columns, chips, order and wording per trait"
area: "[[Finding things]]"
path: .lorewright/browse.toml
format: toml
written_by: you
see_also:
  - "[[Content Browser]]"
covers:
  - crates/core/src/browse.rs
verified_at: f77f4377083936e36476d387503a5118ab82b652
---
# Browse settings

## What it holds

How the [[Content Browser]] shows each trait. Without it, columns and chips are chosen from the
trait's fields and their values.

## Format

```toml
[trait.character]
columns = ["role", "affiliation", "location", "living_status", "age"]
chips = ["affiliation", "location", "living_status"]
order = "importance"          # default sort, most first for enums and numbers
before = ["living_status"]    # fields read as words before the noun: "deceased characters"

[trait.character.phrases]     # how a field reads after the noun
affiliation = "of {}"
location = "in {}"
age = "aged {}"
```

With that, narrowing to deceased characters of House Orien in Lion's Rest reads "deceased characters
of House Orien in Lion's Rest".

## Example

This manual's own, for commands and panels, is in `manual/.lorewright/browse.toml`.
