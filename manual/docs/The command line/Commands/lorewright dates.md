---
components: [command]
status: done
summary: "Work on dates across the vault"
area: "[[The command line]]"
plugin: "[[Timeline plugin]]"
usage: "lorewright dates <command>"
group: time
writes: "yes"
see_also:
  - "[[Dates]]"
---
# lorewright dates

Work on dates across the vault.

## Usage

%% help: start %%
`lorewright dates <command>`

### dates migrate

`lorewright dates migrate`

Copy `aat-event-start-date` / `aat-event-end-date` into `date` / `end` in the world's own form.

The old keys stay, for a Timelines plugin that reads them

*It changes the vault.*
%% help: end %%

## Examples

```
lorewright dates migrate --dry-run
lorewright dates migrate
```

## Notes

See [[Dates]].
