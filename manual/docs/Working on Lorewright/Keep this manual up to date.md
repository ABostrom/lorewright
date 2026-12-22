---
components: [guide]
status: done
summary: How this manual is checked, regenerated and kept true to the code
area: "[[Working on Lorewright]]"
audience: developer
uses:
  - "[[lorewright check]]"
  - "[[Code wiki]]"
  - "[[Types folder]]"
---
# Keep this manual up to date

## Before you start

The manual is the `manual/` folder of the Lorewright repository: its own `.types/`, `.lorewright/`
and `docs/`. Open it in the app like any vault.

## Steps

1. **A new feature** gets a page of the right trait: a panel, a command, a file, a rule, a plugin,
   or a guide or concept. Set its `area` (and `plugin` where it has one); the checker reports the
   missing other side, and `lorewright --root manual fix --all` writes it.
2. **Command pages** are generated from the CLI's own help:

   ```
   python3 scripts/manual-commands.py
   ```

   It writes a page for each command that has none, and refreshes the usage and options on the ones
   that do, leaving their own prose alone.
3. **Check it**: `lorewright --root manual check` must be clean (unwritten links in the text are
   warnings: pages still to write).
4. **Run its examples**: `python3 scripts/manual-examples.py` types every `lorewright` command shown in the
   README and these pages into a fresh copy of the example world, and lists the ones that fail. Write
   examples with that world's names (Harrowmouth, Greyfen, the Tidewardens), so that a reader can type them too.
5. **Stale pages**: pages say what code they cover (`covers:`) and when they were last checked
   against it (`verified_at:`). With the [[Code wiki]] plugin on
   (`lorewright --root manual plugins --on code-wiki`; don't commit that),
   `lorewright --root manual stale` lists pages whose code changed since. Re-read them, fix them,
   and set `verified_at` to the commit you checked against.
6. **See it as a website**: `lorewright site --root manual --out /tmp/manual-site`.
