---
components: [plugin]
status: done
area: "[[Writing and using plugins]]"
id: code-wiki
crate: crates/plugins/code-wiki
kind: world
default: "off"
panels: []
commands: []
rules: []
files: []
build_steps: []
traits:
  - page
summary: For a wiki that documents code; reports pages whose code moved on
covers:
  - crates/plugins/code-wiki/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Code wiki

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

It reads the repository through [[Code repository]]: file names and git history only, never contents. A wiki in its own repository inside the code names the code's root in
`.lorewright/repo.toml` (`root = "../.."`).

It has a panel too: **Outdated** has the pages whose code
changed since they were checked, each with a button that stamps it with the commit checked out, and **Not
covered** the source files no page covers. Which folders it looks in is a setting.

This manual uses it on itself: plugin, panel and command pages cover their source files, so
`lorewright stale` says which pages to re-read after a change to the code.

It brings a `page` trait, and `covers` and `verified_at` as fields any note may have. A vault with a
`page` of its own keeps its own.

[[System map]] draws the pages as a diagram, with those that are behind marked.

Other plugins can ask it which pages cover a file, and how each stands against its code: the contract `lorewright.code-wiki`.

## Switching it off

It is off until a vault asks for it:

```
lorewright plugins --on code-wiki
lorewright stale
lorewright pages crates/plugins/graph/src/lib.rs
```

Its rules can go quiet one by one in the [[Rules file]] (`page-behind-its-code = "off"`).
