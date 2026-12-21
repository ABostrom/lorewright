---
components: [file]
status: done
summary: "extension.toml: an extension's id, what it brings and what it asks for"
area: "[[Plugins and extensions]]"
path: extension.toml (in the extension's folder)
format: toml
written_by: you
see_also:
  - "[[Write an extension]]"
covers:
  - crates/extension-host/src/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Extension manifest

## What it holds

Who the extension is, what kind, and each check, command and exporter it answers.

## Format

```toml
id = "my-extension"          # lowercase letters, digits, hyphens
name = "My extension"
version = "0.1.0"
schema_version = 1
authors = ["You <you@example.com>"]
description = "One line on what it does"
repository = "https://github.com/you/my-extension"
kind = "rules"               # view, rules, world or tool
capabilities = []            # e.g. ["repo"]

[checks.empty-canon]
kind = "canon note with no text"
level = "warning"

[commands.stubs]
about = "stubs [<trait>]: the notes still marked as stubs"
help = "Arguments:\n  [<trait>]  only notes with this trait"   # optional: the rest of --help

[exporters.csv]
about = "one CSV file per trait"

[actions.mark-draft]           # an undoable change: answered by Extension::run_action
label = "Mark as a draft"
about = "set status to draft: it has outgrown being a stub"
traits = []                    # offered only on notes with one of these traits (empty: any)
selection = false              # offered only with text selected
```

Traits go beside it in `types/*.toml`, written like a vault's `.types` files.
