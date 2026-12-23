---
components: [command]
status: done
summary: "Claims, and each person's and group's stance on them"
area: "[[The command line]]"
plugin: "[[Beliefs]]"
usage: "lorewright knowledge [--about <note>] [--kind <kind>] [--members]"
group: knowledge
writes: "no"
---
# lorewright knowledge

Every claim, and who holds what of it.

## Usage

%% help: start %%
`lorewright knowledge [--about <note>] [--kind <kind>] [--members]`

| Argument | What |
|---|---|
| `--about <note>` | Only claims written in this note |
| `--kind <kind>` | Only claims of this kind: `false` is false claims that are believed, `unheard` is claims nobody holds |
| `--members` | Include people whose beliefs all come from their faction, race or culture |
%% help: end %%

## Examples

```
lorewright plugins --on beliefs
lorewright knowledge --kind lies --json
lorewright knowledge --about "The Drowning" --members
```

## Notes

Part of the [[Beliefs]] plugin, which is off until a vault switches it on. Global flags: [[Command line basics]].
