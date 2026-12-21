---
components: [plugin]
status: done
area: "[[Plugins and extensions]]"
id: knowledge
crate: crates/plugins/knowledge
kind: tool
default: "on"
panels:
  - "[[Claims panel]]"
commands:
  - "[[lorewright believes]]"
  - "[[lorewright claims]]"
  - "[[lorewright lies]]"
  - "[[lorewright view-as]]"
  - "[[lorewright who-knows]]"
rules:
  - "[[Mixed stance]]"
  - "[[Unknown claim]]"
  - "[[Unknown truth]]"
files: []
build_steps: []
traits:
  - claim
  - account
summary: Claims, truth and who believes what; lies and false beliefs worked out
covers:
  - crates/plugins/knowledge/**
verified_at: f77f4377083936e36476d387503a5118ab82b652
---
# Knowledge

## What it does

The [[Claims and truth]] format: `[!truth]`, `[!claim]` and `[!account]` callouts, stances on
holders, common beliefs through groups. The [[Claims panel]], five commands, three checker rules,
and the `claim` and `account` traits.

## Switching it off

The panel, commands and rules go. The callouts stay in the notes as ordinary callouts, and the
public website still hides `[!truth]` secrets.

## Under the hood

The rules share one model of every claim per check (`Cx::shared`).
