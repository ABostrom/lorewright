---
components: [concept]
status: done
summary: The plugins folder of Lorewright's repository, packed into release assets; no server
area: "[[Writing and using plugins]]"
see_also:
  - "[[Plugins page]]"
  - "[[Packages]]"
covers:
  - crates/plugin-host/src/catalogue.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Plugin catalogue

## In short

The `plugins` folder of Lorewright's own repository: optional extras, one folder each, added by pull
request. Every build of `main` packs each one and publishes the archives and an `index.json` in the
`latest` release: [[search-by-meaning]] and [[lore-file]].
There is no server. The app reads
`https://github.com/ABostrom/lorewright/releases/download/latest/index.json`.

## Details

- `lorewright package pack <folder> --out <catalogue>` builds a plugin and writes
  `<id>-<version>.tar.gz` and its `index.json` entry. The same files always pack to the same bytes.
- `lorewright package catalogue` lists what it has and what's installed; `package get <id>` installs or
  updates one; `package update` updates all. The [[Plugins page]]'s Browse tab does the same.
- Installing checks the archive's SHA-256 against the index, that the plugin runs on this Lorewright,
  and that it is the one the index named.
- `LOREWRIGHT_CATALOGUE` points at another index (a URL or a local file), to try a catalogue before
  publishing it.
