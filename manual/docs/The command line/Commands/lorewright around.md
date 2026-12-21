---
components: [command]
status: done
summary: "Every note within n steps, by distance and trait"
area: "[[The command line]]"
plugin: "[[Graph]]"
usage: "lorewright around <note> [--depth n] [--where q | --view v] [--fields a,b] [--no-text] [--through-hubs] [--limit n]"
group: find
writes: "no"
in_app: "[[Graph panel]]"
see_also:
  - "[[Trace how two notes are linked]]"
---
# lorewright around

Every note within n steps, by distance and trait.

## Usage

%% help: start %%
```text
lorewright around <note> [--depth n] [--where q | --view v] [--fields a,b] [--no-text] [--through-hubs] [--limit n]: every note within n steps, by distance and trait
```
%% help: end %%

## Examples

```
lorewright around Vasir --depth 2
lorewright around Vasir --fields province,inside --no-text
```

## Notes

See [[Trace how two notes are linked]].
