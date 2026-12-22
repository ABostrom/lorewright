---
components: [guide]
status: done
summary: Journal entries for every note, linked, and safe to re-import
area: "[[Sharing and publishing]]"
audience: game-master
uses:
  - "[[Exports]]"
  - "[[lorewright export]]"
  - "[[Saved views]]"
---
# Send your world to Foundry VTT

## Steps

1. Choose what goes: a query, or a [[Saved views|saved view]] (`--view "<its name>"`).
2. Export it:

   ```
   lorewright export foundry --out ../foundry-pack --where 'region || settlement || faction'
   ```

   `--audience public` (the default) keeps secrets out; `--audience gm` keeps everything but
   comments.
3. Copy the `foundry` folder into Foundry's `Data` folder (say `Data/lore`).
4. In Foundry, make a Script macro, paste `import.js` into it, set `FOLDER` at the top to that
   path, and run it as the GM.
5. Run it again after the next export: entries are replaced, not duplicated.
