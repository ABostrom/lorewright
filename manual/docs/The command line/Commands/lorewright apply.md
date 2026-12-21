---
components: [command]
status: done
summary: "Run many commands as one change: a JSON-lines file (or - for stdin), one object a line, e.g"
area: "[[The command line]]"
usage: "lorewright apply <FILE>"
group: change
writes: "yes"
see_also:
  - "[[Plans]]"
---
# lorewright apply

Run many commands as one change: a JSON-lines file (or - for stdin), one object a line, e.g. {"op":"set","note":"Millford","field":"province","values":["Greyvale"]}.

## Usage

%% help: start %%
```text
Run many commands as one change: a JSON-lines file (or - for stdin), one object a line, e.g. {"op":"set","note":"Millford","field":"province","values":["Greyvale"]}.

Ops and their keys ("note" or "where" picks the notes, where it makes sense): set {field, values}; add / remove {field, items}; rename {note, to, alias?}; move {folder}; new {traits, name, in?, set: {field: value}}; retype {add?, drop?}; write {section?, text, append?, whole?}.

Usage: lorewright apply [OPTIONS] <FILE>

Arguments:
  <FILE>
          

Options:
          The vault's repo root (holds docs/ and .types/)
          
          [default: .]

          Machine-readable output

          Show what a change would do (a diff) and write nothing

          Write even if the checker would report more errors afterwards

          Only the essentials

          Print help (see a summary with '-h')
```
%% help: end %%

## Examples

```
lorewright apply plan.jsonl --dry-run
lorewright apply plan.jsonl
lorewright apply --help
```

## Notes

See [[Plans]].
