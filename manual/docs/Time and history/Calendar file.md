---
components: [file]
status: done
summary: ".lorewright/calendar.toml: ages, months, weekdays, festivals, moons, which fields are dates"
area: "[[Time and history]]"
path: .lorewright/calendar.toml
format: toml
plugin: "[[Timeline plugin]]"
written_by: you
see_also:
  - "[[Set up a calendar]]"
covers:
  - crates/plugins/timeline/src/**
  - crates/calendar-model/src/**
  - crates/plugins/calendar/src/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Calendar file

## What it holds

Everything about how the world counts time. Optional: without it, ages come from the age notes
and dates are plain year numbers. The [[Timeline plugin]] and the [[Calendar plugin]] both read it.

## Format

```toml
numbering = "age"              # years restart at 1 each age; "absolute" is one count (default)
present = "2A 310 Harvest 12"  # the present day
weekdays = ["Firstday", "Seconday", "Thirday", "Fourthday", "Fifthday", "Restday"]
first_weekday = "Firstday"     # the weekday of year 0's first day

[[age]]
note = "The Second Age"        # the age's note
tag = "2A"                     # how dates write it
start = 1001                   # first and last year on the absolute count (else from the note)
end = 2000
# vague = true                 # order only, never years

[[month]]                      # in order; their days add up to the year
name = "Harvest"
days = 30

[[festival]]                   # every year on this day
name = "Harvest Fair"
month = "Harvest"
day = 15

[[moon]]
name = "Pale"
cycle = 29.5                   # days from one full moon to the next
full = "2A 1 Thaw 14"          # any day it was full

[fields]                       # which fields hold what (these are the defaults)
start = ["date", "start", "year", "born", "founded", "aat-event-start-date", "era_of_birth", "era_founded", "founded_era"]
end = ["end", "died", "dissolved", "fell", "aat-event-end-date", "era_of_death", "era_dissolved"]
era = ["era"]
part_of = ["part_of"]
after = ["caused_by", "after"]
before = ["caused", "before"]
place = ["location", "inside", "province", "continent", "region"]
group = ["affiliation", "controlled_by", "society", "held_within", "participants"]
age_trait = "era"
event_traits = ["event"]
people_traits = ["character"]
```

Without `weekdays` there are no weeks, and the month view lays days out in rows of ten. Leap years,
intercalary days and months outside the count are not modelled yet.

## Example

A whole example calendar for a made-up world is in the Lorewright repository at
`docs/examples/calendar.toml`.
