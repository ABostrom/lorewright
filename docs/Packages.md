# Packages: plugins in a sandbox (2.0)

A package is a plugin built as a WebAssembly component, `plugin.wasm`, beside the `plugin.toml` read off
it. Lorewright's own plugins become packages like anyone else's, so any of them can be replaced.

**The promise:** all of 2.x only ever adds to the interface. Nothing in it is removed, renamed
or given another meaning, so a package built for 2.0.0 runs on every later 2.x. A change that would break
one waits for 3.0, on the list in [Wanted-for-3.0.md](Wanted-for-3.0.md).

## What the sandbox is for

Installing a plugin means trusting it, as with any open-source code you choose to run. The sandbox
isn't there to beat somebody who means harm. It is there so that an honest plugin's mistake can't lose
or spoil your notes, run other programs on your computer, or put the GM's secrets and unpublished notes
in front of readers; and so that a crash ends one call and not the window. A check that only a
deliberate attack would need doesn't belong in it.

## Making one

```
rustup target add wasm32-wasip2                # once
lorewright package new word-count              # a small crate that works
lorewright package install word-count          # build it and install it; again after a change
lorewright word-count "Edda Vey"
```

The crate's `src/lib.rs` is a plugin written as [Plugins.md](Plugins.md) says; nothing in it knows where
it runs, so `cargo test` tests it like any crate. `lorewright_plugin_kit::export!(MINE)` is what makes it a
package, with the version in its `Cargo.toml`. Until the kit is on crates.io, it comes from this
repository: `cargo update` brings the newest, and `package new --lorewright <checkout>` uses one on your
disk.

| `lorewright package` | |
|---|---|
| `new <folder>` | start a plugin; the folder's name is its id |
| `build <folder> [--out <folder>]` | `plugin.toml` and `plugin.wasm`, in `target/packages/<id>` |
| `install <folder>`, `uninstall <id>` | put it in this computer's Lorewright, or take it out |
| `list` | what is installed, and why one can't run |
| `pack <folder> --out <catalogue>` | an archive and its entry in `index.json`, to share it |
| `catalogue`, `get <id>`, `update` | see what is shared, install one, bring them up to date |

The kit has all of Lorewright a plugin needs: `core` (notes, types, changes, the checker), `plugin` (what
a plugin can bring) and `panel` ([Panels.md](Panels.md)). Nobody writes `plugin.toml`: Lorewright asks the
plugin. For more to copy from, see [`examples/`](../examples), each written as somebody outside would:

| | |
|---|---|
| `csv-export` | the smallest: one exporter |
| `status-checks` | two checker rules, an action that mends a finding, a setting, a command and a panel |

[`plugins/search-by-meaning`](../plugins/search-by-meaning), an optional extra, carries data of its own (a
language model) and does a long job a little at a time in its panel.

For a whole one, with rules, commands, note types, a setting, a job, a panel and a contract, read
[`crates/plugins/code-wiki`](../crates/plugins/code-wiki), which comes with Lorewright.

### Reading notes

| To get | Write |
|---|---|
| a note's name, path, traits and text | `note.stem`, `note.rel`, `note.traits`, `note.body` |
| whether it has a trait | `note.is_a("character")` |
| a field's one value, or its list | `note.value("status")`, `note.values("tags")`; `note.field` gives it as written, quotes and all |
| the notes a field links to | `vault.linked(i, "province")`, as indices into `vault.notes` |
| a note by its path | `vault.index_of("People/Edda Vey.md")` |
| its lines, each with the heading it is under, without fenced code | `core::note::prose_lines(&note.body)` |
| its headings, `## Trade` and underlined ones alike | `core::note::headings(&note.body)` |
| its headings, with where each section starts and ends | `core::ops::headings(&note.body)` |
| whether a path fits a glob such as `src/net/**` | `glob::matches(glob, path)` |

In a finding, a change and a panel, a note is its path.

### Looking up a name

`cargo doc` writes the reference for exactly the version your plugin uses, and opens it:

```
cargo doc --open -p lorewright-plugin-kit -p lorewright-plugin -p lorewright-core -p lorewright-panel
```

### Testing it

