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
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Plugins page

## What it shows

- **Installed**: every plugin, with its switch for this vault. One you installed also shows its
  version, what it brings, **Update** when the catalogue has a newer one (**Update all** at the top) and
  **Remove**.
- **Browse**: the [[Plugin catalogue]], searchable, with **Install**. One built for an interface this
  Lorewright doesn't run says so.
- **Install from folder…**: a package's folder (`plugin.toml` and `plugin.wasm`), or its Rust crate's,
  which is built first ([[Packages]]). Install it again after a change.

## Using it

Installing, updating, removing and switching take effect at once: the checker, commands, traits and
export formats follow without a restart. Installs and updates show in the bottom bar's tasks.
Anything one asks for beyond the notes (reading the code repository, writing files in a folder) is
shown before you install.
