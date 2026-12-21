---
components: [command]
status: done
summary: "Dated notes in order (ages, events, lives), in the world's own dates"
area: "[[The command line]]"
plugin: "[[Timeline plugin]]"
usage: "lorewright timeline [--where <query>] [--from <date or note>] [--to <date or note>]"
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
`lorewright timeline [--where <query>] [--from <date or note>] [--to <date or note>]`

| Argument | What |
|---|---|
| `--where <query>` | Only notes this query matches |
| `--from <date or note>` | From this date or note |
| `--to <date or note>` | Up to this date or note |
%% help: end %%

## Examples

```
lorewright timeline
lorewright timeline --where event --from "2A 1" --to "2A 999"
```

## Notes

See [[Dates]], [[Date your history]].
