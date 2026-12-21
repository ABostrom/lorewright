---
components: [command]
status: done
summary: "Notes deleted in the vault's history and not back since"
area: "[[The command line]]"
usage: "lorewright deleted"
group: other
writes: "no"
plugin: "[[History plugin]]"
in_app: "[[Note history]]"
---
# lorewright deleted

Notes deleted in the vault's history and not back since.

## Usage

%% help: start %%
`lorewright deleted`

Lists each with its path, the day it went and the commit that removed it. Bring one back with `restore --deleted <name>`.
%% help: end %%

## Examples

```
lorewright deleted
lorewright deleted --json
```

## Notes

Global flags: [[Command line basics]].
