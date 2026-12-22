---
components: [guide]
status: done
summary: A built-in plugin with a panel, commands, rules or build steps
area: "[[Writing and using plugins]]"
audience: developer
uses:
  - "[[Plugins]]"
  - "[[Build from source]]"
---
# Write a plugin in Rust

## Before you start

Built-in plugins live in the Lorewright repository ([[Build from source]]). For anything you'd
share without a new Lorewright release, write a package instead ([[Write a package]]).

## Steps

1. **Make the crate**: `crates/plugins/<name>` (copy `crates/plugins/graph/Cargo.toml`).
2. **Logic first**, in `lib.rs`: it takes a `&Vault` and returns data, so the CLI and the web build can
   use it.
3. **Implement `Plugin`** (`crates/plugin`): `info()` (id, name, about, kind, on by default) and any
   of:

   | Hook | Brings |
   |---|---|
   | `panels()` | panels, each a `PanelSpec` |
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

4. **A panel** is plain data: it is handed events and answers with what to show, and Lorewright draws it.
   `docs/Panels.md` in the repository has the widgets, the canvas and the test driver. Its `role` is how
   saved layouts find it: never rename it. Its `slots` place it in the built-in workspaces.
5. **Register it** in the workspace and in `crates/registry` (its dependency and one line in `list()`), and
   add a crate for it in `packages/`. The CLI and the app both take their plugins from there.
6. **Document it** here: a plugin note in [[Writing and using plugins]], and its panels, commands and
   rules as notes of their own, linked to it.
