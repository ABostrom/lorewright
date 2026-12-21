---
components: [guide]
status: done
summary: Give events, lives and ages dates the timeline can draw
area: "[[Time and history]]"
audience: writer
uses:
  - "[[Dates]]"
  - "[[Ages]]"
  - "[[Timeline]]"
  - "[[lorewright timeline]]"
next: "[[Set up a calendar]]"
---
# Date your history

## Steps

1. **Make the ages**: one note each with the `era` trait, linked in order with `preceded_by` /
   `followed_by`. Or list them in the [[Calendar file]] with tags (`1A`, `2A`).
2. **Date events** with `date:` (and `end:`), in whatever precision you know: `2A 450`, `2A late`,
   `after [[The Sundering]]`. Events you can only place in an age get `era:`.
3. **Date people** with `born:` and `died:`; groups and places with `founded:` and `dissolved:`.
4. **Open the [[Timeline]]**. Anything undated sits in the tray: drag it onto the strip.
5. **Read it back** from the command line:

   ```
   lorewright timeline --where event --from "2A 1" --to "2A 999"
   lorewright when "The Sundering"
   ```

## What next

[[Set up a calendar]] for days, weekdays, festivals and moons.
