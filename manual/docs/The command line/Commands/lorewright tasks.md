---
components: [command]
status: done
summary: "The open tasks, in the board's order: by column, the top card first"
area: "[[The command line]]"
usage: "lorewright tasks [--about <note>] [--owner <who>] [--ready] [--where <query>] [--all]"
group: find
writes: "no"
plugin: "[[Task board]]"
---
# lorewright tasks

The open tasks, in the board's order: by column, the top card first.

## Usage

%% help: start %%
`lorewright tasks [--about <note>] [--owner <who>] [--ready] [--where <query>] [--all]`

| Argument | What |
|---|---|
| `--about <note>` | Only tasks about this note |
| `--owner <who>` | Only this person's |
| `--ready` | Only those that could be started now: in the first column, waiting for nothing |
| `--where <query>` | Only tasks this query matches |
| `--all` | Those that are done as well |
%% help: end %%

## Examples

```
lorewright plugins --on tasks
lorewright tasks --ready --json
lorewright tasks --about Greyfen --all
lorewright tasks --where 'priority == high'
```

## Notes

Part of the [[Task board]] plugin, which is off until a vault switches it on. Global flags: [[Command line basics]].
