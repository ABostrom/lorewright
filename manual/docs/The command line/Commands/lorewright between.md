---
components: [command]
status: done
summary: "What happened between two dates or notes"
area: "[[The command line]]"
plugin: "[[Timeline plugin]]"
usage: "lorewright between <a> <b> [--where <query>]"
group: time
writes: "no"
in_app: "[[Timeline]]"
see_also:
  - "[[Dates]]"
---
# lorewright between

What happened between two dates or notes.

## Usage

%% help: start %%
`lorewright between <a> <b> [--where <query>]`

| Argument | What |
|---|---|
| `<a>` | A date (`2A 450`, `11500`) or a dated note |
| `<b>` | Another date or dated note |
| `--where <query>` | Only notes this query matches |
%% help: end %%

## Examples

```
lorewright between 94 212 --where event
lorewright between "The Drowning" "The Hanging of the Iron Gate"
```

## Notes

See [[Dates]].
