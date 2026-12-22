# Extensions

Extensions are plugins other people write. They follow [Zed's extensions](https://zed.dev/docs/extensions/developing-extensions)
piece for piece: a folder with an `extension.toml`, Rust compiled to a WebAssembly component
against a versioned WIT interface, run sandboxed by wasmtime, installed once per user.

Inside Lorewright an extension is an ordinary plugin: its checks join the checker, its commands
join the CLI, its types join the schema, and a vault switches it on or off in
`.lorewright/plugins.toml` like any built-in one (Settings, Plugins in the app;
`lorewright plugins --off <id>` in the CLI).

## What an extension can do (API 0.1)

| Part | Declared in `extension.toml` | Answered by |
|---|---|---|
| Checker rules | `[checks.<id>] kind = "...", level = "warning"` | `Extension::run_check` |
| CLI commands | `[commands.<name>] about = "<args>: what it does"`, optional `help = "..."` (arguments, options, `Examples:` lines) | `Extension::run_command` |
| Export formats | `[exporters.<name>] about = "..."` | `Extension::run_export` |
| Actions (undoable edits) | `[actions.<id>] label = "...", about = "..."`, optional `traits = [...]`, `selection = true` | `Extension::run_action` |
| Callouts (new `[!kind]` boxes) | `[callouts.<kind>] label, about, colour = "#RRGGBB", icon` | nothing: data only |
| Hiding text from players or the public | `[[hide]] callout = "...", title = "...", from = "players"`; `[visibility] code = true` for more | `Extension::run_visibility` |
| Build steps | `[build_steps.<name>] about = "..."` | `Extension::run_build_step` |
| Hook points | `hooks = ["note.saving", "publish.before", ...]` (top level) | `Extension::run_hook` |
| Code-block renderers | `[renderers.<lang>] about = "..."` | `Extension::run_render` (Markdown out) |
| Completions | `completions = true` (top level) | `Extension::run_complete` |
| Panels (experimental) | `[panels.<id>] title = "...", about = "..."` | `Extension::run_panel` |
| Settings | `[settings.<key>] label, help, type = "flag/number/text/choice/note/colour", default, choices, min, max` | `lorewright_extension_api::setting(key)` |
| Order among plugins | `after = [...]`, `before = [...]`, `requires = [...]` (plugin ids), `experimental = true` | nothing: data only |
| Importers | `[importers.<name>] about = "...", files = ["txt"]` | `Extension::run_import` |
| Reading the code repository | `capabilities = ["repo"]` | `lorewright_extension_api::repo` |
| Traits | `types/*.toml` (no code) | nothing: data only |

It reads the vault through `lorewright_extension_api::vault`: note names, paths, components,
fields (raw or as values), body, links, queries, and `rows(query, fields)` for many notes at once. It cannot write files, reach the network,
read the clock or the environment, or see other vaults. Each call gets a fuel, memory and time
budget: a loop that never ends stops with "ran out of fuel", a call slower than 5 seconds by the
clock (2 minutes for commands, exports, imports and build steps) stops with "took too long", a
panic stops with "crashed", and the extension starts afresh on its next call. A check that took
too long is reported, but never counts as a new error against a change: the same notes may pass
on the next try.

Calls to one extension can overlap (a check in the background while you type), and none waits for
another: each gets its own instance, started when none is free. So `self` is not one place to keep
things: use it for a cache at most, never to pass something from one call to the next.

An extension is compiled once: Lorewright keeps the compiled code in the extensions folder's
`compiled/` (by the wasm's SHA-256 and the engine's version), so later runs start it in
milliseconds. Deleting the folder is safe; it fills again.

Names belong to one plugin: an extension's command, action, exporter, importer, renderer, callout or
build step named like a built-in plugin's is left out, and `lorewright plugins` says so. Give yours
names of their own.

An extension never writes a file: an action returns the edits it wants, and Lorewright makes
them (see Actions below). Generators come in a later API version.

## Native plugins and extensions side by side

What a plugin compiled into Lorewright (a Rust crate under `crates/plugins`) can do, and what an
extension can. The gaps are planned for later API versions, as additions (see Versions below).

| Part | Native plugin | Extension (API 0.1.1) |
|---|---|---|
| Checker rules, commands, exporters, importers, build steps | yes | yes |
| Actions (undoable edits), callouts, hiding text | yes | yes |
| Renderers and completions | yes | yes |
| Traits (`.types`) and world packs | yes | traits yes; a world pack, no |
| Settings | yes (`config::of(id)`) | yes (`setting(key)`) |
| `requires`, `after`, `before`, experimental | yes | yes |
| Answering hook points | all kinds | pipelines, gates and events; not collect points |
| Defining its own hook points | yes (`points()`) | no, planned |
| Offering or using services | yes (`services()`, `service::<T>`) | no, planned |
| Writing to the vault | through `Ops` (checked, undoable) | by returning edits, which Lorewright makes the same way |
| Reading the vault | everything | notes, fields, bodies, links, queries, `rows` |
| Panels | any gpui view, plus workspace slots | a declarative tree inside the experimental Extensions panel |
| Hand-offs between views, shared values | yes (`Host::hand`, `share`) | no |
| Generators | yes | no, planned |
| The network, the clock, files | yes (it is Rust) | no: sandboxed; reading the code repository with the `repo` capability |

Switching either kind off takes away everything it adds; a test checks that for every
built-in plugin (`a_plugin_switched_off_leaves_nothing_behind` in `crates/registry`).

## Capabilities

Anything beyond reading notes is asked for in `extension.toml` and shown on the Plugins page
before install ("Also: ...").

- `repo`: the code repository the vault documents, through git, read-only
  (`lorewright_extension_api::repo`: `root`, `head`, `has_commit`, `files(prefix)`,
  `changed_since(rev)`). The repository is the one holding the vault, or the folder named by
  `root` in the vault's `.lorewright/repo.toml`. File names and history only, never contents;
  paths can't leave the repository. Git runs with fsmonitor and hooks switched off, and a
  repository holding the home folder is refused. For wikis that document code: `extensions/code-wiki`. A
  2.0 plugin asks the contract `lorewright.repo` instead ([Plugins.md](Plugins.md)).
  `lorewright_extension_api::glob` matches path globs (`*`, `**`, `?`) the way such wikis write
  them.

A released API version never changes: see [Versions](#versions) for how the interface grows.

## Writing one

```
my-extension/
  extension.toml
  Cargo.toml      # crate-type = ["cdylib"], lorewright_extension_api
  src/lib.rs
  types/          # optional
```

```toml
# extension.toml
id = "my-extension"          # lowercase letters, digits, hyphens
name = "My extension"
version = "0.1.0"
schema_version = 1
authors = ["You <you@example.com>"]
description = "One line on what it does"
repository = "https://github.com/you/my-extension"
kind = "rules"               # view, rules, world or tool

[checks.empty-canon]
kind = "canon note with no text"
level = "warning"
```

```rust
use lorewright_extension_api::{self as lw, Extension, Finding, vault};

struct Mine;

impl Extension for Mine {
    fn new() -> Self {
        Mine
    }

    fn run_check(&self, check: &str) -> Result<Vec<Finding>, String> {
        match check {
            "empty-canon" => Ok(vault::query("status == canon")?
                .into_iter()
                .filter(|n| vault::body(n).unwrap_or_default().trim().is_empty())
                .map(|n| Finding::new(n, "marked canon but has no text yet"))
                .collect()),
            _ => Err(format!("no check called '{check}'")),
        }
    }
}

lw::register_extension!(Mine);
```

`extensions/status-checks` in this repo is a complete example; `extensions/test-extension` is
the host's test fixture.

## Exporters

An exporter gets the export bundle (the notes picked for one audience, with hidden parts
already cut; its shape is in [Export.md](Export.md)) and returns files. The plugin does the
picking and hiding, so an exporter for a new platform is only the conversion:

```toml
[exporters.csv]
about = "one CSV file per trait, a row per note and a column per field"
```

```rust
use std::collections::BTreeMap;
use lorewright_extension_api::{Extension, OutFile, bundle::Bundle};

impl Extension for CsvExport {
    fn new() -> Self { CsvExport }

    fn run_export(
        &self,
        exporter: &str,
        bundle: &Bundle,
        options: &BTreeMap<String, String>,   // --opt key=value
    ) -> Result<Vec<OutFile>, String> {
        let mut csv = String::from("name,path\r\n");
        for n in &bundle.notes {
            csv.push_str(&format!("{},{}\r\n", n.name, n.path));
        }
        Ok(vec![OutFile::new("notes.csv", csv)])
    }
}
```

Then `lorewright export csv --out <dir>`. `extensions/csv-export` is the whole example (quoting,
one file per trait, `--opt text=yes`). Paths are inside `--out`; one that tries to leave it is
refused. `Note::field(name)` gives a field as text, a list joined with `, `.

## Actions

An action is a named, undoable change: it shows in the command palette, `lorewright actions`
and `lorewright act <id>`, and a finding can offer it as a fix. It answers with edits as data
(`Edit::set`, `add`, `remove`, `set_body`, `create`); Lorewright makes them as one checked change
the user can preview (`--dry-run`) and undo.

```toml
[actions.mark-draft]
label = "Mark as a draft"
about = "set status to draft: it has outgrown being a stub"
traits = []          # offered only on notes with one of these traits (empty: any note)
selection = false    # offered only with text selected
```

```rust
fn run_check(&self, check: &str) -> Result<Vec<Finding>, String> {
    // ...
    Ok(vec![Finding::new("Kas", "a stub with 60 words").with_action("mark-draft")])
}

fn run_action(&self, action: &str, cx: &ActionContext) -> Result<ActionResult, String> {
    // cx.note: the open note; cx.selection: (start, end) in its body; cx.finding: what to mend.
    let note = cx.note.clone().or_else(|| cx.finding.as_ref().map(|f| f.note.clone()))
        .ok_or("open a note first")?;
    Ok(ActionResult::new(format!("{note} is now a draft"),
        vec![Edit::set(&note, "status", &["draft"])]))
}
```

`extensions/status-checks` is the whole example.

## Callouts and hiding

An extension can add callout kinds and say what the website, exports and handouts keep back.
Most of it is data:

```toml
[callouts.whisper]
label = "Whisper"
about = "Something one character told another"
colour = "#7A5FA8"   # #RRGGBB; default grey
icon = "message"

[[hide]]
callout = "whisper"            # every [!whisper] callout...
from = "players"               # ...is kept from players and the public (public, players or gm)

[[hide]]
title = "Behind the Screen"    # a callout or ## section with this title
from = "public"
```

For rules that need code, set `[visibility] code = true` and answer with the body's lines to
hide, counted from 0 (end not included):

```rust
fn run_visibility(&self, body: &str) -> Result<Vec<Hidden>, String> {
    Ok(body.split('\n').enumerate()
        .filter(|(_, l)| l.starts_with("GM:"))
        .map(|(i, _)| Hidden::new(i as u32..i as u32 + 1, Audience::Players))
        .collect())
}
```

If `run_visibility` fails, the whole note is kept from players: a secret-keeper that breaks
errs on the side of the table.

## Importers

`lorewright import <name> <file or folder>` runs an extension's importer. Lorewright reads the
files (only those with the listed extensions, skipping hidden folders, 64 MB at most) and hands
them over, since an extension can't open files itself. It answers with notes as data; Lorewright
makes them as one change (`--dry-run` to preview, `--update` to set fields on notes that exist).

```toml
[importers.roster]
about = "roster: one character per line of each .txt file (Name, House)"
files = ["txt"]      # empty: every file
```

```rust
fn run_import(&self, importer: &str, files: &[InFile], options: &BTreeMap<String, String>)
    -> Result<Vec<ImportedNote>, String> {
    // options: the --opt key=value settings.
    Ok(vec![ImportedNote::new("Mira", &["character"]).field("house", &["[[Orien]]"])])
}
```

`extensions/test-extension` has both.

## Build steps

`[build_steps.<name>]` adds a step to `lorewright build` (and `--steps <name>`). It answers like
an action, with edits and a line for the report; the edits join the build's one checked change. A
step that answers with an error is left out, and the build's other steps carry on.

```rust
fn run_build_step(&self, step: &str, notes: &[String]) -> Result<ActionResult, String> {
    // notes: the --note names, empty for all.
    let places = vault::query("Place")?;
    let edits = places.iter().map(|n| Edit::set(n.as_str(), "seen", &["yes"])).collect();
    Ok(ActionResult::new(format!("{} places", places.len()), edits))
}
```

## Hook points

List the points to answer at the top of `extension.toml` (`lorewright hooks` lists them all,
with whose each is). A point another plugin owns, such as Git and sync's `publish.before`, works
only while that plugin is switched on; otherwise the hook is reported and skipped.

```toml
hooks = ["note.saving", "publish.before", "note.saved"]
after = ["vault-rules"]      # run after these plugins at every point (and before = [...])
```

```rust
fn run_hook(&self, point: &str, files: &[String], text: Option<&str>) -> Result<HookResult, String> {
    Ok(match point {
        // A pipeline: the text to carry on with.
        "note.saving" => HookResult::Text(text.unwrap_or_default().replace("teh", "the")),
        // A gate: stop it, saying why.
        "publish.before" if files.iter().any(|f| f.starts_with("Secret")) =>
            HookResult::Refuse("Secret notes stay home".into()),
        // An event: edits, made afterwards as one more undoable change.
        "note.saved" => HookResult::Edits(vec![Edit::set("Log", "last", &[&files.join(",")])]),
        _ => HookResult::Pass,
    })
}
```

`note.renamed` is an event too: `files` is the note's old path, then its new one, the vault still
reads as it was before the rename, and the edits join the rename's own change.

The vault can be read at events only. A gate that fails (an error, a crash, no fuel left)
counts as the point says: a refusal at `publish.before`, because what is published can't be
taken back, and let through at `note.before-save`; both are reported. A
pipeline or event that fails changes nothing.

In the app, `note.before-save` and `note.saving` together get one second. After that the note is
saved as it was typed, and the late answer is dropped. So is a pipeline's rewrite when more was
typed while it ran; the next save asks again. Undo asks the gates, but no pipeline: it puts back
exactly what was there. `note.saved` is told afterwards, in the background; its edits aren't written
if someone is typing in a note they touch.
Each call has the usual fuel and memory limits.

## Renderers and completions

```toml
completions = true          # top level

[renderers.shout]
about = "the block in capitals"
```

```rust
fn run_render(&self, lang: &str, code: &str) -> Result<String, String> {
    Ok(format!("**{}**", code.to_uppercase()))       // Markdown, drawn everywhere notes are
}

fn run_complete(&self, note: Option<&str>, line: &str, frontmatter: bool) -> Vec<Completion> {
    // line: up to the cursor. replace: how many bytes before the cursor the insert takes over.
    vec![Completion { label: "Kas".into(), insert: "[[Kas]]".into(), replace: 3, detail: "note".into() }]
}
```

## Panels (experimental)

An extension can bring a panel: a flat list of lines, drawn top to bottom, asked for again when
the open note or the vault changes. The app shows every extension panel as a tab of one
**Extensions** panel, which comes from the experimental "Extension panels" plugin: switch it on
on the Plugins page (or `lorewright plugins --on ext-panels`).

```toml
[panels.links]
title = "Links"
about = "the open note's links"
```

```rust
fn run_panel(&self, panel: &str, note: Option<&str>) -> Result<Vec<UiNode>, String> {
    let Some(note) = note else {
        return Ok(vec![UiNode::muted("Open a note to see its links.")]);
    };
    let mut out = vec![UiNode::heading(note), UiNode::divider()];
    out.extend(vault::links(note).into_iter().map(|l| UiNode::note(l).at(1)));
    out.push(UiNode::action("Mark as a stub", "mark-stub"));   // one of this extension's [actions]
    Ok(out)
}
```

Lines are `heading`, `text`, `muted`, `note` (opens the note), `field` (name and value),
`action` (a button that runs the named action on the open note, as one undoable change) and
`divider`; `.at(depth)` indents one. `lorewright panel` lists the panels and
`lorewright panel <id> --note <note>` prints one as text (`--json` for the lines), so an agent or
a test sees what the app draws.

## Settings

Declare what the user can tweak; the Settings page draws it in the extension's own section and
`lorewright settings <id> --set key=value` changes it. Read a value (or its default) with
`setting`:

```toml
[settings.max-words]
label = "Longest stub"
help = "a stub with more words than this is flagged"
type = "number"     # flag, number, text, choice (with choices = [...]), note, colour
default = 50
```

```rust
let max: usize = lw::setting("max-words").and_then(|v| v.parse().ok()).unwrap_or(50);
```

## Building and installing

```
rustup target add wasm32-wasip2
lorewright extension build <folder>        # cargo build --target wasm32-wasip2, copies extension.wasm
lorewright extension install-dev <folder>  # build, then load it from that folder from now on
lorewright extension install <folder>      # copy a built folder in, as a catalogue install will
lorewright extension list
lorewright extension uninstall <id>
```

Extensions live in the app's data folder (`%LOCALAPPDATA%\Lorewright\extensions` on Windows,
`~/.local/share/Lorewright/extensions` on Linux): `installed/<id>/` and `dev.toml`.
`LOREWRIGHT_EXTENSIONS_DIR` moves it. A dev extension takes the place of an installed one with
the same id. After rebuilding a dev extension, restart the app (the CLI picks it up at once).

An extension's id, and each name it declares (commands, exporters, importers, build steps,
actions, panels, renderers), belongs to one extension only. One whose id is a built-in plugin's,
or whose id or names another loaded extension already has, is left out and reported
(`extension not loaded: ...`, and in `lorewright hooks`); the app and the CLI still start.

