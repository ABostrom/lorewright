---
components: [concept]
status: done
summary: "Fields every note may have: status, tags, aliases..."
area: "[[Traits and fields]]"
see_also:
  - "[[Types folder]]"
covers:
  - crates/core/src/types.rs
verified_at: 2793690e997949c83185a6435d4d0e14761a9391
---
# Common fields

## In short

`.types/_common.toml` holds fields that belong to no trait but any note may have: `status`, `tags`,
`aliases`, `created`, `updated`. They get the same typed controls in [[Details]].

## Details

It has only a `[fields]` table, written like a trait's. Plugins can bring common fields too; the
vault's own win.

## Examples

```toml
# .types/_common.toml
[fields]
status = { type = "enum", values = ["stub", "draft", "canon"] }
tags = { type = "list<text>" }
aliases = { type = "list<text>" }
updated = { type = "date" }
```
