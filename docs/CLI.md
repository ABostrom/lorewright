# The `lorewright` command line

The same core as the app. Every change is planned in memory, checked, then written in one go or not
at all, and lands in the journal (`lorewright undo` takes it back; so does Ctrl Alt Z in the app).
Run it from the vault's folder, or pass `--root <path>`. Notes live in the folder's `docs/` when it has
one, else anywhere in it: both layouts work for every command. In a vault made elsewhere, a `docs/` that is one
folder of many, or that holds a website and no notes, is not taken for the place, and `init` notes that down in
`.lorewright/vault.toml` (`notes = "."`, or `"docs"`). In a folder that holds several projects, or
is a folder inside a vault, a command says so; one that changes notes does nothing until `--root` names the
folder to work in.

`init [--preset lore|wiki] [--type <trait>]` starts a vault in a folder, with notes in it or not: a few
traits in `.types/` to change as you like and, for a wiki, the worldbuilding plugins switched off.
`--type page` gives that trait to every note that has none.

Global flags: `--json` (machine-readable), `--dry-run` (print the diff, write nothing),
`--force` (write even if the checker would report more errors), `-q` (essentials only).

## For AI agents (and scripts)

| Command | What you get |
|---|---|
| `commands` | every command this vault has (built-in and plugins'), one line each, grouped |
| `commands --json` | each command's usage, summary, details, arguments and options (kind, default, repeatable), examples, what it changes (`effect`: read, write, files, git, computer; `effect_with` when only a flag makes it change anything), and the plugin it comes from; plus the global options and exit codes |
| `commands <name> [--json]`, `<command> --help` | one command in full, with examples; a plugin's `--help` works outside a vault too |
| `commands <group>` | a group's commands (`graph`, `timeline`, `maps`), one line each |
| `agents` | prints the agent skill (`SKILL.md`, the Agent Skills format Claude Code, Codex, Gemini CLI, Cursor and others read), with examples in the vault's own traits and notes unless it is a world with settlements and characters |
| `agents --write [--for claude,codex,gemini]` | writes it into the vault: `.claude/skills/lorewright/` (Claude), `.agents/skills/lorewright/` (Codex, Gemini and others), each with `SKILL.md` and a full `reference.md`, and a marked pointer block in `AGENTS.md` and `GEMINI.md` (a rerun replaces only that block). `--dry-run` lists the files |
| `agents --out <dir>` | the same two files into any folder |
| `agents --generic` | only the built-in commands and default plugins: the copy shipped in this repository's [skills/lorewright/](../skills/lorewright/SKILL.md) |

The skill lists the commands this vault's plugins add, so run `agents --write` again
after switching or installing plugins. With `--json`, a failed command prints
`{"error": "..."}` on stderr. Exit codes: `0` done, `1` a change refused, `check` found anything (warnings too), or `sync` couldn't pull or push,
`2` the command failed.

A plugin command's `--help` comes from its `Command::help` (`about` is `"<args>: what it does"`).
The CLI's tests fail when a command has no examples or an argument has no help, and when `skills/lorewright/` is out of
date (`LOREWRIGHT_BLESS=1 cargo test -p lorewright shipped_skill` rewrites it).

## Reading (narrow, to save tokens)

| Command | What you get |
|---|---|
| `get <note>... [--fields a,b [--names] [--follow n]] [--section "History"] [--body]` | fields, a few fields, or one section; of several notes too (`--json`: a list). `province.ruler` is the ruler of the province it links to, and `address.city` a field inside a field. `--follow 3` goes on through the same fields of the notes they link to, three links far (`0`: to the end) |
| `outline <note>` | headings, each with its section's lines and characters |
| `context <note>` | fields, headings, links out, unwritten links, linked from: one call |
| `query '<expr>' [--select a,b] [--count] [--limit n]` | matching notes, with chosen fields (`name`, `path`, `traits`, `tags`, `links` work too). `field == ''` finds notes with no value, `field != ''` notes with one |
| `query [<expr>] --count-by <field>` | how many of the matches have each value of a field, the commonest first (`--count-by tags`, `--count-by owner.city`) |
| `query [<expr>] --sort <field>` | in a field's order, `-field` for the largest first: `query character --sort -links_in --select links_in --limit 10` lists the most linked |
| `missing [--limit n]` | link targets with no note yet, most linked first |
| `orphans [--only <path>] [--limit n]` | notes nothing links to |
| `mentions <note> [--names] [--misspelt] [--link] [--limit N]` | notes that name it (or an alias) in plain text without a link; `--misspelt` adds those with one mistake in the name; `--link` links them all |
| `stats` | counts by trait, status, folder; checker errors |
| `check [--summary] [--only <path>]` | the checker: the core's rules, then plugins' rules |
| `check --profile` | how long reading the vault and each rule takes, slowest first ([Performance.md](Performance.md)) |
| `callouts [--css]` | the callout types the switched-on plugins give meaning to; `--css` prints a CSS snippet that colours them in other Markdown apps |
| `rules` | every checker rule, its id and its level in this vault (`.lorewright/rules.toml`) |
| `plugins [--on a,b] [--off c]` | the plugins the CLI has, on or off for this vault (`.lorewright/plugins.toml`), and the commands they add |
| `history`, `undo [--forget]` | the journal; `--forget` drops the newest step without writing (when its files were edited since) |

**Only names.** `--names` on `query`, `missing`, `mentions`, `orphans`, `refs`, `around` and
`find` prints the names alone, one a line, and with `--json` a plain list of them. It is the cheapest answer
to read, and prints all of them unless `--limit` is given. Elsewhere a list stops at a number of lines and
says so; `--limit 0` is all of it.

**What a query can ask.** Besides fields: `links_to == [[A]]` (in a field or the text), `links` (the text
only), `linked_from == [[A]]`, `links_in` (how many notes link to it), and `owner.city == [[A]]` for a field of
the note that `owner` links to (or a field inside `owner` itself). A field's name with a space in it goes in
quotes: `"due date" < 2025-01-01`. So does a value with marks in it. A trait, field, value or note that the vault doesn't have is said on stderr,
with the nearest one.

A command that isn't there gets a pointer to the one that does it (`search` to `find`, `backlinks` to `refs`).

### Tracing ties

Read-only, short answers that name the links they used (`--json` for agents). These come from the
Ties plugin (on unless a vault switches it off) and the `family` chart from Lineage.

| Command | What you get |
|---|---|
| `ties <note>` | every link out, every link in (by field), and worked-out kin |
| `kin <note> [--up n] [--down n]` | parents, children and partners as a tree; siblings worked out |
| `relation <a> <b>` | what a is to b ("first cousin once removed", "brother-in-law", "husband's nephew") and the chain |
| `path <a> <b> [--via f,g]` | the shortest chain of links either way that says something: it steps round realm, continent, era and very wide notes, and adds the shortest of all when that is shorter |
| `sides <faction> [<faction>]` | who stands with it (affiliation, house, parent factions); with two, who stands with both and kin across |
| `tensions` | partners, kin and friends on rival sides, with the rivalry |
| `family <note> [--steps N]` | (lineage plugin) a family chart as a ```` ```mermaid ```` block to paste into a note: many Markdown apps draw it, couples joined at a dot, names linking to notes; `N` links out (3) |

Kin comes from `parents`/`father`/`mother`, `children` and `spouse`/`partners`, read both ways.

### Finding through links (the graph plugin)

The cheapest way to find something is often to follow the links to it rather than search the text:
these answer in a few lines, name the field each link goes through, and quote the sentence when a
link is only in the text. `--where '<query>'` or `--view "<saved view>"` narrows what is listed (the
walk itself goes through anything); `--json` for agents.

| Command | What you get |
|---|---|
| `refs <note>... [--names] [--depth n] [--where q \| --view v] [--limit n]` | who links to it, grouped by field, then each text mention with its sentence and the heading it sits under; `--depth 2` or `3` follows the references back (who links to those). With several notes: the notes that link to all of them |
| `around <note> [--names] [--depth n] [--where q \| --view v] [--fields a,b] [--no-text] [--through-hubs]` | every note within n links either way, by distance and trait, with the field of each first step; `--fields` walks only those fields (`text` for links in the text) |
| `chains <a> <b> [--max n] [--len n] [--fields a,b] [--no-text] [--through-hubs] [--avoid x,y] [--short] [--count] [--names]` | the ways a and b are linked: every shortest chain first (fewest text-only steps leading), then longer ones through other notes; quotes the sentence behind each text step unless `--short`. `--count` prints only how many links apart they are (hubs and any length included) or `none`; `--names` only the notes on the shortest way |
| `find <words> [--names] [--regex] [--where q \| --view v] [--limit n] [--body]` | every line holding all the words, the best matching note first, each line under its heading; a phrase in quotes must be there as it reads, whatever is bold or linked in it; `--regex` takes a pattern |

When no line has every word, `find` says so and lists up to ten notes that come nearest, each with
the line that says most of what was asked. Those are ranked by the words they share with the
question: rare words count for most, a word in a note's name for more than one in its text, and word
endings and small typos don't matter, so `find who betrayed the reeve` works. In `--json` they are
in `close`; `lines`, `notes` and `hits` only ever count and hold lines with every word.

`-province->` is a link a note makes through its `province` field, `<-settlements-` one made to it,
`-text->` a link in the text. Notes linked to by more than an eighth of the vault (the realm, a
continent) join everything to everything, so walks go round them unless `--through-hubs`.

The desktop Graph panel shows the same: Around, References and Chains tabs, and a Narrow box that
takes a query or a saved view.

### Knowledge (the knowledge plugin)

Who tells, believes or doubts what, and whether it is so. All but `stance` are read-only; `--json` for agents. How claims
are written is in [Knowledge.md](Knowledge.md).

| Command | What you get |
|---|---|
| `claims <note>` | the claims written in a note, their truth, and each holder's stance and case (lie, false belief, truth...); then the claims elsewhere that the note's person or group holds |
| `lies [--by <holder>]` | every lie: who tells it, who has been fooled by it |
| `believes <holder> [--false]` | what a person or group believes, including what their faction, race or culture teaches them (`--false`: only the false ones) |
| `who-knows <Note#^id>` | every stance on one claim, then who holds it through their groups |
| `view-as <holder> <note>` | the note as that holder would read it: claims they hold as plain text, secrets and claims they've never heard left out, accounts they believe told their way |
| `knowledge [--about <note>] [--kind <kind>] [--members]` | claims and every stance on them, or only the `lies`, `false`, `doubted`, `secret`, `open` or `unheard` ones; `--members` includes people whose beliefs all come from their group |
| `knows <who>` | one person's false beliefs, lies, knowledge and doubts, and the claims they are unaware of |
| `stance <who> <Note#^id> <word>` | set a stance: `believes`, `tells`, `lies`, `misleads`, `doubts`, `denies`, `unaware`, or `nothing` to remove it |

The last three belong to the experimental Beliefs plugin (`lorewright plugins --on beliefs`).

### Queries

`Character && location == [[Harrowmouth]] && born > 170`. A bare word is a trait test (`character`,
`Settlement`) or a filled field (`province`). `Trait.field` tests both. Operators: `== != < <= > >=`,
`contains`, `in [a, b]`, `&& || !` and brackets. Links compare by target, numbers as numbers, enums
in their schema order (`size >= town`). Pseudo-fields: `name`, `path`, `traits`, `body`, `links`, `tags` (the `tags:` field plus `#tag` words in the body, without the `#`).

### Saved views

The content browser saves views to `.lorewright/queries.toml` in the vault; the CLI reads the same file.

```
lorewright views list                        # name and query of each saved view
lorewright views run "Old wardens"         # the notes, in the order the browser shows them
lorewright views run "Old wardens" --select role,age --json
lorewright views save "Towns" 'settlement && size >= town'
lorewright views rm "Towns"
lorewright query --view "Old wardens" --count
```

The browser's columns, chips, default order and sentence wording per trait can be set in
`.lorewright/browse.toml` (see `crates/core/src/browse.rs` for the keys).

## Changing

| Command | Notes |
|---|---|
| `set <note> <field> <values...>` | lists take several values; link fields get `[[ ]]`; enums are checked. Numbers, `true`, `false` and dates are written plain, or in quotes where the note had them in quotes |
| `add` / `remove <note> <field> <items...>` | list fields |
| `rename <note> <new name> [--alias]` | relinks every `[[link]]` and Markdown link to it, keeps display text and anchors; links in code, or to another note of that name, stay |
| `move <note> <folder>` | folder under docs/. Links that name the old folder are mended, as are the note's own Markdown links |
| `move-folder <from> <to>` | rename or move a folder (under docs/) and every note in it, and mend the links |
| `new <traits> <name> [--in <folder>] [--set a=1 b=2 ...]` | from the traits' templates; `;` splits list values. Without `--in` (or `--from`), it goes where notes of its first trait mostly live, and says so |
| `new <trait> <name> --from <note>` | in context: a character from a house gets `house` and `affiliation`; a settlement from a region gets `province` and its `continent`; a landmark from a city gets `inside`. The folder is where that kind of note already lives beside the source |
| `retype <note> [--add t] [--drop t]` | adding a trait brings its empty fields |
| `write <note> --section <heading> [--append] [text or -]` | a section's text (sub-sections included); `--append` adds to its end. A missing section is added at the end, and it says so. `--whole` writes the entire body. Text from stdin when `-` or left out; when none comes, nothing changes |
| `apply <plan.jsonl or ->` | many steps as one change (below) |

`set`, `add`, `remove`, `move` and `retype` take `--where '<query>'` instead of a note to act on every
match: `lorewright add tags reviewed --where 'waterway && kind == river'`.

Commands that change notes take turns: run several at once and each waits for the one before (30 seconds
at most, then it changes nothing and says so).

A command that is killed halfway loses nothing: the next one puts the notes back as they were before it, and
says so on stderr.

Two-way links stay in step: setting a settlement's `province` adds it to the new region's
`settlements` and takes it out of the old one's. `updated:` is bumped on every note changed.

### apply

One JSON object a line; the whole file is one change (one undo):

```
{"op":"new","traits":["settlement"],"name":"Ashwick","in":"Places","set":{"province":"Greyfen"}}
{"op":"set","note":"Ashwick","field":"size","values":["village"]}
{"op":"add","where":"affiliation contains [[Tidewardens]]","field":"tags","items":["warden"]}
{"op":"rename","note":"Ashwick","to":"Ashwick Ford","alias":true}
{"op":"move","note":"Ashwick Ford","folder":"Places/Greyfen"}
{"op":"retype","note":"Ashwick Ford","add":["region"]}
{"op":"write","note":"Ashwick Ford","section":"History","text":"Built where the old ford was."}
```

`lorewright apply --help` lists every op and its keys. A plugin's command takes `--help` too
(`lorewright kin --help`), and `lorewright --help` lists them under the built-in ones;
`lorewright commands` lists everything.

## Building

`lorewright build` brings generated parts up to date, as one undoable change. Its steps come from
plugins (`lorewright plugins` lists them); the map plugin's `maps` step has three parts:

- `place-maps`: a crop of the world map at the top of every placed note (`images/maps/places/<Note> map.jpg`
  and a `%% map: start %%` block under the frontmatter).
- `world-map`: `docs/World Map.md`, a pin for every placed note (a `leaflet` block, which a Leaflet plugin draws).
- `map-report`: places on the map with no note, and notes whose `province` the map disagrees with.
- `scripts`: the vault's own steps from `.lorewright/build.toml` (`[[step]] name = "..." run = "..."`).
- Plugins' steps, such as `kin-pairs` (lineage: writes the missing side of one-way kin links).
  `lorewright plugins` lists them.

`--steps place-maps,world-map` runs only those, `--note Harrowmouth` redraws only that map, `--dry-run`
writes nothing. A step that fails is left out and the others carry on; the build then says what failed
and exits 2. The vault's scripts stop at the first one that fails. The world map is found in `maps/*.json` (or `[map] data = ...` in `build.toml`).

## Website

```
lorewright site --out site                                   # everything, for yourself
lorewright site --out site --public --repo owner/name        # the public wiki
```

Writes a static website: the browser app (`index.html`, `app.js`), `vault.json` with every note's
fields and HTML, the world map and the pictures notes embed. Open it from any static host (GitHub
Pages, `python -m http.server`). The app has Go to note (Ctrl K), the content browser with trait
facets, queries (the same query language, run by the core as WebAssembly) and saved views, the map
(city maps inside the world map; a note that isn't placed shows at the place a field
marked `place = true` in the types names: `location`, `inside`, `province`), the timeline (narrowed by a query; the content browser's Show on
timeline hands its query over, Show in browser hands it back), the calendar when the calendar file
has months (see [Calendar.md](Calendar.md)), each note's graph and family, and link previews on
hover (with a mouse).

`site` is the Website plugin's command (`crates/plugins/site`, id `site`, on by default; it wraps
`crates/site`, which the web build shares). `--out` (default `site`), `--public`, `--title`,
`--repo` and `--branch` (default `master`) are as they were; `lorewright site --help` lists them.

