---
components: [concept]
status: done
summary: One safe git round: never force-pushes, keeps a safety ref, holds back when the checker fails
area: "[[Sharing and publishing]]"
see_also:
  - "[[Sync settings]]"
  - "[[lorewright sync]]"
covers:
  - crates/plugins/publish/src/sync.rs
verified_at: 9d5b44a28a45aeaa01cc5149c6ea5a32f5a64cb6
---
# Sync

## In short

A sync round, from the app or `lorewright sync`: move stale `.git/*.lock` files aside, fetch, pull
if behind (keeping a safety ref first), commit only the files named, then push.

## Details

- **Never** force-pushes.
- **Safety refs**: before a pull, the current commit is kept under `refs/lorewright/before-sync/`.
  `lorewright sync --refs` lists them; `git reset --hard <ref>` goes back to one.
- **Holds the push** while the checker reports errors or the pull couldn't merge.
- **Offline**: commits, and pushes next time.
- **Automatic rounds** commit only notes saved in the app since the last round; edits made in other
  programs wait for **Publish**.
- **The remote** is the one [[Sync settings]] names (`remote = "origin"`), else the GitHub one
  (called `github`, or any on github.com), else the branch's upstream, else `origin`. Any git host
  works; only the panel's "paste a GitHub address" box is GitHub's own.
