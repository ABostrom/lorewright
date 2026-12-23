---
components: [plugin]
status: done
area: "[[Writing and using plugins]]"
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
verified_at: 41063f88b6a3cfb474625111c105da96c676bedf
---
# Knowledge

## What it does

The [[Claims and truth]] format: `[!truth]`, `[!claim]` and `[!account]` callouts, stances on
holders, common beliefs through groups. The [[Claims panel]], five commands, three checker rules,
and the `claim` and `account` traits. The editor draws its three callout types in its own colour;
`lorewright callouts --css` does the same for other Markdown apps.

## Switching it off

The panel, commands and rules go. The callouts stay in the notes as ordinary callouts, and nothing
knows to hide them. Public output is refused until the plugin is on again, unless you pass
`--allow-unhidden`: that prints secrets and stance lines like any other text
([[Hiding from the public]]).

## Under the hood

The rules share one model of every claim per check (`Cx::shared`).
