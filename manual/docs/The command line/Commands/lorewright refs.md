---
components: [command]
status: done
summary: "Who links to it, by field, with the sentence for each mention; --depth 2+ follows who links to those"
area: "[[The command line]]"
plugin: "[[Graph]]"
usage: "lorewright refs <note> [--depth n] [--where q | --view v] [--limit n]"
group: find
writes: "no"
in_app: "[[Graph panel]]"
see_also:
  - "[[Trace how two notes are linked]]"
---
# lorewright refs

Who links to it, by field, with the sentence for each mention; --depth 2+ follows who links to those.

## Usage

%% help: start %%
```text
lorewright refs <note> [--depth n] [--where q | --view v] [--limit n]: who links to it, by field, with the sentence for each mention; --depth 2+ follows who links to those
```
%% help: end %%

## Examples

```
lorewright refs Vasir
lorewright refs Vasir --depth 2 --where character
```

## Notes

See [[Trace how two notes are linked]].
