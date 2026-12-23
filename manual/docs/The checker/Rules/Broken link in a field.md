---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: broken-link-frontmatter
level: error
fixers:
  - link-to
  - write-it
  - take-off
covers:
  - crates/plugins/vault-rules/src/lib.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
plugin: "[[Vault rules]]"
---
# Broken link in a field

## What it finds

A link in a frontmatter field to a note that doesn't exist.

## Fixing it

Pick one in the [[Problems]] panel, or name one to `lorewright fix`:

| Fixer | Does |
|---|---|
| `link-to` | links to the note with the nearest name; `link-to-2` and `link-to-3` are the next nearest |
| `write-it` | makes the note, as the kind the field takes |
| `take-off` | empties the field, or takes the item off the list |

`link-to` mends every link of the note that has the same wrong name. Where the field takes several kinds,
say which: `lorewright fix <id>=write-it:<trait>`. You can also click the link in [[Details]] to make
the note.
