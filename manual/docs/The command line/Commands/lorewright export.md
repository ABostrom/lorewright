---
components: [command]
status: done
summary: "Formats are json, foundry and any an extension adds"
area: "[[The command line]]"
plugin: "[[Export plugin]]"
usage: "lorewright export <format> --out <dir> [--where <query>] [--view <name>] [--audience public|gm] [--opt key=value]"
group: share
writes: "yes"
see_also:
  - "[[Exports]]"
---
# lorewright export

Formats are json, foundry and any an extension adds.

## Usage

%% help: start %%
```text
lorewright export <format> --out <dir> [--where <query>] [--view <name>] [--audience public|gm] [--opt key=value]: formats are json, foundry and any an extension adds
```
%% help: end %%

## Examples

```
lorewright export
lorewright export json --out ../lore-export
lorewright export foundry --out ../pack --view "Player handbook" --audience public
```

## Notes

See [[Exports]].
