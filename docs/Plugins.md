# Plugins

Lorewright is a small core with features plugged into it. The core keeps notes, types,
transactions, the editor and the plugin host. Views, rule packs, world packs and tools are
plugins: Rust crates compiled and linked into Lorewright. There is no runtime loading yet; a
sandboxed runtime (WASM) could wrap the same traits later for plugins other people write.

## The pieces

| Crate | What it holds |
|---|---|
| `crates/plugin` (`lorewright-plugin`) | `Plugin`, `Info`, `Kind`, the `Plugins` registry and a vault's `Settings`. No UI, so the CLI and the web build can use it. |
| `crates/plugin-ui` (`lorewright-plugin-ui`) | How a plugin adds a panel: the `Host` a view talks to, `ViewSpec`, `MadeView`, `UiPlugin`. |
| `crates/plugins/<name>` | One plugin each. Its headless part is always built; its panel sits behind a `ui` feature. |
| `crates/app/src/plugins.rs` | The list of plugins built into the app, and `LoreHost`, the app's side of `Host`. |

## Switching plugins per vault

A vault switches plugins in `.lorewright/plugins.toml`. A plugin the file doesn't mention keeps
its default; an id no plugin has is logged as a likely typo.

```toml
[plugins]
graph = false
```

A switched-off view loses its title-bar button and its Window menu entry, and its tab closes.

## Writing a view plugin

1. Make `crates/plugins/<name>` with a `ui` feature (copy `crates/plugins/graph/Cargo.toml`).
2. Put the logic with no UI in `lib.rs`: it takes a `&Vault` (or notes) and returns data.
3. Implement `Plugin` (its `Info`) and, under `ui`, `UiPlugin::views()` returning one `ViewSpec`
   per panel. The panel name in a `ViewSpec` is how saved layouts find it: never rename it.
4. The panel itself is an ordinary gpui panel that only uses the `Host`: `vault`, `schema`,
   `current`, `open_note`, `subscribe` (vault opened, note opened or saved, files reloaded) and
   `trait_colour`.
5. Add the crate to the workspace and to `with_views()` in `crates/app/src/plugins.rs`.

## Rules and world packs

`Plugin::add_rules` adds generators, validators and fixers to a generator run (see
[Generators](Generators.md)). More hooks arrive with the plugins that need them: checker rules,
types bundles, CLI commands and build steps.

## Moving features out of the core

One at a time, each as its own change:

| Feature | Kind | State |
|---|---|---|
| Graph | view | moved (the first plugin) |
| Timeline | view | after the timeline rewrite lands; its `core::timeline` moves with it |
| Lineage | view | built as a plugin (`crates/plugins/lineage`): tree, kin, tensions (the CLI's tracing is `core::kin`) |
| Knowledge, calendars | view | new: built as plugins from the start |
| Checker rules, naming rules, map rules | rules | needs a checker hook |
| Qualities, professions, class and ranks, the RPG template bundle | world | needs a types hook |
| Build/cook, site export, exports, handouts | tool | needs CLI and build-step hooks |
| Publish and pull (git) | tool + view | after the tool hooks |
| Map | view | last: the biggest, and the multi-map work is in flight |
