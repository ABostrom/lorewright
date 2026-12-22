---
components: [file]
status: done
summary: ".lorewright/rules.toml: how loud each checker rule is in this vault"
area: "[[The checker]]"
path: .lorewright/rules.toml
format: toml
written_by: you, or setting up a vault
covers:
  - crates/core/src/check.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Rules file

## What it holds

Each rule's level, by the id `lorewright rules` shows: `error`, `warning` or `off`. A rule the file
doesn't name keeps its default. A file that doesn't read leaves every rule at its default.
`lorewright rules` and `lorewright check` say so, and name any key that sets nothing: one outside
`[rules]`, or an id no rule has.

## Format

```toml
[rules]
broken-link-body = "off"
alias-clash = "error"
```

Setting up a vault from the app, or `lorewright init` on a folder that has notes, writes this file with
`no-components = "off"`, so notes without a trait aren't problems. Take that line out once every note
should have one.

## Example

This manual's own: none needed. Every page is typed, so `no-components` stays an error.
