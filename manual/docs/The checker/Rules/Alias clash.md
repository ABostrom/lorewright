---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: alias-clash
level: warning
plugin: "[[Lore rules]]"
fixers: []
covers: crates/plugins/lore-rules/**
verified_at: 69bbf1b9acb57c3b190bd16c5923dc5f363d9502
---
# Alias clash

## What it finds

An alias that is another note's name, or another note's alias too. [[Go to note]] and unlinked
mentions can't tell which note is meant.

## Fixing it

Drop or change one of the aliases.
