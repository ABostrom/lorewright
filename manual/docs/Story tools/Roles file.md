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
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Roles file

## What it holds

The wording of each role key ([[Roles and titles]]).

## Format

```toml
[head]
word = "Headman"
female = "Headwoman"

[head.Marshfolk.settlement]       # the head of a Marshfolk settlement
word = "Reeve"

[ruler."Salt Company"]            # a note's own name works as a key
word = "Factor"

[cultures]                        # which notes count as a culture
Marshfolk = ["The Greyfen League"]
```
