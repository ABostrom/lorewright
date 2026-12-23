---
components: [plugin]
status: done
area: "[[Writing and using plugins]]"
id: publish
crate: crates/plugins/publish
kind: tool
default: "on"
panels:
  - "[[Publish and Pull]]"
  - "[[Resolve sync conflicts]]"
commands:
  - "[[lorewright publish]]"
  - "[[lorewright settle]]"
  - "[[lorewright pull]]"
  - "[[lorewright status]]"
  - "[[lorewright sync]]"
rules: []
files: []
build_steps: []
traits: []
summary: Publish the vault to GitHub and pull in changes made elsewhere, with your own git
covers:
  - crates/plugins/publish/**
verified_at: 1694191a79cb27494d0d8fdced85312450487024
---
# Publish plugin

## What it does

The bottom bar's **Publish** button and the [[Publish and Pull]] panel, [[Resolve sync conflicts]], automatic
[[Sync]], and `status`, `pull`, `publish`, `sync` and `settle` on the command line. It asks [[Git and sync]] to do the work,
so another plugin's panel can stand in for it.

Only the panel's "paste a GitHub address" box is GitHub's own: it adds a remote called `github`. To
publish to another host, name its remote in [[Sync settings]] or make it the branch's upstream.

## Switching it off

The button, panel, commands and automatic sync go (`lorewright plugins --off publish`). Git still works as it
always did.
