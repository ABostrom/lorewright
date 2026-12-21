---
components: [command]
status: done
summary: "Read a note: its fields, or just some of them, or one section of its body"
area: "[[The command line]]"
usage: "lorewright get <note> [--fields <a,b>] [--section <heading>] [--body]"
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
`lorewright get <note> [--fields <a,b>] [--section <heading>] [--body]`

| Argument | What |
|---|---|
| `<note>` | The note's name (or an alias). Case and apostrophes are forgiven |
| `--fields <a,b>` | Comma-separated fields to show (default: all) |
| `--section <heading>` | Show only this section of the body (heading text) |
| `--body` | Include the whole body |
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
