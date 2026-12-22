---
components: [command]
status: done
summary: "Parents, children and partners as a tree; siblings worked out"
area: "[[The command line]]"
plugin: "[[Ties]]"
usage: "lorewright kin <note> [--up n] [--down n]"
group: ties
writes: "no"
in_app: "[[Family panel]]"
see_also:
  - "[[Kin]]"
---
# lorewright kin

Parents, children and partners as a tree; siblings worked out.

## Usage

%% help: start %%
`lorewright kin <note> [--up n] [--down n]`

| Argument | What |
|---|---|
| `<note>` | a person |
| `--up <n>` | generations of ancestors to show (default 2) |
| `--down <n>` | generations of descendants to show (default 2) |

Kin is read from parents/father/mother, children and spouse/partners, both ways.
%% help: end %%

## Examples

```
lorewright kin "Isolde Marrin" --up 2 --down 1
```

## Notes

See [[Kin]].
