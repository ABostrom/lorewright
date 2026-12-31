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
- **Built to be automated.** Everything the app does to your notes, a command line tool does too, with JSON in and
  out. A script or an AI agent drives it by [writing code](#scripts-and-ai-agents), so there is no MCP server to run.
- **Your notes stay yours.** They are ordinary `.md` files in a folder on your computer, with YAML frontmatter
  and `[[wikilinks]]`, and other Markdown apps can open the same folder. There is no account and nothing to pay.

It is open source under the MIT licence: use it, change it and ship it however you like.

## Try it

Take the newest [release](https://github.com/ABostrom/lorewright/releases/latest), under its **Assets**. (The
[pre-releases](https://github.com/ABostrom/lorewright/releases) listed with it are built from every change. An
installed copy moves on to those by itself: to stay on numbered releases, choose **Tagged releases only** in Settings,
Updates.)

**Windows:** run `Lorewright-win-Setup.exe`. It keeps itself up to date. Windows may say it "protected your PC",
because the installer isn't signed yet: choose **More info**, then **Run anyway**. To run it without installing,
unzip [`Lorewright-windows-x64.zip`](https://github.com/ABostrom/lorewright/releases/download/latest/Lorewright-windows-x64.zip)
and start `Lorewright.exe`.

**Linux:** download `Lorewright.AppImage`, allow it to run (`chmod +x Lorewright.AppImage`)
and open it. It keeps itself up to date too, and runs on Ubuntu 22.04, Debian 12, Fedora 36 or newer.

**Mac (beta):** `Lorewright-osx-Setup.pkg`. macOS asks you to allow it first:
see [Install Lorewright](manual/docs/Getting%20started/Install%20Lorewright.md). It has only been tried on GitHub's Macs.

The command line tool comes with the Windows app, and is
[a download of its own](https://github.com/ABostrom/lorewright/releases/download/latest/lorewright-linux-x64.tar.gz)
on Linux: see [Scripts and AI agents](#scripts-and-ai-agents).

Then, on the first screen:

- **Try the example world** opens the Saltreach, the world in the pictures above: a drowned coast, the order
  that mends its sea walls, and the company that profits when they fail. It has 33 short notes and a list of things to
  try. You can read it [here on GitHub](crates/starter/example/Index.md) too.
- **New vault…** starts a world of your own.
- **Open vault…** opens a folder of notes you already have, such as a vault from another Markdown app.
- **Import from another program…** brings a world in from World Anvil, Kanka, Notion, LegendKeeper or Word.

It opens the same vault next time.

**The manual** is itself a Lorewright vault. Start at [manual/docs/Lorewright.md](manual/docs/Lorewright.md),
open the [`manual/`](manual/) folder in the app, or build it as a website with
`lorewright --root manual site --out manual-site`.

## Finding your way around

On a Mac, read Cmd for Ctrl below.

- **Left, Outliner:** the folders. Type in the filter box to find a note by name.
- **Centre, the note:** Preview, Live (the preview, but you can type in it), Split or Markdown
  (Ctrl E cycles). Edits save themselves a moment after you stop typing; Ctrl S saves at
  once. Wikilinks in the preview are clickable.
- **Right, Details:** the note's traits, fields (links clickable), checker problems and what links to it.
- **Views**, in the top bar: Map, Timeline, Family, Claims, Graph, Calendar, Handout, Generate and Publish.
- **Bottom, Content Browser:** every note, as pictures or a table. It starts closed: the small button beside its
  name opens it. Click traits to narrow the list (they combine), or type a query.
- **Ctrl K** (or Ctrl P): jump to any note by name or alias. `settlement: rest` filters by trait.
  When nothing has the name you typed, it offers to create the note (`settlement: Ashford` makes a
  settlement). **Ctrl N** opens it ready to create one.
- **Ctrl Shift F** searches inside every note (text and fields); each hit shows the line.
- **F2** renames the current note (links everywhere and its places on the maps follow). Delete is in
  the command palette, **Ctrl Shift P**, which lists every action with its keys.
- **Undo last change** (Ctrl Alt Z): every save is journalled outside the vault, so changes can be
  undone even after a restart. `lorewright history` and `lorewright undo` use the same journal.
- Alt Left / Alt Right: back and forward. Drag a panel's tab to move it, its edge to resize it, and hide a side with
  the button on its tab bar.

Your settings live in the app's own folder (`%APPDATA%\Lorewright`, or `~/.config/Lorewright` on Linux), not in the
vault. Lorewright never reads or writes another app's settings folder, so two apps can share a vault.

## Scripts and AI agents

Lorewright was built to be automated from the start. The command line tool, `lorewright`, reads and changes a vault
through the same code as the app, so a script gets the same two-way links, the same checks and the same undo. If the
app is open on the vault, it shows the change as it lands.

In the example world's folder:

```sh
lorewright context Harrowmouth                                    # a note's fields, headings and links, in one call
lorewright query 'settlement && size >= town' --select province   # typed questions
lorewright find who paid for the gate                             # plain ones
lorewright set Sedgeby size city --dry-run                        # see a change before you make it
lorewright check --summary                                        # what is wrong, and where
```

Add `--json` to any of them. For something bigger, write code: read what you need, work out the changes, and send
them as one plan, which is checked as a whole and undone as a whole.

```python
import json, subprocess

def lorewright(*args, **more):
    done = subprocess.run(["lorewright", *args, "--json"], capture_output=True, text=True, encoding="utf-8", **more)
    return json.loads(done.stdout or done.stderr)

# A ferry landing for every region that has a town.
towns = lorewright("query", "settlement && size >= town", "--select", "province")
regions = {town["province"].strip("[]") for town in towns}
plan = [{"op": "new", "traits": ["settlement"], "name": f"{region} Landing", "in": "Places",
         "set": {"province": region, "size": "hamlet"}} for region in sorted(regions)]
print(lorewright("apply", "-", input="\n".join(map(json.dumps, plan))))
```

**There is no MCP server, because an agent doesn't need one.** It runs commands and writes scripts like that one,
and reads only what it asked for. `lorewright agents --write` puts a skill in the vault that teaches Claude Code,
Codex, Gemini CLI and others every command the vault has, its plugins' included
([what it looks like](skills/lorewright/SKILL.md)).

**Getting the tool.** On Windows it comes with the app, as `lorewright-cli.exe` in
`%LOCALAPPDATA%\Lorewright\current`: add that folder to your `PATH`, and type `lorewright-cli` where these examples
say `lorewright`. On Linux, unpack
[`lorewright-linux-x64.tar.gz`](https://github.com/ABostrom/lorewright/releases/download/latest/lorewright-linux-x64.tar.gz)
and put `lorewright` on your `PATH`. The manual has
[a guide for scripts and agents](manual/docs/The%20command%20line/Use%20Lorewright%20from%20scripts%20and%20agents.md) and a page for every command.

## What's inside

- **The core** (`crates/core`): notes, types, queries, the checker's engine, and transactions. Every change is planned
  in memory, checked, written atomically, refused if the file changed on disk meanwhile, and journalled for undo.
- **The desktop app** (`crates/app`), written in Rust with GPUI: the window, the editor, search and settings.
- **The command line tool** (`crates/cli`): see [docs/CLI.md](docs/CLI.md).
- **Plugins** (`crates/plugins`), switched on or off for each vault. Maps, Timeline, Calendar, Family, Claims, Graph,
  Generate, Handouts, Publish, the website, imports, exports and even the Outliner are plugins:
  [docs/Plugins.md](docs/Plugins.md). You can write your own in Rust and share it: [docs/Packages.md](docs/Packages.md).
- **The website** (`crates/site`, `crates/web`): `lorewright site` writes the vault as a website with a map, search and
  family trees; `--public` leaves out what your readers shouldn't see.

A full check of 10,000 notes takes about 30 ms: [docs/Performance.md](docs/Performance.md).

## Develop

You need the latest stable Rust (1.100 or newer), and on Linux
`libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libvulkan-dev`.

```
cargo run -p lorewright-app -- crates/starter/example                     # the app, on the example world
cargo run -p lorewright -- --root crates/starter/example check --summary  # the command line tool
cargo test --workspace
scripts/ci-local.sh [--e2e]          # what CI runs, plus the end-to-end tests (docs/Testing.md)
```

GitHub Actions builds every change to `main` for Windows, Linux and the Mac.

## Contributing

Issues and pull requests are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md). To add a feature
without changing Lorewright itself, write a plugin ([docs/Packages.md](docs/Packages.md)).
Report security problems privately, as [SECURITY.md](SECURITY.md) explains. Lorewright collects
nothing about you: see [PRIVACY.md](PRIVACY.md).

## Licence

[MIT](LICENSE). The bundled fonts keep their own licences: Inter and Cinzel under the SIL Open Font
Licence (`assets/fonts/OFL-*.txt`), DejaVu Serif under its own free licence
(`assets/fonts/LICENSE-DejaVu.txt`).
