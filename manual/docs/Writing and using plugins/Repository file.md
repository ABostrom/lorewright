---
components: [file]
status: done
summary: ".lorewright/repo.toml: where the code is, for a wiki that documents a codebase"
area: "[[Writing and using plugins]]"
path: .lorewright/repo.toml
format: toml
written_by: you
see_also:
  - "[[Code wiki]]"
covers:
  - crates/sync/src/repo.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
plugin: "[[Code repository]]"
---
# Repository file

## What it holds

The code repository that [[Code wiki]] and plugins like it read, through [[Code repository]]. Without it, that is the git
repository holding the vault.

## Format

```toml
root = "../.."    # from the vault's root
```

## Example

This manual's: `root = ".."`, the Lorewright repository round the `manual` folder.
