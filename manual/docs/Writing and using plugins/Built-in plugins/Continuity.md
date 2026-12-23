---
components: [plugin]
status: done
area: "[[Writing and using plugins]]"
id: continuity
crate: crates/plugins/continuity
kind: rules
default: "off"
panels: []
commands: []
rules:
  - "[[End before start]]"
  - "[[Wrong era]]"
  - "[[Cause after effect]]"
  - "[[Outside its event]]"
  - "[[Participant dates]]"
  - "[[Two places at once]]"
  - "[[Family dates]]"
  - "[[No overlap]]"
  - "[[Holder dates]]"
  - "[[Two holders at once]]"
  - "[[Living status]]"
  - "[[Custom date rule]]"
files:
  - "[[Continuity file]]"
build_steps: []
traits: []
summary: "Checks for dates and links that contradict each other: lives, events, families and titles"
covers:
  - crates/plugins/continuity/**
  - crates/calendar-model/src/timeline/limits.rs
verified_at: cd41f8dbe96bd4debdb73b16780c058d5529a573
---
# Continuity

## What it does

Adds checker rules for dates and links that contradict each other. It is experimental: still being tried out. Its
findings are in the [[Problems]] panel and in `lorewright check`, all as warnings.

| Rule | Finds |
|---|---|
| [[End before start]] | a death before a birth, an end before a start |
| [[Wrong era]] | a date outside the age the note names |
| [[Cause after effect]] | an event before what caused it |
| [[Outside its event]] | a battle outside its war |
| [[Participant dates]] | somebody at an event after their death or before their birth |
| [[Two places at once]] | somebody at two events on one day, in different places |
| [[Family dates]] | a child older than a parent |
| [[No overlap]] | friends, partners or members who never lived at the same time |
| [[Holder dates]] | a title held by somebody not alive |
| [[Two holders at once]] | two people with one title at the same time |
| [[Living status]] | somebody marked as living who has died |
| [[Custom date rule]] | the vault's own rules |

## Dates it isn't sure of

A rule reports only what can't be true however the dates are read. It reads dates as the timeline does ([[Dates]]).

- A missing date, or one it can't read, is never a problem.
- `450` is any day of that year, so a death and an event in one year can both be right.
- Rough dates (`c. 450`, `400s`, `late 2A`) are given room on both sides: ten years, or half their own length if that is
  more.
- An age without years is only before or after another age, and only if the [[Calendar file]] or the ages' own
  `followed_by` and `preceded_by` say so.
- `before [[The Siege]]` says that it was before the siege and nothing more.

## Settings

On the Settings page, or with `lorewright settings continuity`:

| Setting | Default |
|---|---|
| `participants`: fields of an event that link who took part | `participants` |
| `overlap`: fields that link two notes whose dates must overlap | `spouse, partners, friends, rivals, affiliation, house` |
| `holders`: a title's list of holders | `holders` |
| `current-holder`: a title's holder in the present day | `current_holder` |
| `status`: whether somebody is living or deceased | `living_status` |
| `undead`: statuses of people still active after they die | `undead` |
| `parent-age`: the least age of a parent, in years | `1` |
| `skip`: a query for notes to leave out, such as `tags == time-traveller` | empty |

Which fields hold dates, ages, causes and places is in the [[Calendar file]], under `[fields]`. Each rule can be switched
off or made an error in the [[Rules file]], and a vault adds its own in the [[Continuity file]].

## Switching it off

It is off by default:

```
lorewright plugins --on continuity
lorewright check
```

Switched off again, its rules go. It never writes to a note except for a fix you pick.
