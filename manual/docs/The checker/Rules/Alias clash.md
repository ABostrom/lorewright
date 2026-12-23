---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: alias-clash
level: warning
plugin: "[[Lore rules]]"
fixers:
  - drop-alias
covers:
  - crates/plugins/lore-rules/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Alias clash

## What it finds

An alias that is another note's name, or another note's alias too. [[Go to note]] and unlinked
mentions can't tell which note is meant.

## Fixing it

Drop or change one of the aliases. The fixer `drop-alias` takes it off the note it was found on.
