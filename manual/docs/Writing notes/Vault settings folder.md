---
components: [file]
status: done
summary: ".lorewright/: the vault's own Lorewright settings, kept with it in git"
area: "[[Writing notes]]"
path: .lorewright/
format: folder
written_by: both
see_also:
  - "[[Vaults]]"
  - "[[App settings folder]]"
---
# Vault settings folder

## What it holds

Settings that belong to the vault rather than to one person, so they travel with it in git and
everyone who opens it gets the same:

| File | What | Page |
|---|---|---|
| `plugins.toml` | which plugins are on | [[Plugins file]] |
| `rules.toml` | how loud each checker rule is | [[Rules file]] |
| `queries.toml` | saved views | [[Saved views file]] |
| `browse.toml` | the content browser's columns and wording per trait | [[Browse settings]] |
| `calendar.toml` | ages, months, weekdays, festivals, moons | [[Calendar file]] |
| `build.toml` | the world map's file, and the vault's own build steps | [[Build file]] |
| `words.txt` | words the spell checker shouldn't mark | [[Spelling]] |
| `sync.toml` | automatic sync | [[Sync settings]] |
| `roles.toml` | the words for each role | [[Roles file]] |
| `handouts.toml`, `handouts/*.css` | paper size, handout styles | [[Handout settings]] |
| `generators/`, `pipelines/`, `lists/`, `names/` | generator rules | [[Generator files]] |
| `continuity.toml` | date rules of the vault's own | [[Continuity file]] |
| `repo.toml` | where the code is, for a wiki that documents code | [[Repository file]] |

None is required. A vault with no `.lorewright/` folder gets every default.

## Format

TOML files and folders of them, each described on its own page.

## Example

This manual has `queries.toml` (saved views such as "Commands that write" and "Pages still
drafts") and `repo.toml` (so [[Code wiki]] can tell when a page's code changed).
