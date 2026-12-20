# Calendar

The calendar plugin turns the vault's calendar file into a calendar you can read: what weekday a
date falls on, which festival it is, where each moon is, what happened that day, and how many days
lie between two dates. It is a generic engine: every name comes from the vault, none from Lorewright.

The calendar file is the timeline's: `.lorewright/calendar.toml` (see [Timeline.md](Timeline.md)
for ages, numbering and which fields hold dates). A vault without one, or without months, gets
plain year numbers and the Calendar panel says what to add.

## The file

[`examples/calendar.toml`](examples/calendar.toml) is a whole example for a made-up world. Its
parts:

```toml
numbering = "age"              # years restart at 1 each age ("absolute": one count)
present = "2A 310 Harvest 12"  # the present day: a line on the timeline, "Present day" in the panel
weekdays = ["Firstday", "Seconday", "Thirday", "Fourthday", "Fifthday", "Restday"]
first_weekday = "Firstday"     # the weekday of year 0's first day (the first weekday if left out)

[[age]]
note = "The Second Age"        # the age's note
tag = "2A"                     # how dates write it
start = 1001                   # first and last year on the absolute count
end = 2000

[[month]]                      # in order; the days add up to the year
name = "Harvest"
days = 30

[[festival]]                   # every year on this day
name = "Harvest Fair"
month = "Harvest"
day = 15

[[moon]]                       # as many as the sky has
name = "Pale"
cycle = 29.5                   # days from one full moon to the next
full = "2A 1 Thaw 14"          # any day it was full (else the first day of year 0)
```

Without `weekdays` there are no weeks: the month view lays days out in rows of ten. Leap years,
intercalary days and months of their own outside the count are not modelled yet.

Dates are written as everywhere else: `2A 310 Harvest 15` is a day, `2A 310` a year (its first day,
where a day is needed), and `2A 310 Harvest` (in `calendar month`) a month.

## In the app

**Calendar** in the top bar's Views menu opens the panel. The month view has the weekdays across the top,
festivals in each day, a moon's phase in the corner (filled where it is lit; hover for its name),
and every note dated to that day: click one to open it. Opening a note dated to a day turns the
panel to its month. **Year** shows the months with their festivals and how many notes are dated in
each; click one to open it. **Present day** goes back to the calendar's `present`.

Only dates written to the day show on days. A note dated to a year alone belongs to the year, not
to its first day, so it stays on the timeline.

On the website (`lorewright site`) the same month and year pages are under **Calendar** in the
top bar, and a note dated to a day has a Calendar button that opens its month.

## On the command line

| Command | What |
|---|---|
| `calendar` | the calendar in a few lines: months, week, festivals, moons, present |
| `calendar day <date>` | weekday, day of the year, festivals, moon phases, notes dated that day |
| `calendar month <year> <month>` | the month as a grid (`*` festival, `+` a dated note), then what falls on it |
| `calendar year <year>` | the months, their festivals and how many notes are dated in each |
| `calendar add <date> <n> days\|weeks\|months\|years` | date maths; a month or year step keeps the day, or the month's last day |
| `calendar between <date> and <date>` | days from one to the other |

All take `--json`.

```
$ lorewright calendar day 2A 310 Harvest 15
Fourthday, 2A 310 Harvest 15  (day 106 of 180)
  festival: Harvest Fair
  Pale: new
  on this day: The Fair Riot
```
