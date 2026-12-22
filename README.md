<p align="center"><img src="assets/logo-128.png" width="96" alt="Lorewright"></p>

# Lorewright

A typed, Obsidian-compatible Markdown vault editor in Rust. Notes stay plain `.md` with YAML
frontmatter and `[[wikilinks]]`; traits (schemas in the vault's `.types/` folder) add typed links,
live checks, queries and generators on top. Open source under the MIT licence: use it, change it
and ship it however you like.

**The manual** is itself a Lorewright vault: open the [`manual/`](manual/) folder in the app, or
build it as a website with `lorewright --root manual site --out manual-site`. Start at
[manual/docs/Lorewright.md](manual/docs/Lorewright.md).

## Try it (Windows)

Install it with `Lorewright-win-Setup.exe` from the newest
[release](https://github.com/ABostrom/lorewright/releases) (it keeps itself up to date), or download
`Lorewright-windows-x64.zip` from the **Latest build** release, unzip it anywhere and run
`Lorewright.exe`. The Linux command line tool is `lorewright-linux-x64.tar.gz` on the same release. Click **Open vault…** and pick the folder with your notes (the one holding
`.types/`, if it has one). It remembers the vault next time. `lorewright init` starts a new vault from a command line.

There is a **Mac** app too, as a beta: `Lorewright-osx-Setup.pkg`, on the newest release that has
one. macOS asks you to allow it first; see
[Install Lorewright](manual/docs/Getting%20started/Install%20Lorewright.md). On a Mac, read Cmd for
Ctrl below.

- **Left, Outliner:** the folders. Type in the filter box to find a note by name.
- **Centre, the note:** Preview, Split or Markdown (Ctrl E cycles). Edits save themselves a moment
  after you stop typing; Ctrl S saves at once. Wikilinks in the preview are clickable.
- **Right, Details:** the note's traits, fields (links clickable), checker problems and what links to it.
- **Bottom, Content Browser:** click traits to narrow the list (they combine), search by name.
- **Ctrl K** (or Ctrl P): jump to any note by name or alias. `settlement: rest` filters by trait.
  When nothing has the name you typed, it offers to create the note (`settlement: Ashford` makes a
  settlement). **Ctrl N** opens it ready to create one.
- **Ctrl Shift F** searches inside every note (text and fields); each hit shows the line.
- **F2** renames the current note (links everywhere and its places on the maps follow). Delete is in
  the command palette, **Ctrl Shift P**, which lists every action with its keys.
- **Undo last change** (Ctrl Alt Z): every save is journalled outside the vault, so changes can be
  undone even after a restart. `lorewright history` and `lorewright undo` use the same journal
  (on Windows the command line tool ships as `lorewright-cli.exe`).
- Alt Left / Alt Right: back and forward. Panels can be dragged, resized and hidden (status bar buttons).

Settings live in the app's own folder (`%APPDATA%\Lorewright`); `.obsidian` is never read or written.

## Status

- `lorewright-core`: loads a vault, reads `.types/`, runs structural checks.
- `lorewright` CLI: read, query and change the vault from scripts and AI agents (`get`, `context`,
  `query`, `set`/`add`/`remove` with `--where`, `rename`, `move`, `new`, `retype`, `apply`, `missing`,
  `--json`, `--dry-run`). See [docs/CLI.md](docs/CLI.md). `lorewright commands --json` describes
  every command for agents, and `lorewright agents --write` installs a skill for Claude, Codex and
  Gemini in a vault ([skills/lorewright/](skills/lorewright/SKILL.md)). Its `check` report is byte-for-byte
  identical to Renascitur's `scripts/check_vault.py`.
- Transactions (`lorewright_core::tx`): every write is planned in memory, checked, written atomically
  (temp file + rename), refused if the file changed on disk meanwhile, and journalled for undo.
- `lorewright-app`: the desktop app (GPUI + gpui-component): editor, Outliner, Details, content
  browser (list or picture tiles, queries, saved queries), and Map, Graph and Timeline views.
- `lorewright build`: the map at the top of each placed note, the World Map note, place-map images.
- `lorewright site`: the vault as a website with a browser app (`lorewright-site`, and
  `lorewright-web`, the core as WebAssembly: `scripts/build-web.sh`). `--public` keeps a wiki's
  hiding rules.
- Plugins (`crates/plugins/*`, switched per vault in `.lorewright/plugins.toml`): Graph, Timeline,
  Lineage (family trees), Knowledge (claims, lies, beliefs), Generate, Publish and Sync (git),
  Handouts, Export (JSON, Foundry VTT) and lore rules. See [docs/Plugins.md](docs/Plugins.md).
  Anyone can write their own, in Rust, and share it: [docs/Packages.md](docs/Packages.md).
- Speed: a full check of 10,000 notes takes about 30 ms; see [docs/Performance.md](docs/Performance.md).

## Develop

```
cargo test --workspace
scripts/ci-local.sh [--e2e]          # what CI runs, plus the end-to-end tests (docs/Testing.md)
scripts/release-local.sh             # build the Windows installer on Linux and publish a pre-release
cargo run -p lorewright -- --root ../Renascitur check --summary
cargo run -p lorewright-app -- ../Renascitur
```

Rust 2024 edition, latest stable Rust (1.100+; GPUI needs it). On Linux the app needs
`libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libvulkan-dev`.

## Contributing

Issues and pull requests are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md). To add a feature
without changing Lorewright itself, write a plugin ([docs/Packages.md](docs/Packages.md)).
Report security problems privately, as [SECURITY.md](SECURITY.md) explains.

## Licence

[MIT](LICENSE). The bundled fonts keep their own licences: Inter and Cinzel under the SIL Open Font
Licence (`assets/fonts/OFL-*.txt`), DejaVu Serif under its own free licence
(`assets/fonts/LICENSE-DejaVu.txt`).
