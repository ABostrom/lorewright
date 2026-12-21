---
components: [command]
status: done
summary: "Dated notes in order (ages, events, lives), in the world's own dates"
area: "[[The command line]]"
plugin: "[[Timeline plugin]]"
usage: "lorewright timeline"
group: time
writes: "no"
in_app: "[[Timeline]]"
see_also:
  - "[[Dates]]"
  - "[[Date your history]]"
---
# lorewright timeline

Dated notes in order (ages, events, lives), in the world's own dates.

## Usage

%% help: start %%
```text
Dated notes in order (ages, events, lives), in the world's own dates

Usage: lorewright timeline [OPTIONS]

Options:
      --where <WHERE>  Only notes this query matches
      --from <FROM>    From this date or note
      --to <TO>        Up to this date or note
```
%% help: end %%

## Examples

```
lorewright timeline
lorewright timeline --where event --from "2A 1" --to "2A 999"
```

## Notes

See [[Dates]], [[Date your history]].
