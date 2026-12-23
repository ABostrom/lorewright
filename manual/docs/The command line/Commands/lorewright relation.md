---
components: [command]
status: done
summary: "How a is related to b (\"first cousin once removed\"), with the links between them"
area: "[[The command line]]"
plugin: "[[Ties]]"
usage: "lorewright relation <a> <b>"
group: ties
writes: "no"
in_app: "[[Family panel]]"
see_also:
  - "[[Kin]]"
---
# lorewright relation

What a is to b ("first cousin once removed") and the chain of links.

## Usage

%% help: start %%
`lorewright relation <a> <b>`

| Argument | What |
|---|---|
| `<a>` | two people |
| `<b>` | two people |

Prints what a is to b in words and the chain of kin links behind it.
%% help: end %%

## Examples

```
lorewright relation "Edda Marrin" "Wren Marrin"
```

## Notes

See [[Kin]].
