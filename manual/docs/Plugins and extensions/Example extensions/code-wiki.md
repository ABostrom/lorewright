---
components: [extension]
status: done
area: "[[Plugins and extensions]]"
summary: For a wiki that documents code; reports pages whose code moved on
ext_id: code-wiki
folder: extensions/code-wiki
brings:
  - check stale-page
  - check dead-cover
  - check unknown-verified
  - command pages
  - command uncovered
  - command stale
  - trait page
capabilities:
  - repo
covers:
  - extensions/code-wiki/**
verified_at: f77f4377083936e36476d387503a5118ab82b652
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

It reads the repository through the `repo` capability: file names and git history only, never
contents. A wiki in its own repository inside the code names the code's root in
`.lorewright/repo.toml` (`root = "../.."`).

This manual uses it on itself: plugin, panel and command pages cover their source files, so
`lorewright stale` says which pages to re-read after a change to the code.

## Trying it

```
lorewright extension install-dev extensions/code-wiki
lorewright --root manual stale
lorewright --root manual pages crates/plugins/graph/src/lib.rs
```
