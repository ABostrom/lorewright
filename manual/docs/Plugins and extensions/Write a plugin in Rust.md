---
components: [guide]
status: done
summary: A built-in plugin with a panel, commands, rules or build steps
area: "[[Plugins and extensions]]"
audience: developer
uses:
  - "[[Plugins]]"
  - "[[Build from source]]"
---
# Write a plugin in Rust

## Before you start

Built-in plugins live in the Lorewright repository ([[Build from source]]). For anything you'd
share without a new Lorewright release, write an extension instead ([[Write an extension]]).

## Steps

1. **Make the crate**: `crates/plugins/<name>`, with a `ui` feature for its panel (copy
   `crates/plugins/graph/Cargo.toml`).
2. **Logic without UI** in `lib.rs`: it takes a `&Vault` and returns data, so the CLI and the web
   build can use it.
3. **Implement `Plugin`** (`crates/plugin`): `info()` (id, name, about, kind, on by default) and any
   of:

   | Hook | Brings |
   |---|---|
   | `commands()` | `lorewright <name>` commands: name, about, `run(vault, words)` |
   | `check_rules()` | checker rules (`lorewright_core::check::Rule`); a vault can set their levels |
   | `types()` | traits, as `.types` file text (`include_str!`) |
   | `build_steps()` | steps for `lorewright build`, each with name, parts, about and `run` |
   | `exporters()` | export formats |
   | `actions()` | [[Actions]]: `id`, `label`, `about`, `when` (which notes it fits), `run(&ActionCx, &mut Ops)` returning a line saying what it did |
   | `callouts()` | callout types it gives meaning to: name, label, colour, Lucide icon |
   | `hides()` | a function from a body to the lines an audience mustn't read: `Hidden { lines, from }`, with `from` = `Trust::Public`, `Shared` (the players) or `Full` (the GM) (`lorewright_core::visibility::blocks` finds callouts and sections to choose from) |
   | `contracts()` | what it does for other plugins, as plain data |
   | `jobs()` | long work its panels start, with progress and a stop button |
   | `needs()` | folders of the vault it uses besides the notes |

4. **A panel**: under `ui`, `UiPlugin::views()` returns a `ViewSpec` per panel. The panel name in
   it is how saved layouts find it: never rename it. Its `slots` place it in the built-in
   workspaces, and `UiPlugin::workspaces()` brings workspaces of your own. The panel talks only to the `Host`: `vault`,
   `root`, `schema`, `current`, `open_note`, `reload_from_disk`, `subscribe`, `trait_colour`,
   `hand`/`take` (pass a query to another view), `share`/`shared` (values views share by type,
   like the map's last clicked point), and `run` (one checked, undoable change). Long jobs report to the bottom bar with
   `lorewright_plugin_ui::tasks`.
5. **Register it** in the workspace and in `crates/registry`: its dependency (and its `ui` feature
   in the registry's `ui` list) and one line in `list()`: `Panels(&X)` if it has panels, `Plain(&X)`
   if not. The CLI and the app both take their plugins from there.
6. **Document it** here: a plugin note in [[Plugins and extensions]], and its panels, commands and
   rules as notes of their own, linked to it.
