---
components: [guide]
status: done
summary: Read the checker's report, mend what can be mended, tune what's too loud
area: "[[The checker]]"
audience: writer
uses:
  - "[[lorewright check]]"
  - "[[lorewright fix]]"
  - "[[lorewright rules]]"
  - "[[Rules file]]"
  - "[[lorewright missing]]"
---
# Keep a vault clean

## Steps

1. **See the counts.** The app's bottom bar shows problems; click for the list. Or:

   ```
   lorewright check --summary
   lorewright check --only "Places/Greyfen"     # one folder
   ```

2. **Mend the mechanical ones.** One-way links have fixers. See them, then apply:

   ```
   lorewright check --json          # each finding has an id and its fixers
   lorewright fix --all --dry-run
   lorewright fix --all
   lorewright fix <id>=link-back    # one finding, a chosen fixer
   lorewright fix <id>=mark-draft   # or an action a plugin offers for it
   ```

3. **Treat unwritten links as a to-do list**, not errors to delete. `lorewright missing` ranks
   them by how often they're linked: write the top ones first.
4. **Tune the levels** in `.lorewright/rules.toml` when a rule doesn't suit the vault:

   ```toml
   [rules]
   no-components = "off"        # a wiki that doesn't type every page
   broken-link-body = "error"   # a finished book: no loose ends allowed
   ```

   `lorewright rules` lists every rule, its id and its level here.
5. **Keep it green on GitHub**: run `lorewright check` in the vault's workflow; it exits 1 when
   it finds anything, warnings included, so switch off the rules you don't mean to follow.
