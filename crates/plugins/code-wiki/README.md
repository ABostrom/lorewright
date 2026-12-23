# Code wiki

The plugin for a wiki that documents a codebase. It comes with Lorewright, switched off: `lorewright
plugins --on code-wiki`, or the Plugins page. Each page says which code it describes and
which commit it was last checked against:

```yaml
---
title: Ball and flight
covers:
  - Source/Ball/**
  - Config/Tags/*.ini
verified_at: 7800a5600
---
```

Globs are from the repository's root: `*` within a folder, `**` across folders, `?` one character.

| The checker says | When |
|---|---|
| page behind its code | covered files differ between `verified_at` and the commit checked out |
| covers matches no file | a glob names nothing: the code moved and the page didn't |
| verified_at is not a commit | the stamp names no commit in the repository |

```
lorewright pages <file>...        # which pages cover these files
lorewright uncovered <folder>...  # source files (.h .hpp .cpp .inl .cs .ini .py) no page covers
lorewright stale                  # every page behind its code, with the files
```

The panel shows the same: pages behind their code, each with a button to mark it as checked, and the
files no page covers (**Folders of code** in Settings says where to look).

## Setting up a wiki

Open the wiki as a vault of its own. When it is its own repository inside the code, say where the code
is in `.lorewright/repo.toml`:

```toml
root = "../.."
```

A wiki whose pages don't list components wants `no-components = "off"` under `[rules]` in
`.lorewright/rules.toml`.

The System map plugin draws such a wiki as a diagram, with the pages that are behind marked: its
[README](../system-map/README.md) has the steps.

A vault with a `page` type of its own in `.types/` keeps it: the plugin's is only for one that has none.

## How it is made

| | |
|---|---|
| `src/lib.rs` | what it adds to Lorewright: types, rules, commands, a setting, a contract |
| `src/wiki.rs` | the pages held against the code, asked for by contract (`lorewright.repo`) |
| `src/panel.rs` | the panel and the job that reads the repository for it |
| `api` | the contract `lorewright.code-wiki`: which pages cover a file, and how each stands against its code |

It never touches the repository itself. The "Code repository" plugin does, and gives it the names of
files and commits, not what is in them. Its tests on a real repository are in
`crates/plugins/sync/tests/code_wiki.rs`.
