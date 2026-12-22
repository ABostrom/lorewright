---
components: [plugin]
status: done
area: "[[Writing and using plugins]]"
id: repo
crate: crates/plugins/sync
kind: tool
default: "on"
panels: []
commands: []
rules: []
files:
  - "[[Repository file]]"
build_steps: []
traits: []
summary: Tells other plugins which files a documented codebase has, and which changed
covers:
  - crates/plugins/sync/src/lib.rs
  - crates/sync/src/repo.rs
verified_at: 1694191a79cb27494d0d8fdced85312450487024
---
# Code repository

## What it does

Reads the code repository a vault documents ([[Repository file]]) for plugins such as [[Code wiki]]: the
names of its files and which of them changed, never what is in them. It only reads, so it can stay on
where [[Git and sync]] is off because another tool looks after the vault's git.

It is built into Lorewright and never comes as a package, because a package can't run other programs.

## Switching it off

`lorewright plugins --off repo`. Plugins that ask about the code say that they can't.
