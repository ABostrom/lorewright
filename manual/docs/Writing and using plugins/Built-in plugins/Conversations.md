---
components: [plugin]
status: done
area: "[[Writing and using plugins]]"
id: conversations
crate: crates/plugins/conversations
kind: view
default: "off"
panels: []
commands:
  - "[[lorewright conversation]]"
  - "[[lorewright conversations]]"
rules: []
files: []
build_steps: []
traits:
  - conversation
summary: Branching conversations as notes, with who hears each line and what they learn from it
covers:
  - crates/plugins/conversations/**
verified_at: 3ef7d224de47fbeadfb12c9c45dd79045c748d98
---
# Conversations

## What it does

Works out who hears what in a conversation between several people, and what each of them knows by the
end. It is experimental: still being tried out. You write the words, and it never does.

A conversation is an ordinary note with the trait `conversation`, readable in any Markdown app:

```markdown
---
components: [conversation]
present: ["[[Tobias Quill]]", "[[Linnet Quill]]", "[[Wren Marrin]]"]
listening: [The travellers]
location: "[[Carrow Top]]"
publish: false
---
# The Memorial Supper

## The toast

**[[Tobias Quill]]:** To those the rotten oak took from us.
tells:: [[The Drowning#^gate-rotten]] (lie)

- [[#Press him about the books|Press him]]
- [[#Let it pass]]

## Press him about the books

**Tobias** (quietly to Linnet, overheard by the travellers): Have those books out by morning.
tells:: Tobias wants the gate books gone

- [[#After he has gone]]

## Let it pass

**Tobias:** Then we drink to him as well.

- [[#After he has gone]]

## After he has gone

leaves:: Tobias

**Linnet:** Nobody let that gate rot. Somebody opened it.
tells:: [[The Drowning#^gate-opened]]
```

- **Parts.** Each heading below the title is a part, and the conversation starts at the first. A list item
  that links to a heading is a way on, and a part with none is an ending. A link to another conversation's
  note carries on there. A heading with no lines that nothing leads to, such as `## Notes`, is left alone.
- **Lines.** A name in bold, a colon and the words. Part of a name will do (`Tobias`) when only one person
  there has it. Anything else is what happens, in plain words.
- **Who hears it.** Everybody who is there, unless the brackets say it is said `quietly`, `aside` or
  `whispered`. Then only those it is said `to` hear it, and whoever it is `overheard by`.
- **Coming and going.** `present` and `listening` say who is there at the start. `enters::`, `leaves::` and
  `listens::` lines change that from there on. Whoever is listening isn't known to the others, until they
  speak up.
- **What it gives away.** `tells::` below a line links a claim ([[Claims and truth]]), or says it in words.
  With [[Knowledge]] on, you see whether it is a lie, and whether each listener believes or doubts it already.

Different ways can leave people knowing different things, so what somebody only learns on some of them is
marked: `not on every way`. It follows every way through, however often the conversation goes round.

## The board

**Views**, then **Conversation**, shows the open note's conversation as a board: a card for each part, with who
is there and what is said, and an arrow for each choice. What a line gives away is under it, red for a lie
or something false and green for the truth. **Script** shows the same from top to bottom.

- Click a line to see who hears it and who doesn't. Click a choice to go to the part it leads to.
- **Hear it as** somebody, and the board has only what they hear. Beside it is what they learn, say and miss.
- Double-click a line to edit it, or click it and press **Edit**. A line you add goes after the one chosen, or
  at the end of the part. Double-click a part's name to open the note there. **Add a part** asks what the choice that leads to it is called.
- Somebody new who speaks is added to `present`. For people who come and go, write `enters::`, `leaves::` and `listens::` lines in the note.

It changes only the lines you change, and Ctrl Z takes each change back.

Another note, such as the place it happens in, can show the board as well ([[Conversation blocks]]).

## On the command line

[[lorewright conversation]] has `read` (every line and who hears it, or with `--as <who>` only what one of
them gets), `learns` (what everybody knows by the end, and what they missed) and `new`.
[[lorewright conversations]] lists them, or with `--with <who>` one person's.

[[The checker]] finds ways that lead to no part, parts nothing leads to, people who speak or are spoken to
without being there, `tells::` lines with nobody to say them, and claims that aren't written.

## Switching it off

It is off until a vault asks for it:

```
lorewright plugins --on conversations
lorewright conversation new "The Memorial Supper" --present "Tobias Quill" --present "Wren Marrin"
lorewright conversations
```

Switched off again, the conversations are still there as notes.

New ones are kept off the public website, unless you switch that setting off on the [[Plugins page]]. In
one you do publish, `tells::` and `listens::` lines and lines somebody overhears are left out for
everybody but you. The `listening` field is not, so keep a conversation private while that is a secret.
