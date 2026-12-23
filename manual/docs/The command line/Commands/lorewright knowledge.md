---
components: [command]
status: done
summary: "Every claim, and who holds what of it"
area: "[[The command line]]"
plugin: "[[Who knows what]]"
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
| `--kind <kind>` | Only claims of this kind: `false` has somebody wrongly believing it, `unheard` has nobody holding it |
| `--members` | Also people who only hold what their faction, race or culture teaches |
%% help: end %%

## Examples

```
lorewright plugins --on beliefs
lorewright knowledge --kind lies --json
lorewright knowledge --about "The Drowning" --members
```

## Notes

Part of the [[Who knows what]] plugin, which is off until a vault switches it on. Global flags: [[Command line basics]].
