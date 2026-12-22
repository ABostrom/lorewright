---
components: [concept]
status: done
summary: What a plugin can bring, and how a vault switches one on or off
area: "[[Writing and using plugins]]"
see_also:
  - "[[Plugins file]]"
  - "[[lorewright plugins]]"
covers:
  - crates/plugin/src/**
verified_at: 1694191a79cb27494d0d8fdced85312450487024
---
# Plugins

## In short

A plugin can bring any of: panels, CLI commands, checker rules, traits, build steps, generator
rules, export formats, callout types, what to hide from each audience, and [[Actions]]. Each has an id and a kind (view, tool, rules or world), and is on or off
by default.

## Details

- **Switching**: Settings, Plugins in the app ([[Plugins page]]), `lorewright plugins --on a,b
  --off c`, or the [[Plugins file]] by hand. Changes apply at once: a switched-off panel closes and
  leaves the Panels menu, its commands and rules go. Switched back on, the panel returns to the tab
  it had. Map edits you hadn't saved are kept until then, while the app and the vault stay open.
- **Rules** a plugin brings start as warnings, so switching a pack on never blocks a save.
- **Traits** a plugin brings join the vault's; the vault's own file for the same trait wins.
- **World packs** bring a whole set of traits and type a vault that has no `.types/` at all
  ([[RPG world pack]]).

| Plugin | Kind | On by default | Brings |
|---|---|---|---|
| [[Graph]] | view | yes | Graph panel; `refs`, `around`, `chains` |
| [[Timeline plugin]] | view | yes | Timeline panel; `timeline`, `when`, `between`, `alive`, `date`, `dates` |
| [[Calendar plugin]] | view | yes | Calendar panel; `calendar` |
| [[Lineage]] | view | yes | Family panel; `family`; build step `kin-pairs` |
| [[Ties]] | tool | yes | `ties`, `kin`, `relation`, `path`, `sides`, `tensions` |
| [[Knowledge]] | tool | yes | Claims panel; `claims`, `lies`, `believes`, `who-knows`, `view-as`; three rules; `claim` and `account` traits |
| [[Roles]] | tool | yes | `titles` |
| [[Map plugin]] | view | yes | Map panel; build step `maps` |
| [[Generate plugin]] | tool | yes | Generate panel |
| [[Handout plugin]] | view | yes | Handout panel; `handout`, `handouts` |
| [[Print]] | tool | yes | PDFs and pictures for the plugins that ask |
| [[Export plugin]] | tool | yes | The `json` and `foundry` formats of `export` |
| [[Git and sync]] | tool | yes | keeps the vault in step with its git remote, for the next two |
| [[Publish plugin]] | tool | yes | Publish button and panel; `status`, `pull`, `publish`, `sync` |
| [[Lore rules]] | rules | yes | `alias-clash`, `self-link` |
| [[RPG world pack]] | world | no | 34 traits for a tabletop world |
| [[Task board]] | view | no | Tasks and Page tasks panels; `tasks`, `task`; two rules; the `task` trait |
