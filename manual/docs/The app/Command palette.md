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
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Command palette

## What it shows

Every named command with its keys, and the [[Actions]] the switched-on plugins offer on the open
note.

## Using it

Type a few letters, Enter to run. Some actions live only here: **Delete this note**, **Quick new
note (type kind: name)**, **Check for updates**. Keys can be changed in [[Settings]]
([[Change a key]]).
