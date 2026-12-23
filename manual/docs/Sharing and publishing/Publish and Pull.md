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
  - "[[lorewright settle]]"
covers:
  - crates/plugins/publish/src/panel.rs
verified_at: 1694191a79cb27494d0d8fdced85312450487024
---
# Publish and Pull

## What it shows

The bottom bar's **Publish** button counts what's waiting: changes to send, commits to pull
("Publish (3) · 1 to pull"). The panel lists each changed file, ticked when it was saved in the
app (or by a Lorewright command), unticked when another program changed it.

## Using it

- **Publish** commits exactly the ticked files with your message and pushes. Pulls first if the
  remote moved on.
- **Pull** brings in commits made elsewhere. Changes to different parts of one note are put
  together. Where both sides changed the same words, nothing is brought in, and **Choose what to
  keep** opens [[Resolve sync conflicts]].
- **Sync automatically** pulls when the vault opens and runs a [[Sync]] round every few minutes.
  **Sync now** runs one at once.
- Backups and leftovers never show: `.sync-backup*` folders, merge leftovers (`*.orig`,
  `*_BACKUP_*`), half-written `*.tmp` files, `Thumbs.db`, `desktop.ini`, `.DS_Store`. Lorewright
  keeps that list in the repository's `.git/info/exclude`, so other git tools pass over them too,
  and the vault needs no `.gitignore` for them.
- It uses your own `git` and its sign-in; Lorewright stores no passwords.
