---
components: [plugin]
status: done
area: "[[Writing and using plugins]]"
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
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Lineage

## What it does

The [[Family panel]] (Tree, Kin, Tensions, House, Succession), `lorewright family` (a Mermaid chart),
and the `kin-pairs` build step, which writes the missing side of one-way kin links. Secret ties
inside `[!truth]` callouts are counted and marked. See [[Kin]].

Its action **Link kin both ways** ([[Actions]]) does what `kin-pairs` does, for the open note only.

## Switching it off

The Family panel, `family`, the build step and the action go. The [[Ties]] commands stay.

## Under the hood

Families come from the [[Ties]] plugin, or from another plugin that provides them in its place. With none on, Lineage reads the fields itself.
