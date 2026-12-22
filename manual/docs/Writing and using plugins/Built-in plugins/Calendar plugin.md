---
components: [plugin]
status: done
area: "[[Writing and using plugins]]"
id: calendar
crate: crates/plugins/calendar
kind: view
default: "on"
panels:
  - "[[Calendar]]"
commands:
  - "[[lorewright calendar]]"
rules: []
files: []
build_steps: []
traits: []
summary: Weekdays, festivals and moons on any day, date maths, and a month view
covers:
  - crates/plugins/calendar/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Calendar plugin

## What it does

Turns the [[Calendar file]]'s months, weekdays, festivals and moons into the [[Calendar]] panel and
`lorewright calendar`. A generic engine: every name comes from the vault.

## Switching it off

The Calendar panel and command go. The timeline still reads the calendar file.
