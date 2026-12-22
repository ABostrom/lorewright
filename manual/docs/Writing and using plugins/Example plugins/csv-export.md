---
components: [example]
status: done
area: "[[Writing and using plugins]]"
summary: Notes as spreadsheets, one CSV file per trait
plugin_id: csv-export
folder: examples/csv-export
brings:
  - exporter csv
covers:
  - examples/csv-export/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# csv-export

## What it does

`lorewright export csv`: one CSV file per trait, a row per note and a column per field.
`--opt text=yes` adds each note's text.

## Trying it

```
lorewright package install examples/csv-export
lorewright export csv --out ../sheets --where character
```
