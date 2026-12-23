---
name: lorewright
description: Read, search, link and edit a Lorewright vault (a wiki of typed Markdown notes with [[wikilinks]] under docs/, with schemas in .types/) through the `lorewright` command line. Use it for any question about the vault's notes (people, places, factions, events, links, maps, timeline) and for every change to them.
---

# Working in a Lorewright vault

Markdown notes under `docs/`. A note's frontmatter lists its traits (`components: [settlement]`); `.types/`
says which fields each trait has. Notes link by name (`[[Name]]`), and many links come in
pairs (a settlement's `province` and its region's `settlements`). The vault's own instructions (CLAUDE.md, AGENTS.md) win over this.

Run it from the folder holding `docs/` and `.types/`, or with `--root <path>`.
`lorewright <command> --help` explains one command, with examples.

## Read: ask for as little as answers the question

```
lorewright query 'settlement && province == [[Greyvale]] && status != canon' --select size,controlled_by
lorewright query settlement --count                      # or --count-by <field>, --sort -<field> --limit 5
lorewright get Millford --fields province,size         # several notes: get A B C
lorewright get Millford --fields province --names     # only what it holds; province.name follows the link
lorewright get Millford --fields province --follow 3 --names  # and on, 3 links far
lorewright outline Millford                    # its sections and their sizes, before reading a long note
lorewright get Millford --section History
lorewright context Millford                    # its fields, headings, and links out and in
lorewright missing --names                     # linked to, but not written yet
lorewright mentions "Greyvale" --names         # says it without a link (--misspelt)
lorewright refs "One note" --names            # who links to it (two: who links to both)
lorewright refs "One note"                    # the same with the field, or the sentence, of each link
lorewright around "One note" --depth 2 --names # everything within two links of it
lorewright chains "One note" "Second note"        # how they are linked; --count: only how far apart
lorewright find "two words" --names           # notes with these words; without --names, the lines
lorewright find who betrayed the reeve        # no such line? the notes that come nearest
lorewright around "One note" --depth 1        # the rest is often one link from the best match
```

`--names` prints only names, one a line. Use it whenever they are the answer: the default
quotes the text around each, and stops at a number of lines (`--limit 0`: all).
`--json` is for scripts, and costs more to read.

## Queries

A bare word is a trait (`character`) or a filled field (`status`). `== != < <= > >=`, `contains`,
`in [a, b]`, `&& || !`, brackets. Numbers compare as numbers, enums in their schema's order (`size >= town`).
`field == ''`: no value. A field of the note that a field links to: `province.status == draft`. Also:
- `links_to == [[Name]]`: links to it, in a field or in the text (`links`: in the text only)
- `linked_from == [[Name]]`: the notes it links to
- `links_in`: how many notes link to this one (`--sort -links_in`)
- `name`, `path`, `traits`, `tags`, `body`

A misspelt trait, field or note is said on stderr: read it before you believe an empty answer.

## Change: through the CLI, never by hand in the frontmatter

It checks each change, keeps paired links in step and can undo it.

```
lorewright new settlement Ashford --set province=Greyvale size=village
lorewright new character "Mira Vey" --from Millford   # links and folder from context
lorewright set Ashford province Greyvale              # the region's settlements list follows
lorewright add Ashford tags river market
lorewright write Ashford --section History "What to say there."
lorewright set status draft --where 'settlement && status == stub' --dry-run
lorewright rename Ashford "Ash Ford" --alias          # every link is rewritten
lorewright apply - <<'EOF'
{"op":"set","note":"Millford","field":"province","values":["Greyvale"]}
{"op":"write","note":"Millford","section":"History","text":"What there is to say."}
EOF
lorewright check --summary
lorewright undo
```

- `--dry-run` first for anything wide: it prints the diff and writes nothing. Many edits go in one
  `apply` (`apply --help` lists its ops): one check, one undo.
- A change that would add checker errors is refused (exit 1). Mend the cause (`check --json`, then
  `fix <id>`); don't `--force`.
- More than that is a script: the end of [reference.md](reference.md) has one to start from.
- Don't invent. Fill a field only with what the notes, or the person you work for, say.

## Exit codes

`0` done. `1` a change was refused, or `check` found anything, warnings included. `2` the command failed: `error: ...`
on stderr, or `{"error": "..."}` with `--json`.

## Every command

`lorewright commands <group>` says in a line each what these do, `<command> --help` how.

- Getting started: `commands`, `init`, `agents`
- Read and find: `get`, `outline`, `context`, `query`, `missing`, `orphans`, `mentions`, `stats`, `views list|run|save|rm`
- Change notes: `set`, `add`, `remove`, `rename`, `move`, `move-folder`, `new`, `write`, `retype`, `apply`, `history`, `undo`, `actions`, `act`
- Check and fix: `check`, `plugins`, `rules`, `callouts`, `settings`, `hooks`, `types-rust`, `fix`
- Build: `build`
- Packages: `package new|build|pack|install|uninstall|list|catalogue|get|update`
- Maps: `here`, `trace`, `maps list|new|place|find|fill`
- Graph: `refs`, `around`, `chains`, `find`
- Ties: `kin`, `relation`, `path`, `ties`, `sides`, `tensions`
- Lineage: `family`
- Roles: `titles`
- Knowledge: `claims`, `lies`, `believes`, `who-knows`, `view-as`
- Generators: `gen`
- Timeline: `timeline`, `when`, `between`, `alive`, `date set`, `dates migrate`
- Handouts: `handout`, `handouts`
- Calendar: `calendar`
- Publish and pull: `status`, `pull`, `publish`, `sync`, `settle`
- Export and import: `export`, `import`
- Website: `site`
