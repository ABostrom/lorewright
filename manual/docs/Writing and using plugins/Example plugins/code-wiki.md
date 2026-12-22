---
components: [example]
status: done
area: "[[Writing and using plugins]]"
summary: For a wiki that documents code; reports pages whose code moved on
plugin_id: code-wiki
folder: examples/code-wiki
brings:
  - check stale-page
  - check dead-cover
  - check unknown-verified
  - command pages
  - command uncovered
  - command stale
  - panel Code wiki
  - trait page
covers:
  - examples/code-wiki/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# code-wiki

## What it does

For a wiki kept beside a codebase. Each page says which code it describes (`covers:`, path globs
from the repository's root) and which commit it was last checked against (`verified_at:`). The
checker then reports:

| Finding | When |
|---|---|
| page behind its code | covered files changed in commits after `verified_at` |
| covers matches no file | a glob names nothing: the code moved and the page didn't |
| verified_at is not a commit | the stamp names no commit |

Commands: `pages <file>...` (which pages cover these files), `uncovered <folder>...` (source files
no page covers), `stale` (every page behind its code, with the files).

It reads the repository through [[Git and sync]]: file names and git history only, never contents. A wiki in its own repository inside the code names the code's root in
`.lorewright/repo.toml` (`root = "../.."`).

It has a panel too: **Behind** has the pages whose code
changed since they were checked, each with a button that stamps it with the commit checked out, and **Not
covered** the source files no page covers. Which folders it looks in is a setting.

This manual uses it on itself: plugin, panel and command pages cover their source files, so
`lorewright stale` says which pages to re-read after a change to the code.

## Trying it

```
lorewright package install examples/code-wiki
lorewright --root manual stale
lorewright --root manual pages crates/plugins/graph/src/lib.rs
```
