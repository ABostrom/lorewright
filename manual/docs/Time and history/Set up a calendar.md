---
components: [guide]
status: done
summary: Write down the world's months, weekdays, festivals and moons
area: "[[Time and history]]"
audience: writer
uses:
  - "[[Calendar file]]"
  - "[[Calendar]]"
  - "[[lorewright calendar]]"
---
# Set up a calendar

## Steps

1. Create `.lorewright/calendar.toml` ([[Calendar file]]). Start with the ages and `numbering`.
2. Add the months in order, with their days. Add `weekdays` if the world has weeks.
3. Add festivals (a month and a day) and moons (a cycle in days and one day it was full).
4. Set `present`.
5. Open the [[Calendar]] panel, or try the command line (these
   dates are the example world's):

   ```
   lorewright calendar
   lorewright calendar day 212 Stormgate 15
   lorewright calendar month 212 Stormgate
   lorewright calendar add "212 Stormgate 15" 40 days
   lorewright calendar between "212 Stormgate 15" and "215 Lambing 1"
   ```

6. Date notes to the day (`date: 212 Stormgate 15`) and they appear on it.
