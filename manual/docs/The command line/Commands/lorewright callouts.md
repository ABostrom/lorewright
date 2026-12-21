---
components: [command]
status: done
summary: "The callout types the switched-on plugins give meaning to ([!truth]...)"
area: "[[The command line]]"
usage: "lorewright callouts [--css]"
group: check
writes: "no"
see_also:
  - "[[Callouts and comments]]"
  - "[[Hiding from the public]]"
---
# lorewright callouts

The callout types the switched-on plugins give meaning to (`[!truth]`...).

## Usage

%% help: start %%
`lorewright callouts [--css]`

| Argument | What |
|---|---|
| `--css` | Print an Obsidian CSS snippet that colours them instead |
%% help: end %%

## Examples

```
lorewright callouts
lorewright callouts --css > .obsidian/snippets/lorewright.css
```

## Notes

See [[Callouts and comments]], [[Hiding from the public]].
