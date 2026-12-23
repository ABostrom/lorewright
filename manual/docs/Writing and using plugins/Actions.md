---
components: [concept]
status: done
summary: Named, undoable changes that plugins offer, in the palette, the CLI and as fixes
area: "[[Writing and using plugins]]"
see_also:
  - "[[lorewright actions]]"
  - "[[lorewright act]]"
  - "[[lorewright fix]]"
  - "[[Command palette]]"
covers:
  - crates/core/src/action.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Actions

## In short

An action is one change with a name, such as Lineage's **Link kin both ways**. A plugin
offers it; Lorewright runs it as one checked transaction, so you can preview it first and
undo it afterwards ([[Undo and the journal]]).

## Details

- **Where they show**: the [[Command palette]] lists the actions offered on the open note (an
  action says which notes it fits, or that it needs selected text). On the command line,
  `lorewright actions [<note>]` lists them and `lorewright act <id> --note <n>` runs one; add
  `--dry-run` to see the diff.
- **While one runs** you can carry on: it works in the background, on the notes as they were when it
  started, and shows in the bottom bar. If a note it changes was edited meanwhile, nothing is written
  and you're offered **Run again**.
- **As fixes**: a checker finding can name the actions that mend it, beside its field fixes (which
  run as actions too). `lorewright fix <id>=<action>` runs one ([[Fix vault problems]]).
- **Plugins never write notes themselves.** An action lists the edits it wants (set, add, remove,
  write the body, create a note), and Lorewright checks and makes them ([[Write a package]]).

| Action | From | Does |
|---|---|---|
| `link-kin-both-ways` | [[Lineage]] | writes the open note's one-way spouse, parent, child and friend links back on the other notes |
| `mark-draft` | [[status-checks]] | sets status to draft on a stub that has grown |

## Examples

```
lorewright actions "Wren Marrin"
lorewright act link-kin-both-ways --note "Wren Marrin" --dry-run
lorewright fix <id>=mark-draft
```
