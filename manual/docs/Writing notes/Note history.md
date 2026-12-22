---
components: [panel]
status: done
summary: Every saved version of a note, deleted notes, and what changed lately, read from git
area: "[[Writing notes]]"
plugin: "[[History plugin]]"
opens_with: Views, then History
dock: right
on_web: "no"
commands:
  - "[[lorewright versions]]"
  - "[[lorewright compare]]"
  - "[[lorewright restore]]"
  - "[[lorewright deleted]]"
  - "[[lorewright since]]"
covers:
  - crates/plugins/publish/src/history.rs
  - crates/plugins/publish/src/history_panel.rs
verified_at: 1694191a79cb27494d0d8fdced85312450487024
---
# Note history

Experimental: switch on the [[History plugin]] first.

## What it shows

Three tabs, all read from the vault's git history. Nothing shows for a vault that isn't a git
repository, or for a note that has never been committed.

- **This note**: every commit that touched the open note, newest first, with its number, day,
  author and message. A note that was moved keeps its older versions.
- **Deleted**: notes that were deleted and aren't in the vault now, with the day they went. A note
  that was only moved or renamed isn't listed under its old name if a note of that name is back.
- **Since**: every note new, changed, moved or deleted today, this week or this month, unsaved
  edits included. Click one to open it.

## Using it

- Click a version to see what differs from the note now: each changed field, before and after,
  then the text, green for what was added since and red for what went.
- **Put back version n** makes the note as it was then. **Bring back** writes a deleted note again,
  as it was before it went. Both are ordinary changes: the checker gates them, [[Undo and the journal]]
  takes them back, and nothing is committed until you publish.
- For a fixed point to compare against, tag a commit in git (`git tag session-4`) and ask
  `lorewright since session-4` or `lorewright compare <note> session-4`.

## Keys

None of its own.
