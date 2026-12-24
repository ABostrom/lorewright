---
components: [example]
status: done
area: "[[Writing and using plugins]]"
summary: A world as one file for the Concerto game engine
plugin_id: concerto
folder: plugins/concerto
brings:
  - exporter concerto
covers:
  - plugins/concerto/**
verified_at: f9d15008640bab5f19d950ab04d2827f07ecddcd
---
# concerto

## What it does

`lorewright export concerto` writes one `.lore` file, which the
[Concerto](https://github.com/GuilhermeGSousa/concerto) game engine imports as an asset the game can query.
Unlike `json`, it says by path which note each link means, and has the fields of each trait with their
values in order. `--opt name=saltreach` names the file; without it, `world.lore`.

With `--audience gm` the file keeps every secret, and so does a game that ships it.

An optional extra: it doesn't come with Lorewright, and is got from the [[Plugin catalogue]].

## Trying it

```
lorewright package get concerto
lorewright export concerto --out ../my-game/assets --opt name=saltreach
```
