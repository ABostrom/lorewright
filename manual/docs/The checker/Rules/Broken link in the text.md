---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: broken-link-body
level: warning
fixers:
  - link-to
  - write-it
  - take-off
covers:
  - crates/plugins/vault-rules/src/lib.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
plugin: "[[Vault rules]]"
---
# Broken link in the text

## What it finds

A `[[link]]` or `[link](Note.md)` in a note's text to a note not written yet, or an embed whose file can't be found.
Also a Markdown link whose path is wrong though there is a note of that name elsewhere: it says where,
as in `../Hills/Ashwick: no note there (is it Places/Ashwick.md?)`.
A warning, not an error: unwritten links are the vault's to-do list. Links inside code (inline
`` `code` `` or fenced blocks) are examples and never count, and nor does a Markdown link to a file outside the notes' folder, or one
without an extension that names a file or a folder in the vault (`[terms](LICENSE)`).

## Fixing it

Write the note (click the italic link), or leave it for later. For the rest, pick one in the
[[Problems]] panel, or name one to `lorewright fix`:

| Fixer | Does |
|---|---|
| `link-to` | links to the note with the nearest name; `link-to-2` and `link-to-3` are the next nearest |
| `write-it` | makes the note: say what kind, as in `write-it:town` |
| `take-off` | takes the link off and keeps the words |

A wrong path is corrected by `link-to`. The words you wrote stay as they were, unless they were the
misspelled name itself. `lorewright missing` ranks the
unwritten notes by how many links wait for them.
