---
components: [file]
status: done
summary: ".lorewright/plugins.toml: which plugins and extensions this vault has on"
area: "[[Plugins and extensions]]"
path: .lorewright/plugins.toml
format: toml
written_by: both
covers:
  - crates/plugin/src/**
verified_at: 2793690e997949c83185a6435d4d0e14761a9391
---
# Plugins file

## What it holds

A switch per plugin id. A plugin the file doesn't mention keeps its default; an id no plugin has is
logged as a likely typo. The [[Plugins page]]'s switches write it for you, as does
`lorewright plugins --on a --off b`.

## Format

```toml
[plugins]
graph = false
rpg = true
vault-rules = false   # bring your own structural rules instead
```

## Example

This manual switches nothing off: every plugin is documented, so every plugin's rules and traits
are welcome.
