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

These come with Lorewright, switched on:

| Plugin | Kind | Brings |
|---|---|---|
| [[Outliner]], [[Details]], [[Content Browser]] | view | the panels at the left, right and bottom |
| [[Vault rules]] | rules | the structural checks: broken links, one-way links, wrong kinds of target |
| [[Lore rules]] | rules | `alias-clash`, `self-link` |
| [[Map plugin]] | view | Map panel; `maps`, `here`, `trace`; build step `maps` |
| [[Timeline plugin]] | view | Timeline panel; `timeline`, `when`, `between`, `alive`, `date`, `dates` |
| [[Calendar plugin]] | view | Calendar panel; `calendar` |
| [[Lineage]] | view | Family panel; `family`; build step `kin-pairs` |
| [[Ties]] | tool | `ties`, `kin`, `relation`, `path`, `sides`, `tensions` |
| [[Graph]] | view | Graph panel; `refs`, `around`, `chains`, `find` |
| [[Knowledge]] | tool | Claims panel; `claims`, `lies`, `believes`, `who-knows`, `view-as`; three rules; `claim` and `account` traits |
| [[GM notes]] | rules | keeps "Behind the screen" away from players and the public |
| [[Roles]] | tool | `titles` |
| [[Generate plugin]] | tool | Generate panel; `gen` |
| [[Handout plugin]], with [[Print]] | view | Handout panel; `handout`, `handouts`; PDFs and pictures |
| [[Exports\|Export]] and [[Import from Notion, LegendKeeper or Word\|import]] | tool | `export` and `import`, and the formats they know |
| [[Website]] | tool | `site` |
| [[Publish plugin]], with [[Git and sync]] | tool | Publish button and panel; `status`, `pull`, `publish`, `sync`, `settle` |
| [[Code repository]] | tool | tells other plugins about the code a vault documents |

And these switched off, for you to try:

| Plugin | Kind | Brings |
|---|---|---|
| [[RPG world pack]] | world | 34 traits for a tabletop world |
| [[Code wiki]] | world | for a wiki about a codebase: which code a page covers, and whether it has moved on |
| [[Task board]] | view | experimental: tasks as cards on a board; Tasks and Page tasks panels; `tasks`, `task`; two rules; the `task` trait |
| [[System map]] | view | experimental: a project's systems and what each uses, drawn from its notes; System map panel; `systems`; three rules; the `system` trait |
| [[Conversations]] | view | experimental: branching conversations, who hears each line and what they learn; Conversation panel; `conversations`, `conversation`; five rules; the `conversation` trait |
| [[Beliefs]] | view | experimental: each person's beliefs, doubts and lies in a grid, and the vault as one of them knows it; Beliefs panel; `knowledge`, `knows`, `stance` |
| [[Continuity]] | rules | experimental: checks for dates and links that contradict each other, such as somebody at an event after their death; [[Continuity file]] |
| [[Inventory]] | view | experimental: the items and goods of people, groups and places, with each item's history; Inventory panel; `inventory`, `move-item`; the `item` trait |
| [[Storyboard]] | view | experimental: stories as threads, chapters and scenes, with the lore each scene needs; Storyboard and Context panels; `stories`, `story`; the `story`, `story-thread` and `story-scene` traits |
| [[Whiteboard]] | view | experimental: a free canvas for notes, cards and arrows, as `.canvas` files; Whiteboard panel; `whiteboards`, `whiteboard`; a rule for cards of missing files |
| [[Tables]] | view | experimental: notes in a table, edited like a spreadsheet; Tables panel, and tables inside notes |
| [[Diagrams]] | tool | experimental: draws the flowcharts and sequence diagrams in `mermaid` blocks |
| [[History plugin\|Note history]] | tool | experimental: every saved version of a note, from git |
| `map-ink` | view | experimental: the vault's maps drawn in ink on parchment, to use in place of the Map plugin |
| `claim-tools` | tool | experimental: right-click selected words to make them a claim, a secret or an open question |
| `stamp` | tool | experimental: keeps each note's `updated:` date current |
| `writing-aids` | tool | experimental: dice tables, and callout types offered as you type |
| `widget-gallery` | tool | experimental: every widget a panel can use, for people writing panels |

`lorewright plugins` lists the ones your copy has. More are in the [[Plugin catalogue]].
