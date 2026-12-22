---
components: [plugin]
status: done
area: "[[Writing and using plugins]]"
id: gm-notes
crate: crates/plugins/gm-notes
kind: rules
default: "on"
panels: []
commands: []
rules: []
files: []
build_steps: []
traits: []
summary: "Behind the screen sections and callouts stay off the site, handouts and player exports"
covers:
  - crates/plugins/gm-notes/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# GM notes

## What it does

A section or callout titled "Behind the screen" is the GM's:

```markdown
> [!warning] Behind the screen
> The ferryman is the cult's lookout.

## Behind the Screen
Everything down to the next heading of this level.
```

The website, handouts and player exports leave both out ([[Hiding from the public]]). The plugin
has no rules or panels of its own: it only tells the core which lines the players mustn't read.

## Switching it off

`gm-notes = false` in the [[Plugins file]], and nothing knows what "Behind the screen" means any more. Public
output is refused until it is on again, unless you pass `--allow-unhidden`
([[Hiding from the public]]).
