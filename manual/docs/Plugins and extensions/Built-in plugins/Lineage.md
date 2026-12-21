---
components: [plugin]
status: done
area: "[[Plugins and extensions]]"
id: lineage
crate: crates/plugins/lineage
kind: view
default: "on"
panels:
  - "[[Family panel]]"
commands:
  - "[[lorewright family]]"
rules: []
files: []
build_steps:
  - kin-pairs
traits: []
summary: Family trees and kinship worked out from parents, children and partners
covers:
  - crates/plugins/lineage/**
verified_at: f77f4377083936e36476d387503a5118ab82b652
---
# Lineage

## What it does

The [[Family panel]] (Tree, Kin, Tensions, House, Succession), `lorewright family` (a Mermaid chart),
and the `kin-pairs` build step, which writes the missing side of one-way kin links. Secret ties
inside `[!truth]` callouts are counted and marked. See [[Kin]].

## Switching it off

The Family panel, `family` and the build step go. The [[Ties]] commands stay.

## Under the hood

Families are built on the [[Ties]] plugin's graph.
