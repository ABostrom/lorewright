---
components: [panel]
status: done
summary: Every action in the app, searchable, with its keys
area: "[[The app]]"
opens_with: Ctrl Shift P
dock: window
on_web: "no"
covers:
  - crates/app/src/note_actions.rs
  - crates/app/src/commands.rs
verified_at: 69bbf1b9acb57c3b190bd16c5923dc5f363d9502
---
# Command palette

## What it shows

Every named action, the plugins' included, with its keys.

## Using it

Type a few letters, Enter to run. Some actions live only here: **Delete this note**, **Quick new
note (type kind: name)**, **Check for updates**. Keys can be changed in [[Settings]]
([[Change a key]]).
