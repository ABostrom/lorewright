---
components: [plugin]
status: done
area: "[[Plugins and extensions]]"
id: publish
crate: crates/plugins/publish
kind: tool
default: "on"
panels:
  - "[[Publish and Pull]]"
commands:
  - "[[lorewright publish]]"
  - "[[lorewright pull]]"
  - "[[lorewright status]]"
  - "[[lorewright sync]]"
rules: []
files:
  - "[[Sync settings]]"
build_steps: []
traits: []
summary: Publish the vault to GitHub and pull in changes made elsewhere, with your own git
covers: crates/plugins/publish/**
verified_at: 69bbf1b9acb57c3b190bd16c5923dc5f363d9502
---
# Publish plugin

## What it does

The bottom bar's **Publish** button and the [[Publish and Pull]] panel, automatic [[Sync]], and
`status`, `pull`, `publish` and `sync` on the command line.

## Switching it off

The button, panel and commands go. Git still works as it always did.
