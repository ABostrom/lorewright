# Code wiki

For a wiki that documents a codebase (an engineering wiki kept beside a game or app). Each page
says which code it describes and which commit it was last checked against:

```yaml
---
title: Ball and flight
covers:
  - Source/Ball/**
  - Config/Tags/*.ini
verified_at: 7800a5600
---
```

The checker then reports:

| Finding | When |
|---|---|
| page behind its code | covered files that differ between `verified_at` and the commit checked out (names up to five) |
| covers matches no file | a glob names nothing: the code moved and the page didn't |
| verified_at is not a commit | the stamp names no commit in the repository |

Commands:

```
lorewright pages <file>...        # which pages cover these files (paths from the repository's root)
lorewright uncovered <folder>...  # source files (.h .hpp .cpp .inl .cs .ini .py) no page covers
lorewright stale                  # every page behind its code, with the files
```

Globs: `*` within a folder, `**` across folders, `?` one character, from the repository's root.

## Setting up a wiki

The wiki is opened in Lorewright as its own vault. Three small files in its `.lorewright/`:

```toml
# repo.toml: where the code is, when the wiki is its own repository inside it
root = "../.."
```

```toml
# rules.toml: wiki pages don't list components
no-components = "off"
```

It reads the code through the `repo` capability: file names and git history, read-only. It
never reads file contents, and git runs with literal paths (no globs or `:(magic)` from the
extension).
