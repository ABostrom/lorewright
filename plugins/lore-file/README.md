# Lore file

Writes a world as one `.lore` file, for a game or any other program that wants all of it: every note, which
note each link means, and what each field may hold.

```
lorewright package get lore-file
lorewright export lore --out ../my-game/assets --opt name=saltreach
```

That writes `saltreach.lore`; without `name` it is `world.lore`. `--where` and `--view` choose the notes, as
in any export. To build it from here: `lorewright package install plugins/lore-file` (needs
`rustup target add wasm32-wasip2`, once).

`--audience public`, the default, leaves out what readers may not see. A field a note lists in `hidden_fields`
loses its value there, but `schema` still names every field its traits may have. `--audience gm` keeps every
secret, and a game that ships the file ships them too.

## The file

JSON, version 1, with notes by path:

| Key | Holds |
|---|---|
| `format`, `version` | `lorewright-lore`, `1` |
| `audience` | `public`, `players` or `gm` |
| `schema` | `common`, the fields every note may have, and `traits`, those of each trait in use; each with its `type` and `values` |
| `notes` | each note's `name`, `path`, `traits`, `tags`, `fields`, `text_links` and `text` |

A field is a list of values, each a `{"text": ...}` or, for a link to a note in the file, a
`{"link": "<path>"}`: two notes of one name stay apart. `text_links` are the paths of the notes the text
links to.

`lorewright export json` has no paths in its links and no schema, which is why this is a format of its own.
A change that would break a program reading it raises `version`.
