---
components: [command]
status: done
summary: "Write a handout for the players"
area: "[[The command line]]"
plugin: "[[Handout plugin]]"
usage: "lorewright handout <note> [--style S] [--paper A4|Letter] [--title|--no-title] [--out FILE.pdf|.png|.html] [--check]"
group: share
writes: "yes"
in_app: "[[Handout panel]]"
see_also:
  - "[[Handouts]]"
---
# lorewright handout

Write a handout for the players.

## Usage

%% help: start %%
```text
lorewright handout handout <note> [--style S] [--paper A4|Letter] [--title|--no-title] [--out FILE.pdf|.png|.html] [--check]: write a handout for the players
```
%% help: end %%

## Examples

```
lorewright handout "The Khadi's Summons"
lorewright handout "Magic in Thraysia" --out magic.png --style guide
lorewright handout "The Khadi's Summons" --check
```

## Notes

See [[Handouts]].
