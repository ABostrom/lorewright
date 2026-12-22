---
components: [concept]
status: done
summary: A git repository of plugins, packed into release assets; no server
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

As in Zed: a git repository of plugins (`lorewright-plugins`, one folder or submodule each, added by
pull request) whose CI packs each one and publishes the archives and an `index.json` as release assets.
There is no server. The catalogue isn't open yet: until it is, the app and
`lorewright package catalogue` say so, and plugins install from a folder. The app reads
`https://github.com/ABostrom/lorewright-plugins/releases/latest/download/index.json`.

## Details

- `lorewright package pack <folder> --out <catalogue>` builds a plugin and writes
  `<id>-<version>.tar.gz` and its `index.json` entry. The same files always pack to the same bytes.
- `lorewright package catalogue` lists what it has and what's installed; `package get <id>` installs or
  updates one; `package update` updates all. The [[Plugins page]]'s Browse tab does the same.
- Installing checks the archive's SHA-256 against the index, that the plugin runs on this Lorewright,
  and that it is the one the index named.
- `LOREWRIGHT_CATALOGUE` points at another index (a URL or a local file), to try a catalogue before
  publishing it.
