---
components: [guide]
status: done
summary: Draft a village with its people, change what you don't like, lock it in
area: "[[Story tools]]"
audience: game-master
uses:
  - "[[Generators]]"
  - "[[Generate panel]]"
  - "[[lorewright gen]]"
---
# Generate a village

## Before you start

The vault needs generator files: a few short text files that say what a village is made of here. The
example world has a set, so try it there first. For a world of your own, copy them from the example
world's `.lorewright` folder and change the names and lists ([[Generator files]] explains them).
`lorewright gen list` shows what a vault has; `lorewright gen check` reports problems in them.

## Steps

1. Open the region it belongs in (Greyfen, in the example world), or click the spot on the map.
2. In the [[Generate panel]] (**Views**, **Generate**), **Generate village** (or **Make it at the map point**).
3. Reroll what doesn't fit; name the village yourself if a name comes to mind.
4. Read **Gaps in the lore**: things the generator couldn't pick because the vault doesn't say
   yet. Settle those in the lore rather than letting them be guessed.
5. **Lock it in.** The village and its villagers are written, linked both ways, as one change. Started
   from a click on the map, the village is placed there too.

The same from the command line, where nothing is written until `--lock`:

```
lorewright gen village --from Greyfen --seed 7 --save draft.json
lorewright gen --request draft.json --lock
```
