---
components: [guide]
status: done
summary: Write .types files for your own kinds of note, then type the notes you have
area: "[[Traits and fields]]"
audience: writer
uses:
  - "[[Types folder]]"
  - "[[Fields]]"
  - "[[Two-way links]]"
  - "[[lorewright retype]]"
  - "[[lorewright check]]"
next: "[[Search a vault]]"
---
# Design your own traits

## Before you start

List the kinds of note you already have, and for each, the facts you keep writing at the top:
"in which province", "who rules it", "how big". Those are fields. Facts that point at another note
are links.

## Steps

1. **Make `.types/`** at the vault's root (beside `docs/`).
2. **Write one file per kind.** Start small; fields are cheap to add later.

   ```toml
   # .types/region.toml
   name = "region"
   body = ["Overview", "Settlements", "History"]

   [fields]
   continent = { type = "link", to = ["continent"] }
   settlements = { type = "list<link>", to = ["settlement"] }
   climate = { type = "text" }
   ```

   ```toml
   # .types/settlement.toml
   name = "settlement"
   body = ["Overview", "History"]

   [fields]
   province = { type = "link", to = ["region"] }
   size = { type = "enum", values = ["hamlet", "village", "town", "city"] }

   [relations]
   province = { inverse = "region.settlements" }
   ```

3. **Type the notes you have.** In the app, **+ trait** in [[Details]]; for many at once, the
   command line:

   ```
   lorewright retype --where 'path contains "Places/Towns/"' --add settlement
   ```

4. **Run the checker** and read what it says: links to the wrong kind of note, one-way pairs.

   ```
   lorewright check --summary
   lorewright fix --all --dry-run     # see what it would mend
   lorewright fix --all
   ```

5. **Iterate.** Rename a field by hand in `.types/` and across notes with `lorewright apply`; add
   `values` to a text field once you see the words people use.

## What next

[[Search a vault]]: now that notes are typed, the content browser and queries come alive.
