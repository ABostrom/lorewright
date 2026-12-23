---
components: [command]
status: done
summary: "A family chart as a mermaid block (many Markdown apps draw it)"
area: "[[The command line]]"
plugin: "[[Lineage]]"
usage: "lorewright family <note> [--steps N]"
group: ties
writes: "no"
in_app: "[[Family panel]]"
see_also:
  - "[[Draw a family tree]]"
---
# lorewright family

A family chart as a ```mermaid block (many Markdown apps draw it).

## Usage

%% help: start %%
`lorewright family <note> [--steps N]`

| Argument | What |
|---|---|
| `<note>` | the person the chart is centred on |
| `--steps <N>` | how many links out from them to draw (default 3) |

Prints a ```mermaid block to paste into a note; many Markdown apps draw it, and so does Lorewright with the Diagrams plugin on.
%% help: end %%

## Examples

```
lorewright family "Isolde Marrin"
lorewright family "Isolde Marrin" --steps 2
```

## Notes

See [[Draw a family tree]].
