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

1. **See the counts.** The app's bottom bar shows how many problems there are. Click it for the list ([[Problems]]). Or:

   ```
   lorewright check --summary
   lorewright check --only "Places/Greyfen"     # one folder
   ```

2. **Mend what can be mended.** In [[Problems]], press the button beside a problem, look at what
   changes, and make the change. **Fix those…** at the top does all that have one sure answer. The
   same fixes on the command line:

   ```
   lorewright check --json          # each finding has an id and its fixes
   lorewright fix --all --dry-run
   lorewright fix --all             # only where there is one sure answer
   lorewright fix <id>=link-back    # one finding, a chosen fixer
   lorewright fix <id>=write-it:town  # write the note a link is waiting for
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
