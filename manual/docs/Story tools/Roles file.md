---
components: [file]
status: done
summary: ".lorewright/roles.toml: the words for each role, by culture and by what it's of"
area: "[[Story tools]]"
path: .lorewright/roles.toml
format: toml
plugin: "[[Roles]]"
written_by: you
covers:
  - crates/plugins/roles/**
verified_at: f77f4377083936e36476d387503a5118ab82b652
---
# Roles file

## What it holds

The wording of each role key ([[Roles and titles]]).

## Format

```toml
[head]
word = "Headman"
female = "Headwoman"

[head.Thraysian.settlement]       # a Thraysian settlement's head
word = "Kadkhuda"

[ruler."Velkhar Dominion"]        # a note's own name works as a key
word = "Dominar"

[cultures]                        # which notes count as a culture
Imperial = ["Firebrand Empire"]
```
