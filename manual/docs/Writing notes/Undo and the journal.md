---
components: [concept]
status: done
summary: Every change is journalled outside the vault and can be taken back, even after a restart
area: "[[Writing notes]]"
see_also:
  - "[[Transactions]]"
covers:
  - crates/core/src/tx.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Undo and the journal

## In short

**Ctrl Alt Z** (or `lorewright undo`) takes back the last change, however many notes it touched.
**Ctrl Z** is still the editor's own undo for typing.

## Details

- A *change* is one save, one form edit, one rename (with every relinked note), one command, one
  generator lock-in, one build. Each is written as a whole or not at all ([[Transactions]]).
- The journal lives in the app's data folder, outside the vault, so it never ends up in git and
  survives restarts. The app and the command line share it: undo a CLI change from the app, or the
  other way round.
- If a file was edited since the change you're undoing, undo stops rather than overwrite your
  edit, and offers **Remove this step** (`lorewright undo --forget`): it drops that step from the
  journal without writing anything, so you can undo the ones before it.
- `lorewright history` lists the journal, newest first.

## Examples

```
lorewright history
lorewright undo
lorewright undo --forget
```
