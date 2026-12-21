---
components: [command]
status: done
summary: "The world's calendar and date maths"
area: "[[The command line]]"
plugin: "[[Calendar plugin]]"
usage: "lorewright calendar [day <date> | month <year> <month> | year <year> | add <date> <n> days|weeks|months|years | between <date> and <date>]"
group: time
writes: "no"
in_app: "[[Calendar]]"
see_also:
  - "[[Calendar file]]"
  - "[[Set up a calendar]]"
---
# lorewright calendar

The world's calendar and date maths.

## Usage

%% help: start %%
`lorewright calendar [day <date> | month <year> <month> | year <year> | add <date> <n> days|weeks|months|years | between <date> and <date>]`

With no arguments: the calendar's months, weeks, festivals and moons.
Subcommands:
  day <date>                  weekday, festivals, moon phases and events on a day
  month <year> <month>        a month grid
  year <year>                 the year's months, festivals and how many events each holds
  add <date> <n> <unit>       a date n days|weeks|months|years later (negative n goes back)
  between <date> and <date>   days between two dates
A date is written in the world's form (as `lorewright when` prints it) or names a dated note.
%% help: end %%

## Examples

```
lorewright calendar
lorewright calendar day 2A 310 Harvest 15
lorewright calendar month 2A 310 Harvest
lorewright calendar add "2A 310 Harvest 15" 40 days
lorewright calendar between "2A 310 Thaw 1" and "2A 310 Harvest 15"
```

## Notes

See [[Calendar file]], [[Set up a calendar]].
