---
components: [file]
status: done
summary: ".lorewright/plugins.toml: which plugins and extensions this vault has on"
area: "[[Plugins and extensions]]"
path: .lorewright/plugins.toml
format: toml
written_by: both
covers: crates/plugin/src/**
verified_at: 69bbf1b9acb57c3b190bd16c5923dc5f363d9502
---
# Plugins file

## What it holds

A switch per plugin id. A plugin the file doesn't mention keeps its default; an id no plugin has is
logged as a likely typo. Settings, Plugins writes it for you.

## Format

```toml
[plugins]
graph = false
rpg = true
```

## Example

This manual switches nothing off: every plugin is documented, so every plugin's rules and traits
are welcome.