A site for yourself (without `--public`) also shows each note's claims (who tells, believes or
doubts them, and which are lies) and gives a handout note a Print handout button: the handout as
the players get it, in its style (see [Handouts.md](Handouts.md)), to print from the browser.

`--public` keeps the wiki's hiding rules: nothing under `Story/`, no note with `publish: false`, and
no callout titled "Behind the screen". It also cuts what the knowledge plugin marks as the GM's: a
`[!truth]` callout unless it says `secret:: false`, and the `key:: value` lines of `[!claim]` and
`[!account]` callouts (the claim's words stay, who lies about it doesn't). Claims and handouts
aren't on it at all, and map places, family and links to hidden notes are left off too.

With `--repo`, notes get an Edit button: the reader sets a GitHub token once (kept in their browser)
and Save commits the file to that repository on `--branch` (default `master`).

## Git

These are the Publish plugin's commands: switch it off (`lorewright plugins --off publish`) and they go.

| Command | What it does |
|---|---|
| `status` | Branch, remote, commits ahead/behind, and each changed file (`--json` too). |
| `pull` | Fetch and bring in the remote's commits: fast-forward, or a merge. Changes to the same note are put together. Where both sides changed the same words, nothing is brought in until the conflicts are resolved (`settle`). |
| `publish -m "<message>" <files…>` | Commit exactly these files (new, changed or deleted) and push. Anything else that changed stays uncommitted. Pulls first if the remote moved on. Without files, pushes what is already committed. |
| `sync [-m "<message>"] [--no-push] [<files…>]` | One safe round: move stale `.git/*.lock` files aside, fetch, pull if behind (keeping a safety ref under `refs/lorewright/before-sync/` first), commit only the files named, then push. It never force-pushes, and holds the push while the checker reports errors or the pull could not merge. Offline, it commits and waits. |
| `settle` | Fetch, and list what changed on both sides, with both versions of each spot (`--json` too). Changes nothing. |
| `settle <file>=<picks>… [--mine \| --theirs]` | Say what to keep: `mine`, `theirs` or `both` for each spot, in order with commas between, or one pick for them all. A field that holds one value can't be `both`. Picks are for the conflicts as last listed or synced. `--mine` or `--theirs` covers everything not named. Then all is merged in one commit and pushed. A safety ref is kept first, and both versions stay in git's history. |
| `sync --refs` | List the safety refs, newest first (`git reset --hard <ref>` goes back to one). |

