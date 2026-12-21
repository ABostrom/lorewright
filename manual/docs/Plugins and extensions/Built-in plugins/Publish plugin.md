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
covers:
  - crates/plugins/publish/**
verified_at: 8fefad3c6b648c83060ff1f8e357ae5cf212b3c7
---
# Publish plugin

## What it does

The bottom bar's **Publish** button and the [[Publish and Pull]] panel, automatic [[Sync]], and
`status`, `pull`, `publish` and `sync` on the command line. These four commands are the plugin's
own. Its git plumbing also serves the [[History plugin]].

Plain git (any host) and GitHub's own parts are kept apart: only the panel's "paste a GitHub
address" box knows GitHub, by adding a remote called `github`. To publish to another host, name its
remote in [[Sync settings]] or make it the branch's upstream.

## Switching it off

The button, panel and commands go (`lorewright plugins --off publish`). Git still works as it
always did.