A plugin is ordinary Rust, so `cargo test` tries it with no sandbox and no window: call its exporter,
rule or action with a context (`ExportCx::new`, `check::Cx::new`, `ActionCx::new`) and drive its panel
with [`Driver`](Panels.md#testing). Two things to know:

- A change reads the notes it edits from disk, so a test that makes one needs a `Vault::open` on a real
  folder, not notes put in memory.
- Settings are there only while the plugin is on. Put what reads them inside
  `Plugins::new(vec![&MINE]).installed(&Settings::default(), None).with(|| ...)`.

`tests/plugin.rs` of `status-checks` does all of this.

### Lorewright's own

`packages/` holds one such crate for each bundled plugin, but for the few that are
`Native` in the registry's list and always built in: the website, the `export` and `import` commands,
printing, and git and sync. A package in `LOREWRIGHT_PACKAGES` with a
built-in plugin's id runs instead of it; any other joins the list.

To run Lorewright's own plugins as packages:

```
lorewright package build packages --out target/packages
LOREWRIGHT_PACKAGES=target/packages lorewright ties "Edda Vey"
```

## The ones Lorewright comes with

A release has them in a `packages` folder beside its programs, each with its `plugin.toml`. Their code, as
`plugin.wasm` and, compiled ahead for that system, `plugin.cwasm`, is together in one file there,
`code-<hash>.tar.zst`: the plugins have much of it in common, so it takes about a quarter of the room. The
first start unpacks it into `lorewright/plugins/shipped` in the user's cache folder, and nothing is compiled then.
(`pack` makes that with `--compile <target>`. Without it a package has its `plugin.wasm` beside its
`plugin.toml`, and as with one whose compiled code can't be used, it is compiled at its first use and kept.)

The app and the CLI run every package they find there, and the built-in copy of a plugin that has none; the
Plugins page says which it is for each. Set
`LOREWRIGHT_PACKAGES` to another folder to use that one, or to nothing for the built-in copies.

`lorewright plugins --check` starts every package and fails if one doesn't, or if a built-in plugin has none.
Each release is checked with it as it is built. A new built-in plugin needs a crate in `packages/`.

## Installing one

On the Plugins page, **Install from folder** (`lorewright package install`) takes the folder of a
package, or of its crate, which is built first. It is asked what it is there and then, so one made for
another version of the interface is refused at once. It is kept in `plugins/<id>` in
Lorewright's data folder, for every vault on this computer, and each vault switches it like any
plugin. Its panels open without a restart. Install it again to update it; **Remove** takes it away, and its tab's place is kept in case it comes back.

Panels in the same [role](Panels.md) share one place. Of the plugins that are on, the one the vault names
in `.lorewright/plugins.toml` has it, and otherwise the first:

```toml
[panels]
map = "map-ink"
```

The Plugins page has a button for each where there is a choice.

## The catalogue

The catalogue is this repository's [`plugins`](../plugins) folder: optional extras that don't come with
Lorewright, added by pull request. Every build of `main` runs `lorewright package pack` on each one and
publishes the archives and an `index.json` in the `latest` release. There is no server. Lorewright reads
`https://github.com/ABostrom/lorewright/releases/download/latest/index.json`, or the URL or
file in `LOREWRIGHT_CATALOGUE`, to try a catalogue before publishing it. The Plugins page's Browse
tab and `lorewright package catalogue` show what is in it.

An entry says which version of the interface the plugin was built for, what it brings, which folders it
reads and writes in, whether it looks at git, and who made it (`authors` and `repository` in its `Cargo.toml`). `README.md` and `LICENSE` go
along in the archive. The same files always pack to the same bytes. Installing checks the archive's
SHA-256 against the index, that the plugin runs on this Lorewright, and that it is the one the index named.

A plugin written for Lorewright 1.x (a folder with an `extension.toml`) doesn't run on 2.0 and has to be
rewritten as a package: `lorewright package new` is the place to start.

## What it sees

| | |
|---|---|
| The notes, types and settings | in memory, as `cx.vault` and `cx.schema`, kept in step: after the first time, only what changed is sent |
| `docs`, `.types`, `.lorewright` | as files under `/vault`, to read |
| Folders in `needs().read` and `.write` | the same; `read: &["*"]` is every folder but the hidden ones. A folder to write that isn't there is made for a command that writes, a job or a build step |
| A file or folder the user names or picks | lent for that call: a job's `cx.picked`, or a command's argument whose type is `PathBuf` |
| Anything else on the computer, the network, other programs, environment variables | nothing |

A plugin working for readers who may not see everything (a public site, an export for players) gets the
vault with what they may not see already cut out of it: no hidden lines, no note marked
`publish: false` or under `Story/`, and only the names of files the notes left mention. It gets no
files at all. So the plain way, going through `cx.vault.notes`, is the safe one. One that cuts a text for
readers itself, with `visibility::cut`, cuts what every other plugin hides too, and `unkept` names those
that are off.

`std::fs` works on those folders; read a note's own file with `cx.vault.read_file`, since in a vault with no
folder for its notes the ones at the top aren't files the plugin can see. Two traps: a path that climbs out of one folder into another
(`maps/../images/a.png`) is refused, so build it with `lorewright_core::walk::beside`; and the
`walkdir` crate finds nothing there, so use `lorewright_core::walk::files`.

## What it may do

- **Change notes**, through `cx.apply`, `cx.change` and the like. Lorewright checks the change with
  every plugin's rules, writes it and keeps it for undo. Only notes, the `.canvas` files
  among them, and files in `needs().write` can be changed, and never one in a hidden folder. Only the user can force a change the checker refuses.
  `Ops::plan` in a sandbox knows only the plugin's own rules: `cx.try_out` asks Lorewright.
- **Dry runs** write nothing: `cx.apply` shows the change, and the folders it could write are read-only
  for that call.
- **Ask other plugins** for the [contracts](Plugins.md#contracts-using-what-another-plugin-does) in `uses()`.
- **Open** notes, web and mail links, and documents and pictures of the vault, but not programs.
- **Say where a file is**: `/vault/exports/a.pdf` in what a command, a job or their errors say becomes the
  real path.
- **Print**: what it writes to standard output or error goes to a log. Run a command with
  `LOREWRIGHT_LOG=1` set to see it.

## When it goes wrong

A crash, or a call that takes too long, is an error naming the plugin and why, and ends only that call;
the next one starts it afresh. A panel that fails says why over what it last showed, with a Restart
button, and the rest of the window carries on. A save waits a second for it at most, a menu or a panel
five, a check thirty, a command two minutes and a job an hour. It gets 1 GB of memory. There is a limit
too on what one answer may hold: a panel's widgets, a list's rows, a layer's shapes, a picture's size
(`MOST_*` in `crates/panel`).

While a plugin that hides secrets (`hides()`) is off, missing or failing, Lorewright refuses to write
anything for readers who shouldn't see them. The vault remembers which plugins those are.

## What it costs

Measured 21 December on 10,290 notes (a real vault fifteen times over), on 4 cores:

| | |
|---|---|
| Hearing of the whole vault, once for each instance | about 0.1 s |
| One edit, then the plugin's checks | 0.05 to 0.13 s |
| A check with nothing changed since | what the check itself takes |
| Memory for one plugin at work | 3 to 70 MB |

On that vault itself (686 notes) a command takes about 0.03 s instead of 0.02 s. Pictures are where a
sandbox is slow: drawing all 121 place maps takes 16 s instead of 9 s.

```
cargo run --release -p lorewright-plugin-host --example measure -- /tmp/big target/packages/*
```

## Checking one against the plugin it replaces

```
python scripts/compare-packages.py ../my-vault --cli target/release/lorewright
cargo run --release -p lorewright-registry --example compare-panels -- ../my-vault target/packages
```

The first runs every command in `scripts/compare-packages.txt` both ways and compares what is printed,
the exit code and every file written. The second opens each panel both ways, goes from note to note and
clicks things, and compares everything on show.

`scripts/check-packages.sh` builds the packages and runs the first on the example world. CI does so for
every pull request, as the tests run the plugins built in and a release runs them as packages.

## How the interface can grow

`crates/plugin-wire/wit/plugin.wit` is what crosses the boundary. In WIT, adding a field to a record
stops every older plugin from loading, so 2.x grows by these alone:

| To add | It goes in |
|---|---|
| something new to ask Lorewright for | a new function in `context`, `vault`, `desk` or `contracts`, or a new interface |
| a new kind of plugin work | a new interface, which older plugins simply don't have; never a new function in one that plugins already provide |
| detail in a call to a plugin | its `more` props, or the `props` of `context.call` if it is about any call |
| detail in an answer, a change, an event or a request | its `more` props |
| a new event, request or hook answer | the `other` case |
| a widget, a shape, or a prop of one | its name, in `crates/panel`: older code passes it through |
| a function or field of a contract | the contract's next minor version, the new field with `#[serde(default)]` |

So that a contract can grow like that, ask and answer with structs from the start, an empty one where
there is nothing to say yet: `()` is sent as `null`, which can't gain a field. What changes settings
takes only the fields to change, or an asker built for an older version would reset the ones it doesn't
know.

That keeps a built package running. For the source of one to go on compiling with a newer kit, the
types it writes with are `#[non_exhaustive]`: make them with `new` (or `Click::on`, `Saved::own`,
`Order::ANY`) and the setters, as in `Command::new("near", "<note>", &near).effect(Effect::Writes)`, or
start from `Default` and set fields. A pattern on an event or a request ends with `..`, and a `match`
has a last arm for kinds that come later. A new type here gets the same, and a new method of `Plugin` or
`Panel` a body that does nothing.

A plugin that wants to know what it is running on reads the `lorewright` prop: the interface's version.
A panel that uses a widget an older Lorewright doesn't know still opens: the widget's children are
drawn in its place.

Tests hold us to it. Each release's `plugin.wit` is kept in `crates/plugin-wire/tests/kept`, and
`additions.rs` fails when anything in one has changed. Each release's test plugin is kept, built, in
`crates/plugin-host/tests/kept`, and `sandbox.rs` runs it. Both tests
fail until a new version's copies are there. `2.0.0` is the first, so the promise holds from there on.

The interface has a version of its own (`API` in `crates/plugin/src/manifest.rs`), which isn't the app's. A
release that adds anything a plugin can use, in `plugin.wit` or only in the kit, raises its second number:
an older Lorewright then says it can't run a plugin made for the new one, rather than leaving out what it
doesn't know. Have the test plugin use what is new, and keep its copy.

| Interface | Added |
|---|---|
| 2.1.0 | panels that stand in for code blocks (`PanelSpec::block`), callouts shown as cards and how other plugins' are shown, buttons that mend a finding, pictures with imported notes. Lorewright 2.1.0 has all but the other plugins' cards, and gave its version as 2.0.0 |
