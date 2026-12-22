---
components: [panel]
status: done
summary: Every plugin, its switch for this vault, and the catalogue of more
area: "[[Writing and using plugins]]"
opens_with: Ctrl Shift X, or ☰, Plugins
dock: centre
on_web: "no"
commands:
  - "[[lorewright plugins]]"
  - "[[lorewright package]]"
covers:
  - crates/app/src/plugins_page.rs
  - crates/app/src/plugins_page/list.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Plugins page

## What it shows

- **Browse**: every plugin as a card, those here and those in the [[Plugin catalogue]], with what could
  be installed first.
- **Installed**: the ones here, with what each brings and its switch for this vault.
- **Updates**: the ones the catalogue has a newer version of, and whether the new one asks for more.
  **Update all** installs those that ask for nothing new.
- **Search and kinds**: on Browse and Installed, by words or by kind: views, rules, world packs, tools,
  exporters.
- **The side**: click a plugin to see what it adds and what it asks to do, with **Install**, **Update**,
  **Turn off**, **Remove** and **Source**. In a narrow window it is under the list.
- **Install from folder…**: a package's folder (`plugin.toml` and `plugin.wasm`), or its Rust crate's,
  which is built first ([[Packages]]). Install it again after a change.

## Using it

Installing, updating, removing and switching take effect at once: the checker, commands, traits and
export formats follow without a restart. Installs and updates show in the bottom bar's tasks.
Before a plugin is installed, a window lists what it asks to do (reading the code repository, writing
files in a folder) for you to allow. An update asks again only if it wants more than before.
