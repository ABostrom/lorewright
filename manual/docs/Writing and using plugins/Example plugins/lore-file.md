---
components: [example]
status: done
area: "[[Writing and using plugins]]"
summary: A world as one file, for games and other programs
plugin_id: lore-file
folder: plugins/lore-file
brings:
  - exporter lore
covers:
  - plugins/lore-file/**
verified_at: f9d15008640bab5f19d950ab04d2827f07ecddcd
---
# lore-file

## What it does

`lorewright export lore` writes one `.lore` file, for a game or any other program that wants the whole world.
Unlike `json`, it says by path which note each link means, and has the fields of each trait with their
values in order. `--opt name=saltreach` names the file; without it, `world.lore`.

With `--audience gm` the file keeps every secret, and so does a game that ships it.

An optional extra: it doesn't come with Lorewright, and is got from the [[Plugin catalogue]].

## Trying it

```
lorewright package get lore-file
lorewright export lore --out ../my-game/assets --opt name=saltreach
```
