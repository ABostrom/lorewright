---
components: [plugin]
status: done
area: "[[Writing and using plugins]]"
id: history
crate: crates/plugins/publish
kind: tool
default: "off"
panels:
  - "[[Note history]]"
commands:
  - "[[lorewright versions]]"
  - "[[lorewright compare]]"
  - "[[lorewright restore]]"
  - "[[lorewright deleted]]"
  - "[[lorewright since]]"
rules: []
files: []
build_steps: []
traits: []
summary: Experimental. Every saved version of a note from git, deleted notes, and what changed lately
covers:
  - crates/plugins/publish/src/history.rs
  - crates/plugins/publish/src/history_panel.rs
verified_at: 1694191a79cb27494d0d8fdced85312450487024
---
# History plugin

## What it does

Reads the vault's git history: the [[Note history]] panel, and `versions`, `compare`, `restore`,
`deleted` and `since` on the command line. It writes nothing itself: putting a version back is an
ordinary change, gated by the checker and taken back by Undo.

It is experimental, so it is off until a vault switches it on: in the app, the Plugins page
(Ctrl Shift X); on the command line, `lorewright plugins --on history`. It asks
[[Git and sync]] for the versions, which runs your own `git`.

## Switching it off

The panel and commands go (`lorewright plugins --off history`). Nothing in the vault changes.
