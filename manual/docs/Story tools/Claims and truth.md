---
components: [concept]
status: done
summary: What is so, who believes it, and why they say it; lies worked out, never labelled
area: "[[Story tools]]"
see_also:
  - "[[Claims panel]]"
  - "[[Keep secrets with claims]]"
covers:
  - crates/plugins/knowledge/**
verified_at: 2793690e997949c83185a6435d4d0e14761a9391
---
# Claims and truth

## In short

Plain text is true. Where it matters that something is false, disputed or secret, write a claim
as a callout with a block id, say whether it's true, and list who tells, believes or doubts it.
Lorewright works out the rest: who is lying, who is fooled, who knows better. Change a claim's
truth and every label changes with it.

## Details

**Claims in a note**

```markdown
> [!truth] The blade corrupted him ^kas-turned
> Vecna reforged the blade; it turned him.

> [!claim] Kas chose betrayal freely ^kas-chose
> truth:: false
> told_by:: [[War Council]] (lie), [[Court poets]]
> believed_by:: [[Imperial scholars]]
> The court histories say Kas sought the throne for himself.
```

- `[!truth]` is a true claim and a **secret** (left off the public website and player exports)
  unless it says `secret:: false`. Any other claim marked `secret:: true` is hidden the same way.
- For the players and the public, the `key:: value` lines of every claim go too, since they say
  who lies and who is fooled; the claim's own words stay.
- `[!claim]` carries `truth::`: `true`, `false`, `partly` or `open` (deliberately unanswered).
- Holders: `told_by::`, `believed_by::`, `doubted_by::`, `known_false_by::`, listing characters,
  factions, races, cultures. A word in brackets sets the stance: `(lie)`, `(believes)`,
  `(doubts)`, `(knows false)`, `(deceives)` (true words told to mislead).

**Accounts**: another telling of a note, false unless it says otherwise:

```markdown
> [!account] As the Imperial court tells it ^court
> told_by:: [[Firebrand Empire]] (lie)
> believed_by:: [[Imperials]]
> living_status:: deceased
> retells:: History
> Kas fell in battle, loyal to the last.
```

A long account or a big claim (a prophecy, a founding myth) can be a note of its own with the
`account` or `claim` trait, which the knowledge plugin brings.

**Stances on the holder's note**, when writing an NPC is easier that way: `tells:`, `believes:`
(or `knows:`), `doubts:`, `knows_false:`, each a list of `"[[Note#^id]] (lie)"`.

**Common beliefs**: a character takes the stances of their `affiliation`, `race` and `culture` (and
those groups' groups) on any claim they have none of their own on. Members inherit the belief, not
the telling: a lying faction doesn't make each member a liar.

**The cases**

| Holder | Claim is | Case |
|---|---|---|
| tells it, knows it's false | false | lie |
| tells or believes it | false | false belief |
| tells or believes it | true | truth |
| tells it as a lie | true | accidental truth |
| tells it to mislead, knows it's true | true | deceptive truth |
| knows it's false | false | sees through it |
| doubts it | any | doubted |
| any | partly | partly true |
| any | open | account |

**Secret kin**: a `parents::` or `spouse::` line inside a `[!truth]` callout counts as kin in the
[[Family panel]], marked "(secret)", but the open fields, the checker and builds never see it.

Checker rules: [[Unknown truth]], [[Mixed stance]], [[Unknown claim]].

## Examples

```
lorewright claims Kas
lorewright lies --by "War Council"
lorewright believes "Imperial scholars" --false
lorewright who-knows "Kas#^kas-chose"
lorewright view-as "Imperial scholars" Kas
```
