---
components: [file]
status: done
summary: ".lorewright/queries.toml: the vault's saved views"
area: "[[Finding things]]"
path: .lorewright/queries.toml
format: toml
written_by: both
see_also:
  - "[[Saved views]]"
covers:
  - crates/core/src/views.rs
verified_at: 2793690e997949c83185a6435d4d0e14761a9391
---
# Saved views file

## What it holds

Each saved view's name and query, and, when it was saved from the [[Content Browser]], the browser
state that made it. The browser's **Save view** writes it; `lorewright views save` too; you may edit
it by hand.

## Format

```toml
[[query]]
name = "Towns"
query = "settlement && size >= town"
```

## Example

This manual's own views: open the Content Browser's SAVED VIEWS, or run
`lorewright --root manual views list`.
