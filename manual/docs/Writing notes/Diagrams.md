---
components: [concept]
status: done
summary: Flowcharts and sequence diagrams from a `mermaid` block, drawn as you type
area: "[[Writing notes]]"
see_also:
  - "[[Family panel]]"
  - "[[Switching from another Markdown app]]"
  - "[[Pictures and embeds]]"
covers:
  - crates/plugins/diagrams/**
  - crates/drawing/**
---
# Diagrams

## In short

A `mermaid` block in a note is drawn as a picture in Preview, Live and Split modes, on the website, in
exports and in handouts, in the theme's own colours. It is the same block GitHub and other Markdown apps draw, so
nothing in the note is Lorewright's own.

The Diagrams plugin does it. It is experimental and off until you switch it on in [[Plugins page]], or
with `lorewright plugins --on diagrams`.

## Details

- **Flowcharts** (`flowchart` or `graph`): every direction, the box shapes, groups (`subgraph`), the kinds
  of line and arrow with words on them, and colours from `style`, `classDef` and `linkStyle`.
- **Sequence diagrams** (`sequenceDiagram`): participants and actors, the kinds of arrow, notes, `loop`,
  `alt`, `opt`, `par`, `critical`, `break`, `rect` and `box`, who is busy (`activate`, or `+` and `-`), and
  `autonumber`.
- **Links**: a box with the class `internal-link` opens the note it is named after. A
  click opens it, and Ctrl (Cmd on a Mac) opens it in a new tab. `click Mill "https://..."` makes a box open
  a web page.
- **A name and a description**: only the first line of a linked box is the note's name, so
  `Mill["Millford Mill<br>grinds flour"]` opens Millford Mill. Don't break the name itself with `<br>`: a long
  one wraps by itself.
- **In Live mode** a click anywhere else on the picture shows its text to edit.
- **Too wide** for the page, a picture is made smaller, though never so small that its words can't be
  read: then it scrolls sideways.
- A block that can't be read stays as text, with a line under it that says which line of it is wrong.

The other kinds Mermaid has aren't drawn yet, and say so under the block: class, state, entity
relationship, requirement, block, architecture and C4 diagrams, Gantt, pie, quadrant, XY, radar, Sankey
and packet charts, mind maps, timelines, user journeys, git graphs, kanban boards, treemaps and ZenUML.

Some details differ from Mermaid's own picture. A `direction` inside a group is not followed, a shape
written `@{ shape: ... }` that has no bracket form is a plain box, and someone made or ended part of the
way down a sequence has a line all the way. Renaming a note doesn't change its name in a diagram.

## What the public sees

`%% comments %%` in a diagram never reach the website, exports or handouts. A box that links to a note
the public can't see keeps its words and loses its link, as a link in the text does
([[Hiding from the public]]). Editing a note on the website shows a diagram as text until the site is
built again.

## Examples

````
```mermaid
flowchart LR
  Mill[Millford Mill] -->|grain| Toll{Toll paid?}
  Toll -->|yes| Barn[(Granary)]
  Toll -.->|no| Gaol[The Gaol]
  class Mill,Gaol internal-link
```
````

````
```mermaid
sequenceDiagram
  actor W as Warden
  W->>+Miller: Where is the grain?
  Miller-->>-W: Gone down river
```
````
