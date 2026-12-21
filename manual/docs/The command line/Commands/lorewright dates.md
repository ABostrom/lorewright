---
components: [command]
status: done
summary: "Work on dates across the vault"
area: "[[The command line]]"
plugin: "[[Timeline plugin]]"
usage: "lorewright dates <COMMAND>"
group: time
writes: "yes"
see_also:
  - "[[Dates]]"
---
# lorewright dates

Work on dates across the vault.

## Usage

%% help: start %%
```text
Work on dates across the vault

Usage: lorewright dates [OPTIONS] <COMMAND>

Commands:
  migrate  Copy `aat-event-start-date` / `aat-event-end-date` into `date` / `end` in the world's own form. The old keys stay, for the Obsidian plugin
  help     Print this message or the help of the given subcommand(s)

Options:
```
%% help: end %%

## Examples

```
lorewright dates migrate --dry-run
lorewright dates migrate
```

## Notes

See [[Dates]].
