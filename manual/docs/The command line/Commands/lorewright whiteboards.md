---
components: [command]
status: done
summary: "The vault's whiteboards, and what is on them"
area: "[[The command line]]"
plugin: "[[Whiteboard]]"
usage: "lorewright whiteboards [--with <note>]"
group: find
writes: "no"
---
# lorewright whiteboards

The vault's whiteboards, and what is on them.

## Usage

%% help: start %%
`lorewright whiteboards [--with <note>]`

| Argument | What |
|---|---|
| `--with <note>` | Only those this note is on |
%% help: end %%

## Examples

```
lorewright plugins --on whiteboard
lorewright whiteboards
lorewright whiteboards --with "Tobias Quill" --json
```

## Notes

Global flags: [[Command line basics]].
