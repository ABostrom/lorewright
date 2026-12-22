---
components: [plugin]
status: done
area: "[[Writing and using plugins]]"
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
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Roles

## What it does

[[Roles and titles]]: "Reeve of Old Ashstead" from `role: head`, `role_of: "[[Old Ashstead]]"` and the
[[Roles file]]. `lorewright titles`.

## Switching it off

`titles` goes; generators fall back to the plain role key.
