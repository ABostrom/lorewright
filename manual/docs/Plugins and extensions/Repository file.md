---
components: [file]
status: done
summary: ".lorewright/repo.toml: where the code is, for a wiki that documents a codebase"
area: "[[Plugins and extensions]]"
path: .lorewright/repo.toml
format: toml
written_by: you
see_also:
  - "[[code-wiki]]"
covers: crates/extension-host/src/**
verified_at: 69bbf1b9acb57c3b190bd16c5923dc5f363d9502
---
# Repository file

## What it holds

The code repository an extension with the `repo` capability reads. Without it, that is the git
repository holding the vault.

## Format

```toml
root = "../.."    # from the vault's root
```

## Example

This manual's: `root = ".."`, the Lorewright repository round the `manual` folder.
