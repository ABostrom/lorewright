---
components: [command]
status: done
summary: "What happened between two dates or notes"
area: "[[The command line]]"
plugin: "[[Timeline plugin]]"
usage: "lorewright between <A> <B>"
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
```text
What happened between two dates or notes

Usage: lorewright between [OPTIONS] <A> <B>

Arguments:
  <A>  
  <B>  

Options:
      --where <WHERE>
```
%% help: end %%

## Examples

```
lorewright between "2A 400" "2A 500" --where event
lorewright between "The Sundering" "The Long Peace"
```

## Notes

See [[Dates]].
