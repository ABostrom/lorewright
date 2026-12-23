---
name: lorewright
description: Read, search, link and edit a Lorewright vault (an Obsidian-style wiki of typed Markdown notes under docs/, with schemas in .types/) through the `lorewright` command line. Use it for any question about the vault's notes (people, places, factions, events, links, maps, timeline) and for every change to them.
---

# Working in a Lorewright vault

A Lorewright vault is a folder of Markdown notes under `docs/`. Each note's frontmatter lists its
traits (`components: [settlement]`), and each trait's schema in `.types/` says which fields it has
and what each link field must point at. Notes are linked by name (`[[Name]]`), and many links
come in pairs (a settlement's `province` and its region's `settlements`).

The `lorewright` CLI reads and changes the vault through the same core as the Lorewright app. It
plans each change in memory, checks it, keeps paired links in step, bumps `updated:`, writes it in
one go and records it so `lorewright undo` takes it back.

## Start

- Run it from the vault's root (the folder holding `docs/` and `.types/`), or pass `--root <path>`.
  On Windows the program may be `lorewright-cli.exe` (in `%LOCALAPPDATA%\Lorewright\current\`).
- `lorewright commands` lists every command this vault has, plugins' included.
  `lorewright <command> --help` explains one with examples. `lorewright commands --json` gives
  every command's usage, arguments, defaults, examples and what it changes, in one call.
- The vault may have its own instructions (CLAUDE.md, AGENTS.md, a README): they win over this.

## Rules

1. **Change notes through the CLI**, not by editing frontmatter by hand: `set`, `add`, `remove`,
   `new`, `rename`, `move`, `retype`, `write`. Hand edits skip the paired links, the checker and
   undo. Body prose may be edited by hand, but `write --section` is safer.
2. **Read narrow.** `context` or `outline` first, then `get --fields a,b` or `get --section
   <heading>`, and `query ... --select a,b`. `outline` gives each section's size: read a
   long one with `--brief`, or in parts with `--limit 20000` and the `--from` it ends with.
3. **Use `--json`** whenever you will parse the answer. A change prints
   `{"status": "written"|"dry-run"|"unchanged"|"refused", "files": [...], "did": [...],
   "errors_before": n, "errors_after": n}`, with `"why"` naming the new errors if it adds any.
4. **`--dry-run` first** for anything wide: `--where`, `apply`, `fix --all`, `rename`,
   `move-folder`, `mentions --link`. It prints the diff and writes nothing.
5. **Don't force past the checker.** A change that would add checker errors is refused (exit 1);
   fix the cause instead of adding `--force`. `lorewright check --summary` after a session of edits.
6. **Batch** many edits into one `apply` (JSON lines): one check, one undo.
7. **Don't invent.** Fill a field only with what the notes (or the person you work for) say.
   A blank field is better than a plausible guess that will read as settled fact.
8. Names, not paths: a note is found by its name or an alias, case and apostrophes forgiven.
   A miss suggests the nearest name ("did you mean").

## Recipes

Find something:
```
lorewright query 'settlement && province == [[Greyvale]]' --select size,controlled_by --json
lorewright mentions "Greyvale"               # named in text but not linked
lorewright missing --limit 20                # linked but not written yet
```

Read a note:
```
lorewright context Millford --json           # fields, headings, links out and in: one call
lorewright outline Millford                  # headings with line counts
lorewright get Millford --fields province,size
lorewright get Millford --section History
```

Make and change notes:
```
lorewright new settlement Ashford --set province=Greyvale size=village --dry-run
lorewright new character "Mira Vey" --from Millford        # links and folder from context
lorewright write Ashford --section History "What to say there."
lorewright set Ashford province Greyvale                      # the region's settlements list follows
lorewright add Ashford tags river market
lorewright set status draft --where 'settlement && status == stub' --dry-run
lorewright rename Ashford "Ash Ford" --alias                  # every link is rewritten
lorewright retype Ashford --add region
lorewright undo                                               # take the last change back
```

Many changes as one (`lorewright apply --help` lists every op):
```
lorewright apply - <<'EOF'
{"op":"new","traits":["settlement"],"name":"Ashwick","in":"Places"}
{"op":"set","note":"Ashwick","field":"province","values":["Greyvale"]}
{"op":"write","note":"Ashwick","whole":true,"text":"What there is to say."}
{"op":"add","where":"settlement && status == stub","field":"tags","items":["new"]}
EOF
```

Check and mend:
```
lorewright check --summary
lorewright check --only Places --json        # each finding has an id and its fixers
lorewright fix <id> --dry-run                # or fix <id>=<fixer>, or fix --all
```

Anything bigger, as a script. These commands are the whole interface, so there is no server to connect
to: read with `--json`, work out the changes in code, and send them as one `apply`:
```python
import json, subprocess

def lorewright(*args, stdin=None):
    done = subprocess.run(["lorewright", *args, "--json"], input=stdin, capture_output=True, text=True, encoding="utf-8")
    if done.returncode:
        raise SystemExit(done.stdout + done.stderr)
    return json.loads(done.stdout)

notes = lorewright("query", "settlement && !tags")
steps = [{"op": "add", "note": n["name"], "field": "tags", "items": ["to-sort"]} for n in notes]
print(lorewright("apply", "-", "--dry-run", stdin="\n".join(map(json.dumps, steps))))
```

With the Graph plugin on:
```
lorewright refs "One note" --json            # who links to it, and the sentence for each mention
lorewright around "One note" --depth 2           # everything within two links of it
lorewright chains "One note" "Another"       # how two notes are connected
lorewright find "two words"                  # every line with these words, best notes first
lorewright find who betrayed the reeve       # no such line? the notes that come nearest
lorewright around "One note" --depth 1 --json    # the rest of an answer is often one link from the best match
```

## Queries

`settlement && province == [[Greyvale]] && status != canon`. A bare word is a trait test
(`character`) or a filled field (`status`); `Trait.field` tests both. Operators: `== != < <= > >=`,
`contains`, `in [a, b]`, `&& || !` and brackets. Links compare by target, numbers as numbers,
enums in their schema's order (`size >= town`). `field == ''` finds notes with no value.
Pseudo-fields: `name`, `path`, `traits`, `body`, `links`, `tags`. Saved views (`lorewright views
list`) are named queries: `--view <name>` wherever `--where` is taken.

## Output and exit codes

- `0`: done. `1`: a change was refused, or `check` found anything, warnings included. `2`: the command failed
  (`error: ...` on stderr; with `--json`, `{"error": "..."}` on stderr).
- Read commands print short text, or one JSON value with `--json`.

## Every command

One line each; `lorewright <command> --help` or [reference.md](reference.md) for the rest.

### Start here

- `lorewright commands [<name>...]`: Every command this vault has (built-in and plugins'), one line each; with --json, each one's usage, arguments, defaults, examples and what it changes
- `lorewright init [--preset <lore|wiki>] [--type <trait>]`: Start a vault: a few traits in .types/, and for a wiki the worldbuilding plugins switched off *(writes files)*
- `lorewright agents [--write] [--for <claude,codex,gemini>] [--out <path>] [--generic]`: The agent skill for this vault: a SKILL.md (the Agent Skills format Claude Code, Codex, Gemini CLI, Cursor and others read) and a reference.md listing every command in full *(changes with a flag)*

### Read and find

- `lorewright get <note> [--fields <a,b>] [--section <heading>] [--body] [--brief] [--limit <characters>] [--from <line>]`: Read a note: its fields, or just some of them, or one section of its body
- `lorewright outline <note>`: A note's headings with the size of each section: a map of a long note before reading part of it
- `lorewright context <note>`: Everything around a note in one go: fields, outline, links out, links in
- `lorewright query [<expr>] [--view <name>] [--select <a,b>] [--count] [--limit <n>]`: Find notes
- `lorewright missing [--limit <n>]`: Link targets with no note yet, most-linked first: the to-do list
- `lorewright orphans [--only <path>]`: Notes nothing links to
- `lorewright mentions [<note>] [--all] [--first] [--link] [--limit <n>]`: Notes that name this one (or an alias) in plain text without linking it *(changes with a flag)*
- `lorewright stats`: Counts by trait, status and folder
- `lorewright views list`: Every saved view and its query
- `lorewright views run <name> [--select <a,b>] [--limit <n>]`: The notes a saved view finds, in the view's order
- `lorewright views save <name> <query>`: Save a query as a view (replaces a view of the same name) *(changes notes)*
- `lorewright views rm <name>`: Delete a saved view *(changes notes)*

### Change notes

- `lorewright set <note> <field> <values>... | lorewright set <field> <values>... --where <query>`: Set a field (lists take several values) *(changes notes)*
- `lorewright add <note> <field> <items>... | lorewright add <field> <items>... --where <query>`: Add items to a list field *(changes notes)*
- `lorewright remove <note> <field> [<items>...] | lorewright remove <field> [<items>...] --where <query>`: Remove items from a list field (or clear a scalar) *(changes notes)*
- `lorewright rename <note> <new-name> [--alias]`: Rename a note and fix every link to it *(changes notes)*
- `lorewright move <note> <folder> | lorewright move <folder> --where <query>`: Move a note to another folder (under docs/) *(changes notes)*
- `lorewright move-folder <from> <to>`: Rename or move a folder (under docs/) with every note in it *(changes notes)*
- `lorewright new <traits> <name> [--in <folder>] [--set <field=value>] [--from <note>]`: Make a note from its traits' templates *(changes notes)*
- `lorewright write <note> [<text>] [--section <heading>] [--append] [--whole]`: Write a note's text: one section (`--section Description`, sub-sections included), or the whole body with --whole *(changes notes)*
- `lorewright retype [<note>] [--add <a,b>] [--drop <a,b>] [--where <query>]`: Add or drop traits *(changes notes)*
- `lorewright apply <file>`: Run many commands as one change: a JSON-lines file (or - for stdin), one object a line, e.g. {"op":"set","note":"Millford","field":"province","values":["Greyvale"]} *(changes notes)*
- `lorewright history [--limit <n>]`: List recent changes made through Lorewright (newest first)
- `lorewright undo [--forget]`: Undo the newest change *(changes notes)*
- `lorewright actions [<note>]`: The actions the switched-on plugins offer: everywhere, or on one note
- `lorewright act <id> [--note <note>] [--select <a,b>]`: Run a plugin's action as one checked, undoable change *(changes notes)*

### Check and mend

- `lorewright check [--summary] [--only <path>] [--profile]`: Check notes against the trait schemas
- `lorewright plugins [--on <ids>] [--off <ids>] [--check]`: The plugins built into this CLI that the vault has on (.lorewright/plugins.toml) *(changes with a flag)*
- `lorewright rules`: Every checker rule, its id and how loud it is in this vault (.lorewright/rules.toml)
- `lorewright callouts [--css]`: The callout types the switched-on plugins give meaning to (`[!truth]`...)
- `lorewright settings [<plugin>] [--set <set>] [--reset]`: Each switched-on plugin's settings and this vault's values (.lorewright/plugins/<id>.toml); change one with --set, put a plugin back to its defaults with --reset *(changes with a flag)*
- `lorewright hooks`: The hook points where plugins step in, and which plugins answer at each, in the order they run; then any trouble (a hook that crashed, failed or ran slow)
- `lorewright types-rust [--out <path>]`: Typed field access for Rust code that reads notes: writes a module with a function per field of every trait (`character::father(&note)`), so a field renamed in .types/ fails to compile where it is read *(changes with a flag)*
- `lorewright fix [<ids>...] [--all]`: Mend checker findings by id (from `check --json`): `fix one-way-link:3f9a2c1b` uses its first fixer, `fix one-way-link:3f9a2c1b=unlist` picks one *(changes notes)*

### Build

- `lorewright build [--steps <a,b>] [--note <notes>]`: Bring generated parts up to date: runs each switched-on plugin's build steps (`lorewright plugins` lists them), then the vault's own (.lorewright/build.toml), as one checked change *(changes notes)*

### Packages

- `lorewright package new <dir> [--lorewright <folder>]`: Start a plugin: a small Rust crate that builds, runs and has a test *(writes files)*
- `lorewright package build <dir> [--out <folder>]`: Build a plugin's crate, or a workspace of them, into packages: a folder each, with plugin.toml and plugin.wasm *(writes files)*
- `lorewright package pack <dir> --out <folder>`: Pack a plugin as <id>-<version>.tar.gz into a catalogue folder and add it to that folder's index.json (what the catalogue's CI runs) *(writes files)*
- `lorewright package install <dir>`: Install a plugin from its folder, for every vault on this computer *(installs)*
- `lorewright package uninstall <id>`: Remove an installed plugin *(installs)*
- `lorewright package list`: The packages installed on this computer, and any this Lorewright can't run
- `lorewright package catalogue`: The packages in the catalogue, and which are installed or have an update
- `lorewright package get <id>`: Install a package from the catalogue, or update it *(installs)*
- `lorewright package update`: Install every update the catalogue has for the packages installed here *(installs)*

### Maps

- `lorewright here <at>`: What the world map knows about a point ("x,y" fractions): the region, rivers, coast, mountains and settlements around it
- `lorewright trace <from> <to> [--map <place>]`: Follow the painted map from one point to another (map fractions "x,y"), along pixels like those at the two ends: prints the corners as JSON, ready for the map file
- `lorewright maps list`: Every map, nested under the map it sits in, with how many places each has
- `lorewright maps new <place> <picture>`: Give a place a map of its own from a picture: copies it to images/maps/ and starts maps/<place>.json (same format as the world map, keyed by note name) *(changes notes)*
- `lorewright maps place <map> <name> [--at <x,y>] [--near <x,y>]`: Put a note on a place's map as a point: at "x,y" (map fractions), or on a free spot of dry land near the middle (or near --near "x,y") *(changes notes)*
- `lorewright maps find <name>`: Which maps a note is on, and where
- `lorewright maps fill <at> [--map <place>] [--spread <n>] [--save <note>]`: Smart region fill: the outline of the painted region around "x,y" (map fractions), as an area's corners *(changes with a flag)*

### Graph (plugin)

- `lorewright refs <note> [--depth n] [--where q | --view v] [--limit n]`: who links to it, by field, with the sentence for each mention; --depth 2+ follows who links to those
- `lorewright around <note> [--depth n] [--where q | --view v] [--fields a,b] [--no-text] [--through-hubs] [--limit n]`: every note within n steps, by distance and trait
- `lorewright chains <a> <b> [--max n] [--len n] [--fields a,b] [--no-text] [--through-hubs] [--avoid x,y] [--short]`: the ways a and b are linked, shortest first, quoting text links
- `lorewright find <words> [--where q | --view v] [--limit n] [--body]`: every line holding all the words, best notes first, with its heading; if no line has them all, the notes that come nearest

### Ties (plugin)

- `lorewright kin <note> [--up n] [--down n]`: parents, children and partners as a tree; siblings worked out
- `lorewright relation <a> <b>`: what a is to b ("first cousin once removed") and the chain of links
- `lorewright path <a> <b> [--via f,g]`: the shortest chain of links either way
- `lorewright ties <note>`: every link out, every link in (by field), and worked-out kin
- `lorewright sides <faction> [<faction>]`: who stands with it; with two, who stands with both and kin across
- `lorewright tensions`: partners, kin and friends on rival sides, with the rivalry

### Lineage (plugin)

- `lorewright family <note> [--steps N]`: a family chart as a ```mermaid block (Obsidian draws it)

### Roles (plugin)

- `lorewright titles [note]`: characters' titles ("Reeve of Millford"); without a note, every character with a role

### Knowledge (plugin)

- `lorewright claims <note>`: its claims, their truth, and who tells, believes or doubts them
- `lorewright lies [--by <holder>]`: lies, who tells them and who believes them
- `lorewright believes <holder> [--false]`: what a holder believes, with their groups' common beliefs
- `lorewright who-knows <Note#^id>`: every holder's stance on one claim
- `lorewright view-as <holder> <note>`: the note as that holder would read it

### Generators

- `lorewright gen [<run>] [--from <note>] [--seed <n>] [--off <stage>] [--pin <key.field=value>] [--reroll <key>] [--fix <conflict=fixer>] [--request <file.json>] [--save <file.json>] [--lock] [--at <x,y>] [--each <trait>]`: Make notes with the vault's generators and pipelines (the generators plugin) *(changes with a flag)*

### Timeline

- `lorewright timeline [--where <query>] [--from <date or note>] [--to <date or note>]`: Dated notes in order (ages, events, lives), in the world's own dates
- `lorewright when <note>`: When a note happened: its date in world form, the absolute year, and how sure it is
- `lorewright between <a> <b> [--where <query>]`: What happened between two dates or notes
- `lorewright alive <date> [--where <query>]`: Who was alive at a date (or during a note's span)
- `lorewright date set <note> <date> [--end]`: Set a note's date (or with --end, when it ended) *(changes notes)*
- `lorewright dates migrate`: Copy `aat-event-start-date` / `aat-event-end-date` into `date` / `end` in the world's own form *(changes notes)*

### Handouts (plugin)

- `lorewright handout <note> [--style <s>] [--paper <size>] [--title] [--no-title] [--out <file>] [--pdf] [--png] [--html] [--check] [--allow-unhidden]`: Write a handout for the players *(writes files)*
- `lorewright handouts [--campaign <c>] [--from <note>] [--export <kind>]`: List the vault's handout notes, and with --export write each one *(changes with a flag)*

### Calendar (plugin)

- `lorewright calendar [day <date> | month <year> <month> | year <year> | add <date> <n> days|weeks|months|years | between <date> and <date>]`: the world's calendar and date maths

### Publish and pull (plugin)

- `lorewright status`: what has changed in the vault's git repository, and how far it is from the remote
- `lorewright pull`: bring in what changed on the remote (fast-forward, or merge) *(git)*
- `lorewright publish [-m <message>] [<files>...]`: commit the given files and push them to the remote *(git)*
- `lorewright sync [-m <message>] [--no-push] [--refs] [<files>...]`: one safe round of pull, commit and push *(git)*

### Export and import (plugin)

- `lorewright export [<format>] [--out <dir>] [--where <query>] [--view <name>] [--audience <public|gm>] [--allow-unhidden] [--opt <key=value>]`: Write the notes for another tool *(writes files)*
- `lorewright import [<importer>] [<source>] [--opt <key=value>] [--update]`: Bring notes in from a folder or file *(changes notes)*

### Website (plugin)

- `lorewright site [--out <dir>] [--public] [--allow-unhidden] [--title <t>] [--repo <owner/name>] [--branch <b>]`: Write the vault as a website: the browser app, every note as HTML, the maps and pictures *(writes files)*
