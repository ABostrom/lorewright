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
verified_at: 9d5b44a28a45aeaa01cc5149c6ea5a32f5a64cb6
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
remote = "origin"    # the remote to publish to (else GitHub's, the upstream, or origin)
```