The remote is the one `.lorewright/sync.toml` names (`remote = "origin"`), else the GitHub one (called `github`, or any on github.com), else the branch's upstream, else `origin`. Any git host works; only the app's "paste a GitHub address" box is GitHub's own.
It uses your own `git` and its sign-in. The app's **Publish** button (bottom bar) does the same.

In the app, the Publish panel's **Sync automatically** pulls when the vault opens and runs a sync round every few minutes (`.lorewright/sync.toml`: `auto`, `every_minutes`, `commit`, `push`). A round commits only the notes saved in the app since the last one; edits made in other programs wait for Publish. **Sync now** runs a round at once. When both sides changed the same words, the bottom bar says "2 to resolve": click it to choose what to keep.

## Map

A vault has a world map (`maps/world.json`, or `[map] data` in `.lorewright/build.toml`) and can
give any place a map of its own: `maps/<Note>.json` in the same format, keyed by note name, with
`"of": "<Note>"` and `"image"` pointing at its picture. A place's map sits under the map that has the
place on it, so the world holds Harrowmouth, and Harrowmouth's map holds its districts and buildings.

```
lorewright maps list                         # every map, nested
lorewright maps new Harrowmouth plan.jpg   # copy the picture to images/maps/, start maps/Harrowmouth.json
lorewright maps place Harrowmouth "Old Gate" [--at x,y | --near x,y]
lorewright maps find "Old Gate"              # which maps it is on, and where
lorewright maps fill 0.19,0.69 [--map <place>] [--spread 30] [--save "<Region>"]
```

