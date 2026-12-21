---
components: [command]
status: done
summary: "Everything around a note in one go: fields, outline, links out, links in"
area: "[[The command line]]"
usage: "lorewright context <NOTE>"
group: read
writes: "no"
in_app: "[[Details]]"
see_also:
  - "[[Use Lorewright from scripts and agents]]"
---
# lorewright context

Everything around a note in one go: fields, outline, links out, links in.

## Usage

%% help: start %%
```text
Everything around a note in one go: fields, outline, links out, links in

Usage: lorewright context [OPTIONS] <NOTE>

Arguments:
  <NOTE>  

Options:
```
%% help: end %%

## Examples

```
lorewright context "Lion's Rest"
lorewright context "Lion's Rest" --json
```

## Notes

See [[Use Lorewright from scripts and agents]].
