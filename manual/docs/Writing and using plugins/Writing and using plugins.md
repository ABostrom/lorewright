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
  - "[[Code wiki]]"
  - "[[Task board]]"
  - "[[System map]]"
  - "[[Conversations]]"
  - "[[Whiteboard]]"
  - "[[Beliefs]]"
  - "[[Continuity]]"
  - "[[Inventory]]"
  - "[[Storyboard]]"
  - "[[Code repository]]"
  - "[[csv-export]]"
  - "[[status-checks]]"
  - "[[search-by-meaning]]"
  - "[[lore-file]]"
  - "[[Plugin catalogue]]"
  - "[[Packages]]"
  - "[[Write a package]]"
  - "[[Plugins file]]"
  - "[[Plugins page]]"
  - "[[Plugins]]"
  - "[[Write a plugin in Rust]]"
  - "[[Write an exporter]]"
  - "[[Repository file]]"
  - "[[GM notes]]"
  - "[[Vault rules]]"
  - "[[Actions]]"
  - "[[History plugin]]"
  - "[[Tables]]"
---
# Writing and using plugins

## Overview

Lorewright is a small core (notes, traits, queries, transactions, the checker's engine,
the editor, the Outliner, Details, the content browser and the website) with everything else
plugged in. Some **plugins** come with Lorewright; anyone can write another, built as a
[[Packages|package]] that runs in a sandbox. Inside Lorewright the two are alike: their panels join the
window, their checks the checker, their commands the CLI, their traits the schema, and a vault switches
either on or off.

## Start here

- [[Plugins]]: what a plugin can bring, and switching them per vault ([[Plugins file]]).
- [[Plugins page]]: the app's page for them.
- The built-in plugins: [[Graph]], [[Timeline plugin]], [[Calendar plugin]], [[Lineage]],
  [[Ties]], [[Knowledge]], [[Roles]], [[Map plugin]], [[Generate plugin]], [[Handout plugin]],
  [[Print]], [[Export plugin]], [[Git and sync]], [[Publish plugin]], [[Lore rules]],
  [[RPG world pack]], [[Code wiki]], [[Code repository]], [[Task board]], [[Tables]],
  [[System map]], [[Conversations]], [[Whiteboard]], [[Beliefs]], [[Continuity]],
  [[Inventory]] and [[Storyboard]] (experimental).
- Your own: [[Packages]], [[Write a package]], [[Write an exporter]], [[Plugin catalogue]], and the
  examples: [[csv-export]], [[status-checks]], [[search-by-meaning]],
  [[lore-file]].
- One that comes with Lorewright: [[Write a plugin in Rust]].