`place` without `--at` picks a free spot on dry land (it reads the picture: the sea is the colour
round its edge, and anything clearly blue). `fill` is the smart region fill: the outline of the
painted region round the point, stopping at the sea, borders, rivers and other colours, as an
area's corners; `--save` writes it as that note's area.

`trace <x,y> <x,y> [--map <place>]` follows the painted map from one point to the other (map
fractions), along pixels like those at the two ends (a river's channel, a road), and prints the
corners as JSON. The map editor's **Follow the map** does the same between clicks.

`lorewright build` draws each placed note's page map from the most detailed map it is on. In the
app, a place with a map of its own wears a ring (double-click it, or **Open <place>'s map**), the
breadcrumb goes back up, opening a note moves the view to the map it is on (a note that isn't on a
map, such as a person or an event, shows the first placed note a field marked `place = true` in the types
links to, such as `location`, `inside` or `province`), and in edit mode
**Add a map for <place>…** and **Fill <place>** do what `maps new` and `maps fill` do.
A building or district made by **Generate** inside a town that has a map is pinned on it.

`lorewright site` writes every map too (hidden places' maps are left off with `--public`): the web
map has the same breadcrumb, ringed places and **Open <place>'s map**, at `#/map?m=<n>`.

## Timeline

Dates are read the way notes write them (see [Timeline.md](Timeline.md)): `11500`, `2A 450`,
`2A late`, `2A 400s`, `c. 450`, `[[The Second Age]]`, `before [[Event]]`, `after [[Event]]`.

| Command | What |
|---|---|
| `timeline [--where q] [--from date] [--to date]` | dated notes in order, grouped by age; undated ones last |
| `when <note>` | its date in world form, the absolute year, which age, how sure, other tellers' dates |
| `between <a> <b> [--where q]` | what happened between two dates or notes |
| `alive <date> [--where q]` | people whose lives cover a date (or a note's span) |
| `date set <note> <date> [--end]` | change a date; writes back to the field it came from (an `aat-*` year stays a bare number) |
| `dates migrate` | copy `aat-event-start-date` / `aat-event-end-date` into `date` / `end` in world form; old keys stay |

All take `--json`; `date set` and `dates migrate` take `--dry-run`.

## Calendar

`lorewright calendar` reads the calendar file: `calendar day <date>` (weekday, festivals, moons,
what happened), `calendar month <year> <month>`, `calendar year <year>`,
`calendar add <date> <n> days|weeks|months|years` and `calendar between <date> and <date>`.
See [Calendar.md](Calendar.md).

## Handouts

`lorewright handouts` lists the handout notes; `lorewright handout <note>` writes one for the
players as a PDF (or `--out x.png`, `--html`), with the GM's parts kept off, and `--check` reports
what it names that `reveals:` leaves out. Styles, exports and what prints: [Handouts.md](Handouts.md).

## Generators

| Command | What |
|---|---|
| `gen list` | the vault's pipelines, generators and lists |
| `gen list <name> [--roll N]` | a list's entries with their weights, or N of them rolled |
| `gen threads --from <note>` | loose threads round a note, and the command that starts something from each |
| `gen check` | problems in the generator files |
| `gen <run> --from <note> [--seed N] [--save r.json]` | draft a run and show it (nothing written) |
| `gen --request r.json --reroll <key> --pin <key>.<field>=<value> --off <stage> --fix <conflict>=<fixer> --save r.json` | change a saved draft |
| `gen --request r.json --choices <key>.<field>` | what a field could be instead, to give one with `--pin`; `--unpin <key>.<field>` takes one back, and `--reroll <key>.<field>` rerolls it alone |
| `gen <run> --use <key>=<note> --count <stage>=1-3` | fill a place with a note the vault has (`key=` drafts a new one again), and set how many new ones a stage makes |
| `gen <run> --limit <stage.field>=<values> --chance <stage[.field]>=<odds> --between <stage>=<note>` | change what a stage makes: what a field may be (`20-40`, or `a; b`), how often (`never`, `always`, 0 to 1), who a tie is between. `--fields <stage>` lists what can be limited |
| `gen <run> --move <key.field>=household --left <note.field>=<who>` | move an existing note that `--use` put there, with its household (or `alone`, or names), and say who takes what is left behind (`empty`, `keep` or a note) |
| `gen <run> --save-preset <name>`, `gen --preset <name>` | keep a run's stages, counts and limits by name, and use them again |
| `gen --request r.json --lock` | write it, as one transaction (with `--at`, a place goes on the map at that point) |
| `gen <run> --at x,y` | start at a map point: the run knows the region, rivers and towns there |
| `gen <run> --each <trait>` | dry-run from every note of a trait, and list the gaps in the lore it hit |
| `here x,y` | what the map says about a point |
| `titles [note]` | (roles plugin) characters' titles, worded from `role`, `role_of` and `.lorewright/roles.toml` |

## Export

`export <json|foundry> --out <dir> [--where <query>] [--view <name>] [--audience public|gm]` writes
the chosen notes for another tool: `lore.json` for game engines and scripts, or Foundry VTT journal
entries plus an `import.js` macro. `public` (the default) follows the wiki's hiding rules. See
[Export.md](Export.md). Both formats come from the `export` plugin; others add theirs.

## Import

`import <importer> <source> [--opt key=value] [--update]` brings notes in from a file or folder:
`markdown` reads a folder of `.md` files (a vault from another app, a notes folder), keeping each file's
frontmatter and folder (`--opt trait=<trait>` for files with no `components:`, `--opt flat=yes` to
file them where their trait usually lives, `--opt wikilinks=yes` to write their `[text](Note.md)` links
as `[[Note|text]]`; either way they count as links); `json` reads the `lore.json` that `export json` writes;
`worldanvil` reads a World Anvil world export in JSON, zipped or not (its secrets go behind the screen; see the
manual's "Import from World Anvil");
`kanka` reads a campaign exported from Kanka as JSON, the zip or its folder (`--opt <kind>=<trait>`, such as
`item=artifact`, to choose a kind's trait, `--opt unpublished=yes` for `publish: false` on every note).
`notion` reads a Markdown & CSV export (the zip or its folder), `legendkeeper` a `.lk` file, and `word` a
`.docx` or a folder of them (`--opt split=2` makes each heading down to level 2 a note). In these three a
folder, page or database named after a trait (`Characters`) gives its notes that trait, `--opt
trait.<Folder>=<trait>` says it for any other, and `--opt trait=<trait>` covers the rest.
Everything goes in as one change, checked and journalled like `set`: `--dry-run` shows the diff,
`--force` writes despite new checker errors, and `undo` takes it back. A note the vault already
has is skipped and reported; `--update` sets its fields and replaces its text instead. These
importers come from the `import` plugin; other plugins add theirs (see [Plugins.md](Plugins.md#importers)).

## Checker fixes

`check --json` gives every finding an `id` that stays the same while the finding does, and the
`fixes` it has, each with an `id` and what it `does` (`fixers` lists the ids alone): what the rule
offers (one-way links: `list-it`, `link-back`, `unlist`, `move-here`; broken links: `link-to`,
`write-it`, `take-off`) and any plugin action the finding names. `guess` says that only a person can
tell which is right. Each runs as an action: one checked, undoable change.

| Command | What |
|---|---|
| `fix <id>` / `fix <id>=<fixer>` | mend findings (first fixer unless one is named); `--dry-run` shows the diff |
| `fix <id>=write-it:<trait>` | write the note a link is waiting for, as this kind |
| `fix --all` | mend every finding with one sure answer; guesses are left alone |
| `actions [<note>]` | the actions the switched-on plugins offer (on one note) |
| `act <id> [--note <n>] [--select "<text>"]` | run one as a checked, undoable change; `--dry-run` shows the diff |
| `types-rust [--out fields.rs]` | typed field accessors for Rust code, from `.types/` |

A vault sets how loud each rule is in `.lorewright/rules.toml`, by the id `rules` shows:

```toml
[rules]
broken-link-body = "off"   # off, warning or error
alias-clash = "error"
```

Errors block a change that would add more of them (unless `--force`); warnings never do, and their rules don't
run for an edit at all, so a slow one costs only a `check`.
