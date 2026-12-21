---
components: [panel]
status: done
summary: Commit what you changed, push it, and pull in changes made elsewhere
area: "[[Sharing and publishing]]"
plugin: "[[Publish plugin]]"
opens_with: Publish in the bottom bar
dock: bar
on_web: "no"
commands:
  - "[[lorewright status]]"
  - "[[lorewright pull]]"
  - "[[lorewright publish]]"
  - "[[lorewright sync]]"
covers:
  - crates/plugins/publish/src/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Publish and Pull

## What it shows

The bottom bar's **Publish** button counts what's waiting: changes to send, commits to pull
("Publish (3) · 1 to pull"). The panel lists each changed file, ticked when it was saved in the
app (or by a Lorewright command), unticked when another program changed it.

## Using it

- **Publish** commits exactly the ticked files with your message and pushes. Pulls first if the
  remote moved on.
- **Pull** brings in commits made elsewhere: a fast-forward, or a merge, or nothing at all if it
  can't merge cleanly (it says which file clashes).
- **Sync automatically** pulls when the vault opens and runs a [[Sync]] round every few minutes.
  **Sync now** runs one at once.
- It uses your own `git` and its sign-in; Lorewright stores no passwords.
