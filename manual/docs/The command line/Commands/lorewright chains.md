---
components: [command]
status: done
summary: "The ways a and b are linked, shortest first, quoting text links"
area: "[[The command line]]"
plugin: "[[Graph]]"
usage: "lorewright chains <a> <b> [--max n] [--len n] [--fields a,b] [--no-text] [--through-hubs] [--avoid x,y] [--short]"
group: find
writes: "no"
in_app: "[[Graph panel]]"
see_also:
  - "[[Trace how two notes are linked]]"
---
# lorewright chains

The ways a and b are linked, shortest first, quoting text links.

## Usage

%% help: start %%
```text
lorewright chains <a> <b> [--max n] [--len n] [--fields a,b] [--no-text] [--through-hubs] [--avoid x,y] [--short]: the ways a and b are linked, shortest first, quoting text links
```
%% help: end %%

## Examples

```
lorewright chains "Kheros Medani" "Lion's Rest"
lorewright chains "Kheros Medani" "Lion's Rest" --max 5 --short
```

## Notes

See [[Trace how two notes are linked]].
