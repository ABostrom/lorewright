---
components: [command]
status: done
summary: "Start a vault: a few traits in .types/, and for a wiki the worldbuilding plugins switched off"
area: "[[The command line]]"
usage: "lorewright init [--preset <lore|wiki>] [--type <trait>]"
group: other
writes: "yes"
---
# lorewright init

Start a vault: a few traits in .types/, and for a wiki the worldbuilding plugins switched off.

## Usage

%% help: start %%
`lorewright init [--preset <lore|wiki>] [--type <trait>]`

| Argument | What |
|---|---|
| `--preset <lore\|wiki>` | What the vault is for: lore or wiki (default lore) |
| `--type <trait>` | Give this trait to every note that has none (`lorewright undo` takes it back) |

The folder may hold notes already, in docs/ or at its top level; they stay where they are

*It writes files outside the notes.*
%% help: end %%

## Examples

```
lorewright init
lorewright init --preset wiki --type page
lorewright --root ../handbook init --preset wiki --dry-run
```

## Notes

Global flags: [[Command line basics]].
