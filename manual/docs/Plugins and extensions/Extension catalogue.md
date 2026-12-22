---
components: [concept]
status: done
summary: A git repository of plugins, packed into release assets; no server
area: "[[Plugins and extensions]]"
see_also:
  - "[[Plugins page]]"
  - "[[Packages]]"
covers:
  - crates/extension-host/src/**
  - crates/plugin-host/src/catalogue.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Extension catalogue

## In short

As in Zed: a git repository of extensions (`lorewright-extensions`, one folder or submodule each,
added by pull request) whose CI packs each one and publishes the archives and an `index.json` as
release assets. The app reads
`https://github.com/ABostrom/lorewright-extensions/releases/latest/download/index.json`.

It holds both kinds: [[Packages]] (`lorewright package`) and the older [[Extensions]]
(`lorewright extension`), with the same commands for each.

## Details

- `lorewright package pack <folder> --out <catalogue>` builds, writes `<id>-<version>.tar.gz` and its
  `index.json` entry; `package catalogue`, `package get <id>` and `package update` read it.
- `lorewright extension pack <folder> --out <catalogue>` builds, writes `<id>-<version>.tar.gz` and
  its `index.json` entry. The same files always pack to the same bytes.
- `lorewright extension catalogue` lists what it has and what's installed; `get <id>` installs or
  updates one; `update` updates all.
- Installing checks the archive's SHA-256 against the index, refuses one built for an interface
  this Lorewright doesn't run, refuses archive paths that would land outside its folder, and checks
  the manifest inside is the one the index named.
- `LOREWRIGHT_EXTENSIONS_INDEX` points at another index (a URL or a local file) to try a catalogue
  before publishing it.
