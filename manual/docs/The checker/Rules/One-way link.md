---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: one-way-link
level: error
fixers:
  - list-it
  - link-back
  - unlist
  - move-here
covers:
  - crates/plugins/vault-rules/src/lib.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
plugin: "[[Vault rules]]"
---
# One-way link

## What it finds

A pair declared two-way in `[relations]` that only goes one way: a settlement names its province,
but the province doesn't list it; or a province lists a settlement that names another province
([[Two-way links]]).

## Fixing it

The [[Problems]] panel and `lorewright fix` offer, depending on which side is missing:

| Fixer | Does |
|---|---|
| `list-it` | adds the child to the parent's list |
| `link-back` | sets the child's field to the parent |
| `unlist` | takes the stray item out of the parent's list |
| `move-here` | the child names another parent: names this one instead |

`lorewright fix --all` mends the ones with one answer. Where the child names another parent, only you know
which is right, so it asks. Changes made in Lorewright never
create these; they come from edits made elsewhere.
