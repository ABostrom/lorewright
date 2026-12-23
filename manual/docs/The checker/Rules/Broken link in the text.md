---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: broken-link-body
level: warning
fixers: []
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

Write the note (click the italic link), or leave it for later. Where the path is wrong, correct it. `lorewright missing` ranks the
unwritten notes by how many links wait for them.
