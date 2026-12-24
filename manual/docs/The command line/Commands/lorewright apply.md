---
components: [command]
status: done
summary: "Run many commands as one change: a JSON-lines file (or - for stdin), one object a line, e.g"
area: "[[The command line]]"
usage: "lorewright apply <file>"
group: change
writes: "yes"
see_also:
  - "[[Plans]]"
---
# lorewright apply

Run many commands as one change: a JSON-lines file (or - for stdin), one object a line, e.g. {"op":"set","note":"Millford","field":"province","values":["Greyvale"]}.

## Usage

%% help: start %%
`lorewright apply <file>`

| Argument | What |
|---|---|
| `<file>` | The JSON-lines file, or `-` for stdin |

Ops and their keys ("note" or "where" picks the notes, where it makes sense): set {field, values}; add / remove {field, items}; rename {note, to, alias?}; move {folder}; new {traits, name, in?, set: {field: value}, all_fields?}; retype {add?, drop?}; write {section?, text, append?, whole?}.

*It changes the vault.*
%% help: end %%

## Examples

```
lorewright apply plan.jsonl --dry-run
lorewright apply plan.jsonl
lorewright apply --help
```

## Notes

See [[Plans]].
