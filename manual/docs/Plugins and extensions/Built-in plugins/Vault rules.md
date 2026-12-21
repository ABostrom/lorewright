---
components: [plugin]
status: done
area: "[[Plugins and extensions]]"
id: vault-rules
crate: crates/plugins/vault-rules
kind: rules
default: "on"
panels: []
commands: []
rules:
  - "[[File name]]"
  - "[[No components]]"
  - "[[Unknown component]]"
  - "[[Duplicate name]]"
  - "[[Wrong target]]"
  - "[[One-way link]]"
  - "[[Broken link in a field]]"
  - "[[Broken link in the text]]"
files: []
build_steps: []
traits: []
summary: "The structural checks: note names, components, link targets, broken links, two-way links"
covers:
  - crates/plugins/vault-rules/**
verified_at: 2793690e997949c83185a6435d4d0e14761a9391
---
# Vault rules

## What it does

The checker rules that keep a vault sound: [[File name]], [[No components]], [[Unknown component]],
[[Duplicate name]], [[Wrong target]], [[One-way link]], [[Broken link in a field]] and
[[Broken link in the text]], with their fixers. The core runs rules but has none of its own; this
pack comes first, so its findings head every report.

## Switching it off

`vault-rules = false` in the [[Plugins file]]. The structural rules go, and a vault can bring its
own instead. Its rules are errors by default, unlike other packs', which start as warnings.
