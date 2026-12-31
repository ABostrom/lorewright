# lorewright command reference

Written by `lorewright agents` from the CLI itself. `lorewright commands --json` has the same, as JSON.

## Options every command takes

- `--root <path>`: The vault's folder: it holds .types/, and the notes in docs/ or, without one, anywhere in it (default .)
- `--json`: Machine-readable output
- `--dry-run`: Show what a change would do (a diff) and write nothing
- `--force`: Write even if the checker would report more errors afterwards
- `--quiet`: Only the essentials

## Getting started

### commands

Every command this vault has (built-in and plugins'), one line each; with --json, each one's usage, arguments, defaults, examples and what it changes

```
lorewright commands [<name>...]
```

The place for an AI agent (or a script) to start

- `<name>`: Only this command (`get`, `maps place`), in full, or a group's (`graph`, `timeline`), a line each (repeatable)

```
lorewright commands
lorewright commands --json
lorewright commands get --json
lorewright commands timeline
```

Changes: nothing (read only). From: built-in.

### init

Create a vault: a few traits in .types/, and for a wiki the worldbuilding plugins switched off

```
lorewright init [--preset <lore|wiki>] [--type <trait>]
```

The folder may hold notes already, in docs/ or at its top level; they stay where they are

- `--preset <lore|wiki>`: The preset: lore or wiki (default lore)
- `--type <trait>`: Give this trait to every note that has none (`lorewright undo` takes it back)

```
lorewright init
lorewright init --preset wiki --type page
lorewright --root ../handbook init --preset wiki --dry-run
```

Changes: files outside the notes. From: built-in.

### agents

The agent skill for this vault: a SKILL.md (the Agent Skills format Claude Code, Codex, Gemini CLI, Cursor and others read) and a reference.md listing every command in full

```
lorewright agents [--write] [--for <claude,codex,gemini>] [--out <path>] [--generic]
```

Prints the SKILL.md; --write puts the files into the vault: .claude/skills/lorewright/ for Claude, .agents/skills/lorewright/ for Codex and Gemini, and a short pointer block in AGENTS.md and GEMINI.md (a rerun replaces it and leaves the rest of the file alone)

- `--write`: Write the files into the vault (see --for)
- `--for <claude,codex,gemini>`: Which agents to write for: claude, codex, gemini (default: all three) (repeatable)
- `--out <path>`: Instead, write SKILL.md and reference.md into this folder
- `--generic`: Leave out what this vault's plugins add: only the built-in commands and the plugins switched on by default (for a skill that ships with Lorewright)

```
lorewright agents
lorewright agents --write
lorewright agents --write --for claude
lorewright agents --out skills/lorewright
```

Changes: files outside the notes, only with --write; otherwise nothing. From: built-in.

## Read and find

### get

Read a note: all fields, chosen fields, or one section of its body

```
lorewright get <note>... [--fields <a,b>] [--names] [--follow <levels>] [--section <heading>] [--body] [--brief] [--limit <characters>] [--from <line>]
```

- `<note>`: The note's name, an alias or its path. Case and apostrophes are forgiven. Several notes are answered one after another (with --json, as a list) (repeatable)
- `--fields <a,b>`: Comma-separated fields to show (default: all). `province.ruler` is a field of the note province links to (repeatable)
- `--names`: Only what those fields hold, one a line: the names of the notes they link to
- `--follow <levels>`: Follow those fields from note to note, this many links far; 0 goes on to the end
- `--section <heading>`: Show only this section of the body (heading text)
- `--body`: Include the whole body
- `--brief`: Only the opening of the section (or of the body), and the headings below it with their sizes
- `--limit <characters>`: Stop at the last line end within this many characters, and say how to go on
- `--from <line>`: Go on from this line, as the last answer or `outline --json` counts them

```
lorewright get Millford --json
lorewright get Millford --fields province,size
lorewright get Millford --fields province.ruler --names
lorewright get "Aldric Vey" --fields parents --follow 3 --names
lorewright get Millford Greyvale "House Vey" --fields status
lorewright get Millford --section History
lorewright get Millford --section History --brief
lorewright get Millford --section History --limit 20000 --from 212
```

Changes: nothing (read only). From: built-in.

### outline

A note's headings with the size of each section: a map of a long note before reading part of it

```
lorewright outline <note>
```

- `<note>`: The note's name

```
lorewright outline Millford
```

Changes: nothing (read only). From: built-in.

### context

A note's fields, outline, outgoing links and incoming links

```
lorewright context <note>
```

- `<note>`: The note's name

```
lorewright context Millford --json
```

Changes: nothing (read only). From: built-in.

### query

Find notes

```
lorewright query [<expr>] [--view <name>] [--select <a,b>] [--count] [--count-by <field>] [--sort <field>] [--names] [--limit <n>]
```

`Character && house == [[House Vey]] && age > 16`.

Besides their fields, every note has `name`, `path`, `traits`, `tags`, `body`, `links` (in its text), `links_to` (in its text and fields) and `links_in` (how many notes link to it), and `linked_from == [[Millford]]` finds what a note links to. `house.seat == [[Millford]]` asks the note that `house` links to. A trait, field or note that isn't there is said on stderr.

- `<expr>`: The query. Leave it out with --view, or for every note with --sort, --count-by and the like
- `--view <name>`: Run a saved view instead (by name)
- `--select <a,b>`: Comma-separated fields to print for each match (repeatable)
- `--count`: Print only how many match
- `--count-by <field>`: Print how many of the matches have each value of this field, the commonest first
- `--sort <field>`: Sort by this field (-field: largest first). Numbers sort as numbers
- `--names`: Only names: the text is that already, so this is for a plain list with --json
- `--limit <n>`: At most this many matches (0: all) (default 0)

```
lorewright query 'settlement && province == [[Greyvale]]' --select size,population --json
lorewright query 'character && house == ''' --count
lorewright query settlement --count-by province
lorewright query --sort -links_in --select links_in --limit 10
lorewright query 'links_to == [[Millford]] && links_to == [[House Vey]]'
lorewright query 'character && house.seat == [[Millford]]'
lorewright query --view Towns --limit 20
```

Changes: nothing (read only). From: built-in.

### missing

Link targets with no note, most-linked first

```
lorewright missing [--limit <n>] [--names]
```

- `--limit <n>`: How many to list (30 unless given, 0: all)
- `--names`: Only the names, one a line and all of them: the cheapest answer to read

```
lorewright missing --limit 10 --json
lorewright missing --names
```

Changes: nothing (read only). From: built-in.

### orphans

Notes nothing links to

```
lorewright orphans [--names] [--limit <n>] [--only <path>]
```

- `--names`: Only the names, not the paths
- `--limit <n>`: How many to list (all unless given)
- `--only <path>`: Only notes whose path contains this text

```
lorewright orphans --only Places
lorewright orphans --names
```

Changes: nothing (read only). From: built-in.

### mentions

Notes that name this one (or an alias) in plain text without linking it

```
lorewright mentions [<note>] [--all] [--first] [--link] [--names] [--misspelt] [--limit <n>]
```

With --all, every note named somewhere without a link, most-mentioned first: the links still to make

- `<note>`: The note whose name to look for (leave out with --all)
- `--all`: Every note in the vault, counted: how often each is named without a link. Counts only mentions written with a capital, so a note called Nature isn't credited with "nature"
- `--first`: Only the first mention in each note, written with a capital, and only in notes that don't link it anywhere yet (the wiki habit: link a name the first time a note uses it)
- `--link`: Turn every mention listed into a link
- `--names`: Only the names of the notes, one a line and all of them
- `--misspelt`: Also names with one mistake: a letter missing, extra or wrong, two swapped, or a space left out
- `--limit <n>`: How many to list (50 unless given, 0: all)

```
lorewright mentions Greyvale
lorewright mentions Greyvale --names
lorewright mentions "Aldric Vey" --misspelt
lorewright mentions Greyvale --first --link --dry-run
lorewright mentions --all --limit 20
```

Changes: notes in the vault (checked, journalled: `lorewright undo` takes it back; --dry-run shows the diff), only with --link; otherwise nothing. From: built-in.

### stats

Counts by trait, status and folder

```
lorewright stats
```

```
lorewright stats --json
```

Changes: nothing (read only). From: built-in.

### views list

Every saved view and its query

```
lorewright views list
```

```
lorewright views list
```

Changes: nothing (read only). From: built-in.

### views run

The notes a saved view finds, in the view's order

```
lorewright views run <name> [--select <a,b>] [--limit <n>]
```

- `<name>`: The view's name
- `--select <a,b>`: Comma-separated fields to print for each match (repeatable)
- `--limit <n>`: At most this many (0: all) (default 0)

```
lorewright views run Towns --select size --json
```

Changes: nothing (read only). From: built-in.

### views save

Save a query as a view (replaces a view of the same name)

```
lorewright views save <name> <query>
```

- `<name>`: The view's name
- `<query>`: The query (`lorewright query --help`)

```
lorewright views save Towns 'settlement && size >= town'
```

Changes: notes in the vault (checked, journalled: `lorewright undo` takes it back; --dry-run shows the diff). From: built-in.

### views rm

Delete a saved view

```
lorewright views rm <name>
```

- `<name>`: The view's name

Changes: notes in the vault (checked, journalled: `lorewright undo` takes it back; --dry-run shows the diff). From: built-in.

## Change notes

### set

Set a field (lists take several values)

```
lorewright set <note> <field> <values>... | lorewright set <field> <values>... --where <query>
```

Two-way links are kept in step. `set <note> <field> <values...>`, or `set <field> <values...> --where <query>`

- `<args>`: `<note> <field> <values...>`, or `<field> <values...>` with --where (repeatable)
- `--where <query>`: Every note this query matches (then leave out the note)

```
lorewright set Millford province Greyvale
lorewright set Millford aliases "Mill Ford" "The Ford"
lorewright set status draft --where 'settlement && status == stub' --dry-run
```

Changes: notes in the vault (checked, journalled: `lorewright undo` takes it back; --dry-run shows the diff). From: built-in.

### add

Add items to a list field

```
lorewright add <note> <field> <items>... | lorewright add <field> <items>... --where <query>
```

`add <note> <field> <items...>` or with --where

- `<args>`: `<note> <field> <items...>`, or `<field> <items...>` with --where (repeatable)
- `--where <query>`: Every note this query matches (then leave out the note)

```
lorewright add Millford tags market river
lorewright add tags reviewed --where 'waterway'
```

Changes: notes in the vault (checked, journalled: `lorewright undo` takes it back; --dry-run shows the diff). From: built-in.

### remove

Remove items from a list field (or clear a scalar)

```
lorewright remove <note> <field> [<items>...] | lorewright remove <field> [<items>...] --where <query>
```

Like `add`

- `<args>`: `<note> <field> [<items...>]` (no items clears the field), or the same without the note with --where (repeatable)
- `--where <query>`: Every note this query matches (then leave out the note)

```
lorewright remove Millford tags market
lorewright remove Millford province
```

Changes: notes in the vault (checked, journalled: `lorewright undo` takes it back; --dry-run shows the diff). From: built-in.

### rename

Rename a note and fix every link to it

```
lorewright rename <note> <new-name> [--alias]
```

- `<note>`: The note to rename
- `<new-name>`: Its new name (also the file's name)
- `--alias`: Keep the old name as an alias

```
lorewright rename Millford "Mill Ford" --alias --dry-run
```

Changes: notes in the vault (checked, journalled: `lorewright undo` takes it back; --dry-run shows the diff). From: built-in.

### move

Move a note to another folder (under docs/)

```
lorewright move <note> <folder> | lorewright move <folder> --where <query>
```

Links that name the old folder are mended

- `<args>`: `<note> <folder>`, or just `<folder>` with --where (repeatable)
- `--where <query>`: Every note this query matches (then leave out the note)

```
lorewright move Millford Places/Greyvale
lorewright move Places/Towns --where 'settlement && size == town'
```

Changes: notes in the vault (checked, journalled: `lorewright undo` takes it back; --dry-run shows the diff). From: built-in.

### move-folder

Rename or move a folder (under docs/) with every note in it

```
lorewright move-folder <from> <to>
```

`move-folder Places World/Places`

- `<from>`: The folder under docs/
- `<to>`: Its new path under docs/

```
lorewright move-folder Places World/Places --dry-run
```

Changes: notes in the vault (checked, journalled: `lorewright undo` takes it back; --dry-run shows the diff). From: built-in.

### new

Make a note from its traits' templates

```
lorewright new <traits> <name> [--in <folder>] [--set <field=value>] [--from <note>] [--all-fields]
```

`new settlement "Ashford" --in Places --set province=Greyvale`

- `<traits>`: Comma-separated traits; the first decides the template's body
- `<name>`: The new note's name
- `--in <folder>`: Folder under docs/. Without it (or --from), where notes of its first trait mostly live
- `--set <field=value>`: field=value, one or more (`--set size=village province="The High Downs"`); lists split on ';' (repeatable)
- `--from <note>`: Make it in the context of this note: a character from a house gets the house and affiliation, a settlement from a region gets the province and continent, and the folder is where that kind of note already lives nearest it
- `--all-fields`: Write every field its traits have, the ones with no value too (`harbour: ''`)

```
lorewright new settlement Ashford --set province=Greyvale size=village
lorewright new character "Aldric Vey" --from "House Vey"
lorewright new region,feature "Grey Wood" --in Places
```

Changes: notes in the vault (checked, journalled: `lorewright undo` takes it back; --dry-run shows the diff). From: built-in.

### write

Write a note's text: one section (`--section Description`, sub-sections included), or the whole body with --whole

```
lorewright write <note> [<text>] [--section <heading>] [--append] [--whole]
```

The text is the last argument, or stdin when it is `-` or left out. --append adds to the end instead of replacing. A section the note lacks is added at the end

- `<note>`: The note to write in
- `--section <heading>`: The heading whose section to write (its words, with or without the #s)
- `--append`: Add to the end of the section (or body) instead of replacing it
- `--whole`: Replace the whole body (needed without --section, unless --append)
- `<text>`: The text (Markdown). `-` or left out: read it from stdin

```
lorewright write Millford --section History "Built where the old ford was."
lorewright write Millford --section History --append "It burned in the third winter."
cat body.md | lorewright write Millford --whole -
```

Changes: notes in the vault (checked, journalled: `lorewright undo` takes it back; --dry-run shows the diff). From: built-in.

### retype

Add or remove traits

```
lorewright retype [<note>] [--add <a,b>] [--drop <a,b>] [--where <query>]
```

- `<note>`: The note (leave it out with --where)
- `--add <a,b>`: Comma-separated traits to add (their empty fields come with them) (repeatable)
- `--drop <a,b>`: Comma-separated traits to drop (repeatable)
- `--where <query>`: Every note this query matches

```
lorewright retype Millford --add landmark
lorewright retype --drop feature --where 'region && feature'
```

Changes: notes in the vault (checked, journalled: `lorewright undo` takes it back; --dry-run shows the diff). From: built-in.

### apply

Run many commands as one change: a JSON-lines file (or - for stdin), one object a line, e.g. {"op":"set","note":"Millford","field":"province","values":["Greyvale"]}

```
lorewright apply <file>
```

Ops and their keys ("note" or "where" picks the notes, where it makes sense): set {field, values}; add / remove {field, items}; rename {note, to, alias?}; move {folder}; new {traits, name, in?, set: {field: value}, all_fields?}; retype {add?, drop?}; write {section?, text, append?, whole?}.

- `<file>`: The JSON-lines file, or `-` for stdin

```
lorewright apply plan.jsonl --dry-run
lorewright apply - < plan.jsonl
```

Changes: notes in the vault (checked, journalled: `lorewright undo` takes it back; --dry-run shows the diff). From: built-in.

### history

List recent changes made through Lorewright (newest first)

```
lorewright history [--limit <n>]
```

- `--limit <n>`: How many changes to list (0: all) (default 20)

```
lorewright history --limit 5
```

Changes: nothing (read only). From: built-in.

### undo

Undo the newest change

```
lorewright undo [--forget]
```

Refuses if a file it touched has changed since

- `--forget`: Drop the newest change from the undo list without writing anything (when its files were edited since, so undoing it would overwrite that)

```
lorewright undo --dry-run
lorewright undo
```

Changes: notes in the vault (checked, journalled: `lorewright undo` takes it back; --dry-run shows the diff). From: built-in.

### actions

The actions the switched-on plugins offer: everywhere, or on one note

```
lorewright actions [<note>]
```

Run one with `act`

- `<note>`: A note: list the actions offered on it

```
lorewright actions
lorewright actions Millford --json
```

Changes: nothing (read only). From: built-in.

### act

Run a plugin's action as one checked, undoable change

```
lorewright act <id> [--note <note>] [--select <a,b>]
```

With --dry-run, shows the diff only

- `<id>`: The action's id (`lorewright actions` lists them)
- `--note <note>`: The note it acts on
- `--select <a,b>`: Text in the note's body to act on, as if selected (the first place it appears)

```
lorewright act mark-stub --note Millford --dry-run
lorewright act claim-from-selection --note "Aldric Vey" --select "the bridge fell"
```

Changes: notes in the vault (checked, journalled: `lorewright undo` takes it back; --dry-run shows the diff). From: built-in.

## Check and fix

### check

Check notes against the trait schemas

```
lorewright check [--summary] [--only <path>] [--profile]
```

- `--summary`: Counts only
- `--only <path>`: Only findings whose path contains this text
- `--profile`: Time loading the vault and each rule, slowest first, instead of listing findings

```
lorewright check --summary
lorewright check --only Places --json
lorewright check --profile
```

Changes: nothing (read only). From: built-in.

### plugins

Every plugin, on or off for this vault (.lorewright/plugins.toml), and what each one adds here

```
lorewright plugins [--on <ids>] [--off <ids>] [--check]
```

A view's panel opens in the app

- `--on <ids>`: Switch these on (plugin ids) (repeatable)
- `--off <ids>`: Switch these off (repeatable)
- `--check`: Start each one that runs from its package, to see that this Lorewright is whole

```
lorewright plugins
lorewright plugins --on knowledge --off lore-rules
```

Changes: notes in the vault (checked, journalled: `lorewright undo` takes it back; --dry-run shows the diff), only with --on/--off; otherwise nothing. From: built-in.

### rules

Every checker rule, its id and its level in this vault (.lorewright/rules.toml)

```
lorewright rules
```

```
lorewright rules --json
```

Changes: nothing (read only). From: built-in.

### callouts

The callout types the switched-on plugins give meaning to (`[!truth]`...)

```
lorewright callouts [--css]
```

- `--css`: Print a CSS snippet that colours them in other Markdown apps instead

```
lorewright callouts
lorewright callouts --css > callouts.css
```

Changes: nothing (read only). From: built-in.

### settings

Each plugin's settings and this vault's values (.lorewright/plugins/<id>.toml); change one with --set, put a plugin back to its defaults with --reset

```
lorewright settings [<plugin>] [--set <set>] [--reset]
```

- `<plugin>`: Only this plugin
- `--set <set>`: key=value, checked against the setting (needs a plugin) (repeatable)
- `--reset`: Put the plugin back to its defaults (needs a plugin)

```
lorewright settings
lorewright settings stamp --set field=modified
lorewright settings stamp --reset
```

Changes: files outside the notes, only with --set/--reset; otherwise nothing. From: built-in.

### hooks

The hook points where plugins step in, and which plugins answer at each, in the order they run; then any trouble (a hook that crashed, failed or ran slow)

```
lorewright hooks
```

```
lorewright hooks
lorewright hooks --json
```

Changes: nothing (read only). From: built-in.

### types-rust

Typed field access for Rust code that reads notes: writes a module with a function per field of every trait (`character::father(&note)`), so a field renamed in .types/ fails to compile where it is read

```
lorewright types-rust [--out <path>]
```

Prints it, or writes it to --out

- `--out <path>`: Write the module to this file instead of printing it

```
lorewright types-rust --out src/fields.rs
```

Changes: files outside the notes, only with --out; otherwise nothing. From: built-in.

### fix

Fix checker findings by id (from `check --json`): `fix one-way-link:3f9a2c1b` uses its first fix, `fix one-way-link:3f9a2c1b=unlist` picks one, and `=write-it:settlement` answers what a fix asks

```
lorewright fix [<ids>...] [--all]
```

`--all` mends every finding with a sure answer and leaves the ones where the fix is a guess. With --dry-run, shows the diff only

- `<ids>`: Finding ids from `check --json`, each optionally `=<fix>` (one of the `fixes` it lists) (repeatable)
- `--all`: Every finding with a sure answer

```
lorewright check --json
lorewright fix one-way-link:3f9a2c1b --dry-run
lorewright fix one-way-link:3f9a2c1b=unlist
lorewright fix broken-link-body:51c0d7e2=write-it:settlement
lorewright fix --all --dry-run
```

Changes: notes in the vault (checked, journalled: `lorewright undo` takes it back; --dry-run shows the diff). From: built-in.

## Build

### build

Update generated content: runs each switched-on plugin's build steps (`lorewright plugins` lists them), then the vault's own (.lorewright/build.toml), as one checked change

```
lorewright build [--steps <a,b>] [--note <notes>]
```

- `--steps <a,b>`: Only these steps: a plugin's by name, or one of its parts (`lorewright plugins` lists them), and scripts for the vault's own (repeatable)
- `--note <notes>`: Only these notes, for the steps that can work on some (repeatable)

```
lorewright build --dry-run
lorewright build --steps scripts
```

Changes: notes in the vault (checked, journalled: `lorewright undo` takes it back; --dry-run shows the diff). From: built-in.

## Packages

### package new

Create a plugin: a small Rust crate that builds, runs and has a test

```
lorewright package new <dir> [--lorewright <folder>]
```

The folder's name is the plugin's id

- `<dir>`: The folder to make
- `--lorewright <folder>`: Build it with the plugin kit of this checkout of Lorewright instead of the published one

```
lorewright package new word-count
```

Changes: files outside the notes. From: built-in.

### package build

Build a plugin's crate, or a workspace of them, into packages: a folder each, with plugin.toml and plugin.wasm

```
lorewright package build <dir> [--out <folder>]
```

- `<dir>`: The crate's folder
- `--out <folder>`: Where the packages go, each in a folder named after its id (default: target/packages in the crate's folder)

```
lorewright package build word-count
lorewright package build packages --out target/packages
```

Changes: files outside the notes. From: built-in.

### package pack

Pack a plugin as <id>-<version>.tar.gz into a catalogue folder and add it to that folder's index.json (what the catalogue's CI runs)

```
lorewright package pack <dir> --out <folder>
```

A crate is built first

- `<dir>`: The crate's folder, or a built package's
- `--out <folder>`: The catalogue folder

```
lorewright package pack word-count --out catalogue
```

Changes: files outside the notes. From: built-in.

### package install

Install a plugin from its folder, for every vault on this computer

```
lorewright package install <dir>
```

A crate is built first. Install it again to update it

- `<dir>`: The crate's folder, or a built package's

```
lorewright package install word-count
```

Changes: what is installed on this computer. From: built-in.

### package uninstall

Remove an installed plugin

```
lorewright package uninstall <id>
```

- `<id>`: The plugin's id

```
lorewright package uninstall word-count
```

Changes: what is installed on this computer. From: built-in.

### package list

The packages installed on this computer, and any this Lorewright can't run

```
lorewright package list
```

Changes: nothing (read only). From: built-in.

### package catalogue

The packages in the catalogue, and which are installed or have an update

```
lorewright package catalogue
```

Changes: nothing (read only). From: built-in.

### package get

Install a package from the catalogue, or update it

```
lorewright package get <id>
```

- `<id>`: The package's id in the catalogue

```
lorewright package get csv-export
```

Changes: what is installed on this computer. From: built-in.

### package update

Install every update the catalogue has for the packages installed here

```
lorewright package update
```

Changes: what is installed on this computer. From: built-in.

## Maps

### here

What the world map knows about a point ("x,y" fractions): the region, rivers, coast, mountains and settlements around it

```
lorewright here <at>
```

What a generator made there reads as `{here.*}`

- `<at>`: A point on the world map, "x,y" fractions of the picture (from the left, from the top)

```
lorewright here 0.42,0.31 --json
```

Changes: nothing (read only). From: plugin map.

### trace

Follow the painted map from one point to another (map fractions "x,y"), along pixels like those at the two ends: prints the corners as JSON, ready for the map file

```
lorewright trace <from> <to> [--map <place>]
```

- `<from>`: Start point, "x,y" map fractions
- `<to>`: End point, "x,y" map fractions
- `--map <place>`: The place whose map to follow (default: the world map)

```
lorewright trace 0.40,0.30 0.47,0.52
```

Changes: nothing (read only). From: plugin map.

### maps list

Every map, nested under the map it sits in, with how many places each has

```
lorewright maps list
```

```
lorewright maps list
```

Changes: nothing (read only). From: plugin map.

### maps new

Add a map to a place from a picture: copies it to images/maps/ and starts maps/<place>.json (same format as the world map, keyed by note name)

```
lorewright maps new <place> <picture>
```

- `<place>`: The note the map is of
- `<picture>`: The picture file

Changes: notes in the vault (checked, journalled: `lorewright undo` takes it back; --dry-run shows the diff). From: plugin map.

### maps place

Put a note on a place's map as a point: at "x,y" (map fractions), or on a free spot of dry land near the middle (or near --near "x,y")

```
lorewright maps place <map> <name> [--at <x,y>] [--near <x,y>]
```

- `<map>`: The place whose map it goes on
- `<name>`: The note to place
- `--at <x,y>`: Exactly here, "x,y" map fractions
- `--near <x,y>`: On free dry land near "x,y"

```
lorewright maps place Greyvale "Old Gate" --near 0.5,0.5
```

Changes: notes in the vault (checked, journalled: `lorewright undo` takes it back; --dry-run shows the diff). From: plugin map.

### maps find

Which maps a note is on, and where

```
lorewright maps find <name>
```

- `<name>`: The note to look for

```
lorewright maps find Millford
```

Changes: nothing (read only). From: plugin map.

### maps fill

Smart region fill: the outline of the painted region around "x,y" (map fractions), as an area's corners

```
lorewright maps fill <at> [--map <place>] [--spread <n>] [--save <note>]
```

With --save NAME it is written to the map as NAME's area

- `<at>`: A point inside the region, "x,y" map fractions
- `--map <place>`: The place whose map to fill on (default: the world map)
- `--spread <n>`: How far the fill spreads into different colours (default 30) (default 30)
- `--save <note>`: Write the outline as this note's area

Changes: notes in the vault (checked, journalled: `lorewright undo` takes it back; --dry-run shows the diff), only with --save; otherwise nothing. From: plugin map.

## Graph (plugin)

### refs

who links to it, by field, with the sentence for each mention; several notes: who links to all of them; --depth 2+ follows who links to those

```
lorewright refs <note> [<note>...] [--depth n] [--where q | --view v] [--limit n] [--names]
```

```
Arguments:
  <note>        the note being referred to
  <note>...     with more than one, only the notes that link to every one of them
Options:
  --depth n     1 (default): who links to it; 2 or 3: also who links to those
  --where q     list only referrers this query matches (the walk still goes through anything)
  --view v      the same, with a saved view
  --limit n     at most n referrers (default 200, 0 for all)
  --names       only their names, one a line and all of them: the cheapest answer to read
Field links come grouped by field; each text mention is quoted with its sentence and heading.
The quickest way to learn what the vault says about something.
```

```
lorewright refs Greyvale
lorewright refs Greyvale --names
lorewright refs Greyvale "House Vey" --names
lorewright refs Greyvale --depth 2 --where character --json
```

Changes: nothing (read only). From: plugin graph.

### around

every note within n steps, by distance and trait

```
lorewright around <note> [--depth n] [--where q | --view v] [--fields a,b] [--no-text] [--through-hubs] [--limit n] [--names]
```

```
Arguments:
  <note>            where to start
Options:
  --depth n         how many links out, either way (default 1)
  --where q         list only notes this query matches
  --view v          the same, with a saved view
  --fields a,b      walk only these fields (`text` = links in the body)
  --no-text         don't walk links in the body
  --through-hubs    also walk through hub notes (realm, continent...)
  --limit n         at most n notes (default 300, 0 for all)
  --names           only their names, one a line and all of them, nearest first
Notes tied by frontmatter fields all the way come first; those reached through some
note's text are listed after them as "through text" (looser ties).
```

```
lorewright around "Lord Ashen" --depth 2 --where character --names
lorewright around "Millford" --fields province,inside --json
```

Changes: nothing (read only). From: plugin graph.

### chains

the ways a and b are linked, shortest first, quoting text links

```
lorewright chains <a> <b> [--max n] [--len n] [--fields a,b] [--no-text] [--through-hubs] [--avoid x,y] [--short] [--count] [--names]
```

```
Arguments:
  <a> <b>           two notes
Options:
  --max n           how many chains (default 5)
  --len n           longest chain, in steps (default 6)
  --fields a,b      walk only these fields (`text` = links in the body)
  --no-text         don't walk links in the body
  --through-hubs    also walk through hub notes (realm, continent...)
  --avoid x,y       never pass through these notes
  --short           don't quote the sentence behind each text step
  --count           only how many links apart they are, hubs and any length included, or `none`
  --names           only the notes on the way, one a line (the shortest way; more with --max)
Shortest chains first, fewest text-only steps leading. `-province->` is a field link out,
`<-settlements-` one in, `-text->` a link in the body.
```

```
lorewright chains "Lord Ashen" "Millford"
lorewright chains "Lord Ashen" "Millford" --count
lorewright chains "Lord Ashen" "Millford" --no-text --max 3 --json
```

Changes: nothing (read only). From: plugin graph.

### find

every line holding all the words, best notes first, with its heading; if no line has them all, the notes that come nearest

```
lorewright find <words> [--where q | --view v] [--limit n] [--body] [--names] [--regex]
```

```
Arguments:
  <words>       words to find in a line, case ignored ("salt road" in quotes: a whole phrase)
Options:
  --where q     only in notes this query matches
  --view v      the same, with a saved view
  --body        only the text, not frontmatter fields
  --limit n     at most n lines (default 60, 0 for all)
  --names       only the names of the notes with such a line, one a line and all of them
  --regex       the words are one regular expression, tried on each line (case ignored)
Lines come grouped by note, the best match first, each under the heading it sits beneath; a
frontmatter hit shows as its field. Apostrophes don't matter: larks finds Lark's. When no
line has all the words, up to ten notes that come nearest follow instead (`close` in the
JSON, never in `hits`): there word endings don't matter and small typos are forgiven, so a
half-remembered description will do. Use it for prose nothing links to; `refs` and `chains`
for how notes are tied.
```

```
lorewright find "salt road"
lorewright find toll bridge --where settlement
lorewright find ferry --body --json
lorewright find "salt road" --names
lorewright find --regex "built in 1[0-9]{3}"
lorewright find who betrayed the reeve
```

Changes: nothing (read only). From: plugin graph.

## Ties (plugin)

### kin

parents, children and partners as a tree; siblings worked out

```
lorewright kin <note> [--up n] [--down n]
```

```
Arguments:
  <note>      a person
Options:
  --up n      generations of ancestors to show (default 2)
  --down n    generations of descendants to show (default 2)
Kin is read from parents/father/mother, children and spouse/partners, both ways.
```

```
lorewright kin "Aldric Vey"
lorewright kin "Aldric Vey" --up 4 --down 0 --json
```

Changes: nothing (read only). From: plugin ties.

### relation

how a is related to b ("first cousin once removed"), with the links between them

```
lorewright relation <a> <b>
```

```
Arguments:
  <a> <b>     two people
Prints what a is to b in words and the chain of kin links behind it.
```

```
lorewright relation "Aldric Vey" "Mira Vey"
lorewright relation "Aldric Vey" "Mira Vey" --json
```

Changes: nothing (read only). From: plugin ties.

### path

the shortest chain of field links either way, and any shorter one through text

```
lorewright path <a> <b> [--via f,g]
```

```
Arguments:
  <a> <b>     any two notes
Options:
  --via f,g   follow only these fields (and then hubs such as realms and continents are allowed)
Follows links in fields, not in the text, and skips realm/continent/era fields and notes linked
from very many others. If a way through any of those is shorter, it is given too, as the
shortest of all (with --json, on the error output). `chains` lists several ways.
```

```
lorewright path "Lord Ashen" "Millford"
lorewright path "Mira Vey" "House Vey" --via affiliation,house
```

Changes: nothing (read only). From: plugin ties.

### ties

every link out, every link in (by field), and worked-out kin

```
lorewright ties <note>
```

```
Arguments:
  <note>      any note
Every link out and in, grouped by field, plus kin worked out from parents/children/spouse.
The first thing to run on an unfamiliar note.
```

```
lorewright ties "Millford"
lorewright ties "Millford" --json
```

Changes: nothing (read only). From: plugin ties.

### sides

members and allies; with two, those shared by both and kin across

```
lorewright sides <faction> [<faction>]
```

```
Arguments:
  <faction>             who stands with it (affiliation, house, parent factions)
  <faction> <faction>   who stands with both, and kin across the two
```

```
lorewright sides "House Vey"
lorewright sides "House Vey" "House Orrin" --json
```

Changes: nothing (read only). From: plugin ties.

### tensions

partners, kin and friends on rival sides, with the rivalry

```
lorewright tensions
```

```
No arguments. Partners, kin and friends on rival sides (rival_factions), with the rivalry.
```

```
lorewright tensions --json
```

Changes: nothing (read only). From: plugin ties.

## Lineage (plugin)

### family

a family chart as a ```mermaid block (many Markdown apps draw it)

```
lorewright family <note> [--steps N]
```

```
Arguments:
  <note>      the person the chart is centred on
Options:
  --steps N   how many links out from them to draw (default 3)
Prints a ```mermaid block to paste into a note; many Markdown apps draw it, and so does Lorewright with the Diagrams plugin on.
```

```
lorewright family "Aldric Vey"
lorewright family "Aldric Vey" --steps 2
```

Changes: nothing (read only). From: plugin lineage.

## Roles (plugin)

### titles

characters' titles ("Reeve of Millford"); without a note, every character with a role

```
lorewright titles [note]
```

```
Arguments:
  [note]      a character; leave it out for every character with a role
How each role reads in its culture ("Reeve of Millford"), from role, role_of and the
vault's .lorewright/roles.toml.
```

```
lorewright titles
lorewright titles "Aldric Vey" --json
```

Changes: nothing (read only). From: plugin roles.

## Knowledge (plugin)

### claims

its claims, their truth, and who tells, believes or doubts them

```
lorewright claims <note>
```

```
Arguments:
  <note>      a note holding claims, or a person or group who holds some
The claims written in the note ([!truth], [!claim], [!account] callouts), whether each is true,
and each holder's stance (tells, believes, doubts, lie...). Format: docs/Knowledge.md.
```

```
lorewright claims "Fall of Ashford" --json
```

Changes: nothing (read only). From: plugin knowledge.

### lies

lies, who tells them and who believes them

```
lorewright lies [--by <holder>]
```

```
Options:
  --by <holder>   only lies this person or group tells
```

```
lorewright lies --by "Lord Ashen"
```

Changes: nothing (read only). From: plugin knowledge.

### believes

what a holder believes, with their groups' common beliefs

```
lorewright believes <holder> [--false]
```

```
Arguments:
  <holder>    a person or group
Options:
  --false     only beliefs that are false
Includes what their faction, race or culture teaches them.
```

```
lorewright believes "Aldric Vey" --false
```

Changes: nothing (read only). From: plugin knowledge.

### who-knows

every holder's stance on one claim

```
lorewright who-knows <Note#^id>
```

```
Arguments:
  <Note#^id>  one claim, by its note and block id
Every stance on the claim, then who holds it through their groups.
```

```
lorewright who-knows "Fall of Ashford#^fall" --json
```

Changes: nothing (read only). From: plugin knowledge.

### view-as

the note as that holder would read it

```
lorewright view-as <holder> <note>
```

```
Arguments:
  <holder>    a person or group
  <note>      the note to read
The note as the holder would read it: claims they hold as plain text, secrets and claims they've
never heard left out, accounts they believe told their way.
```

```
lorewright view-as "Aldric Vey" "Fall of Ashford"
```

Changes: nothing (read only). From: plugin knowledge.

## Generators

### gen

Make notes with the vault's generators and pipelines (the generators plugin)

```
lorewright gen [<run>] [<list>] [--roll <n>] [--from <note>] [--seed <n>] [--off <stage>] [--pin <key.field=value>] [--unpin <key.field>] [--reroll <key>] [--choices <key.field>] [--fix <conflict=fixer>] [--use <key=note>] [--count <stage=n>] [--chance <stage=odds>] [--limit <stage.field=values>] [--between <stage=note>] [--surnames <stage=allow>] [--move <key.field=who>] [--left <note.field=who>] [--fields <stage>] [--preset <name>] [--save-preset <name>] [--request <file.json>] [--save <file.json>] [--lock] [--at <x,y>] [--each <trait>]
```

Shows the draft and its conflicts; nothing is written until --lock. Keep a draft between calls with --save and --request, changing it with --pin, --reroll, --off and --fix. --choices says what a field could be. --count, --chance, --limit and --between change what a whole stage makes; --preset keeps such changes

- `<run>`: A pipeline, generator or trait (`gen:<name>` for a generator that shares a pipeline's name). `list` lists them, and the vault's lists; `threads --from <note>` says what is unsettled round a note, and what could start from it; `check` checks the vault's generator files
- `<list>`: After `list`: a list of the vault's (`.lorewright/lists/<name>.toml`), to show its entries
- `--roll <n>`: With `list <list>`: roll this many of its entries instead of showing them all
- `--from <note>`: The note to start from (a city, a house...)
- `--seed <n>`: Random seed, for a draft you can make again
- `--off <stage>`: Switch an optional stage off (repeatable) (repeatable)
- `--pin <key.field=value>`: Give a field by hand: key.field=value (values split on ';'). Repeatable (repeatable)
- `--unpin <key.field>`: Take back a field given by hand: key.field. Repeatable (repeatable)
- `--reroll <key>`: Reroll one draft by key, or one field of it by key.field, leaving the rest (repeatable) (repeatable)
- `--choices <key.field>`: Show what a field of the draft could be instead (key.field), to give one with --pin
- `--fix <conflict=fixer>`: Apply a conflict's fixer: conflict=fixer (repeatable) (repeatable)
- `--use <key=note>`: Fill a place in the draft with a note the vault has: key=note (`village.0/folk.0=Edda`). `key=` drafts a new one there again. Repeatable (repeatable)
- `--count <stage=n>`: How many new notes a stage makes for each it starts from: stage=2 or stage=1-3. For this and the four after it, nothing after the `=` goes back to what the pipeline says, and all are repeatable (repeatable)
- `--chance <stage=odds>`: How often a stage makes each of its notes, or gives a field a value: stage=0.5, stage.field=0.2, stage.field=never, stage=always (repeatable)
- `--limit <stage.field=values>`: What a field may be in a stage's notes: stage.field=20-40, or values split on ';' (repeatable)
- `--between <stage=note>`: Who a stage of ties is between, by note or key: stage=Edda, or stage=Edda;village.0/folk.0 for both ends (repeatable)
- `--surnames <stage=allow>`: Whether a stage may give somebody new the surname of people they aren't related to: stage=allow (repeatable)
- `--move <key.field=who>`: Move an existing note that --use put here, with whoever lives with them: key.field=household, =alone, or =Nell;Una for just those. `key.field=stay` leaves them where they are. Repeatable (repeatable)
- `--left <note.field=who>`: What becomes of a link that somebody who moves leaves behind: note.field=empty, =keep, or the note that takes it (repeatable) (repeatable)
- `--fields <stage>`: Show what the fields of a stage's notes could be, to limit them with --limit and --chance
- `--preset <name>`: Use the stages, counts and limits kept as a preset. `gen list` lists them
- `--save-preset <name>`: Keep this run's stages, counts and limits as a preset (`.lorewright/presets/<name>.toml`)
- `--request <file.json>`: Start from a saved request (JSON)
- `--save <file.json>`: Save the request (after the changes above) to a file
- `--lock`: Write the drafts as notes, in one transaction
- `--at <x,y>`: Make it at a point on the world map ("x,y" fractions): it reads its surroundings there, and locking in places it on the map
- `--each <trait>`: Dry-run it from every note with this trait and list the gaps in the lore it ran into

```
lorewright gen list
lorewright gen village --from Greyvale --seed 7 --save draft.json
lorewright gen --request draft.json --choices village.0.size
lorewright gen village --from Greyvale --count folk=3 --limit "folk.trade=smith; miller" --save-preset "Smiths and millers"
lorewright gen --request draft.json --reroll village.0/folk.1 --save draft.json
lorewright gen --request draft.json --lock
```

Changes: notes in the vault (checked, journalled: `lorewright undo` takes it back; --dry-run shows the diff), only with --lock; otherwise nothing. From: plugin generate.

## Timeline

### timeline

Dated notes in order (ages, events, lives), in the world's own dates

```
lorewright timeline [--where <query>] [--from <date or note>] [--to <date or note>]
```

- `--where <query>`: Only notes this query matches
- `--from <date or note>`: From this date or note
- `--to <date or note>`: Up to this date or note

```
lorewright timeline --where character --from '2A 400' --to '2A 500' --json
```

Changes: nothing (read only). From: plugin timeline.

### when

When a note happened: its date in world form, the absolute year, and how sure it is

```
lorewright when <note>
```

- `<note>`: A dated note

```
lorewright when "Fall of Ashford" --json
```

Changes: nothing (read only). From: plugin timeline.

### between

What happened between two dates or notes

```
lorewright between <a> <b> [--where <query>]
```

- `<a>`: A date (`2A 450`, `11500`) or a dated note
- `<b>`: Another date or dated note
- `--where <query>`: Only notes this query matches

```
lorewright between "Fall of Ashford" "2A 500" --where event
```

Changes: nothing (read only). From: plugin timeline.

### alive

Who was alive at a date (or during a note's span)

```
lorewright alive <date> [--where <query>]
```

- `<date>`: A date (`2A 450`) or a note, for its span
- `--where <query>`: Only people this query matches

```
lorewright alive '2A 450' --where 'house == [[House Vey]]'
```

Changes: nothing (read only). From: plugin timeline.

### date set

Set a note's date (or with --end, when it ended)

```
lorewright date set <note> <date> [--end]
```

Writes back to the field the date came from where it can, else `date` / `end`

- `<note>`: The note
- `<date>`: The date in the world's form (`2A 450`, `c. 450`, `after [[Event]]`)
- `--end`: Set when it ended instead

```
lorewright date set "Fall of Ashford" '2A 452' --dry-run
```

Changes: notes in the vault (checked, journalled: `lorewright undo` takes it back; --dry-run shows the diff). From: plugin timeline.

### dates migrate

Copy `aat-event-start-date` / `aat-event-end-date` into `date` / `end` in the world's own form

```
lorewright dates migrate
```

The old keys stay, for a Timelines plugin that reads them

```
lorewright dates migrate --dry-run
```

Changes: notes in the vault (checked, journalled: `lorewright undo` takes it back; --dry-run shows the diff). From: plugin timeline.

## Handouts (plugin)

### handout

Write a handout for the players

```
lorewright handout <note> [--style <s>] [--paper <size>] [--title] [--no-title] [--out <file>] [--pdf] [--png] [--html] [--check] [--allow-unhidden]
```

It holds the "For the players" callout and what follows it, with the GM's parts kept off. PDFs and pictures need the Print plugin, and Chrome or Edge.

- `<note>`: A handout note (or any note: then its whole public text)
- `--style <s>`: Page style (default from the note's format; extra styles in .lorewright/handouts/)
- `--paper <size>`: Paper size: A4 or Letter (default from the vault's settings)
- `--title`: Print the note's name as a title
- `--no-title`: Leave the title off
- `--out <file>`: Where to write; the extension picks PDF, PNG or HTML
- `--pdf`: A PDF (what it is without --out: written to exports/handouts/ in the vault, kept out of git)
- `--png`: A picture of the first page
- `--html`: The page itself
- `--check`: Write nothing; report names the players aren't meant to see yet, missing pictures
- `--allow-unhidden`: Write it even though a switched-off plugin (GM notes, Knowledge) would have kept part of it back

```
lorewright handout "The Reeve's Summons" --check --json
lorewright handout "The Reeve's Summons" --out summons.pdf
```

Changes: files outside the notes. From: plugin handout.

### handouts

List the vault's handout notes, and with --export write each one

```
lorewright handouts [--campaign <c>] [--from <note>] [--export <kind>]
```

- `--campaign <c>`: Only this campaign's handouts
- `--from <note>`: Only the handouts this note (a session) links to
- `--export <kind>`: Also write each one, to exports/handouts/

```
lorewright handouts --json
lorewright handouts --from "Session 3" --export pdf
```

Changes: files outside the notes, only with --export; otherwise nothing. From: plugin handout.

## Calendar (plugin)

### calendar

the world's calendar and date maths

```
lorewright calendar [day <date> | month <year> <month> | year <year> | add <date> <n> days|weeks|months|years | between <date> and <date>]
```

```
With no arguments: the calendar's months, weeks, festivals and moons.
Subcommands:
  day <date>                  weekday, festivals, moon phases and events on a day
  month <year> <month>        a month grid
  year <year>                 the year's months, festivals and how many events each holds
  add <date> <n> <unit>       a date n days|weeks|months|years later (negative n goes back)
  between <date> and <date>   days between two dates
A date is written in the world's form (as `lorewright when` prints it) or names a dated note.
```

```
lorewright calendar
lorewright calendar day "<date>" --json
lorewright calendar add "<date>" 40 days
```

Changes: nothing (read only). From: plugin calendar.

## Publish and pull (plugin)

### status

the vault's uncommitted changes, and commits ahead of and behind the remote

```
lorewright status
```

```
Prints the branch, the remote, commits ahead and behind (as of the last fetch), and each changed file.
```

```
lorewright status
lorewright status --json
```

Changes: nothing (read only). From: plugin publish.

### pull

fetch and merge changes from the remote

```
lorewright pull
```

```
Changes to the same note are merged. Where both sides changed the same words, nothing is merged until the conflict is resolved with `lorewright settle`.
```

```
lorewright pull
```

Changes: the git repository (commits, pulls or pushes). From: plugin publish.

### publish

commit the given files and push them to the remote

```
lorewright publish [-m <message>] [<files>...]
```

```
Arguments:
  <files>...         files to commit, as paths from the vault's root
Options:
  -m, --message m    the commit message (default "Edits in Lorewright")
Without files, pushes what is already committed. Other changes stay uncommitted. Pulls first if the remote moved on.
```

```
lorewright publish -m "Add Millford" docs/Places/Millford.md
lorewright publish
```

Changes: the git repository (commits, pulls or pushes). From: plugin publish.

### sync

pull, commit and push

```
lorewright sync [-m <message>] [--no-push] [--refs] [<files>...]
```

```
Arguments:
  <files>...         files to commit (paths from the vault's root); nothing else is committed
Options:
  -m, --message m    the commit message (default: one naming the files)
  --no-push          only bring changes in; don't push
  --refs             list the safety refs left before changes came in, instead of syncing
Moves stale git locks aside, fetches, pulls if behind (leaving a safety ref under refs/lorewright/before-sync/), commits the files named, and pushes if the checker finds no errors. Never forces. Exits 1 if something couldn't be pulled, committed or pushed; being offline isn't that.
```

```
lorewright sync -m "Notes from session 4" docs/Places/Millford.md
lorewright sync --no-push
lorewright sync --refs
```

Changes: the git repository (commits, pulls or pushes). From: plugin publish.

### settle

resolve files that changed both here and on the remote

```
lorewright settle [<file>=<picks>...] [--mine | --theirs]
```

```
Arguments:
  <file>=<picks>     a note's name or a file's path, and `mine`, `theirs` or `both` for each spot in order, with commas between; one pick is for every spot. A field that holds one value can't be `both`
Options:
  --mine             keep this side's version of everything not named
  --theirs           take the other side's version of everything not named
Without arguments, asks the remote what is new and lists the conflicts, with both versions of each spot. List them first: picks are for the conflicts as last listed or synced. Nothing changes until every spot has a pick; then all is merged in one commit and pushed. Other changes are merged either way. A safety ref is left first, and both versions stay in git's history. Exits 1 if it couldn't be pushed.
```

```
lorewright settle
lorewright settle Millford=mine,both "Lark's Rest=theirs"
lorewright settle Millford=both --mine
```

Changes: the git repository (commits, pulls or pushes). From: plugin publish.

## Export and import (plugin)

### export

Write the notes for another tool

```
lorewright export [<format>] [--out <dir>] [--where <query>] [--view <name>] [--audience <public|gm>] [--allow-unhidden] [--opt <key=value>]
```

Files go outside docs/ and nothing in the vault changes. The shapes are in docs/Export.md

- `<format>`: json, foundry, or one a plugin adds. Leave it out to list them
- `--out <dir>`: Folder to write into (required)
- `--where <query>`: Only notes this query matches
- `--view <name>`: Only notes a saved view finds
- `--audience <public|gm>`: `public` keeps the wiki's hiding rules; `gm` exports everything (default public)
- `--allow-unhidden`: Export for the public even though a switched-off plugin's secrets would show
- `--opt <key=value>`: A setting for the exporter (repeatable) (repeatable)

```
lorewright export json --out out/json
lorewright export foundry --out out/foundry --audience gm --where "character"
```

Changes: files outside the notes. From: plugin exchange.

### import

Import notes from a folder or file

```
lorewright import [<importer>] [<source>] [--opt <key=value>] [--update]
```

Everything goes in as one change: checked first, refused if it adds checker errors (unless --force), and `lorewright undo` takes it back

- `<importer>`: markdown, json, kanka, worldanvil, notion, legendkeeper, word, or one a plugin adds. Leave it out to list them
- `<source>`: The file or folder to read from
- `--opt <key=value>`: A setting for the importer (repeatable): `trait=character` for markdown's notes with no `components:`, or for World Anvil articles the vault has no trait for; `flat=yes` to file notes where their trait usually lives, not in the source's folders; `wikilinks=yes` to write markdown's `[text](Note.md)` links as `[[Note|text]]`; `item=artifact` to choose the trait for a kind of Kanka entry; `unpublished=yes` to keep all of a Kanka campaign off the public site; `trait.Characters=character` for the notes in a Notion, LegendKeeper or Word folder of that name; `split=2` to make each heading of a Word document down to that level a note (repeatable)
- `--update`: Set the fields and replace the text of notes the vault already has (otherwise they are skipped)

```
lorewright import markdown ../old-notes --opt trait=character --dry-run
lorewright import json out/json/lore.json
lorewright import json out/json --update
lorewright import kanka my-campaign.zip --dry-run
lorewright import worldanvil my-world.zip --dry-run
lorewright import notion Export.zip --opt trait.People=character --dry-run
lorewright import word "World bible.docx" --opt split=2 --opt trait=settlement
```

Changes: notes in the vault (checked, journalled: `lorewright undo` takes it back; --dry-run shows the diff). From: plugin exchange.

## Website (plugin)

### site

Write the vault as a website: the browser app, every note as HTML, the maps and pictures

```
lorewright site [--out <dir>] [--public] [--allow-unhidden] [--title <t>] [--repo <owner/name>] [--branch <b>]
```

`--public` keeps the wiki's hiding rules (no Story/, no `publish: false` notes, and what the switched-on plugins hide: "Behind the screen" with GM notes, secret `[!truth]` callouts with Knowledge). While a plugin that hides secrets is off, a public site that would carry them is refused.

- `--out <dir>`: Folder to write the site into (default site)
- `--public`: Keep the wiki's hiding rules (for a site others will read)
- `--allow-unhidden`: With --public: write it even though a switched-off plugin's secrets would show
- `--title <t>`: The site's title (default: the vault folder's name)
- `--repo <owner/name>`: GitHub repository the app's Edit button saves to
- `--branch <b>`: The branch the Edit button commits to (default master)

```
lorewright site --out site
lorewright site --out public --public --repo owner/name
```

Changes: files outside the notes. From: plugin site.

## Anything bigger, as a script

These commands are the whole interface, so there is no server to connect to: read with `--json`, work out
the changes in code, and send them as one `apply`.

```python
import json, subprocess

def lorewright(*args, stdin=None):
    done = subprocess.run(["lorewright", *args, "--json"], input=stdin, capture_output=True, text=True, encoding="utf-8")
    if done.returncode:
        raise SystemExit(done.stdout + done.stderr)
    return json.loads(done.stdout)

notes = lorewright("query", "!tags")
steps = [{"op": "add", "note": n["name"], "field": "tags", "items": ["to-sort"]} for n in notes]
print(lorewright("apply", "-", "--dry-run", stdin="\n".join(map(json.dumps, steps))))
```
