---
components: [concept]
status: done
summary: A trait's named values, kept in the note's frontmatter
area: "[[Traits and fields]]"
see_also:
  - "[[Field types]]"
  - "[[Frontmatter]]"
covers:
  - crates/core/src/types.rs
verified_at: 2793690e997949c83185a6435d4d0e14761a9391
---
# Fields

## In short

A field is a frontmatter key a trait defines, with a type:
`province = { type = "link", to = ["region"] }`. The note holds the value:
`province: "[[Vasir]]"`.

## Details

A field's definition in `.types/<trait>.toml` takes:

| Key | Means |
|---|---|
| `type` | what it holds ([[Field types]]) |
| `to` | for links: the traits a target must have; the checker reports others ([[Wrong target]]) |
| `values` | for enums: the allowed values, in order (queries compare them in this order) |
| `note` | a hint shown beside the field |
| `gen` | how a generator picks it ([[Generators]]) |

A note may hold keys no trait defines; they are kept, shown and searchable. Commands refuse to
*add* an undefined field without `--force`, so a typo like `provence` doesn't quietly start a new
field.

## Examples

```toml
[fields]
province = { type = "link", to = ["region"] }
size = { type = "enum", values = ["hamlet", "village", "town", "city"] }
leadership = { type = "list<link>", to = ["character"], note = "who rules it" }
population = { type = "number" }
founded = { type = "date" }
```
