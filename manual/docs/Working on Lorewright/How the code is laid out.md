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
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# How the code is laid out

## In short

A small core, a plugin host, plugins, and three front ends (desktop, CLI, website).

## Details

| Crate | Holds |
|---|---|
| `crates/core` (`lorewright-core`) | notes and the vault, `.types` schemas, frontmatter editing, queries, saved views, the content browser's engine, search, the checker's engine (no rules of its own), what each audience may read (`visibility`), transactions and the journal, typed accessors |
| `crates/plugin` | `Plugin`, `Info`, `Kind`, the registry and a vault's plugin switches (no UI) |
| `crates/registry` (`lorewright-registry`) | the one list of built-in plugins the CLI and the app both use, plus installed packages |
| `crates/calendar-model` (`lorewright-calendar-model`) | the calendar file, dates, day maths and the timeline's layout: a model the Timeline and Calendar plugins, the website and its browser app share |
| `crates/plugin-ui` | between the app and the panels it shows: `Host`, workspaces, background tasks |
| `crates/panel-view` | draws panels in the app |
| `crates/plugins/*` | one crate per built-in plugin; panels included. `vault-rules` holds the structural checker rules |
| `crates/plugins/*/api`, `ties/graph`, `map/data` | what a plugin offers others: its contracts (contract crates) and models. No crate but the registry links a plugin itself |
| `crates/pictures` | small copies of pictures for the website and the map panel |
| `crates/gen` (`lorewright-gen`) | the generator engine: pickers, pipelines, names, validators, fixers |
| `crates/starter` | what a new vault starts with: traits, suggestions for a folder of plain notes, and the example world |
| `crates/exchange` | `export` and `import`: what a format is given and gives back |
| `crates/dataview` | [[Dataview queries]] |
| `crates/maths` | draws `$x^2$` |
| `crates/sync`, `crates/source` | git: keeping a vault in step, and reading the code a vault documents |
| `crates/mobile`, `mobile/` | the phone app, a prototype |
| `crates/panel` | what a panel is made of, as data: widgets, events, the canvas |
| `crates/plugin-wire` | the interface packages are built against (`wit/plugin.wit`) |
| `crates/plugin-kit` | what a package's author depends on |
| `crates/plugin-host` | runs packages in wasmtime; builds, packs and fetches them |
| `packages/*`, `examples/*` | Lorewright's own plugins built as packages, and two written as somebody outside would |
| `plugins/*` | optional extras: plugins that don't come with Lorewright, published in the [[Plugin catalogue]] |
| `crates/cli` (`lorewright`) | the command line |
| `crates/app` (`lorewright-app`) | the desktop app: window, editor, search, settings, updates |
| `crates/site`, `crates/web` | `lorewright site` and the core as WebAssembly for the website |
| `bench/` | the benchmark of search methods, and its paper |

The rule for what stays in the core: notes, types, queries, transactions, the checker's engine, the
editor, the plugin host and the site. Everything else is a plugin a vault can switch
off.
