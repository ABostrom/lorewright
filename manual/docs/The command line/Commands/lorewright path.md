---
components: [command]
status: done
summary: "The shortest chain of links either way"
area: "[[The command line]]"
plugin: "[[Ties]]"
usage: "lorewright path <a> <b> [--via f,g]"
group: ties
writes: "no"
see_also:
  - "[[Ties]]"
---
# lorewright path

The shortest chain of links either way.

## Usage

%% help: start %%
```text
lorewright path <a> <b> [--via f,g]: the shortest chain of links either way
```
%% help: end %%

## Examples

```
lorewright path "Kheros Medani" "Lion's Rest"
lorewright path "Kheros Medani" "Lion's Rest" --via affiliation,location
```

## Notes

See [[Ties]].
