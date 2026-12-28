# Plugins

Lorewright is a small core with features plugged into it. The core keeps notes, types,
transactions, the editor and the plugin host. Views, rule packs, world packs and tools are
plugins: Rust crates compiled and linked into Lorewright. The same crate can also be built as a
**package**, which runs in a sandbox and is installed at run time: that is how to write a plugin of
your own. [Packages](Packages.md#making-one) has the first steps and [`examples/`](../examples) two whole
ones to copy; what this page says of a `Plugin` holds for both.

## The pieces

| Crate | What it holds |
|---|---|
| `crates/plugin` (`lorewright-plugin`) | `Plugin`, `Info`, `Kind`, the `Plugins` registry and a vault's `Settings`. No UI, so the CLI and the web build can use it. |
| `crates/panel` (`lorewright-panel`) | What a panel is made of: widgets, canvas, events and a test driver, as plain data. See [Panels](Panels.md). |
| `crates/plugin-ui` (`lorewright-plugin-ui`) | Between the app and the panels it shows: the `Host`, workspaces and their slots, dialogs, background tasks. Plugins don't use it. |
| `crates/panel-view` (`lorewright-panel-view`) | Draws panels in the app. |
| `crates/plugins/<name>` | One plugin each, its panel included. None of them knows gpui. |
| `crates/exchange` (`lorewright-exchange`) | The `export` and `import` commands, over the formats plugins bring. Listed as a plugin, so a vault can switch it off, but always built in: no package replaces it (`Native` in the registry's list). |
| `crates/source` (`lorewright-source`) | What importers share: a folder or a zip as one list of files, and HTML as Markdown. |
| `crates/registry` (`lorewright-registry`) | The one list of built-in plugins, used by the CLI and the app: `list()`, in the order things run and buttons appear, each plugin marked `Plain` or `Native` (never a package). `built_in()` and `all()` (with installed packages) read it. |
| `crates/app/src/plugins.rs` | `LoreHost`, the app's side of `Host`. |

## Switching plugins per vault

A vault switches plugins in `.lorewright/plugins.toml`. A plugin the file doesn't mention keeps
its default; an id no plugin has is logged as a likely typo.

```toml
[plugins]
graph = false
```

A panel is made when its plugin is switched on and dropped, with everything it was listening to,
when it is switched off (`crates/app/src/plugin_panels.rs`). Switched off, it leaves the Views menu
and the ☰ menu's Panels list, and its tab closes; the layout keeps its place, so it comes back in
the same tab, also after a restart or in a saved workspace. In the app, the Plugins page (Ctrl Shift X) has a switch for each one; a change applies at once.

## Writing a view plugin

1. Make `crates/plugins/<name>` (copy `crates/plugins/graph/Cargo.toml`), or start a package of your own
   with `lorewright package new`. The two are written alike.
2. Put the logic in `lib.rs`: it takes a `&Vault` (or notes) and returns data.
3. Implement `Plugin`: its `Info`, and `panels()` with one `PanelSpec` per panel. The panel's `role` is how
   layouts and other plugins find it, so never rename it. Its `slots` place it in the built-in workspaces.
4. Write the panel as [Panels](Panels.md) says: plain data out, events in. It asks for whatever it wants
   done (open a note, change one, run a job, hand a query to another panel), and Lorewright draws it,
   runs it off the window's thread and keeps its state for next time.
5. For one that comes with Lorewright, add the crate to the workspace and to `crates/registry` (its
   dependency and one line in `list()`), and a crate in `packages/` that exports it. The CLI and the app
   pick it up from there.

## Checker rules

The checker is a list of rules (`lorewright_core::check::Rule`), each reporting one kind of
finding. The core runs rules but has none of its own: every rule comes from a plugin's
`Plugin::check_rules`. The structural ones that keep a vault sound (names, components, link
targets, broken links and two-way links) are `crates/plugins/vault-rules`, on by default and
first in the list, so their findings head the report. A vault can switch the pack off
(`vault-rules = false` in `.lorewright/plugins.toml`) and bring its own. The app and the CLI
install the switched-on plugins' rules when a vault opens, and from then on every check runs them:
the app's problem list, `lorewright check`, and the gate on every transaction.

A rule has an id (its kind as a slug: `one-way link` is `one-way-link`) and a default level. A
vault sets any rule to `off`, `warning` or `error` in `.lorewright/rules.toml`; `lorewright
rules` lists them. Rule packs other than vault-rules start as warnings, so switching one on never blocks a save.

`crates/plugins/lore-rules` is the first rule pack: an alias that is another note's name or
another note's alias (`alias-clash`), and a frontmatter field that links a note to itself
(`self-link`).

A rule goes through `cx.vault.notes` and adds a `Finding::new(&note.rel, message)` for each one it finds
wrong. To offer a button that mends it, name one of the plugin's [actions](#actions) by id in
`finding.actions`: the action gets that note as `cx.note`. `examples/status-checks` has both.

## CLI commands

`Plugin::commands` adds `lorewright <name> ...` commands without touching the CLI's own code:
each `Command` has a name, a one-line `about`, and a `run` that gets the vault and the words after
the name and returns what to print (JSON when `--json` was given). `lorewright plugins` lists
them. Its `effect` says what it changes (`Effect::Reads`, `Writes`, `Files`, `Git`, or
`WritesWith("--lock")` when only a flag makes it change anything) and its `group` the heading it is
listed under (empty: the plugin's own name); `lorewright commands` and the agent skill read both.

A command with more than a word or two of arguments can declare them instead of reading its words
itself: `.args(Args::new(&WhenArgs::command))`, where `WhenArgs` derives
`clap::Parser` (from `lorewright_plugin::clap`). The CLI then checks the words and writes `--help`
as it does for a built-in command, and `run` reads them with `CommandCx::parse`. `effects` names the
sub-commands that change something else than the command's own `effect` says. The Timeline plugin's
`cli.rs` is an example. `CommandCx::report_change` answers a change the way `lorewright set` does,
`CommandCx::warn` says something beside the answer (on stderr), and `CommandCx::exit` sets another
exit code than 0. Never print or write notes yourself: `CommandCx::writer` does the writing, on
disk here and through Lorewright when the plugin runs in its sandbox.

One that changes notes goes through the core's transactions like every other change (the
`import` command does): `CommandCx::dry_run` and `CommandCx::force` carry `--dry-run` and
`--force`, which the CLI takes out of a plugin command's words wherever they are written.

## Traits and world packs

`Plugin::types` brings traits: each item is the text of a `.types` file, usually
`include_str!("../types/claim.toml")`. They join the vault's own traits when the schema loads, and
a vault's own file for the same trait wins, so a vault can always reshape a plugin's trait. A vault
with no `.types` folder isn't typed, and gets none. The knowledge plugin brings `claim` and
`account` this way. A world pack (`Kind::World`) brings a whole set, and is the one exception to the
rule above: switched on, it types a vault that has no `.types` folder. `crates/plugins/rpg-pack`
is the first: `lorewright plugins --on rpg` and a plain folder of notes has places, people,
factions, history and play to fill in.

## Exporters

`Plugin::exporters` adds formats to `lorewright export`, which is Lorewright's own command
(`crates/exchange`, built in, never a package). It picks the notes and
cuts what the audience mustn't see, then hands each `Exporter` an `ExportCx` (the vault, schema,
chosen notes, audience, `--opt` settings and the shared JSON bundle); the exporter returns
`OutFile`s, which are written inside `--out`. JSON and Foundry are the
exporters of the `export` plugin; others can add more. See [Export.md](Export.md).

## Importers

`Plugin::importers` adds sources to `lorewright import`, Lorewright's own command as well. An `Importer` (`name`, `about`, `run`) is handed an
`ImportCx` (the vault, schema, `source` path the user gave, `--opt` settings and its own name) and
only reads: it returns `Imported` notes as data (`name`, `traits`, `folder`, empty for where the
first trait's notes usually live, `fields` as `(field, values)`, and `body`). Lorewright
makes them one transaction: a new name is created from its traits' templates (`Ops::create`, or
by hand when the vault doesn't know a trait), then its fields are set as given, links shaped by
the schema, and its body written (`Ops::set_body`). Fields are taken as the source has them, with
no two-way links added, so a sound source comes back sound. A name the vault has is reported and
skipped, or with `--update` set over. The change is checked and journalled like any other:
`--dry-run` shows the diff, and `lorewright undo` takes the whole import back.

The importers of the `import` plugin (`crates/plugins/import`) are `markdown` (a folder of `.md` files, such as a vault
from another app, keeping each file's frontmatter and folder; `--opt trait=<trait>` for files with no
`components:`), `json` (`lore.json` from `lorewright export json`, so an export comes back in), `kanka`
(a campaign's JSON export: links go in the fields the vault's traits have for them, the rest is written
out in the note, and what Kanka hides goes behind the screen), `worldanvil` (a World Anvil world export
in JSON; what it reads is told at the top of `crates/plugins/import/src/worldanvil/mod.rs`), `notion` (a
Markdown & CSV export), `legendkeeper` (a `.lk` file) and `word` (`.docx`). How the last three make names,
traits and fields is in `common.rs`.

```rust
fn importers(&self) -> Vec<Importer> {
    vec![Importer::new("csv", "one note per row", &csv)]
}

fn csv(cx: &ImportCx) -> Result<Vec<Imported>, String> {
    let text = std::fs::read_to_string(cx.source).map_err(|e| e.to_string())?;
    // ... one Imported per row
    Ok(vec![])
}
```

A note can bring files with it: `pictures` names each one's path in the source and the file name to keep
it under, and Lorewright copies it into the vault's `images/` once the notes are written. It never writes
over a file: a name another picture has gets a new one, in the note as well. Undo takes back the
notes and leaves the pictures.

`crates/source` (`lorewright-source`) is what the bundled importers share. `Source` reads a folder, a zip
or bytes in memory as one list of files, zips inside zips too, and `html::markdown` turns HTML into
Markdown, with a say for the importer in what each link and picture becomes.

## Callout types

`Plugin::callouts` names the callout types a plugin gives meaning to (`[!truth]`, `[!claim]`), with
a label, a colour and a Lucide icon. The notes stay plain Markdown: other apps show any callout type,
and only the plugin reads meaning into it. The editor colours a known type in its plugin's colour,
and `lorewright callouts --css` prints a CSS snippet for other Markdown apps that does the same there.

A type can also be shown as a plain card, with `Callout::card`: a `Card` says which field stands beside
the title (each value's words and dot), and the words for the rows its other fields become under the
text. The website shows only what is written: a value the type assumes (`Card::unwritten`) is left out
there, since the line may have been cut from what that reader is given.

## Visibility: what each audience may read

`Plugin::hides()` gives a function from a note's body to the lines some readers mustn't see, as data:
`Hidden { lines, from }`, where `from` is a level of `Trust`: `Public` (anyone), `Shared` (the people
it is shared with, a game's players) or `Full` (its keeper, the GM), least trusted first; a line hidden
from `Shared` is hidden from `Public` too. The core cuts them
(`lorewright_core::visibility::cut`), the same way for the public site and exports (`Public`) and
handouts (`Shared`), so none of those knows any plugin's markup. `visibility::blocks` finds a body's
callouts and sections (at any depth of quoting, not in code) for a plugin to choose from.

Two plugins use it today: GM notes (`gm-notes`: "Behind the screen" sections and callouts) and
Knowledge (secret `[!truth]` callouts whole, and the stance lines of claims and accounts).

## Actions

An action is one undoable change with a name (`lorewright_core::action::Action`: `id`, `label`,
`about`, `when`, `run`). `Plugin::actions` hands a plugin's over; the switched-on plugins' are
installed when a vault opens. `run` gets an `ActionCx` (the vault, the schema, the note, the
selected text, the finding it mends, and its own id) and the open change (`Ops`); it edits only
that and returns a line saying what it did. Whoever runs it previews, checks and commits the
change as one transaction, so every action can be dry-run and undone:

- the app's command palette lists the actions offered on the open note (`when` says where);
- `lorewright actions [<note>]` lists them and `lorewright act <id> --note <n>` runs one;
- a checker finding names the actions that mend it (`Finding::actions`), beside its field fixes,
  which run as actions too (`action::for_finding`); `lorewright fix <id>=<action>` runs one, and the
  app's Problems panel shows them all.

A rule offers fixes with `Finding::fix(Fix::new(..))`: an `op` from `Fix::OPS` (`add`, `set`, `remove`,
`relink`, `unlink`, `write`, `rename`, `retype`) on a note and field, with the words for its button.
The first is taken for the sure answer; add `.guess()` when only a person can tell. The user sees the
lines a fix changes before it is made. In a panel, a finding (`Found`)
carries the words for its fix button in `fix`, and `Cx::mend` opens its fixes in Problems.

Lineage's `link-kin-both-ways` is the first: the open note's one-way kin links written back.

## Build steps

`Plugin::build_steps` adds steps to `lorewright build`. Every step is a plugin's: the build itself
only runs them in order, in one transaction, then the vault's own `scripts`. Each `BuildStep` has
a name for `--steps`, any `parts` that `--steps` may name instead (the map step's `place-maps`,
`world-map`, `map-report`), a one-line `about` (`lorewright plugins` lists them), and a `run` that
gets a `BuildCx` (the steps asked for, the `--note` names, `--dry-run`) and the build's `Ops`. Their
edits are checked together and undone together. Steps are mechanical: a build never invents lore.

A step that fails or crashes is left out: none of its edits go in, the other steps and the vault's
scripts still run, and the rest is committed. The build then says which steps failed and why, and
exits 2. If the checker refuses the change as a whole, nothing is written and the scripts don't run.

The map plugin's `maps` step is the map work that used to be built in. The plugin owns the drawing
(`lorewright_map::draw`, `render`; the app's map Save calls it too) and the map files: those sit in
`crates/plugins/map/data` (`lorewright-map-data`, re-exported by `lorewright-map`), a crate of their
own so the generator engine can read them without the plugin. The vault's own `[[step]]` scripts are
the CLI's. With the map plugin off, a build draws no maps, and renaming a note leaves its key in `maps/*.json`
as it was: carrying it over is the plugin's answer to `note.renamed`. Its `stale-map-pin` rule finds
pins left behind that way (from the journal, an alias or a close name), and `relink-pin` mends them.

The lineage plugin's `kin-pairs` is the first: where one note names a spouse, parent, child or
friend who doesn't name it back, it writes the other side. A list gains the link; a single-value
field (`spouse`) takes it only when empty, so a clash is left for the checker to report.

`Cx::shared` lets a plugin's checker rules share work: a value built once per check (the knowledge
plugin's model of every claim) and handed to each rule that asks for the same type.

## Hook points and order

Plugins step in at named points (`lorewright hooks` lists them, with who answers each, in order):

| Point | Kind | When |
|---|---|---|
| `note.renamed` | event | as a note is renamed (`files`: old path, new path; `cx.renamed()` has the names); edits join the rename's own change, one undo for both |
| `note.moved` | event | as notes are moved to other folders (`files`: the old and new path of each in turn; `cx.moved()` has the pairs, here and at `note.renamed`); the edits join as there |
| `note.before-save` | gate | before any save is written; `Err(reason)` refuses the whole change. In the app this and `note.saving` get one second together, then the save goes ahead as typed |
| `note.saving` | pipeline | each saved note's new text, as it is written (after the checker looked: keep it small); not asked by undo |
| `note.saved` | event | after a save (in the app: in the background); edits made into the `Ops` are one more checked, undoable change |
| `render.body` | pipeline | a body's Markdown before it becomes HTML (site, exports, handouts) |
| `publish.before` | gate | before `publish` or a sync pushes (Git and sync's own point) |
| `publish.done` | event | after `publish` or a sync pushed (Git and sync's own point) |

The first six are the core's (`hook::POINTS`). The others belong to the plugin that owns the
run: a plugin declares them with `points()` and fires them itself, and any plugin
hooks in by name. A gate's point says what a breaking handler counts as (`.refusing()` for one
where a wrong yes can't be taken back):

```rust
fn points(&self) -> Vec<Point> {
    vec![
        Point::new("publish.before", HookKind::Gate, "before publish or sync pushes").refusing(),
        Point::new("publish.done", HookKind::Event, "after publish or sync pushed"),
    ]
}
// and where the run happens:
hook::gate(&HookCx { files: &paths, ..HookCx::new("publish.before") })?;
```

Name a point `<plugin>.<what>`. A name already taken is reported and dropped, and so is a hook
at a point no switched-on plugin declares (both show under `lorewright hooks`, which also says
whose each point is).

The trait's list methods (`check_rules`, `callouts`, `actions`, `build_steps`...) are the
**collect** points: every plugin adds, in plugin order.

```rust
fn hooks(&self) -> Vec<Hook> {
    vec![Hook::new(hook::NOTE_SAVING, Handler::Pipeline(&stamp))]
}
fn order(&self) -> Order {
    Order::ANY.after(&["vault-rules"])   // ids not installed are ignored
}
```

The order everywhere is the registry's, rearranged so each plugin runs after its `after` ids and
before its `before` ids. A loop is reported (`lorewright plugins`, `lorewright hooks`) and those
plugins keep registry order. A point doesn't fire again while it is running on the same thread,
so an event's own save doesn't loop. A handler that panics is skipped, except that a gate says
what its crash counts as: `Handler::Gate(check, OnFailure::Refuse)` stops the publish or save,
`OnFailure::Allow` lets it through (`hook::on_failure(point)` is the point's own answer:
refuse where the point was declared `.refusing()`, as `publish.before` is; allow elsewhere).
The stricter of the hook's and the point's answers counts, so a hook can't weaken a refusing
point; and a refusing gate asked again from inside one of its own hooks refuses. A pipeline or event that
fails leaves nothing behind; one slower than its budget (250 ms, events 2 s) is reported under
`lorewright hooks`.

`crates/plugins/stamp` (Updated dates, experimental, off by default) is the example: it keeps a
note's `updated:` date current at `note.saving`.

## When a plugin crashes

A panic in a plugin stops that plugin's part, not Lorewright. The core calls everything a plugin
runs through `lorewright_core::crash`:

| What crashed | What happens |
|---|---|
| a checker rule | it becomes one finding ("rule 'x' crashed (why)"); every other rule still runs. A change that newly breaks an error-level rule counts as making the vault worse |
| a command, exporter or importer | an ordinary error, naming it and why |
| a build step or action | the same, and its half-made edits are dropped; a build carries on with its other steps |
| `visibility` | the whole note is hidden from players and the public |

Code that runs a plugin's part should use `call` on `Command`, `BuildStep`, `Exporter` and
`Importer`, and `action::run`, never the `run` field directly. The web build can't catch a panic.

## Renderers and completions

A renderer draws a fenced code block of its own language as Markdown (never HTML), so the
editor's preview, the website, exports and handouts all show it the same way. A block whose
renderer fails stays as it was and is reported under `lorewright hooks`.

```rust
fn renderers(&self) -> Vec<Renderer> {
    vec![Renderer::new("dice", "a roll table", &dice)]   // fn(lang, code) -> Result<Markdown, String>
}
```

### Live blocks

A block that shows the vault as it is, and may be edited, is a panel with `PanelSpec::block`
([Panels.md](Panels.md#in-a-note)). In the app the panel stands in the note. For the website, exports and
handouts the plugin gives the same as Markdown, through the contract `lorewright.note-view`:

```rust
fn contracts(&self) -> Vec<Contract> {
    vec![
        Contract::new(note_view::NAME, note_view::VERSION, "Writes a table block out as Markdown")
            .answer(&note_view::DRAW, |seat, block| draw(&block.text, seat.vault, seat.schema)),
    ]
}
```

![The note of a house, with a table of its members under the text](images/house-members.webp)

`seat.vault` holds only what the reader may see. Draw nothing when there is nothing to show.

A panel that draws on a canvas gives the same shapes as a picture: `lorewright_drawing::still`, with `about` for what
it shows in words, which a reader who can't see it gets, and an export as JSON. Links in Markdown to notes that
are kept from the reader are taken out afterwards, but words in a picture can't be. So leave out a name that
`seat.vault` doesn't know, unless `seat.reader` is `Trust::Full`. `crates/plugins/system-map/src/block.rs` is one to
copy.

A trait can carry such blocks, and Dataview queries, for every note of its kind: `[[views]]` in its
file, a plugin's own types included. A vault's view of the same title stands in for the plugin's, and `off = true`
switches it off.

### Completions

A completer suggests text while typing in the editor, beside the app's own link, heading and
field completions. It gets the line up to the cursor and answers with what to put in place of
its end:

```rust
fn completions(&self) -> Vec<Completer> {
    vec![Completer::new("callout types", &callout_types)]   // fn(&CompleteCx) -> Vec<Completion>
}
```

A picture is Markdown too: `lorewright_drawing::Drawing` holds canvas shapes ([Panels](Panels.md)) and its
`markdown()` is a code block that the app draws on a canvas and a page shows as SVG, both in the
theme's colours. A shape's key makes it a link: `note:` and a note's name, or a web address. The crate's
`layout` sets boxes, groups and lines out in ranks. `crates/plugins/diagrams` (Diagrams, experimental, off by
default) draws ```` ```mermaid ```` flowcharts and sequence diagrams with both.

`crates/plugins/writing-aids` (Writing aids, experimental, off by default) has both: ```` ```dice ````
roll tables and callout types after `> [!`.

## Settings

A plugin lists what the user can tweak; the Settings page draws a section for each switched-on
plugin that has any (flags and choices as buttons, the rest as boxes), with Reset to defaults.
Values live in the vault, one file per plugin, `.lorewright/plugins/<id>.toml`, holding only what
differs from the default. `lorewright settings [<plugin>] [--set key=value] [--reset]` does the
same from the CLI.

```rust
fn settings(&self) -> Vec<Setting> {
    // Flag, Number { min, max }, Text, Choice(&[..]), Note, Colour
    vec![
        Setting::new("field", "Date field", SettingKind::Text, "updated")
            .help("the frontmatter field to keep current"),
    ]
}
// anywhere in the plugin, for the open vault, through its own id:
let field = lorewright_plugin::config::of("stamp").text("field");   // flag(), number(), get::<T>()
```

A plugin reads only its own settings. Another plugin's are that plugin's business: if others
need a value, it answers it in a contract.

## Everything a plugin adds, as one value

`Plugins::installed(&settings, root)` builds an `Installed` value with everything the switched-on
plugins add (rules, traits, exporters, importers, callouts, hiders, actions, hook points, hooks,
contracts, renderers, completers, commands, build steps, and the vault's plugin settings) without
installing any of it. `Plugins::install` builds it and swaps it in as one
`lorewright_core::snapshot::Snapshot`, an `Arc` behind one lock. Everything that asks what is
installed (`check::rules()`, `hook::at()`, `lorewright_plugin::exporters()`, `config::value()`...)
reads that snapshot, so nothing sees one plugin's rules beside another set's traits.

Work that runs beside a switch pins the snapshot it started with: `snapshot::with(snap, || ...)`
makes it what is installed on this thread only. The background check does that, and so do tests:

```rust
plugins.installed(&settings, None).with(|| { /* these plugins are on, here only */ });
```

The registry's tests ask those getters for everything each plugin adds, built in or not:
all of it is there while the plugin is on and none of it once it is off.

## Names

Commands, actions, exporters, importers, renderers, callouts and build steps (with their parts) go
by name, in any case, and each name has one owner:

- A built-in plugin's name is never an installed one's, whatever order they run in and even while the
  built-in plugin is off.
- Otherwise the plugin that runs first keeps it.

The other plugin's one is left out and the rest of that plugin works as usual. `lorewright plugins`
prints a note for each clash (`clashes` with `--json`), including a command named like one of the
CLI's own, and the Plugins page says it on the row of the plugin that lost the name; in code they are `Installed::clashes`.

## Dependencies and contracts

`fn requires(&self) -> &'static [&'static str]` names the plugins one can't work without. It
runs after them, and stays off while any is off or missing: `lorewright plugins` and the Plugins
page say what it is waiting for, and switching it on switches them on too (`plugins --off ties`
says which plugins go quiet with it).

### Contracts: using what another plugin does

No plugin links another plugin's crate, and neither does the website: only `lorewright-registry`
does, and a test there (`nothing_else_links_a_plugin_crate`) fails the build otherwise. What a plugin
does for others is a **contract** ([`contract`](../crates/plugin/src/contract.rs)): a name, a version and
some functions that take and give JSON, so the two may run in sandboxes, be built apart and be replaced
one at a time. It is declared once, in a small **contract crate** beside the plugin with no plugin code
in it:

```rust
pub const KIN: Function<Of, Vec<Relative>> = Function::new("lorewright.kin", "1.0", "of");

// a provider
fn contracts(&self) -> Vec<Contract> {
    vec![Contract::new("lorewright.kin", "1.0", "Who is related to whom").answer(&KIN, |seat, of| ..)]
}

// anyone who says so asks
fn uses(&self) -> Vec<Use> { vec![KIN.used("Family trees")] }
// `Problem::Unavailable` is an ordinary answer: nobody provides it, so carry on without
let kin = KIN.ask(&seat, &Of { note });
```

So a vault with Lineage off gets a site without family lists, not no site; a map handout's picture
needs a map plugin on; secret kin ties need Knowledge on.

Code with no plugin in it goes in a model crate anyone may depend on: `lorewright-calendar-model`
(dates and calendars), `lorewright-ties-graph` (the tie graph and the kinship maths), the Map's
`lorewright-map-data`, `lorewright-pictures`. Dev-dependencies don't count. `lorewright_plugin::is_running("<id>")` says whether a plugin runs, and is false when
none were installed; asking a contract needs no such check.

| Contract | Crate | Gives | Asked by |
|---|---|---|---|
| `lorewright.places` | `lorewright-map-api` | every map with its size and what is on it; a clean picture of part of the world map; and the map files as they would be with a place added or moved, for the asker to write in its own change | the website, Handouts, Generate |
| `lorewright.handouts` | `lorewright-handout-api` | every handout note as its page | the website (GM only) |
| `lorewright.print` | `lorewright-print-api` | an HTML page as a PDF or a picture | Handouts |
| `lorewright.claims` | `lorewright-knowledge-api` | every claim or one note's, links known only from secrets, and what one person or group holds with what their groups teach them (`holds`, since 1.1); nothing to readers below `Full` | the website (GM only), Lineage, Conversations |
| `lorewright.ties` | `lorewright-ties-api` | every parent, child and partner tie; who stands with a house or faction; ties across rival sides | Lineage, which reads the fields itself while nobody provides it |
| `lorewright.tasks` | `lorewright-tasks-api` | every task of the Task board: its status, owner, the pages it is about, what it waits for and whether it is ready; all of them, a page's, or only the open ones; and (1.1) what to write in a task's note to finish it, for the asker's own change | System map |
| `lorewright.code-wiki` | `lorewright-code-wiki-api` | which pages cover a file; and (1.1) how every page stands against its code: the commit it was checked at and the files changed since | System map |
| `lorewright.families` | `lorewright-lineage-api` | the kin of some notes, or of all, in words | the website |

**Names.** `lorewright.<thing>` is one of ours: its crate is in this repository, and any plugin may
provide it. Any other contract is `<plugin id>.<thing>`. The manifest check refuses the rest.

**Versions.** The version in a `Function` is the oldest contract that has it. Only a provider of the
same major version and at least that minor one is asked. Adding a function or a field raises the
minor version; changing what one means takes a new major one, and a provider can offer both.

`ask` goes to the vault's provider: the one named in `.lorewright/plugins.toml` under `[contracts]`
(`"lorewright.kin" = "lineage"`), or the first that is on. `ask_all` goes to every one. The `Seat` holds the vault,
the schema and who will read the answer (`Trust`), so there is no flag to forget: a provider
works from what that reader may see. Give new fields `#[serde(default)]` and never change what one
means, and plugins built before the change keep working. A provider that crashes, or ends up asking
itself the same thing, is a failed answer and nothing worse. New work should use contracts.

Lorewright's git engine is one such provider. It runs `git`, which nothing in a sandbox can, so Publish
and Note history are plugins that ask it ([`lorewright-sync-api`](../crates/sync/api/src/lib.rs)):

| Contract | What it does |
|---|---|
| `lorewright.sync` | what has changed in the vault; publish it; bring in what changed elsewhere; how it syncs |
| `lorewright.history` | every saved version of a note, deleted notes, what changed since a day. It only reads |
| `lorewright.repo` | the code repository a vault documents: which files it has, and which changed since a commit, in some folders or all. Names only, never what is in a file |

`lorewright.repo` reads the repository that holds the vault, or the one that `root` in the vault's
`.lorewright/repo.toml` names. A path can't leave it, and one holding the home folder is refused.
It is a plugin of its own ("Code repository"), so that it works where Git and sync is off.
[`crates/plugins/code-wiki`](../crates/plugins/code-wiki) is over it: pages say which code they cover, and
the checker, three commands and a panel say when that code has moved on. It answers one itself,
`lorewright.code-wiki`: which pages cover a file, and how each stands against its code. Path globs are in the kit (`lorewright_plugin_kit::glob`).

The structs a contract takes and gives may gain fields: end one you write out with
`..Default::default()`, and yours still builds.

They wait for git and the network, so a panel asks them from a job. How things stand it needn't ask:
the app shares that as `lorewright.sync/state`, and syncs in the background while a panel in the role
`sync` is on.

## The manifest, jobs and folders (2.0)

`Manifest::of(plugin, version)` ([`manifest`](../crates/plugin/src/manifest.rs)) turns everything a
plugin declares into `plugin.toml`, which is what a packaged plugin carries, so nobody writes one by
hand. A test in `lorewright-registry` takes every built-in plugin through it and back.

`Plugin::jobs()` are long work its panels start (`Job`): each says how far it has got with
`JobCx::progress`, and can be stopped. `Plugin::needs()` names the folders of the vault it uses
besides the notes (`maps`, `images`), to read or to write. [Packages.md](Packages.md) says what a
packaged plugin sees and may do.

## Experimental plugins

`Info::experimental` marks a plugin still being tried out: the Plugins page and `lorewright
plugins` say so. Ship these off by default, for the user to switch on and test.

Today: `stamp` (Updated dates), `writing-aids` (dice tables, callout completions), `diagrams` (Mermaid
flowcharts and sequence diagrams), `tables` (notes edited like a spreadsheet), `history` (note history
from git) and `claim-tools` (right-click claims).

## Moving features out of the core

What stays in the core: notes and the vault, types, queries (`core::browse`, `core::views`),
transactions and the journal, the checker, actions and build engines, the editor, and the plugin
host. Everything else is a plugin a vault can switch off: the structural checks, the Outliner,
Details, the content browser and the website included.

One at a time, each as its own change:

| Feature | Kind | State |
|---|---|---|
| Import (new) | tool | `lorewright import` is native (`crates/exchange`); `crates/plugins/import` brings its sources (a folder of Markdown, a JSON export, a Kanka campaign), see [Importers](#importers) |
| Export (new) | tool | `lorewright export` is native (`crates/exchange`); `crates/plugins/export` brings its formats (JSON, Foundry VTT), see [Export.md](Export.md) |
| Graph | view | moved (the first plugin). The panel has three tabs: Around (the rings, with arrows for which way a link points), References (who links here, by field, with the sentence for each mention; up to three links back) and Chains (the ways two notes are linked, shortest first, round the hubs). Its Narrow box takes a query or a saved view; the content browser's Show in graph fills it. CLI: `refs`, `around`, `chains` |
| Timeline | view | moved: `crates/plugins/timeline`, the panel and the commands, over the model in `crates/calendar-model` (dates, ages, layout). Its `cli.rs` is the `timeline`, `when`, `between`, `alive`, `date` and `dates` commands, and the website's strip reads the same model without the plugin |
| Task board | view | new, `crates/plugins/tasks` (id `tasks`, experimental, off by default): tasks as notes with a `task` trait, the board and list (Tasks), the open page's tasks (Page tasks), the `tasks` and `task` commands, two actions, two rules, the contract `lorewright.tasks` and the `board` block, for a board in a note. Its columns are a setting, which its `status` field takes its values from (`values_from`) |
| System map | view | new, `crates/plugins/system-map` (id `system-map`, experimental, off by default): systems as notes (a `system` trait, or every page with `covers`), drawn as boxes, frames and arrows laid out by `crates/drawing`; the `systems` command and three rules. A list in a page's text puts words on the arrows. What is behind its code and what is still to be done come by contract from Code wiki and Task board, and it does without either |
| Lineage | view | new, `crates/plugins/lineage`: the Family panel (Tree with in-laws and step-kin, a Kin list with friends and rivals, Tensions, a House tab listing a house by generation, and Succession: a title's holders in order with what each was to the last; Copy as Mermaid, and `lorewright family`, give the tree as a chart many Markdown apps draw; the Kin tab's Add a parent / child / spouse / friend writes both notes in one undoable change; secret ties, `parents:: [[X]]` or `spouse::` inside a `[!truth]` callout, count as kin and are marked "(secret)") |
| Diagrams | tool | new, `crates/plugins/diagrams` (experimental, off by default): Mermaid flowcharts and sequence diagrams read by its own reader, laid out by `dugong` (a Rust port of dagre, the layout Mermaid uses) and drawn as canvas shapes by `crates/drawing` |
| Tracing ties | tool | moved: `crates/plugins/ties` (the graph that was `core::kin`, and the CLI's `kin`, `relation`, `path`, `ties`, `sides` and `tensions`). Lineage asks for the ties by the contract `lorewright.ties`, so another plugin can say who is whose kin; with Ties off it reads them itself |
| Roles | tool | moved: `crates/plugins/roles` (the role wording that was `core::roles`: `role` + `role_of` + `.lorewright/roles.toml` give "Reeve of Millford"), and the CLI's `titles` |
| Knowledge | tool + view | new, `crates/plugins/knowledge`: claims and stances, the cases worked out, five CLI commands, three checker rules, the Claims panel |
| Conversations | view | new, `crates/plugins/conversations` (experimental, off by default): a branching conversation as an ordinary note with a `conversation` trait. `read.rs` takes the text apart, `hear.rs` follows everybody along every way at once to say who hears each line and what they always, or only sometimes, learn, and asks Knowledge what is true and what they already hold. The `conversations` and `conversation` commands and five rules. The Conversation panel is the board: `board.rs` sets it out with `crates/drawing` and draws it on the canvas, `side.rs` is what stands beside it, and `write.rs` changes the note's text and nothing round it. The format is on its page in the manual |
| Beliefs | view | new, in `crates/plugins/knowledge` beside Knowledge (id `beliefs`, experimental, off by default): `grid.rs` sets every claim against everybody who holds something of it, `stance.rs` writes a stance where it already is, `board.rs` is the panel (Grid, One person) and `beliefs.rs` the `knowledge`, `knows` and `stance` commands |
| Continuity | rules | new, `crates/plugins/continuity` (experimental, off by default): twelve rules for dates and links that contradict each other. `lorewright_calendar_model::limits` says what is certain about each date, `world.rs` sets notes against each other by it, `rules.rs` has the rules and `own.rs` the vault's own ones in `.lorewright/continuity.toml` |
| Inventory | view | new, `crates/plugins/inventory` (experimental, off by default): `read.rs` works out what each person, group and place has from the items' own fields, `write.rs` moves an item and keeps its earlier holders, `rumours.rs` compares what is said of an item with its note, `panel.rs` is the panel and `cli.rs` the `inventory`, `move-item` and `rumours` commands. Which fields say what is in its settings |
| Storyboard | view | new, `crates/plugins/storyboard` (experimental, off by default): `read.rs` reads a story's chapters from the headings of its note, and its scenes' prose; `lore.rs` takes one note apart into its fields and sections, of which a scene can go without any (`leave_out`); `context.rs` gathers what a scene or a chapter needs, and `write.rs` makes the changes. `board.rs` is the Storyboard panel, `panel.rs` the Context panel and `cli.rs` the `stories` and `story` commands. It never writes prose |
| Whiteboard | view | new, `crates/plugins/whiteboard` (experimental, off by default): a free canvas of notes, cards, pictures and groups with arrows between them. A board is a `.canvas` file among the notes, in the open JSON Canvas format: `canvas.rs` reads and writes it, a card to a line, and keeps what it doesn't know. `files.rs` finds the boards and keeps cards on their notes at `note.renamed` and `note.moved`. The Whiteboard panel is `panel.rs`, drawn by `draw.rs` with `side.rs` beside it. The `whiteboards` and `whiteboard` commands and one rule |
| Calendars | tool + view | new, `crates/plugins/calendar`: weekdays, festivals and moons on any day, date maths (`lorewright calendar`), and the Calendar panel (month and year). Reads the same calendar file as the timeline, through `crates/calendar-model`. See [Calendar](Calendar.md) |
| Generate panel | tool + view | moved: `crates/plugins/generate` (the panel, old and 2.0, the `gen` command, and putting made places on the maps, which it asks of whichever plugin answers `lorewright.places`). The engine stays in `lorewright-gen` |
| Checker rules | rules | hook done; core keeps the structural rules, `lore-rules` is the first pack |
| Naming rules, map rules | rules | with the generator pack and the map plugin |
| RPG template bundle | world | new, `crates/plugins/rpg-pack` (id `rpg`, off until a vault turns it on): 34 traits for a tabletop world. Turned on, it types a vault with no `.types` folder; a vault's own trait files still win |
| Qualities, professions, class and ranks | world | the types hook is ready; these belong in a world's own pack, not the engine |
| Handouts | tool + view | new, `crates/plugins/handout`: a handout note as a page for the players (HTML, and PDF or picture through Print), `handout` and `handouts` commands, the Handout panel. See [Handouts](Handouts.md) |
| Print | tool | new, `crates/plugins/print`: answers `lorewright.print` with a headless Chrome or Edge. Built in and never a package, since a package can't run programs; packaged plugins ask it like any other contract |
| Build/cook | tool | done: `lorewright build` only runs plugins' steps (the map plugin's `maps`, lineage's `kin-pairs`), then the vault's own `scripts` |
| Website | tool | native: `crates/plugins/site` (`lorewright-site-plugin`, id `site`, on by default) is listed as a plugin but never a package, as it hides for every plugin at once. Its `site` command wraps `crates/site`, which the web build shares, and asks for the maps, families, claims and handout pages through contracts, once each for the whole vault. With `-q` it prints nothing (`CommandCx::quiet`) |
| Publish and pull (git) | tool + view | moved: `crates/plugins/publish` has the panels and commands of Publish and Note history. The git and sync engine is Lorewright's own (`crates/sync`), offered to any plugin by `crates/plugins/sync` as the contracts `lorewright.sync` and `lorewright.history` |
| Map | view | moved: `crates/plugins/map` (the map view, nested maps of places, edit mode, and the `maps`, `here` and `trace` commands). It owns the build's `maps` step, the drawing behind it and the map files (`lorewright-map-data`, inside the plugin's folder); `lorewright-build` is gone. Saved layouts find it by its old panel name, `MapView`. The app's Map workspace is there while a panel of any plugin has its place in the middle of it |
| Ink map | view | new, `crates/plugins/map-ink`, package `packages/map-ink`; not built in. The same map files drawn as an ink chart, in place of the Map plugin: the same role, contract, and `maps list` and `find`. It has no editing and draws no place maps. It is there to show that a plugin can be swapped, and as a start for a map of your own |
| Outliner, Details, Content Browser | view | moved: `crates/plugins/outliner`, `details` and `browser`, on by default. Only the panels moved; what they show is worked out in the core. Saved layouts find them by their old panel names (`Outliner`, `Details`, `ContentBrowser`), and the app still gives them the side docks, the head of the ☰ menu's Panels list (not the Views menu) and the F6 order. Switched off, a panel leaves the screen and its dock keeps its place |
