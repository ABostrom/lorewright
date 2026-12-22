---
components: [plugin]
status: done
area: "[[Writing and using plugins]]"
id: rpg
crate: crates/plugins/rpg-pack
kind: world
default: "off"
panels: []
commands: []
rules: []
files: []
build_steps: []
traits:
  - artifact
  - campaign
  - celestial
  - character
  - chronicle
  - continent
  - cosmic-force
  - culture
  - deity
  - era
  - essay
  - event
  - faction
  - feature
  - handout
  - house
  - item
  - landmark
  - language
  - myth
  - organisation
  - prophecy
  - race
  - range
  - realm
  - region
  - resource
  - scene
  - session
  - settlement
  - technology
  - title
  - tradition
  - waterway
summary: Traits for a tabletop world, for a vault that has none of its own
covers:
  - crates/plugins/rpg-pack/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# RPG world pack

## What it does

Brings 34 traits for a tabletop world (places from continents to landmarks, people, factions,
houses, history, campaigns, sessions, handouts), taken from a real campaign world with its names
taken out. Switched on, it types a vault that has no `.types/` folder at all, so a plain folder of
notes has forms, filters and checks at once.

## Switching it off

Off by default. Turn it on in Settings, Plugins, or `lorewright plugins --on rpg`. A vault's own
`.types` files always win over the pack's.
