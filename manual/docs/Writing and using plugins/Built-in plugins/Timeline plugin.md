---
components: [plugin]
status: done
area: "[[Writing and using plugins]]"
id: timeline
crate: crates/plugins/timeline
kind: view
default: "on"
panels:
  - "[[Timeline]]"
commands:
  - "[[lorewright alive]]"
  - "[[lorewright between]]"
  - "[[lorewright date]]"
  - "[[lorewright dates]]"
  - "[[lorewright timeline]]"
  - "[[lorewright when]]"
rules: []
files:
  - "[[Calendar file]]"
build_steps: []
traits: []
summary: Ages, dates in the world's own form, and every dated note on one strip
covers:
  - crates/plugins/timeline/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Timeline plugin

## What it does

Reads [[Dates]] and [[Ages]], draws the [[Timeline]], and answers `timeline`, `when`, `between`,
`alive`, `date set` and `dates migrate`. The website's strip uses the same model.

## Switching it off

The Timeline panel and its commands go. Dates stay in the notes untouched.

## Under the hood

Reads the [[Calendar file]]. The web build takes the model without the panel.
