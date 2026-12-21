---
components: [plugin]
status: done
area: "[[Plugins and extensions]]"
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
  - crates/plugins/publish/src/history_view.rs
verified_at: 6c265fa4124c05eaa4d08a590be5035834c894cc
---
# History plugin

## What it does

Reads the vault's git history: the [[Note history]] panel, and `versions`, `compare`, `restore`,
`deleted` and `since` on the command line. It writes nothing itself: putting a version back is an
ordinary change, gated by the checker and taken back by Undo.

It is experimental, so it is off until a vault switches it on: in the app, the Plugins page
(Ctrl Shift X); on the command line, `lorewright plugins --on history`. It shares the [[Publish plugin]]'s
crate and runs your own `git`.

## Switching it off

The panel and commands go (`lorewright plugins --off history`). Nothing in the vault changes.
