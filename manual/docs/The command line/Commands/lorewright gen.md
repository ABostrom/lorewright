---
components: [command]
status: done
summary: "Make notes with the vault's generators and pipelines (the generators plugin)"
area: "[[The command line]]"
usage: "lorewright gen [RUN]"
group: generate
writes: "yes"
in_app: "[[Generate panel]]"
see_also:
  - "[[Generators]]"
  - "[[Generator files]]"
---
# lorewright gen

Make notes with the vault's generators and pipelines (the generators plugin). Shows the draft and its conflicts; nothing is written until --lock. Keep a draft between calls with --save and --request, changing it with --pin, --reroll, --off and --fix.

## Usage

%% help: start %%
```text
Make notes with the vault's generators and pipelines (the generators plugin). Shows the draft and its conflicts; nothing is written until --lock. Keep a draft between calls with --save and --request, changing it with --pin, --reroll, --off and --fix

Usage: lorewright gen [OPTIONS] [RUN]

Arguments:
  [RUN]  A pipeline, generator or trait (`gen:<name>` for a generator that shares a pipeline's name). `list` lists them; `check` checks the vault's generator files

Options:
      --from <FROM>        The note to start from (a city, a house...)
      --seed <SEED>        
      --off <OFF>          Switch an optional stage off (repeatable)
      --pin <PIN>          Give a field by hand: key.field=value (values split on ';'). Repeatable
      --reroll <REROLL>    Reroll one draft by key (repeatable)
      --fix <FIX>          Apply a conflict's fixer: conflict=fixer (repeatable)
      --request <REQUEST>  Start from a saved request (JSON)
      --save <SAVE>        Save the request (after the changes above) to a file
      --lock               Write the drafts as notes, in one transaction
      --at <AT>            Make it at a point on the world map ("x,y" fractions): it reads its surroundings there, and locking in places it on the map
      --each <EACH>        Dry-run it from every note with this trait and list the gaps in the lore it ran into
```
%% help: end %%

## Examples

```
lorewright gen list
lorewright gen village --from Vasir --seed 7 --save draft.json
lorewright gen --request draft.json --reroll village.0/folk.1 --save draft.json
lorewright gen --request draft.json --lock
lorewright gen village --each region
```

## Notes

See [[Generators]], [[Generator files]].
