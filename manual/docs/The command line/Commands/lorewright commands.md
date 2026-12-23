---
components: [command]
status: done
summary: "Every command this vault has (built-in and plugins'), one line each; with --json, each one's usage, arguments, defaults, examples and what it changes"
area: "[[The command line]]"
usage: "lorewright commands [<name>...]"
group: other
writes: "no"
see_also:
  - "[[Use Lorewright from scripts and agents]]"
  - "[[Keep this manual up to date]]"
---
# lorewright commands

Every command this vault has (built-in and plugins'), one line each; with --json, each one's usage, arguments, defaults, examples and what it changes.

## Usage

%% help: start %%
`lorewright commands [<name>...]`

| Argument | What |
|---|---|
| `<name>...` | Only this command (`get`, `maps place`), in full, or a group's (`graph`, `timeline`), a line each |

The place for an AI agent (or a script) to start
%% help: end %%

## Examples

```
lorewright commands
lorewright commands --json
lorewright commands get --json
```

## Notes

See [[Use Lorewright from scripts and agents]], [[Keep this manual up to date]].
