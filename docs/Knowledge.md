# Knowledge: truth, claims and who believes what

The knowledge plugin (`crates/plugins/knowledge`) keeps three things apart that one true/false tag
mixes up: whether something **is so**, whether a person or group **believes** it, and **why they say
it**. From those it works out the case: a lie, a false belief, the truth, an accidental truth (a lie
that turns out right), a deceptive truth (true words told to mislead). Nobody labels a lie by hand:
change a claim's truth and every label changes with it.

## Plain text is true

Nothing needs marking unless it is one of the less common cases: a claim that is false, partly true or
deliberately open; someone who lies about it or wrongly believes it; or a secret.

## Claims in a note

Write a claim where it is about, as a callout with a block id, so other notes can point at it with
`[[Note#^id]]`:

```markdown
> [!truth] The blade corrupted him ^kas-turned
> Vecna reforged the blade; it turned him.

> [!claim] Kas chose betrayal freely ^kas-chose
> truth:: false
> told_by:: [[War Council]] (lie), [[Court poets]]
> believed_by:: [[Imperial scholars]]
> The court histories say Kas sought the throne for himself.
```

- `[!truth]` is a true claim, and a secret (GM-only) unless it has `secret:: false`.
- `[!claim]` carries `truth::` (`true`, `false`, `partly` or `open`). An `open` claim is never treated
  as true or false, and nothing asks for an answer.
- `told_by::`, `believed_by::`, `doubted_by::` and `known_false_by::` list holders: characters,
  factions, races, cultures. A word in brackets after a holder sets their stance: `(lie)` (tells it and
  knows it's false), `(believes)`, `(doubts)`, `(knows false)`, `(deceives)` (tells it to mislead).
  Someone in `told_by` with no word tells it sincerely.
- The block id can sit at the end of the title line or on its own line just after the callout.

## Accounts: another telling

An account is how someone tells the note differently. It lists who tells and believes it, the fields
that read differently, and the section it retells. It is false unless it gives a `truth::`.

```markdown
> [!account] As the Imperial court tells it ^court
> told_by:: [[Firebrand Empire]] (lie)
> believed_by:: [[Imperials]]
> living_status:: deceased
> retells:: History
> Kas fell in battle, loyal to the last.
```

The plugin brings `claim` and `account` traits (a vault's own `.types/claim.toml` or
`account.toml` wins), so `lorewright new claim "The Ashen Omen"` makes one with its fields.

A long account can be its own note instead: `components: [account]`, `about: "[[Kas]]"`, the same
fields in frontmatter, and the retold sections as ordinary headings. A big claim (a prophecy, a
founding myth) can be its own note with `components: [claim]`.

## Stances on a holder's note

When writing an NPC it is often easier to list what they hold on their own note:

```yaml
tells:
  - "[[Kas#^kas-chose]] (lie)"
believes:
  - "[[Kas#^court]]"
doubts: []
knows_false: []
```

`knows:` reads the same as `believes:`.

## Common beliefs

A character takes the stances of the groups in their `affiliation`, `race` and `culture` (and those
groups' groups) on any claim they have no stance of their own on. So "what every Imperial is taught" is
written once, on the Empire or the Imperial culture. A group telling a lie doesn't make each member a
liar: members inherit the belief, not the telling.

## The cases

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

## Checks

| Rule | Level | Finds |
|---|---|---|
| `unknown-truth` | error | a `truth::` that isn't true, false, partly or open |
| `mixed-stance` | warning | one holder written as both believing a claim and knowing it false |
| `unknown-claim` | warning | `tells:`, `believes:`... on a holder pointing at a claim that isn't there |

Two holders believing opposite things is never a problem: that is how lore works.

## Secret kin

A parent, child or partner nobody is meant to know goes in a `[!truth]` callout on the person's
note, as a field line:

```markdown
> [!truth] His real father
> parents:: [[Cato]]
```

The Family panel counts it like any other tie and marks every kinship that runs through it
"(secret)"; `lorewright family` draws it as a dotted line labelled secret. The open `parents:`
field, the checker and the kin-pairs build step never see it.

## Who sees what

The plugin tells the core what to hide through the visibility hook ([Plugins.md](Plugins.md)): for
the players and the public, a secret claim (a `[!truth]`, or any claim marked `secret:: true`) goes
whole, and the `key:: value` lines of the rest go, since they say who lies and who is fooled. The
claim's own words stay. The site, handouts and exports all follow it. `lorewright callouts --css`
gives `[!truth]`, `[!claim]` and `[!account]` their colours in Obsidian.

## Tools

The CLI commands are in [CLI.md](CLI.md#knowledge-the-knowledge-plugin). In the app, the Claims panel
shows the open note's claims with each holder's case marked (red lie, amber false belief, green truth),
then the claims elsewhere that the note's person or group holds. Its **See as** row names everyone
with a stance on a claim in the note: pick one to read the note as they would tell it (the same
text as `lorewright view-as`), and **Back** to return. **Every claim** switches to the whole vault's claims, note by note, each
with its truth and how many hold it as a lie, a false belief or the truth.

With the experimental **Claim tools** plugin switched on (Plugins page, or
`lorewright plugins --on claim-tools`), select words in the editor and right-click to **make them a false claim, a secret truth or an open
question**: they become a callout with its own id, ready for who tells it. The same actions run from
the CLI (`lorewright act claim-false --note Zahirah --select "the words"`).

Still to come: "See as" for the whole app (every note and view at once), marks in the editor, browser
fields, and tracking what the players have learned.