## The Plugins page

Menu, Plugins (Ctrl Shift X), as in Zed's Extensions page:

- **Installed:** every plugin, built in or extension, with its switch for this vault. Extensions
  also show their version, what they bring, an **Update** button when the catalogue has a newer
  one ("Update all" at the top), and **Remove** (a dev extension is only unloaded; its folder
  stays). A plugin that lost a name to another says which, and to whom.
- **Browse:** the catalogue, searchable, with **Install**.
- **Install from folder…:** a folder with Rust code is built and loaded from there (a dev
  extension); a built folder (`extension.toml` + `extension.wasm`) is copied in.

Installing, updating and removing take effect at once: the checker, commands, types and export
formats follow without a restart. Installs and updates show in the bottom bar's tasks.

## The catalogue

(Plugins of the 2.0 interface share it: [Packages.md](Packages.md#the-catalogue).)

Copied from Zed: a git repo of extensions (`lorewright-extensions`, one folder or submodule per
extension, added by pull request), whose CI packs each one and publishes the archives and an
`index.json` as release assets. No server. The app reads
`https://github.com/ABostrom/lorewright-extensions/releases/latest/download/index.json`;
`LOREWRIGHT_EXTENSIONS_INDEX` points it at another index (a URL or a local file), for trying a
catalogue before publishing it.

```
lorewright extension pack <folder> --out <catalogue>   # <id>-<version>.tar.gz + index.json entry
lorewright extension catalogue                         # what the catalogue has, and what's installed
lorewright extension get <id>                          # install or update one
lorewright extension update                            # every update
```

`pack` builds first, writes the same bytes for the same files (so a re-pack doesn't change the
hash), and replaces an older entry for the same id. Installing checks the archive's SHA-256
against the index, refuses an extension built for an API this host doesn't run, refuses
archive paths that would land outside the extension's folder, and checks the manifest inside
is the one the index named.

## Versions

The interface lives in `crates/extension-api/wit/since_v<version>/extension.wit`, one folder per
version, as in Zed. The extension API crate builds against the newest (`API_VERSION`, now
`0.1.1`); the host lists every version it runs in `API_VERSIONS` (`0.1.0`, `0.1.1`).

| Version | What it added |
|---|---|
| 0.1.0 | checks, commands, actions, exporters, importers, callouts and hiding, build steps, hook points, renderers, completions, settings, panels, the vault and `repo` reads |
| 0.1.1 | `vault::rows(query, fields)`: many notes and fields in one call |

The rules:

- **A released version never changes.** Its folder is frozen; a test fails if
  `since_v0.1.0/extension.wit` differs by a byte.
- **Adding is a patch version** (0.1.0 to 0.1.1): new imports (functions the host offers) and new
  types. An extension built against 0.1.0 runs on a 0.1.1 host unchanged, because its imports
  resolve to the newer ones by semver.
- **Anything else is a minor version** (0.1 to 0.2): a new or changed export, or a changed
  signature. The host then binds both worlds and keeps running the older one.
- **Every version is tested with a real old binary.** `tests/compat/v<version>/` holds one
  extension built against that version and never rebuilt; CI loads it and runs a check.
- An old version is dropped only in a major Lorewright release, and `lorewright extension list`
  says which installed extensions it would break.

`schema_version` in `extension.toml` versions the manifest the same way.

## How it is built

| Crate | What it holds |
|---|---|
| `crates/extension-api` (`lorewright_extension_api`) | The WIT, the `Extension` trait, `register_extension!`, the `vault` functions. What extension authors depend on. |
| `crates/extension-host` (`lorewright-extension-host`) | wasmtime and an empty WASI, the `vault` host functions, budgets, `extension.toml`, the install folders, and `ExtensionPlugin`, which registers an extension as a `Plugin`. |

Extensions start lazily: nothing is compiled until a check or command first calls one.
