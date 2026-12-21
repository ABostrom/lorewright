---
components: [concept]
status: done
summary: A named query the app, the website, the CLI and exports all share
area: "[[Finding things]]"
see_also:
  - "[[Saved views file]]"
  - "[[lorewright views]]"
covers:
  - crates/core/src/views.rs
verified_at: f77f4377083936e36476d387503a5118ab82b652
---
# Saved views

## In short

**Save view** in the [[Content Browser]] keeps the current narrowing under a name, in the vault's
`.lorewright/queries.toml`. Because it lives in the vault, it travels with git and everything reads
the same views.

## Details

- **In the app**: the Content Browser's SAVED VIEWS list and the [[Outliner]]'s. Click to run;
  the menu has Update (write the current narrowing over it), Rename, Clone and Delete.
- **On the website**: the same list in its content browser.
- **On the command line**: `lorewright views list | run | save | rm`, and `--view "<name>"` on
  `query`, `export`, `refs`, `around`, and `chains`.
- A view keeps its query, and when it came from the browser, the browser state that made it
  (columns, sort, grid or table).

## Examples

```
lorewright views save "Towns" 'settlement && size >= town'
lorewright views run "Towns" --select province,size --json
lorewright export foundry --out ../pack --view "Player handbook"
```
