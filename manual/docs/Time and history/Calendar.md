---
components: [panel]
status: done
summary: The world's own months, weekdays, festivals and moons, with dated notes on their days
area: "[[Time and history]]"
plugin: "[[Calendar plugin]]"
opens_with: ☰, Panels, Calendar
dock: centre
on_web: "yes"
commands:
  - "[[lorewright calendar]]"
covers:
  - crates/plugins/calendar/src/**
  - crates/calendar-model/src/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Calendar

## What it shows

**Month**: the weekdays across the top, festivals in their days, each moon's phase in the corner
(hover for its name), and every note dated to that day. **Year**: the months with their festivals
and how many notes are dated in each.

## Using it

- Click a dated note to open it. Opening a note dated to a day turns the panel to its month.
- **Present day** goes back to the calendar's `present`.
- Only dates written to the day show on days; a note dated to a year stays on the [[Timeline]].
- A vault with no calendar file, or one without months, sees what to add instead
  ([[Set up a calendar]]).

On the website, the same month and year pages are under **Calendar**, and a note dated to a day
has a Calendar button.
