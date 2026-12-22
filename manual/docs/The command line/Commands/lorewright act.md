---
components: [command]
status: done
summary: "Run a plugin's action as one checked, undoable change"
area: "[[The command line]]"
usage: "lorewright act <id> [--note <note>] [--select <a,b>]"
group: change
writes: "yes"
in_app: "[[Command palette]]"
see_also:
  - "[[Actions]]"
---
# lorewright act

Run a plugin's action as one checked, undoable change.

## Usage

%% help: start %%
`lorewright act <id> [--note <note>] [--select <a,b>]`

| Argument | What |
|---|---|
| `<id>` | The action's id (`lorewright actions` lists them) |
| `--note <note>` | The note it acts on |
| `--select <a,b>` | Text in the note's body to act on, as if selected (the first place it appears) |

With --dry-run, shows the diff only

*It changes the vault.*
%% help: end %%

## Examples

```
lorewright act link-kin-both-ways --note "Wren Marrin" --dry-run
lorewright act link-kin-both-ways --note "Wren Marrin"
```

## Notes

See [[Actions]].
