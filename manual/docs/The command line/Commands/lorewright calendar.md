---
components: [command]
status: done
summary: "The world's calendar and date maths"
area: "[[The command line]]"
plugin: "[[Calendar plugin]]"
usage: "lorewright calendar [day <date> | month <year> <month> | year <year> | add <date> <n> days|weeks|months|years | between <date> <date>]"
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
```text
lorewright calendar calendar [day <date> | month <year> <month> | year <year> | add <date> <n> days|weeks|months|years | between <date> <date>]: the world's calendar and date maths
```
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
