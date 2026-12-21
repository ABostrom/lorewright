---
components: [file]
status: done
summary: ".lorewright/rules.toml: how loud each checker rule is in this vault"
area: "[[The checker]]"
path: .lorewright/rules.toml
format: toml
written_by: you
covers:
  - crates/core/src/check.rs
verified_at: f77f4377083936e36476d387503a5118ab82b652
---
# Rules file

## What it holds

Each rule's level, by the id `lorewright rules` shows: `error`, `warning` or `off`. A rule the file
doesn't name keeps its default. A file that doesn't read leaves every rule at its default and says
so.

## Format

```toml
[rules]
broken-link-body = "off"
alias-clash = "error"
```

## Example

This manual's own: none needed. Every page is typed, so `no-components` stays an error.
