---
components: [command]
status: done
summary: "The wiki pages whose covers match these files"
area: "[[The command line]]"
usage: "lorewright pages <file>..."
group: other
writes: "no"
---
# lorewright pages

The wiki pages whose covers match these files.

## Usage

%% help: start %%
`lorewright pages <file>...`

| Argument | What |
|---|---|
| `<file>...` | source files, as paths from the repository root |
%% help: end %%

## Examples

```
lorewright pages src/main.rs
lorewright pages src/lib.rs src/cli.rs --json
```

## Notes

Global flags: [[Command line basics]].
