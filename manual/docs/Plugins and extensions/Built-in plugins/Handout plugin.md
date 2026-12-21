---
components: [plugin]
status: done
area: "[[Plugins and extensions]]"
id: handout
crate: crates/plugins/handout
kind: view
default: "on"
panels:
  - "[[Handout panel]]"
commands:
  - "[[lorewright handout]]"
  - "[[lorewright handouts]]"
rules: []
files:
  - "[[Handout settings]]"
build_steps: []
traits: []
summary: Handout notes as pages for the players, printed, as PDF or as a picture
covers:
  - crates/plugins/handout/**
verified_at: 2793690e997949c83185a6435d4d0e14761a9391
---
# Handout plugin

## What it does

[[Handouts]]: the [[Handout panel]], `handout` and `handouts`, six styles plus the vault's own
([[Handout settings]]), and map excerpts.

## Switching it off

The panel and commands go; handout notes stay ordinary notes.
