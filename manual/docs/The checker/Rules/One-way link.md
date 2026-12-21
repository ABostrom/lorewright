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
covers: crates/core/src/check.rs
verified_at: 69bbf1b9acb57c3b190bd16c5923dc5f363d9502
---
# One-way link

## What it finds

A pair declared two-way in `[relations]` that only goes one way: a settlement names its province,
but the province doesn't list it; or a province lists a settlement that names another province
([[Two-way links]]).

## Fixing it

`lorewright fix` offers, depending on which side is missing:

| Fixer | Does |
|---|---|
| `list-it` | adds the child to the parent's list |
| `link-back` | sets the child's field to the parent |
| `unlist` | takes the stray item out of the parent's list |

`lorewright fix --all` applies the first fixer to every finding. Changes made in Lorewright never
create these; they come from edits made elsewhere.
