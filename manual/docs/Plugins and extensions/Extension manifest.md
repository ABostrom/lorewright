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
covers: crates/extension-host/src/**
verified_at: 69bbf1b9acb57c3b190bd16c5923dc5f363d9502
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

[exporters.csv]
about = "one CSV file per trait"
```

Traits go beside it in `types/*.toml`, written like a vault's `.types` files.
