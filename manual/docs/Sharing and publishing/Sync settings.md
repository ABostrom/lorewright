---
components: [file]
status: done
summary: ".lorewright/sync.toml: automatic sync, how often, whether to commit and push"
area: "[[Sharing and publishing]]"
path: .lorewright/sync.toml
format: toml
plugin: "[[Publish plugin]]"
written_by: the app
covers:
  - crates/plugins/publish/src/sync.rs
verified_at: f77f4377083936e36476d387503a5118ab82b652
---
# Sync settings

## What it holds

Whether the app syncs by itself, and how. The Publish panel's **Sync automatically** writes it.

## Format

```toml
auto = true          # sync in the background while the app is open (off unless set)
every_minutes = 5    # how often
commit = true        # commit the notes saved in the app (else only pull and push)
push = true          # publish commits (else only bring changes in)
```
