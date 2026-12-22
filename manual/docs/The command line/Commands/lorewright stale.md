---
components: [command]
status: done
summary: "Each page behind its code, with the files that changed since it was verified"
area: "[[The command line]]"
usage: "lorewright stale"
group: other
writes: "no"
---
# lorewright stale

Each page behind its code, with the files that changed since it was verified.

## Usage

%% help: start %%
`lorewright stale`

No arguments. A page is behind when a file its covers match changed after its verified_at commit.
%% help: end %%

## Examples

```
lorewright stale --json
```

## Notes

Global flags: [[Command line basics]].
