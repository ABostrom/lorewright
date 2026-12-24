---
components: [plugin]
status: done
area: "[[Writing and using plugins]]"
id: beliefs
crate: crates/plugins/knowledge
kind: view
default: "off"
panels: []
commands:
  - "[[lorewright knowledge]]"
  - "[[lorewright knows]]"
  - "[[lorewright stance]]"
rules: []
files: []
build_steps: []
traits: []
summary: A grid of each person's beliefs, doubts and lies, and the vault as one of them knows it
covers:
  - crates/plugins/knowledge/src/beliefs.rs
  - crates/plugins/knowledge/src/board.rs
  - crates/plugins/knowledge/src/grid.rs
  - crates/plugins/knowledge/src/stance.rs
verified_at: 575bc993c3b789e4a808ace24fc062abbc1a38c3
---
# Beliefs

## What it does

Shows every claim in the vault against each person's and group's stance on it, and the vault as one of them
knows it. It is experimental: still being tried out. It reads and writes the same claims as [[Knowledge]]
([[Claims and truth]]).

## Grid

**Views**, then **Beliefs**, opens the grid: claims in rows, under the note each is written in, and people and
groups in columns. Each cell is a stance, with a dot when it is a lie or a false belief:

| Stance | Dot | Meaning |
|---|---|---|
| lies, misleads | red | they say it to deceive |
| believes, tells | amber | a false belief |
| knows, disbelieves | | they are correct |
| doubts | | they are unsure |
| any, on an open claim | | the claim is an open question |
| in *italics* | | inherited from their faction, race or culture |
| empty | | unaware of the claim |

- **Click a cell** to see the claim and their stance beside the grid, and change it there. Right-click for the
  same choices. Ctrl Z undoes a change.
- **Click a claim** to see every stance on it. Double-click to open its note.
- **Click a name** to see as that person.
- Filter by kind (**Lies**, **False beliefs**, **Secrets**, **Held by nobody**...), by words or a query about the
  notes the claims are in, or by **This note**.
- **Include members** adds people whose beliefs all come from their group. **Add person** adds a column for
  somebody with no stances yet.

An existing stance is changed where it is written: on the claim, or on the person's own note. A new one is
written on the claim. **Unaware** overrides what their group teaches, and is written `(unaware)`. **Not set**
removes the stance.

## One person

Choose a person to list their false beliefs, lies, knowledge and doubts, and the claims they are unaware of.
Beside the list is the open note as they would read it: claims they hold told as fact, the rest left out,
accounts they believe told their way.

Text outside claims is treated as known, so a secret written as ordinary text shows. Text under a GM's heading
([[GM notes]]) is left out for everybody. The family tree, the timeline and the maps don't change.

## On the command line

[[lorewright knowledge]] lists claims and stances, [[lorewright knows]] lists one person's beliefs, and
[[lorewright stance]] sets a stance. [[lorewright view-as]] prints a note as one person reads it.

## Switching it off

It is off by default:

```
lorewright plugins --on beliefs
lorewright knows "Wren Marrin"
lorewright stance "Wren Marrin" "The Drowning#^gate-rotten" doubts
```

Keep [[Knowledge]] on, so that secrets stay hidden from the public. Switched off again, the stances stay in the
notes.
