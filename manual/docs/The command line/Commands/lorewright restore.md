---
components: [command]
status: done
summary: "Put a note back as it was, or bring back a deleted one"
area: "[[The command line]]"
usage: "lorewright restore <note> <version> | --deleted <name>"
group: other
writes: "yes"
plugin: "[[History plugin]]"
in_app: "[[Note history]]"
---
# lorewright restore

Put a note back as it was, or bring back a deleted one.

## Usage

%% help: start %%
`lorewright restore <note> <version> | --deleted <name>`

| Argument | What |
|---|---|
| `<note>` | the note's name (or an alias) |
| `<version>` | its number from `versions`, or a commit, tag or branch |
| `--deleted <<name>>` | bring back a deleted note (see `deleted`), as it was before it went |

An ordinary change: --dry-run shows it, the checker gates it, and `lorewright undo` takes it back. Nothing is committed.

*It changes the vault.*
%% help: end %%

## Examples

```
lorewright restore Millford 3 --dry-run
lorewright restore Millford 3
lorewright restore --deleted "Old Mill"
```

## Notes

Global flags: [[Command line basics]].
