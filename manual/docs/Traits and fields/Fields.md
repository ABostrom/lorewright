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
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Fields

## In short

A field is a frontmatter key a trait defines, with a type:
`province = { type = "link", to = ["region"] }`. The note holds the value:
`province: "[[Greyfen]]"`.

## Details

A field's definition in `.types/<trait>.toml` takes:

| Key | Means |
|---|---|
| `type` | what it holds ([[Field types]]) |
| `to` | for links: the traits a target must have; the checker reports others ([[Wrong target]]) |
| `values` | for enums: the allowed values, in order (queries compare them in this order) |
| `values_from` | for enums: a plugin's setting that holds the values, as `<plugin>.<setting>`; `values` are for when that plugin is off |
| `note` | a hint shown beside the field |
| `inherit` | `true`: a note made from another copies this field from it, when both have it (a tavern made from a town is in the town's province) |
| `place` | `true`: the field says where the note is (`location`, `inside`); see [[Types folder]] |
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
