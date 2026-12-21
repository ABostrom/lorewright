---
components: [command]
status: done
summary: "Every link out, every link in (by field), and worked-out kin"
area: "[[The command line]]"
plugin: "[[Ties]]"
usage: "lorewright ties <note>"
group: ties
writes: "no"
see_also:
  - "[[Ties]]"
---
# lorewright ties

Every link out, every link in (by field), and worked-out kin.

## Usage

%% help: start %%
`lorewright ties <note>`

| Argument | What |
|---|---|
| `<note>` | any note |

Every link out and in, grouped by field, plus kin worked out from parents/children/spouse. The first thing to run on an unfamiliar note.
%% help: end %%

## Examples

```
lorewright ties "Kheros Medani" --json
```

## Notes

See [[Ties]].
