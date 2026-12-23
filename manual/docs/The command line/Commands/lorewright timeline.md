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
  - "[[Add dates to events]]"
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
lorewright timeline --where event --from 100 --to 215
```

## Notes

See [[Dates]], [[Add dates to events]].
