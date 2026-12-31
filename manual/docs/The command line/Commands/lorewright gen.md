---
components: [command]
status: done
summary: "Make notes with the vault's generators and pipelines (the generators plugin)"
area: "[[The command line]]"
usage: "lorewright gen [<run>] [<list>] [--roll <n>] [--from <note>] [--seed <n>] [--off <stage>] [--pin <key.field=value>] [--unpin <key.field>] [--reroll <key>] [--choices <key.field>] [--fix <conflict=fixer>] [--use <key=note>] [--count <stage=n>] [--chance <stage=odds>] [--limit <stage.field=values>] [--between <stage=note>] [--surnames <stage=allow>] [--move <key.field=who>] [--left <note.field=who>] [--fields <stage>] [--preset <name>] [--save-preset <name>] [--request <file.json>] [--save <file.json>] [--lock] [--at <x,y>] [--each <trait>]"
group: generate
writes: "yes"
in_app: "[[Generate panel]]"
see_also:
  - "[[Generators]]"
  - "[[Generator files]]"
plugin: "[[Generate plugin]]"
---
# lorewright gen

Make notes with the vault's generators and pipelines (the generators plugin). Shows the draft and its conflicts; nothing is written until --lock. Keep a draft between calls with --save and --request, changing it with --pin, --reroll, --off and --fix.

## Usage

%% help: start %%
`lorewright gen [<run>] [<list>] [--roll <n>] [--from <note>] [--seed <n>] [--off <stage>] [--pin <key.field=value>] [--unpin <key.field>] [--reroll <key>] [--choices <key.field>] [--fix <conflict=fixer>] [--use <key=note>] [--count <stage=n>] [--chance <stage=odds>] [--limit <stage.field=values>] [--between <stage=note>] [--surnames <stage=allow>] [--move <key.field=who>] [--left <note.field=who>] [--fields <stage>] [--preset <name>] [--save-preset <name>] [--request <file.json>] [--save <file.json>] [--lock] [--at <x,y>] [--each <trait>]`

| Argument | What |
|---|---|
| `<run>` | A pipeline, generator or trait (`gen:<name>` for a generator that shares a pipeline's name). `list` lists them, and the vault's lists; `threads --from <note>` says what is unsettled round a note, and what could start from it; `check` checks the vault's generator files |
| `<list>` | After `list`: a list of the vault's (`.lorewright/lists/<name>.toml`), to show its entries |
| `--roll <n>` | With `list <list>`: roll this many of its entries instead of showing them all |
| `--from <note>` | The note to start from (a city, a house...) |
| `--seed <n>` | Random seed, for a draft you can make again |
| `--off <stage>` | Switch an optional stage off (repeatable) |
| `--pin <key.field=value>` | Give a field by hand: key.field=value (values split on ';'). Repeatable |
| `--unpin <key.field>` | Take back a field given by hand: key.field. Repeatable |
| `--reroll <key>` | Reroll one draft by key, or one field of it by key.field, leaving the rest (repeatable) |
| `--choices <key.field>` | Show what a field of the draft could be instead (key.field), to give one with --pin |
| `--fix <conflict=fixer>` | Apply a conflict's fixer: conflict=fixer (repeatable) |
| `--use <key=note>` | Fill a place in the draft with a note the vault has: key=note (`village.0/folk.0=Edda`). `key=` drafts a new one there again. Repeatable |
| `--count <stage=n>` | How many new notes a stage makes for each it starts from: stage=2 or stage=1-3. For this and the four after it, nothing after the `=` goes back to what the pipeline says, and all are repeatable |
| `--chance <stage=odds>` | How often a stage makes each of its notes, or gives a field a value: stage=0.5, stage.field=0.2, stage.field=never, stage=always |
| `--limit <stage.field=values>` | What a field may be in a stage's notes: stage.field=20-40, or values split on ';' |
| `--between <stage=note>` | Who a stage of ties is between, by note or key: stage=Edda, or stage=Edda;village.0/folk.0 for both ends |
| `--surnames <stage=allow>` | Whether a stage may give somebody new the surname of people they aren't related to: stage=allow |
| `--move <key.field=who>` | Move an existing note that --use put here, with whoever lives with them: key.field=household, =alone, or =Nell;Una for just those. `key.field=stay` leaves them where they are. Repeatable |
| `--left <note.field=who>` | What becomes of a link that somebody who moves leaves behind: note.field=empty, =keep, or the note that takes it (repeatable) |
| `--fields <stage>` | Show what the fields of a stage's notes could be, to limit them with --limit and --chance |
| `--preset <name>` | Use the stages, counts and limits kept as a preset. `gen list` lists them |
| `--save-preset <name>` | Keep this run's stages, counts and limits as a preset (`.lorewright/presets/<name>.toml`) |
| `--request <file.json>` | Start from a saved request (JSON) |
| `--save <file.json>` | Save the request (after the changes above) to a file |
| `--lock` | Write the drafts as notes, in one transaction |
| `--at <x,y>` | Make it at a point on the world map ("x,y" fractions): it reads its surroundings there, and locking in places it on the map |
| `--each <trait>` | Dry-run it from every note with this trait and list the gaps in the lore it ran into |

Shows the draft and its conflicts; nothing is written until --lock. Keep a draft between calls with --save and --request, changing it with --pin, --reroll, --off and --fix. --choices says what a field could be. --count, --chance, --limit and --between change what a whole stage makes; --preset keeps such changes

*It changes the vault.*
%% help: end %%

## Examples

```
lorewright gen list
lorewright gen village --from Greyfen --seed 7 --save draft.json
lorewright gen --request draft.json --reroll village.0/folk.1 --save draft.json
lorewright gen --request draft.json --choices village.0.size
lorewright gen --request draft.json --pin village.0.size=hamlet --save draft.json
lorewright gen --request draft.json --lock
lorewright gen village --each region
lorewright gen threads --from Harrowmouth
```

## Notes

See [[Generators]], [[Generator files]].
