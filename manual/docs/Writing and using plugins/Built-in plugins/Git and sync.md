---
components: [plugin]
status: done
area: "[[Writing and using plugins]]"
id: sync
crate: crates/plugins/sync
kind: tool
default: "on"
panels: []
commands: []
rules: []
files:
  - "[[Sync settings]]"
build_steps: []
traits: []
summary: Keeps the vault in step with its git remote, for the Publish and History plugins
covers:
  - crates/plugins/sync/**
  - crates/sync/**
verified_at: 1694191a79cb27494d0d8fdced85312450487024
---
# Git and sync

## What it does

Runs your own `git` with your sign-in for the plugins that show it: the [[Publish plugin]], the
[[History plugin]], or any that take their place. It has no panel or commands of its own.

What is safe is decided here, whichever plugin asks: it never force-pushes, commits only the files it
was given, leaves no merge half done, and holds a push back when a plugin refuses it. See [[Sync]].

It also reads the code repository a vault documents ([[Repository file]]), for plugins such as
[[code-wiki]]: the names of its files and which of them changed, never what is in them.

It is built into Lorewright and never comes as a package, because a package can't run other programs.

## Switching it off

The [[Publish plugin]] and [[History plugin]] need it, so they go too (`lorewright plugins --off sync`).
Git still works as it always did.
