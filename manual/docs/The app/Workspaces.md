---
components: [panel]
status: done
summary: Named layouts of panels, four built in, as many of your own as you like
area: "[[The app]]"
opens_with: ☰, Workspaces
dock: window
on_web: "no"
covers:
  - crates/app/src/workspaces.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Workspaces

## What it shows

| Workspace | Layout |
|---|---|
| Writing | Outliner, note, details; the content browser tucked away |
| Everything | Every main panel on screen at once, each in its own tab |
| Map | The map in the middle, with the note and its details beside it |
| Focus | Only the note |

Plugins say where their panels go in these, and can bring workspaces of their own: Map comes with
the [[Map plugin]] and goes when it is off.

## Using it

**Save workspace as…** keeps where every panel sits now under a name; using an existing name
updates it. Your own workspaces are listed under the built-in ones.
