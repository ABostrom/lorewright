---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: broken-link-heading
level: warning
fixers:
  - link-to
  - take-off
covers:
  - crates/plugins/vault-rules/src/lib.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
plugin: "[[Vault rules]]"
---
# Broken link to a heading

## What it finds

A link in a note's text to a heading its note doesn't have: `[[Ashwick#Histroy]]`, `[[#Terms]]` in the
note itself, or `[text](Ashwick.md#terms)`. Mostly a heading that was renamed, as nothing rewrites
the links to it. Only letters and digits are compared, so GitHub's `#second-part` finds
`## Second part`. Links to blocks (`#^old-ford`) aren't checked.

## Fixing it

Correct the link, or pick one in the [[Problems]] panel (or name one to `lorewright fix`): `link-to`
links to the nearest heading, when one is close, and `take-off` takes the link off and keeps the words.
