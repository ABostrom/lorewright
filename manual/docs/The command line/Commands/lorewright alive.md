---
components: [command]
status: done
summary: "Who was alive at a date (or during a note's span)"
area: "[[The command line]]"
plugin: "[[Timeline plugin]]"
usage: "lorewright alive <DATE>"
group: time
writes: "no"
in_app: "[[Timeline]]"
see_also:
  - "[[Dates]]"
---
# lorewright alive

Who was alive at a date (or during a note's span).

## Usage

%% help: start %%
```text
Who was alive at a date (or during a note's span)

Usage: lorewright alive [OPTIONS] <DATE>

Arguments:
  <DATE>  

Options:
      --where <WHERE>
```
%% help: end %%

## Examples

```
lorewright alive "2A 450"
lorewright alive "The Sundering" --where 'affiliation contains [[House Orien]]'
```

## Notes

See [[Dates]].
