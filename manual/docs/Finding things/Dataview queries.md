---
components: [concept]
status: done
summary: Tables, lists and tasks from a `dataview` block, for vaults that come from Obsidian with some
area: "[[Finding things]]"
see_also:
  - "[[Queries]]"
  - "[[Saved views]]"
  - "[[Coming from Obsidian]]"
covers:
  - crates/dataview/**
verified_at: 03022f3fe54b674319fb9655c70d39ef2cd3e49f
---
# Dataview queries

## In short

A `dataview` block in a note shows its answer in the preview: a table, a list or tasks. Lorewright
reads the queries Obsidian's Dataview plugin does, so a vault that has some keeps working, with
nothing to install. The note itself is never changed.

## Details

- **Kinds**: `TABLE`, `LIST` and `TASK`, with `WITHOUT ID`, `FROM`, `WHERE`, `SORT`, `GROUP BY`,
  `FLATTEN` and `LIMIT`.
- **Fields**: a note's frontmatter, `key:: value` lines and `[key:: value]` in its text, and
  Dataview's own `file.name`, `file.link`, `file.tags`, `file.inlinks`, `file.tasks` and the rest.
- **In a line**: `` `= this.age` `` shows one value of the note it is in.
- **Not supported**: `CALENDAR` and DataviewJS. A query that can't be answered says why, and the
  query is shown under the reason.
- **Tasks** can be read here but not ticked: open the note to tick one.
- **Dates** `file.ctime` and `file.mtime` are the file's own on this computer.
- One block shows at most 1,000 results. Notes come in order of their path until a `SORT` says
  otherwise.

The website, exports and handouts show the answers too, as they were when it was written out. They
are worked out from what that audience may read, so a query on a public page never lists a hidden
note ([[Hiding from the public]]). Editing a note on the website shows a query as it is written until the site
is built again.

To edit what a table lists, use a [[Table blocks|table block]] in its place. Either can be shown on every
note of a kind ([[Views on every note of a kind]]). For a new vault, a [[Saved views|saved view]] does the same job in the [[Content Browser]], and the command line and
exports can use it too.

## Examples

````
```dataview
TABLE population, province
FROM "Places"
WHERE population > 1000
SORT population DESC
```
````

````
```dataview
TASK
FROM "Story"
WHERE !completed
```
````
