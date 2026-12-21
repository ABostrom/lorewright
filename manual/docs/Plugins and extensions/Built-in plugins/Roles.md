---
components: [plugin]
status: done
area: "[[Plugins and extensions]]"
id: roles
crate: crates/plugins/roles
kind: tool
default: "on"
panels: []
commands:
  - "[[lorewright titles]]"
rules: []
files:
  - "[[Roles file]]"
build_steps: []
traits: []
summary: Characters' titles worded from role, role_of and the roles file
covers:
  - crates/plugins/roles/**
verified_at: 2793690e997949c83185a6435d4d0e14761a9391
---
# Roles

## What it does

[[Roles and titles]]: "Reeve of Old Ashstead" from `role: head`, `role_of: "[[Old Ashstead]]"` and the
[[Roles file]]. `lorewright titles`.

## Switching it off

`titles` goes; generators fall back to the plain role key.
