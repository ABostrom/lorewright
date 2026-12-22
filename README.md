<p align="center"><img src="assets/logo-128.png" width="96" alt="Lorewright"></p>

# Lorewright

**Lorewright is a free desktop app for building a fictional world: you write plain Markdown notes, and it
keeps the people, places and events in them linked, checked and drawn as maps, timelines and family trees.**

![The example world open in Lorewright: its notes on the left, a map of the coast with towns and rivers pinned in the middle, and the city of Harrowmouth's details on the right](docs/images/map.webp)

| | |
|---|---|
| ![A family tree of three generations, with rival sides marked in red](docs/images/family.png) **Family trees** from the parents and partners on each note, with who is on a rival side. | ![A timeline with a lane of lives and a lane of events](docs/images/timeline.png) **A timeline** of lives, events and ages, in your world's own calendar. |
| ![A note about a flood beside a panel showing a false claim, who is lying and who believes it](docs/images/claims.png) **Truth and lies**: mark a claim false, and see who is lying and who believes them. | ![A letter laid out on parchment, ready to export](docs/images/handout.png) **Handouts** for your players, with your own notes left off the page. |

- **Links go both ways.** Give a town its region and the region lists the town. Rename a note and every
  link, and its pin on the map, follows.
- **It tells you what's wrong.** Broken links, one-sided family ties and a person filed as a place show up as you write.
- **Your notes stay yours.** They are ordinary `.md` files in a folder on your computer, with YAML frontmatter
  and `[[wikilinks]]`, and Obsidian can open the same folder. There is no account and nothing to pay.

It is open source under the MIT licence: use it, change it and ship it however you like.

## Try it

**Windows:** run `Lorewright-win-Setup.exe` from the newest
[release](https://github.com/ABostrom/lorewright/releases). It keeps itself up to date. Windows may
say it "protected your PC", because the installer isn't signed yet: choose **More info**, then **Run anyway**.
To run it without installing, unzip `Lorewright-windows-x64.zip` from the **Latest build** release and start `Lorewright.exe`.

**Linux:** download `Lorewright.AppImage` from the same release, allow it to run (`chmod +x Lorewright.AppImage`)
and open it. It keeps itself up to date too, and runs on Ubuntu 22.04, Debian 12, Fedora 36 or newer. The command
line tool is `lorewright-linux-x64.tar.gz`. There is no Mac version yet.

Then, on the first screen:

- **Try the example world** opens the Saltreach, the world in the pictures above: a drowned coast, the order
  that mends its sea walls, and the company that profits when they fail. It has 33 short notes and a list of things to
  try. You can read it [here on GitHub](crates/starter/example/Index.md) too.
- **New vault…** starts a world of your own.
- **Open vault…** opens a folder of notes you already have, such as an Obsidian vault.

It remembers the vault next time. `lorewright init` starts one from a command line.

**The manual** is itself a Lorewright vault. Start at [manual/docs/Lorewright.md](manual/docs/Lorewright.md),
open the [`manual/`](manual/) folder in the app, or build it as a website with
`lorewright --root manual site --out manual-site`.

## Finding your way around

There is a **Mac** app too, as a beta: `Lorewright-osx-Setup.pkg`, on the newest release that has
one. macOS asks you to allow it first; see
[Install Lorewright](manual/docs/Getting%20started/Install%20Lorewright.md). On a Mac, read Cmd for
Ctrl below.

- **Left, Outliner:** the folders. Type in the filter box to find a note by name.
- **Centre, the note:** Preview, Live (the preview, but you can type in it), Split or Markdown
  (Ctrl E cycles). Edits save themselves a moment after you stop typing; Ctrl S saves at
  once. Wikilinks in the preview are clickable.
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

## What's inside

- `lorewright-core`: loads a vault, reads `.types/`, runs structural checks.
- `lorewright` CLI: read, query and change the vault from scripts and AI agents (`get`, `context`,
  `query`, `set`/`add`/`remove` with `--where`, `rename`, `move`, `new`, `retype`, `apply`, `missing`,
  `--json`, `--dry-run`). See [docs/CLI.md](docs/CLI.md). `lorewright commands --json` describes
  every command for agents, and `lorewright agents --write` installs a skill for Claude, Codex and
  Gemini in a vault ([skills/lorewright/](skills/lorewright/SKILL.md)).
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
cargo run -p lorewright -- --root crates/starter/example check --summary
cargo run -p lorewright-app -- crates/starter/example
```

Rust 2024 edition, latest stable Rust (1.100+; GPUI needs it). On Linux the app needs
`libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libvulkan-dev`.

## Contributing

Issues and pull requests are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md). To add a feature
without changing Lorewright itself, write a plugin ([docs/Packages.md](docs/Packages.md)).
Report security problems privately, as [SECURITY.md](SECURITY.md) explains. Lorewright collects
nothing about you: see [PRIVACY.md](PRIVACY.md).

## Licence

[MIT](LICENSE). The bundled fonts keep their own licences: Inter and Cinzel under the SIL Open Font
Licence (`assets/fonts/OFL-*.txt`), DejaVu Serif under its own free licence
(`assets/fonts/LICENSE-DejaVu.txt`).
