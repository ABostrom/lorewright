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
summary: A grid of who believes, doubts and lies about what, and the world as one person knows it
covers:
  - crates/plugins/knowledge/src/beliefs.rs
  - crates/plugins/knowledge/src/board.rs
  - crates/plugins/knowledge/src/grid.rs
  - crates/plugins/knowledge/src/stance.rs
verified_at: 575bc993c3b789e4a808ace24fc062abbc1a38c3
---
# Who knows what

## What it does

Puts every claim in the vault against everybody who holds something of it, and shows you the world as one
of them knows it. It is experimental: still being tried out. It reads and writes the same claims as
[[Knowledge]] ([[Claims and truth]]), so there is nothing new to write in your notes.

## Everyone

**Views**, then **Who knows what**, opens on the grid: claims down the side, under the note each is written
in, and people and groups across the top. Each cell is one word, in the colour of what it comes to:

| Word | Colour | Means |
|---|---|---|
| lies, misleads | red | they say it, and know better |
| believes, tells | amber | they are wrong, and don't know it |
| knows, knows it's false | green | they are right |
| doubts | plain | they aren't sure |
| any of them, on an open claim | grey | nobody can say who is right |
| in *italics* | | it isn't their own: their faction, race or culture teaches it |
| nothing | | it has never reached them |

- **Click a cell** to see the claim and what they hold of it beside the grid, and pick something else there.
  Right-clicking the cell offers the same. Ctrl Z takes it back.
- **Click a claim** to see everybody's part in it. Double-click to open its note.
- **Click a name** at the top to see the world as they do.
- Narrow it by kind (**Lies**, **False beliefs**, **Secrets**, **Known to nobody**...), by words or a query about
  the notes the claims are in, or to **This note**.
- **Members too** adds people who only hold what their group teaches. **Add somebody** gives a column to
  a person who holds nothing yet, so you can give them something.

A change goes where it is written already: on the claim, or on the person's own note. Something new goes on the
claim. **Has never heard it** is for somebody whose group teaches a claim that has passed them by: it is
written `(unaware)`. **Nothing of their own** takes out what is written, so what their group teaches is
theirs again.

## As one person

Pick somebody, and the left side has what they are wrong about, what they tell to mislead, what they know,
what they doubt and what has never reached them. The right side is the open note as they would read it: claims they hold
told as fact, the rest left out, accounts they believe told their way.

What isn't a claim is taken as known, so a secret written as ordinary text shows. Text under a GM's heading
([[GM notes]]) is left out for everybody.

The rest of the window still shows the world as it is: the family tree, the timeline and the maps don't
change with who you are looking as.

## On the command line

[[lorewright knowledge]] is the grid as text, [[lorewright knows]] one person's world, and
[[lorewright stance]] writes what somebody holds. For a whole note as somebody reads it, use
[[lorewright view-as]].

## Switching it off

It is off until a vault asks for it:

```
lorewright plugins --on beliefs
lorewright knows "Wren Marrin"
lorewright stance "Wren Marrin" "The Drowning#^gate-rotten" doubts
```

It needs [[Knowledge]] on, so that secrets stay hidden from the public. Switched off again, everything you wrote with it is still there in the
notes.
