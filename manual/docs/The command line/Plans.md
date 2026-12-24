---
components: [concept]
status: done
summary: "lorewright apply: many steps as one change, one JSON object a line"
area: "[[The command line]]"
see_also:
  - "[[lorewright apply]]"
---
# Plans

## In short

A plan is a file of steps, one JSON object a line, applied as one change: one check, one write,
one undo. It's how a script or an agent makes a set of related edits that should stand or fall
together.

## Details

| `op` | Keys |
|---|---|
| `new` | `traits`, `name`, `in`, `set`, `all_fields` |
| `set` | `note` or `where`, `field`, `values` |
| `add`, `remove` | `note` or `where`, `field`, `items` |
| `rename` | `note`, `to`, `alias` |
| `move` | `note` or `where`, `folder` |
| `retype` | `note` or `where`, `add`, `drop` |
| `write` | `note`, `section` (or `whole`), `text`, `append` |

`in` is the folder a new note goes in; without it, the note lands at the top of the vault. A new note
holds the fields that are `set`; with `"all_fields": true` the empty ones are written too.
`lorewright apply --help` lists every op and its keys.

## Examples

```json
{"op":"new","traits":["settlement"],"name":"Ashwick","in":"Places","set":{"province":"Greyfen"}}
{"op":"set","note":"Ashwick","field":"size","values":["village"]}
{"op":"add","where":"affiliation contains [[Tidewardens]]","field":"tags","items":["warden"]}
{"op":"rename","note":"Ashwick","to":"Ashwick Ford","alias":true}
{"op":"write","note":"Ashwick Ford","section":"History","text":"Built where the old ford was."}
```

```
lorewright apply plan.jsonl --dry-run
lorewright apply plan.jsonl
cat plan.jsonl | lorewright apply -
```
