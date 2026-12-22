---
components: [area]
status: done
summary: Every built-in plugin, switching them per vault, and writing your own
order: 11
pages:
  - "[[Calendar plugin]]"
  - "[[Export plugin]]"
  - "[[Generate plugin]]"
  - "[[Graph]]"
  - "[[Handout plugin]]"
  - "[[Print]]"
  - "[[Knowledge]]"
  - "[[Lineage]]"
  - "[[Lore rules]]"
  - "[[Map plugin]]"
  - "[[Git and sync]]"
  - "[[Publish plugin]]"
  - "[[RPG world pack]]"
  - "[[Roles]]"
  - "[[Ties]]"
  - "[[Timeline plugin]]"
  - "[[code-wiki]]"
  - "[[csv-export]]"
  - "[[status-checks]]"
  - "[[Extension catalogue]]"
  - "[[Extension manifest]]"
  - "[[Extensions]]"
  - "[[Packages]]"
  - "[[Write a package]]"
  - "[[Plugins file]]"
  - "[[Plugins page]]"
  - "[[Plugins]]"
  - "[[Write a plugin in Rust]]"
  - "[[Write an exporter]]"
  - "[[Write an extension]]"
  - "[[Repository file]]"
  - "[[GM notes]]"
  - "[[Vault rules]]"
  - "[[Actions]]"
  - "[[History plugin]]"
---
# Plugins and extensions

## Overview

Lorewright is a small core (notes, traits, queries, transactions, the checker's engine,
the editor, the Outliner, Details, the content browser and the website) with everything else
plugged in. **Plugins** are built into the app; **extensions** are plugins anyone can write,
compiled to WebAssembly and run sandboxed. Inside Lorewright the two are alike: their checks join
the checker, their commands the CLI, their traits the schema, and a vault switches either on or
off.

## Start here

- [[Plugins]]: what a plugin can bring, and switching them per vault ([[Plugins file]]).
- [[Plugins page]]: the app's page for both.
- The built-in plugins: [[Graph]], [[Timeline plugin]], [[Calendar plugin]], [[Lineage]],
  [[Ties]], [[Knowledge]], [[Roles]], [[Map plugin]], [[Generate plugin]], [[Handout plugin]],
  [[Print]], [[Export plugin]], [[Git and sync]], [[Publish plugin]], [[Lore rules]], [[RPG world pack]].
- Your own: [[Packages]] and [[Write a package]].
- The older kind: [[Extensions]], [[Write an extension]], [[Write an exporter]], [[Extension catalogue]], and the
  examples: [[status-checks]], [[csv-export]], [[code-wiki]].
- In Rust, inside the repository: [[Write a plugin in Rust]].
