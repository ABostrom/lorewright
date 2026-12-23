---
components: [concept]
status: done
summary: One safe git round: never force-pushes, keeps a safety ref, holds back when the checker fails
area: "[[Sharing and publishing]]"
see_also:
  - "[[Resolve sync conflicts]]"
  - "[[Sync settings]]"
  - "[[lorewright sync]]"
covers:
  - crates/sync/src/round.rs
verified_at: 1694191a79cb27494d0d8fdced85312450487024
---
# Sync

## In short

A sync round, from the app or `lorewright sync`: move stale `.git/*.lock` files aside, fetch, pull
if behind (keeping a safety ref first), commit only the files named, then push.

## Details

- **Never** force-pushes.
- **Safety refs**: before a pull, the current commit is kept under `refs/lorewright/before-sync/`.
  `lorewright sync --refs` lists them; `git reset --hard <ref>` goes back to one.
- **Conflicts wait for you**: changes to different parts of one note are put together. When both sides
  changed the same words, nothing is brought in or pushed until you choose what to keep in
  [[Resolve sync conflicts]]. Your notes stay as you left them meanwhile, and you can carry on writing.
- **Holds the push** while the checker reports errors or a conflict waits.
- **Offline**: commits, and pushes next time.
- **Automatic rounds** commit only notes saved in the app since the last round; edits made in other
  programs wait for **Publish**.
- **The remote** is the one [[Sync settings]] names (`remote = "origin"`), else the GitHub one
  (called `github`, or any on github.com), else the branch's upstream, else `origin`. Any git host
  works; only the panel's "paste a GitHub address" box is GitHub's own.
