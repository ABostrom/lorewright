---
components: [concept]
status: done
summary: "11500, 2A 450, 2A late, c. 450, before an event: how dates are written and read"
area: "[[Time and history]]"
see_also:
  - "[[Calendar file]]"
  - "[[lorewright when]]"
covers:
  - crates/plugins/timeline/src/**
  - crates/calendar-model/src/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Dates

## In short

A note's date is its `date:` field (and `end:` for a span); people use `born:` and `died:`;
factions and places `founded:` and `dissolved:`. Which fields count is set in the
[[Calendar file]].

## Details

| Written | Means |
|---|---|
| `11500` | that year on the one absolute count |
| `2A 450`, `450 2A` | year 450 of the age tagged `2A` (tags come from the calendar file) |
| `2A 450 Harvest 14` | a day, once the calendar has months |
| `2A late`, `2A early`, `2A mid` | the last, first or middle third of the age: a soft bar |
| `2A 400s`, `11500s` | a century or a decade: a soft bar |
| `c. 450`, `around 450` | roughly: a soft bar a little either side |
| `[[The Second Age]]` | somewhere in that age, no year |
| `before [[X]]`, `after [[X]]` | just before or after X, and it moves when X does |
| `during [[X]]` | inside X's span |

- An event with only an `era:` sits somewhere in that age. An event with `part_of:` (a battle in a
  war) nests inside its parent.
- A Timelines plugin's `aat-event-start-date` and `aat-event-end-date` are read as plain years;
  `lorewright dates migrate` copies them into `date` / `end` in world form.
- Different tellings of when something happened are drawn as ghosts beside the mark
  ([[Claims and truth]]).

## Examples

In the example world, which counts its years in one long run:

```
lorewright when "The Drowning"
lorewright date set "The Drowning" "212 Stormgate 15"
lorewright between 94 212 --where event
lorewright alive 212 --where 'affiliation contains [[Tidewardens]]'
```
