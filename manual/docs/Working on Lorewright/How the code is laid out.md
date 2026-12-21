---
components: [concept]
status: done
summary: The crates and what each holds
area: "[[Working on Lorewright]]"
see_also:
  - "[[Plugins]]"
  - "[[Write a plugin in Rust]]"
covers:
  - Cargo.toml
verified_at: f77f4377083936e36476d387503a5118ab82b652
---
# How the code is laid out

## In short

A small core, a plugin host, plugins, and three front ends (desktop, CLI, website).

## Details

| Crate | Holds |
|---|---|
| `crates/core` (`lorewright-core`) | notes and the vault, `.types` schemas, frontmatter editing, queries, saved views, the content browser's engine, search, the checker and its structural rules, transactions and the journal, typed accessors |
| `crates/plugin` | `Plugin`, `Info`, `Kind`, the registry and a vault's plugin switches (no UI) |
| `crates/plugin-ui` | how a plugin adds a panel: `Host`, `ViewSpec`, background tasks |
| `crates/plugins/*` | one crate per built-in plugin; panels behind a `ui` feature |
| `crates/gen` (`lorewright-gen`) | the generator engine: pickers, pipelines, names, validators, fixers |
| `crates/build` (`lorewright-build`) | map files, nested maps, place maps, region fill, tracing |
| `crates/extension-api` | what extension authors depend on: the WIT, `Extension`, `vault` functions |
| `crates/extension-host` | wasmtime, budgets, manifests, install folders, extensions as plugins |
| `crates/cli` (`lorewright`) | the command line |
| `crates/app` (`lorewright-app`) | the desktop app: window, editor, Outliner, Details, content browser, settings, updates |
| `crates/site`, `crates/web` | `lorewright site` and the core as WebAssembly for the website |

The rule for what stays in the core: notes, types, queries, transactions, structural rules, the
editor and its panels, the plugin host and the site. Everything else is a plugin a vault can switch
off.
