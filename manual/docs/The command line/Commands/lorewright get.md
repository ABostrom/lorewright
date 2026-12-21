---
components: [command]
status: done
summary: "Read a note: its fields, or just some of them, or one section of its body"
area: "[[The command line]]"
usage: "lorewright get <NOTE>"
group: read
writes: "no"
in_app: "[[Note editor]]"
see_also:
  - "[[Sections]]"
---
# lorewright get

Read a note: its fields, or just some of them, or one section of its body.

## Usage

%% help: start %%
```text
Read a note: its fields, or just some of them, or one section of its body

Usage: lorewright get [OPTIONS] <NOTE>

Arguments:
  <NOTE>  

Options:
      --fields <FIELDS>    Comma-separated fields to show (default: all)
      --section <SECTION>  Show only this section of the body (heading text)
      --body               Include the whole body
```
%% help: end %%

## Examples

```
lorewright get "Lion's Rest"
lorewright get "Lion's Rest" --fields province,size
lorewright get "Lion's Rest" --section History
lorewright get "Lion's Rest" --body
```

## Notes

See [[Sections]].
