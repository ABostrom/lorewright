---
components: [plugin]
status: done
area: "[[Writing and using plugins]]"
id: graph
crate: crates/plugins/graph
kind: view
default: "on"
panels:
  - "[[Graph panel]]"
commands:
  - "[[lorewright around]]"
  - "[[lorewright chains]]"
  - "[[lorewright refs]]"
  - "[[lorewright find]]"
rules: []
files: []
build_steps: []
traits: []
summary: The notes round the current one, who refers to it, and chains of links
covers:
  - crates/plugins/graph/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Graph

## What it does

The [[Graph panel]]'s three tabs, Around, References and Chains, and the same as commands: `refs`,
`around`, `chains`. Links in fields and in text both count; text links are quoted. Notes that a
large share of the vault links to are walked round unless asked. See
[[Trace how two notes are linked]].

## Switching it off

The Graph panel and its three commands go. The content browser's **Show in graph** goes with them.

## Under the hood

The first plugin moved out of the core. The panel name `GraphView` is how saved layouts find it.
