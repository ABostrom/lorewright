---
components: [panel]
status: done
summary: Every plugin and extension, its switch for this vault, and the extension catalogue
area: "[[Plugins and extensions]]"
opens_with: Ctrl Shift X, or ☰, Plugins
dock: centre
on_web: "no"
commands:
  - "[[lorewright plugins]]"
  - "[[lorewright extension]]"
covers:
  - crates/app/src/plugins_page.rs
verified_at: 2793690e997949c83185a6435d4d0e14761a9391
---
# Plugins page

## What it shows

- **Installed**: every plugin, built in or extension, with its switch for this vault. Extensions
  also show their version, what they bring, **Update** when the catalogue has a newer one
  (**Update all** at the top) and **Remove** (a dev extension is only unloaded; its folder stays).
- **Browse**: the [[Extension catalogue]], searchable, with **Install**. An extension built for an
  API this Lorewright doesn't run says "Needs a newer Lorewright".
- **Install from folder…**: a folder with Rust code is built and loaded from there (a dev
  extension); a built folder (`extension.toml` + `extension.wasm`) is copied in.

## Using it

Installing, updating, removing and switching take effect at once: the checker, commands, traits and
export formats follow without a restart. Installs and updates show in the bottom bar's tasks.
Anything an extension asks for beyond reading notes (such as reading the code repository) is shown
before you install.
