//! Lorewright's plugins: features that live outside the core and plug into it.
//!
//! The core keeps notes, types, transactions, the editor and this host. Everything else (views
//! such as the graph and timeline, rule packs, world packs, build steps, publishing) is meant to
//! be a plugin: a crate that is compiled and linked into Lorewright and describes itself with a
//! [`Plugin`]. A vault switches plugins off (or back on) in `.lorewright/plugins.toml`:
//!
//! ```toml
//! [plugins]
//! graph = false
//! ```
//!
//! Plugins are typed Rust in the same process for now. The traits are kept small and plain so a
//! sandboxed runtime (WASM) could wrap them later without changing the plugins themselves.
//!
//! This crate has no UI in it, so the CLI and the web build can use it. Views add their panels
//! through `lorewright-plugin-ui`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What sort of thing a plugin adds. Groups plugins in lists; a `World` plugin's traits also type
/// a vault that has no `.types` folder of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A panel: map, graph, timeline, lineage...
    View,
    /// Validators and fixers: checker rules, naming rules, map rules.
    Rules,
    /// A world's own types: places, people, factions, history.
    World,
    /// Something run on the vault: build, site export, publish.
    Tool,
}

impl Kind {
    pub fn named(name: &str) -> Option<Kind> {
        [Kind::View, Kind::Rules, Kind::World, Kind::Tool]
            .into_iter()
            .find(|k| k.name() == name)
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::View => "view",
            Kind::Rules => "rules",
            Kind::World => "world",
            Kind::Tool => "tool",
        }
    }
}

/// How a plugin describes itself.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct Info {
    /// Short and stable: the key in `plugins.toml`. Lowercase, no spaces.
    pub id: &'static str,
    pub name: &'static str,
    /// One line on what it does.
    pub about: &'static str,
    pub kind: Kind,
    /// Whether a vault that says nothing about it has it on.
    pub on_by_default: bool,
    /// Still being tried out: the Plugins page and `lorewright plugins` say so. Ship these off
    /// by default, for the user to switch on and test.
    pub experimental: bool,
}

impl Info {
    /// A plugin that is on unless the vault says otherwise.
    pub const fn new(id: &'static str, name: &'static str, about: &'static str, kind: Kind) -> Info {
        Info {
            id,
            name,
            about,
            kind,
            on_by_default: true,
            experimental: false,
        }
    }

    /// Off until the user switches it on.
    pub const fn off(mut self) -> Info {
        self.on_by_default = false;
        self
    }

    /// Still being tried out, so off until the user switches it on.
    pub const fn experimental(mut self) -> Info {
        self.experimental = true;
        self.off()
    }
}

/// Where a plugin runs among the others, at every hook point (and for its build steps, rules
/// and the rest): after the plugins in `after`, before those in `before`. Ids not installed are
/// ignored. Otherwise the registry's order stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Order {
    pub after: &'static [&'static str],
    pub before: &'static [&'static str],
}

impl Order {
    /// Wherever the registry has it.
    pub const ANY: Order = Order {
        after: &[],
        before: &[],
    };

    /// Run after these plugins.
    pub const fn after(mut self, ids: &'static [&'static str]) -> Self {
        self.after = ids;
        self
    }

    /// Run before these plugins.
    pub const fn before(mut self, ids: &'static [&'static str]) -> Self {
        self.before = ids;
        self
    }
}

/// A feature outside the core. Every hook has a default, so a plugin only writes the ones it uses.
pub trait Plugin: Sync {
    fn info(&self) -> Info;

    /// Whether this runs as a package rather than being built into Lorewright. The host says; a
    /// plugin leaves it alone. A package can't take a built-in plugin's names (see [`Clash`]).
    fn is_package(&self) -> bool {
        false
    }

    /// Rules for the vault checker. They run beside the core's, after every change, and a vault
    /// sets how loud each is in `.lorewright/rules.toml`.
    fn check_rules(&self) -> Vec<&'static dyn CheckRule> {
        Vec::new()
    }

    /// Commands for the `lorewright` CLI (`lorewright kin <note>`). A command that changes notes
    /// goes through the core's transactions (`Ops`, then a checked, journalled commit) and honours
    /// `CommandCx::dry_run` and `force`, as the import plugin's `import` does.
    fn commands(&self) -> Vec<Command> {
        Vec::new()
    }

    /// Command lines worth showing an agent, with a `# why` after each: the agent skill
    /// (`lorewright agents`) prints them among its recipes while the plugin is on, and says which
    /// plugin they need. Only this plugin's own commands.
    fn recipes(&self) -> &'static str {
        ""
    }

    /// Traits the plugin brings, each the text of a `.types` file (`include_str!` it). A vault's
    /// own file for the same trait wins.
    fn types(&self) -> Vec<&'static str> {
        Vec::new()
    }

    /// Steps for `lorewright build`, run in registry order (the map plugin's first), in the same
    /// transaction, so the checker sees every step's edits together before anything is written. A
    /// step that fails leaves its edits out and the others carry on ([`run_build_steps`]).
    fn build_steps(&self) -> Vec<BuildStep> {
        Vec::new()
    }

    /// Formats for `lorewright export <name>`. The export plugin picks the notes and cuts what
    /// the audience mustn't see; an exporter only turns that into its platform's files.
    fn exporters(&self) -> Vec<Exporter> {
        Vec::new()
    }

    /// Callout types the plugin gives meaning to (`[!truth]`), so the editor can colour them, the
    /// insert menu can offer them and `lorewright callouts --css` can style them elsewhere. The
    /// notes stay plain Markdown: a callout type is only a name.
    fn callouts(&self) -> Vec<Callout> {
        Vec::new()
    }

    /// Finds the lines of a note's body that some readers mustn't see. Data only: the core cuts
    /// them, the same way for the site, handouts and exports.
    /// [`lorewright_core::visibility::blocks`] finds the callouts and sections to choose from.
    fn hides(&self) -> Option<Hides> {
        None
    }

    /// Undoable changes for buttons, the command palette and `lorewright act`, and the ones a
    /// finding can name to mend it ([`lorewright_core::check::Finding::actions`]). An action only
    /// edits the open change it is given; the caller previews, checks and commits it.
    fn actions(&self) -> Vec<Action> {
        Vec::new()
    }

    /// Sources for `lorewright import <name>`: a folder of notes, an export's `lore.json`... An
    /// importer only reads its source and returns notes as data; the import plugin makes them one
    /// checked, undoable change.
    fn importers(&self) -> Vec<Importer> {
        Vec::new()
    }

    /// Code-block languages it draws (```` ```dice ````), as Markdown, for the preview, the
    /// website and exports alike.
    fn renderers(&self) -> Vec<lorewright_core::render::Renderer> {
        Vec::new()
    }

    /// Suggestions while typing in the editor.
    fn completions(&self) -> Vec<lorewright_core::complete::Completer> {
        Vec::new()
    }

    /// What a user can tweak, drawn by the Settings page in a section of its own and changed by
    /// `lorewright settings`. Read the values with [`config::value`].
    fn settings(&self) -> Vec<Setting> {
        Vec::new()
    }

    /// Panels made of plain data (docs/Panels.md), which Lorewright draws. They replace the gpui
    /// views of `lorewright-plugin-ui`, one role at a time, on the way to 2.0.
    fn panels(&self) -> Vec<lorewright_panel::PanelSpec> {
        Vec::new()
    }

    /// Long work for its panels, done while the user carries on: see [`Job`].
    fn jobs(&self) -> Vec<Job> {
        Vec::new()
    }

    /// Folders of the vault it reads or writes besides the notes. See [`Needs`].
    fn needs(&self) -> Needs {
        Needs::NONE
    }

    /// Where it runs among the other plugins. See [`Order`].
    fn order(&self) -> Order {
        Order::ANY
    }

    /// Plugins it can't work without, by id. It runs after them, and is off while any is off
    /// or missing ("off means gone" for what depends on it too).
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    /// The contracts it provides: what it does for other plugins, as plain data, so that neither
    /// links the other ([`contract`]).
    fn contracts(&self) -> Vec<contract::Contract> {
        Vec::new()
    }

    /// The contracts it asks other plugins for. In the sandbox it can ask for no others.
    fn uses(&self) -> Vec<contract::Use> {
        Vec::new()
    }

    /// Handlers at named hook points (the core's, [`lorewright_core::hook::POINTS`], or another
    /// plugin's from [`Plugin::points`]): change a note's text as it is saved, refuse a publish,
    /// answer a save with more edits...
    fn hooks(&self) -> Vec<Hook> {
        Vec::new()
    }

    /// Hook points of the runs this plugin owns, for other plugins to step into: Publish has
    /// `publish.before` and `publish.done`. Name them `<plugin>.<what>`; the plugin fires them
    /// with `lorewright_core::hook::{gate, pipeline, event}`. A name already taken is reported.
    fn points(&self) -> Vec<Point> {
        Vec::new()
    }

    /// The plugin's Rust type path (`lorewright_lineage::Lineage`), which says the crate it
    /// lives in. Leave it as it is: the registry's tests use it to check crate dependencies.
    #[doc(hidden)]
    fn type_path(&self) -> &'static str {
        std::any::type_name::<Self>()
    }
}

pub use lorewright_core::hook::{Handler, Hook, HookCx, OnFailure, Point};

pub mod config;
pub mod contract;
pub mod manifest;
pub mod note_view;
pub mod write;

/// Folders of the vault a plugin uses besides the notes, by path from the vault's root (`maps`,
/// `images`). In its sandbox it sees these, `docs`, `.types` and `.lorewright`, and nothing else on
/// the computer; and it may write files itself only in `write`. Changes to notes are never written
/// by the plugin: they go through `Ops`. `read: &["*"]` is every folder of the vault but the hidden
/// ones, for a plugin that shows pictures, which can be anywhere.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Needs {
    pub read: &'static [&'static str],
    pub write: &'static [&'static str],
}

impl Needs {
    /// Nothing but the notes.
    pub const NONE: Needs = Needs {
        read: &[],
        write: &[],
    };

    /// Folders it reads.
    pub const fn read(mut self, folders: &'static [&'static str]) -> Self {
        self.read = folders;
        self
    }

    /// Folders it may write files in, and read.
    pub const fn write(mut self, folders: &'static [&'static str]) -> Self {
        self.write = folders;
        self
    }
}

/// What a job is handed.
#[non_exhaustive]
pub struct JobCx<'a> {
    pub vault: &'a lorewright_core::Vault,
    pub schema: Option<&'a lorewright_core::Schema>,
    /// Which job, so that one `run` can serve several.
    pub job: &'a str,
    pub writer: &'a dyn Writer,
    /// The files and folders the user picked for it, or dropped, in the order the panel gave them. A
    /// job may read these, write them, and nothing else outside the vault.
    pub picked: &'a [PathBuf],
    /// Says how far it has got; false once the user has cancelled. See [`JobCx::progress`].
    pub tell: &'a dyn Fn(&str, Option<f32>) -> bool,
}

impl<'a> JobCx<'a> {
    pub fn new(
        vault: &'a lorewright_core::Vault,
        schema: Option<&'a lorewright_core::Schema>,
        job: &'a str,
        writer: &'a dyn Writer,
        picked: &'a [PathBuf],
        tell: &'a dyn Fn(&str, Option<f32>) -> bool,
    ) -> Self {
        JobCx {
            vault,
            schema,
            job,
            writer,
            picked,
            tell,
        }
    }
}

impl JobCx<'_> {
    /// For asking other plugins' [contracts](contract).
    pub fn seat(&self) -> contract::Seat<'_> {
        contract::Seat::new(self.vault, self.schema)
    }

    /// Say how far it has got: a line, and 0 to 1 when that is known. An error once the user has
    /// cancelled, so `cx.progress(..)?` stops the work.
    pub fn progress(&self, line: &str, part: Option<f32>) -> Result<(), String> {
        if (self.tell)(line, part) {
            Ok(())
        } else {
            Err("cancelled".into())
        }
    }

    /// Check a change to the notes and write it, as one step the user can undo.
    pub fn change(
        &self,
        label: &str,
        f: impl FnOnce(&mut lorewright_core::ops::Ops) -> Result<(), String>,
    ) -> Result<Applied, String> {
        let mut ops = lorewright_core::ops::Ops::new(self.vault, self.schema, label);
        f(&mut ops)?;
        self.writer
            .apply(self.vault, self.schema, ops.into_change(), Terms::default())
    }
}

/// Long work a panel starts (`Cx::start`), such as drawing every map: it runs apart from the panel,
/// says how far it has got, and can be stopped. It gets the panel's JSON and gives JSON back.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct Job {
    pub name: &'static str,
    pub about: &'static str,
    pub run: JobRun,
}

impl Job {
    pub const fn new(name: &'static str, about: &'static str, run: JobRun) -> Job {
        Job { name, about, run }
    }
}

pub type JobRun = &'static (dyn Fn(&JobCx, &str) -> Result<lorewright_panel::Answer, String> + Sync);

impl Job {
    /// Run it. A crash in it is an error like any other: call this, not `run`.
    pub fn call(&self, cx: &JobCx, json: &str) -> Result<lorewright_panel::Answer, String> {
        crash::caught(&format!("the job '{}'", self.name), || (self.run)(cx, json))
    }
}

/// What the plugins offer one another and the CLI and app, beside what they add to the core: the
/// host's half of the installed [`Snapshot`], swapped together with the core's.
#[derive(Clone, Default)]
pub struct Offers {
    /// The ids of the plugins running.
    pub running: Vec<&'static str>,
    pub exporters: Vec<Exporter>,
    pub importers: Vec<Importer>,
    pub callouts: Vec<Callout>,
    /// Each with the plugin it comes from, as are the next two.
    pub contracts: Vec<(&'static str, contract::Contract)>,
    pub commands: Vec<(&'static str, Command)>,
    pub build_steps: Vec<(&'static str, BuildStep)>,
    /// The running plugins' settings and the open vault's values for them, by plugin id.
    pub settings: BTreeMap<&'static str, config::PluginSettings>,
}

impl Offers {
    /// The full name of a value `plugin` shares: `<plugin>/<topic>`, or a topic given as
    /// `<contract>/<topic>` when the plugin provides that contract. Whoever reads it then needn't know
    /// which plugin does.
    pub fn topic(&self, plugin: &str, topic: &str) -> Result<String, String> {
        match topic.split_once('/') {
            None => Ok(format!("{plugin}/{topic}")),
            Some((of, _)) if self.contracts.iter().any(|(p, c)| *p == plugin && c.name == of) => {
                Ok(topic.to_string())
            }
            Some((of, _)) => Err(format!("'{topic}' is for a plugin that provides '{of}'")),
        }
    }
}

/// What the running plugins offer, as [`Plugins::install`] last set it; None before that.
pub fn offers() -> Option<Arc<Offers>> {
    snapshot::current().host.clone()?.downcast().ok()
}

/// One part of [`offers`], nothing when nothing is installed.
fn offered<T: Default>(part: impl FnOnce(&Offers) -> T) -> T {
    offers().map(|o| part(&o)).unwrap_or_default()
}

/// Whether plugin `id` runs in this vault. False when no plugins were installed, so a caller that
/// forgot to install gets nothing extra rather than everything; a test installs what it needs.
/// To use what another plugin does, ask its contract ([`contract`]) instead: that needs
/// neither this check nor the plugin's crate.
pub fn is_running(id: &str) -> bool {
    offers().is_some_and(|o| o.running.contains(&id))
}

pub use config::{Setting, SettingKind};
pub use write::{Applied, Disk, Outcome, Terms, Writer};

pub use lorewright_core::action::{Action, ActionCx};
pub use lorewright_core::render::Card;
use lorewright_core::render::LiveBlock;
use lorewright_core::snapshot::{self, Snapshot};
pub use lorewright_core::visibility::{Hidden, Trust};
use lorewright_core::{Vault, crash};

/// A callout type a plugin brings: `> [!name] Title`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Callout {
    /// The word between `[!` and `]`, lower case.
    pub name: &'static str,
    /// What the insert menu calls it.
    pub label: &'static str,
    /// One line on what it means.
    pub about: &'static str,
    /// `#RRGGBB`.
    pub colour: &'static str,
    /// A Lucide icon name (`eye-off`).
    pub icon: &'static str,
    /// Shown as a plain card, with its fields set out, instead of a box in its colour.
    pub card: Option<Card>,
}

impl Callout {
    /// Grey, with a pencil, until it has a colour and an icon of its own.
    pub const fn new(name: &'static str, label: &'static str, about: &'static str) -> Callout {
        Callout {
            name,
            label,
            about,
            colour: "#888888",
            icon: "pencil",
            card: None,
        }
    }

    /// `#RRGGBB`.
    pub const fn colour(mut self, rgb: &'static str) -> Self {
        self.colour = rgb;
        self
    }

    /// A Lucide icon name.
    pub const fn icon(mut self, name: &'static str) -> Self {
        self.icon = name;
        self
    }

    /// Show it as a plain card, with its fields set out.
    pub const fn card(mut self, card: Card) -> Self {
        self.card = Some(card);
        self
    }
}

/// The switched-on plugins' callout types, as [`Plugins::install`] last set them.
pub fn callouts() -> Vec<Callout> {
    offered(|o| o.callouts.clone())
}

/// A known callout type by name, any case.
pub fn callout(name: &str) -> Option<Callout> {
    callouts().into_iter().find(|c| c.name.eq_ignore_ascii_case(name))
}

/// The older name of [`callout_css`], kept for plugins built for 2.x.
#[deprecated(note = "use `callout_css`")]
pub fn obsidian_css(list: &[Callout]) -> String {
    callout_css(list)
}

/// A CSS snippet giving each callout type its colour and icon in Markdown apps that take one.
pub fn callout_css(list: &[Callout]) -> String {
    let mut out = String::from("/* Lorewright callouts: a CSS snippet for Markdown apps that take one. */\n");
    for c in list {
        let hex = c.colour.trim_start_matches('#');
        let byte = |i: usize| {
            hex.get(i..i + 2)
                .and_then(|h| u8::from_str_radix(h, 16).ok())
                .unwrap_or(0)
        };
        out.push_str(&format!(
            ".callout[data-callout=\"{}\"] {{\n  --callout-color: {}, {}, {};\n  --callout-icon: lucide-{};\n}}\n",
            c.name,
            byte(0),
            byte(2),
            byte(4),
            c.icon
        ));
    }
    out
}

/// A body to the lines hidden in it: see [`Plugin::hides`].
pub type Hides = &'static (dyn Fn(&str) -> Vec<Hidden> + Send + Sync);

/// A plugin's [`Plugin::hides`], as the core's hider list holds it.
struct PluginHider(&'static str, Hides);

impl lorewright_core::visibility::Hider for PluginHider {
    fn plugin(&self) -> &str {
        self.0
    }

    fn hidden(&self, body: &str) -> Vec<Hidden> {
        crash::catch(|| (self.1)(body)).unwrap_or_else(|why| {
            lorewright_core::hook::note_trouble(
                "visibility",
                self.0,
                format!("crashed ({why}); the whole note is hidden"),
            );
            // A secret-keeper that crashes keeps the whole body from the table.
            vec![Hidden::new(0..body.split('\n').count(), Trust::Shared)]
        })
    }
}

/// What an exporter is handed: the notes picked for one audience, already cleaned.
#[non_exhaustive]
pub struct ExportCx<'a> {
    pub vault: &'a lorewright_core::Vault,
    pub schema: Option<&'a lorewright_core::Schema>,
    /// The exported notes, as indices into `vault.notes`, sorted by name.
    pub notes: &'a [usize],
    /// Who will read the export.
    pub reader: Trust,
    /// The export bundle as JSON text: every exported note with its fields, links and text
    /// (Markdown and HTML), hidden parts already cut. Its shape is in docs/Export.md.
    pub bundle: &'a str,
    /// The exporter's name as asked for, so one `run` can serve several (a package's).
    pub exporter: &'a str,
    /// `--opt key=value` settings, for the exporter to read as it likes.
    pub options: &'a std::collections::BTreeMap<String, String>,
}

impl<'a> ExportCx<'a> {
    pub fn new(
        vault: &'a lorewright_core::Vault,
        schema: Option<&'a lorewright_core::Schema>,
        notes: &'a [usize],
        reader: Trust,
        bundle: &'a str,
        exporter: &'a str,
        options: &'a BTreeMap<String, String>,
    ) -> Self {
        ExportCx {
            vault,
            schema,
            notes,
            reader,
            bundle,
            exporter,
            options,
        }
    }
}

/// One file an exporter writes, at a path inside the export folder (`/` separated).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct OutFile {
    pub path: String,
    pub contents: Vec<u8>,
}

impl OutFile {
    pub fn new(path: impl Into<String>, contents: impl Into<Vec<u8>>) -> OutFile {
        OutFile {
            path: path.into(),
            contents: contents.into(),
        }
    }
}

/// What an exporter does: the files it answers with are written into the export folder.
pub type ExportRun = &'static (dyn Fn(&ExportCx) -> Result<Vec<OutFile>, String> + Sync);

/// A format for `lorewright export`: Foundry VTT, JSON, CSV...
#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct Exporter {
    /// What `lorewright export <name>` calls it.
    pub name: &'static str,
    /// One line for `lorewright plugins` and `lorewright export --help`.
    pub about: &'static str,
    pub run: ExportRun,
}

impl Exporter {
    pub const fn new(name: &'static str, about: &'static str, run: ExportRun) -> Exporter {
        Exporter { name, about, run }
    }
}

impl Exporter {
    /// Run it. A crash in it is an error like any other: call this, not `run`.
    pub fn call(&self, cx: &ExportCx) -> Result<Vec<OutFile>, String> {
        crash::caught(&format!("the exporter '{}'", self.name), || (self.run)(cx))
    }
}

/// The switched-on plugins' exporters, as [`Plugins::install`] last set them.
pub fn exporters() -> Vec<Exporter> {
    offered(|o| o.exporters.clone())
}

/// What an importer is handed: where to read from, and the vault the notes are going into.
#[non_exhaustive]
pub struct ImportCx<'a> {
    pub vault: &'a lorewright_core::Vault,
    pub schema: Option<&'a lorewright_core::Schema>,
    /// The file or folder the user named.
    pub source: &'a Path,
    /// `--opt key=value` settings, for the importer to read as it likes.
    pub options: &'a BTreeMap<String, String>,
    /// The importer's name as asked for, so one `run` can serve several (a package's).
    pub importer: &'a str,
}

impl<'a> ImportCx<'a> {
    pub fn new(
        vault: &'a lorewright_core::Vault,
        schema: Option<&'a lorewright_core::Schema>,
        source: &'a Path,
        options: &'a BTreeMap<String, String>,
        importer: &'a str,
    ) -> Self {
        ImportCx {
            vault,
            schema,
            source,
            options,
            importer,
        }
    }
}

/// One note an importer brings in, as data: created if the vault has no note of that name, or
/// (with `--update`) set over the one it has.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Imported {
    pub name: String,
    /// Its traits (`components:`), first one first.
    pub traits: Vec<String>,
    /// The folder under `docs/` it goes in (`/` separated); empty for where its first trait's
    /// notes usually live.
    pub folder: String,
    /// Frontmatter fields: a scalar is one value, a list any number. Links as names or `[[Name]]`.
    pub fields: Vec<(String, Vec<String>)>,
    /// Markdown after the frontmatter; empty keeps the trait's template headings.
    pub body: String,
    /// Pictures and other files its text or fields show, which Lorewright copies out of the source
    /// into the vault's `images/` folder.
    pub pictures: Vec<Picture>,
}

/// A file an import brings along with a note.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Picture {
    /// Its path in the source, from the top of the folder or zip the user named. A file in a zip
    /// inside that one is `inner.zip!path/in/it.png`.
    pub from: String,
    /// The file name to keep it under. The note shows it by this name (`![[Edda.png]]`); if the
    /// vault has another file of that name, Lorewright picks a new one and changes the note to match.
    pub name: String,
}

impl Picture {
    pub fn new(from: impl Into<String>, name: impl Into<String>) -> Picture {
        Picture {
            from: from.into(),
            name: name.into(),
        }
    }
}

impl Imported {
    /// A note with only a name; set the fields it has.
    pub fn new(name: impl Into<String>) -> Imported {
        Imported {
            name: name.into(),
            ..Default::default()
        }
    }
}

/// What an importer does: the notes it answers with go into the vault as one change.
pub type ImportRun = &'static (dyn Fn(&ImportCx) -> Result<Vec<Imported>, String> + Sync);

/// A source for `lorewright import`: a folder of Markdown, a JSON export...
#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct Importer {
    /// What `lorewright import <name>` calls it.
    pub name: &'static str,
    /// One line for `lorewright plugins` and `lorewright import --help`.
    pub about: &'static str,
    pub run: ImportRun,
}

impl Importer {
    pub const fn new(name: &'static str, about: &'static str, run: ImportRun) -> Importer {
        Importer { name, about, run }
    }
}

impl Importer {
    /// Run it. A crash in it is an error like any other: call this, not `run`.
    pub fn call(&self, cx: &ImportCx) -> Result<Vec<Imported>, String> {
        crash::caught(&format!("the importer '{}'", self.name), || (self.run)(cx))
    }
}

/// The switched-on plugins' importers, as [`Plugins::install`] last set them.
pub fn importers() -> Vec<Importer> {
    offered(|o| o.importers.clone())
}

/// What a build step does: it stages edits, and answers with lines to print.
pub type BuildRun =
    &'static (dyn Fn(&BuildCx, &mut lorewright_core::ops::Ops) -> Result<Vec<String>, String> + Sync);

/// A `lorewright build` step a plugin adds. `run` stages its edits in the build's transaction
/// and returns lines to print. Keep steps mechanical: a build never invents lore.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct BuildStep {
    /// Its name for `--steps`, like `kin-pairs`.
    pub name: &'static str,
    /// Smaller steps inside it that `--steps` can also name (the map step's `place-maps`,
    /// `world-map`, `map-report`); `BuildCx::wants` says which were asked for.
    pub parts: &'static [&'static str],
    /// One line for `lorewright plugins`.
    pub about: &'static str,
    pub run: BuildRun,
}

impl BuildStep {
    pub const fn new(name: &'static str, about: &'static str, run: BuildRun) -> BuildStep {
        BuildStep {
            name,
            parts: &[],
            about,
            run,
        }
    }

    /// Smaller steps inside it that `--steps` can also name.
    pub const fn parts(mut self, names: &'static [&'static str]) -> Self {
        self.parts = names;
        self
    }
}

impl BuildStep {
    /// Run it. A crash in it is an error like any other: call this, not `run`. A step that
    /// fails or crashes leaves none of its edits in the build's change.
    pub fn call(&self, cx: &BuildCx, ops: &mut lorewright_core::ops::Ops) -> Result<Vec<String>, String> {
        let mark = ops.mark();
        let done = crash::caught(&format!("the build step '{}'", self.name), || (self.run)(cx, ops));
        if done.is_err() {
            ops.back_to(mark);
        }
        done
    }
}

/// The switched-on plugins' build steps, each with its plugin, in the order they run.
pub fn build_steps() -> Vec<(&'static str, BuildStep)> {
    offered(|o| o.build_steps.clone())
}

/// Run each step the build asks for, in order, into one open change. A step that fails is left
/// out and the rest still run. Returns the lines to print, and each failed step with why.
pub fn run_build_steps(
    steps: &[(&'static str, BuildStep)],
    cx: &BuildCx,
    ops: &mut lorewright_core::ops::Ops,
) -> (Vec<String>, Vec<(&'static str, String)>) {
    let (mut lines, mut failed) = (Vec::new(), Vec::new());
    for (_, step) in steps.iter().filter(|(_, s)| cx.runs(s)) {
        match step.call(
            &BuildCx {
                step: step.name,
                ..*cx
            },
            ops,
        ) {
            Ok(said) => lines.extend(said),
            Err(why) => failed.push((step.name, why)),
        }
    }
    (lines, failed)
}

/// What a build step is told about the run.
#[non_exhaustive]
pub struct BuildCx<'a> {
    /// The step running now, by name, so one `run` can serve several (a package's).
    pub step: &'a str,
    /// `--steps`: the steps asked for; empty for all of them.
    pub steps: &'a [&'a str],
    /// `--note`: only these notes, for steps that can narrow (the map step redraws only them).
    pub notes: &'a [String],
    /// `--dry-run`: stage edits but write no other files (pictures and the like).
    pub dry_run: bool,
}

impl<'a> BuildCx<'a> {
    pub fn new(step: &'a str, steps: &'a [&'a str], notes: &'a [String], dry_run: bool) -> Self {
        BuildCx {
            step,
            steps,
            notes,
            dry_run,
        }
    }
}

impl BuildCx<'_> {
    /// Was this step or part asked for (or every step)?
    pub fn wants(&self, name: &str) -> bool {
        self.steps.is_empty() || self.steps.contains(&name)
    }

    /// Does the run include this step: asked for by name or by one of its parts?
    pub fn runs(&self, step: &BuildStep) -> bool {
        self.wants(step.name) || step.parts.iter().any(|p| self.steps.contains(p))
    }
}

/// What a plugin's CLI command gets.
#[non_exhaustive]
pub struct CommandCx<'a> {
    pub root: &'a Path,
    pub vault: &'a lorewright_core::Vault,
    pub schema: Option<&'a lorewright_core::Schema>,
    /// `--json` was given: print JSON.
    pub json: bool,
    /// `--dry-run` was given: a command that changes notes shows the change and writes nothing.
    pub dry_run: bool,
    /// `--force` was given: a change that adds checker errors is written anyway.
    pub force: bool,
    /// `-q` was given: print only the answer, no summary lines.
    pub quiet: bool,
    /// The command's name as typed, so one `run` can serve several commands (a package's).
    pub command: &'a str,
    /// The exit code once `run` has returned text: 0 unless the command sets another (1: a change
    /// was refused, or there was nothing to answer with). An `Err` always exits 2.
    pub exit: std::cell::Cell<u8>,
    /// Lines for the error output, which the caller prints: see [`CommandCx::warn`].
    pub warnings: std::cell::RefCell<Vec<String>>,
    /// What writes its changes.
    pub writer: &'a dyn Writer,
}

impl<'a> CommandCx<'a> {
    /// A plain run of `command` on the vault at `root`, with none of the flags; the
    /// methods named as they are set them.
    pub fn new(
        root: &'a Path,
        vault: &'a lorewright_core::Vault,
        schema: Option<&'a lorewright_core::Schema>,
        command: &'a str,
    ) -> Self {
        CommandCx {
            root,
            vault,
            schema,
            json: false,
            dry_run: false,
            force: false,
            quiet: false,
            command,
            exit: Default::default(),
            warnings: Default::default(),
            writer: &Disk,
        }
    }

    /// `--json`.
    pub fn json(mut self, on: bool) -> Self {
        self.json = on;
        self
    }

    /// `--dry-run`.
    pub fn dry_run(mut self, on: bool) -> Self {
        self.dry_run = on;
        self
    }

    /// `--force`.
    pub fn force(mut self, on: bool) -> Self {
        self.force = on;
        self
    }

    /// `-q`.
    pub fn quiet(mut self, on: bool) -> Self {
        self.quiet = on;
        self
    }

    /// What writes its changes; the vault itself unless this is set.
    pub fn writer(mut self, writer: &'a dyn Writer) -> Self {
        self.writer = writer;
        self
    }

    /// Say something beside the answer, on the error output.
    pub fn warn(&self, line: impl Into<String>) {
        self.warnings.borrow_mut().push(line.into());
    }

    /// Read a command's words with its clap definition ([`Command::args`]).
    pub fn parse<T: clap::Parser>(&self, args: &[String]) -> Result<T, String> {
        let words = std::iter::once(self.command).chain(args.iter().map(String::as_str));
        T::try_parse_from(words).map_err(|e| {
            let text = e.to_string();
            text.strip_prefix("error: ")
                .unwrap_or(&text)
                .trim_end()
                .to_string()
        })
    }

    /// For asking other plugins' [contracts](contract), which hear of a dry run.
    pub fn seat(&self) -> contract::Seat<'_> {
        contract::Seat::new(self.vault, self.schema).dry_run(self.dry_run)
    }

    /// A note's index in the vault, the way every built-in command finds one: see [`find_note`].
    pub fn find(&self, name: &str) -> Result<usize, String> {
        find_note(self.vault, name)
    }

    /// Like [`CommandCx::change`], but answers the way `lorewright set` does: what `f` logged on
    /// [`Ops`], then a line with the status and the number of files (with `--json`, an object with
    /// `status`, `files`, `did`, `errors_before` and `errors_after`, and `why` if it adds errors).
    /// A refused change says why on stderr and exits 1.
    ///
    /// [`Ops`]: lorewright_core::ops::Ops
    pub fn report_change(
        &self,
        label: &str,
        f: impl FnOnce(&mut lorewright_core::ops::Ops) -> Result<(), String>,
    ) -> Result<String, String> {
        let mut ops = lorewright_core::ops::Ops::new(self.vault, self.schema, label);
        f(&mut ops)?;
        let log = std::mem::take(&mut ops.log);
        let done = self.apply(ops)?;
        let status = done.outcome.word();
        if done.outcome == Outcome::Refused {
            self.exit.set(1);
        }
        if !done.why.is_empty() {
            self.warn(done.why.clone());
        }
        let (files, before, after) = (done.files, done.errors_before, done.errors_after);
        if self.json {
            let mut o = serde_json::json!({"status": status, "files": files, "did": log,
                "errors_before": before, "errors_after": after});
            if done.outcome == Outcome::Shown {
                o["diff"] = done.diff.into();
            }
            if !done.why.is_empty() {
                o["why"] = done.why.into();
            }
            return Ok(o.to_string());
        }
        let mut out = done.diff;
        if !self.quiet {
            for l in &log {
                out.push_str(l);
                out.push('\n');
            }
        }
        out.push_str(&format!("{status}: {} file(s)", files.len()));
        if after != before {
            out.push_str(&format!(", errors {before} -> {after}"));
        }
        Ok(out)
    }

    /// Make a change to the notes the way the CLI's own commands do: `f` plans it on [`Ops`], then
    /// it is shown (`--dry-run`) or checked and written through the journal, so `lorewright undo`
    /// takes it back. Refused, writing nothing, if the checker would find more errors (unless
    /// `--force`). Returns `f`'s line, with the diff on a dry run.
    ///
    /// [`Ops`]: lorewright_core::ops::Ops
    pub fn change(
        &self,
        label: &str,
        f: impl FnOnce(&mut lorewright_core::ops::Ops) -> Result<String, String>,
    ) -> Result<String, String> {
        let mut ops = lorewright_core::ops::Ops::new(self.vault, self.schema, label);
        let line = f(&mut ops)?;
        let done = self.apply(ops)?;
        match done.outcome {
            Outcome::Unchanged | Outcome::Written => Ok(line),
            Outcome::Shown => Ok(format!("{line} (dry run, nothing written)\n{}", done.diff)),
            Outcome::Refused => Err(done.why),
        }
    }

    /// What writing `ops` would come to, with every plugin's rules run over it, and nothing written.
    /// (`Ops::plan` in a sandbox knows only the plugin's own rules.)
    pub fn try_out(&self, ops: lorewright_core::ops::Ops) -> Result<Applied, String> {
        let terms = Terms::new(true, self.force);
        self.writer
            .apply(self.vault, self.schema, ops.into_change(), terms)
    }

    /// Check what was planned on [`Ops`] and write it, as the flags say.
    ///
    /// [`Ops`]: lorewright_core::ops::Ops
    pub fn apply(&self, ops: lorewright_core::ops::Ops) -> Result<Applied, String> {
        let terms = Terms::new(self.dry_run, self.force);
        self.writer
            .apply(self.vault, self.schema, ops.into_change(), terms)
    }
}

/// The note called `name` (a name, a path, a `[[link]]` or an alias), as an index into the vault's
/// notes. The error suggests the nearest name.
pub fn find_note(vault: &lorewright_core::Vault, name: &str) -> Result<usize, String> {
    use lorewright_core::vault::Target;
    let t = lorewright_core::note::links(name)
        .first()
        .cloned()
        .unwrap_or_else(|| name.trim().to_string());
    if let Some(i) = vault.index_of(&t) {
        return Ok(i);
    }
    // As other tools print it: `docs/Places/Millford.md`, `./docs/...`, or from the disk's root.
    if t.ends_with(".md") {
        let t = t.replace('\\', "/");
        let docs = vault.docs.to_string_lossy().replace('\\', "/");
        let path = t.strip_prefix(docs.as_str()).unwrap_or(&t);
        let path = path.trim_start_matches("./").trim_start_matches('/');
        let path = path.strip_prefix("docs/").unwrap_or(path);
        if let Some(i) = vault.index_of(path) {
            return Ok(i);
        }
    }
    if let Some(Target::Note(i)) = vault.resolve(&t) {
        return Ok(i);
    }
    let lower = t.to_lowercase();
    vault
        .notes
        .iter()
        .position(|n| {
            n.field("aliases").is_some_and(|a| {
                lorewright_core::fm::list_items(a)
                    .iter()
                    .any(|x| x.to_lowercase() == lower)
            })
        })
        .ok_or_else(|| match vault.suggest(&t) {
            Some(s) => format!("no note called '{t}' (did you mean '{s}'?)"),
            None => format!("no note called '{t}'"),
        })
}

/// What a command does with the words after its name: it answers with the text to print.
pub type CommandRun = &'static (dyn Fn(&CommandCx, &[String]) -> Result<String, String> + Sync);

/// A CLI command a plugin adds. `run` gets the words after the command's name and returns what to
/// print; an error is printed as one and exits non-zero.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct Command {
    pub name: &'static str,
    /// One line for `lorewright plugins`: its arguments, then a colon and what it does
    /// (`"<note> [--up n]: parents, children and partners"`).
    pub about: &'static str,
    /// The rest of `lorewright <name> --help`: each argument and option, what it prints, and
    /// examples. Empty is allowed; agents read it through `lorewright commands --json`.
    pub help: &'static str,
    /// What it changes, for `lorewright commands` and the agent skill.
    pub effect: Effect,
    /// The heading it is listed under (`"Timeline"`); empty for one named after the plugin.
    pub group: &'static str,
    /// Its arguments as a clap definition, for a command that would rather declare them than read
    /// its words itself. The CLI then checks the words and writes `--help` from it, as for a
    /// built-in command, and `run` reads them with [`CommandCx::parse`]; `help` is not used.
    pub args: Option<Args>,
    pub run: CommandRun,
}

impl Command {
    /// A command that only reads, listed under its plugin's name.
    pub const fn new(name: &'static str, about: &'static str, run: CommandRun) -> Command {
        Command {
            name,
            about,
            help: "",
            effect: Effect::Reads,
            group: "",
            args: None,
            run,
        }
    }

    /// The rest of its `--help`.
    pub const fn help(mut self, text: &'static str) -> Self {
        self.help = text;
        self
    }

    /// What it changes.
    pub const fn effect(mut self, effect: Effect) -> Self {
        self.effect = effect;
        self
    }

    /// The heading it is listed under.
    pub const fn group(mut self, heading: &'static str) -> Self {
        self.group = heading;
        self
    }

    /// Its arguments, declared with clap.
    pub const fn args(mut self, args: Args) -> Self {
        self.args = Some(args);
        self
    }
}

/// A switched-on plugin's command by name.
pub fn command(name: &str) -> Option<Command> {
    offered(|o| o.commands.iter().map(|(_, c)| *c).find(|c| c.name == name))
}

/// A command's arguments, declared with clap (the `clap` this crate re-exports).
#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct Args {
    /// `<T as clap::CommandFactory>::command` of a `#[derive(clap::Parser)]` type, named as the
    /// command is.
    pub clap: &'static (dyn Fn() -> clap::Command + Sync),
    /// The sub-commands that change something else than [`Command::effect`] says (`("new",
    /// Effect::Writes)`).
    pub effects: &'static [(&'static str, Effect)],
}

impl Args {
    /// `clap`: `<T as clap::CommandFactory>::command`.
    pub const fn new(clap: &'static (dyn Fn() -> clap::Command + Sync)) -> Args {
        Args { clap, effects: &[] }
    }

    /// What sub-commands change, where that differs from the command.
    pub const fn effects(mut self, effects: &'static [(&'static str, Effect)]) -> Self {
        self.effects = effects;
        self
    }
}

/// What a command changes. The `With` ones change something only when given that flag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Nothing: it only reads.
    Reads,
    /// Notes in the vault, through the journal (`lorewright undo` takes it back).
    Writes,
    WritesWith(&'static str),
    /// Files outside the notes.
    Files,
    FilesWith(&'static str),
    /// The vault's git repository.
    Git,
    /// What is installed on this computer.
    Computer,
}

impl Effect {
    /// The effect [`Effect::name`] and [`Effect::flag`] describe.
    pub fn named(name: &str, flag: Option<&str>) -> Option<Effect> {
        Some(match (name, flag) {
            ("read", _) => Effect::Reads,
            ("write", None) => Effect::Writes,
            ("write", Some(f)) => Effect::WritesWith(manifest::leak(f)),
            ("files", None) => Effect::Files,
            ("files", Some(f)) => Effect::FilesWith(manifest::leak(f)),
            ("git", _) => Effect::Git,
            ("computer", _) => Effect::Computer,
            _ => return None,
        })
    }

    /// `read`, `write`, `files`, `git` or `computer`, as `lorewright commands --json` says it.
    pub fn name(self) -> &'static str {
        match self {
            Effect::Reads => "read",
            Effect::Writes | Effect::WritesWith(_) => "write",
            Effect::Files | Effect::FilesWith(_) => "files",
            Effect::Git => "git",
            Effect::Computer => "computer",
        }
    }

    /// The flag it needs before it changes anything.
    pub fn flag(self) -> Option<&'static str> {
        match self {
            Effect::WritesWith(f) | Effect::FilesWith(f) => Some(f),
            _ => None,
        }
    }
}

impl Command {
    /// Run it. A crash in it is an error like any other: call this, not `run`.
    pub fn call(&self, cx: &CommandCx, args: &[String]) -> Result<String, String> {
        crash::caught(&format!("the command '{}'", self.name), || (self.run)(cx, args))
    }

    /// The arguments part of `about` (before the first `": "`), without a leading copy of the
    /// command's own name, and the summary after it. An `about` with no arguments part is all
    /// summary.
    pub fn usage_and_summary(&self) -> (String, String) {
        split_about(self.name, self.about)
    }
}

/// Split an `about` line into its arguments and its summary (see [`Command::usage_and_summary`]).
pub fn split_about(name: &str, about: &str) -> (String, String) {
    let about = about.trim();
    let about = about
        .strip_prefix(name)
        .filter(|rest| rest.is_empty() || rest.starts_with([' ', ':']))
        .map(str::trim_start)
        .unwrap_or(about);
    let looks_like_args = |s: &str| s.is_empty() || s.starts_with(['<', '[', '-', '"']);
    match about.split_once(": ") {
        Some((args, what)) if looks_like_args(args.trim()) => {
            (args.trim().to_string(), what.trim().to_string())
        }
        _ => match about.strip_prefix(':') {
            Some(rest) => (String::new(), rest.trim().to_string()),
            None => (String::new(), about.to_string()),
        },
    }
}

pub use clap;
pub use lorewright_core::check::Rule as CheckRule;

/// Where a vault keeps its plugin switches.
pub fn settings_path(root: &Path) -> PathBuf {
    root.join(".lorewright").join("plugins.toml")
}

/// A vault's plugin switches. Plugins it doesn't mention keep their default.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub plugins: BTreeMap<String, bool>,
    /// Which plugin provides a contract, where more than one could: `"lorewright.kin" = "lineage"`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub contracts: BTreeMap<String, String>,
    /// Which plugin's panel is shown for a role, where more than one could be: `map = "map-ink"`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub panels: BTreeMap<String, String>,
    /// Installed plugins that have kept secrets in this vault. While one of them is off or missing,
    /// nothing goes out to the public without a warning. Lorewright adds them as they are switched on;
    /// take one out to let its secrets go.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub keepers: std::collections::BTreeSet<String>,
}

impl Settings {
    /// The vault's switches; none if the file is missing. A file that won't read is an error, so
    /// a typo doesn't quietly turn everything back on.
    pub fn load(root: &Path) -> Result<Self, String> {
        let path = settings_path(root);
        match std::fs::read_to_string(&path) {
            Ok(text) => toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    pub fn save(&self, root: &Path) -> Result<(), String> {
        let path = settings_path(root);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let text = toml::to_string(self).map_err(|e| e.to_string())?;
        std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn is_on(&self, info: &Info) -> bool {
        self.plugins.get(info.id).copied().unwrap_or(info.on_by_default)
    }

    /// Switch a plugin; a switch back to its default is dropped from the file.
    pub fn set(&mut self, info: &Info, on: bool) {
        if on == info.on_by_default {
            self.plugins.remove(info.id);
        } else {
            self.plugins.insert(info.id.to_string(), on);
        }
    }
}

/// Two plugins with the same name for the same kind of thing (a command, an action...). One keeps
/// it and the other's is left out: a built-in plugin's name always beats a package's, even
/// while the built-in one is off; otherwise the plugin that runs first keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clash {
    /// `command`, `action`, `exporter`, `importer`, `renderer`, `build step` or `callout`.
    pub what: &'static str,
    pub name: String,
    /// The plugin that keeps the name, and the one whose thing is left out, by id.
    pub kept: &'static str,
    pub dropped: &'static str,
}

impl std::fmt::Display for Clash {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Clash {
            what,
            name,
            kept,
            dropped,
        } = self;
        write!(
            f,
            "{kept} and {dropped} both have the {what} '{name}': {kept} keeps it, {dropped}'s is left out"
        )
    }
}

/// The plugins compiled into this build, in the order they were listed.
pub struct Plugins {
    all: Vec<&'static dyn Plugin>,
    /// Whether what a plugin requires is seen to elsewhere.
    alone: bool,
    loops: Vec<String>,
}

/// `list` rearranged so each plugin comes after the ones it runs after and before the ones it
/// runs before; where nothing says, the given order stands. Plugins caught in a loop keep their
/// given order, after the rest, and each loop is described.
pub fn ordered(list: Vec<&'static dyn Plugin>) -> (Vec<&'static dyn Plugin>, Vec<String>) {
    let ids: Vec<&str> = list.iter().map(|p| p.info().id).collect();
    let at = |id: &str| ids.iter().position(|x| *x == id);
    let n = list.len();
    // first[i]: the plugins that must come before i.
    let mut first: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (i, p) in list.iter().enumerate() {
        let o = p.order();
        for a in o.after.iter().chain(p.requires()) {
            if let Some(j) = at(a).filter(|&j| j != i) {
                first[i].push(j);
            }
        }
        for b in o.before {
            if let Some(j) = at(b).filter(|&j| j != i) {
                first[j].push(i);
            }
        }
    }
    let mut placed = vec![false; n];
    let mut out = Vec::with_capacity(n);
    // Each time, the earliest plugin whose predecessors are all placed.
    while let Some(i) = (0..n).find(|&i| !placed[i] && first[i].iter().all(|&j| placed[j])) {
        placed[i] = true;
        out.push(list[i]);
    }
    let mut loops = Vec::new();
    let stuck: Vec<usize> = (0..n).filter(|&i| !placed[i]).collect();
    if !stuck.is_empty() {
        loops.push(format!(
            "these plugins' after/before orders go round in a loop, so they run in registry order: {}",
            stuck.iter().map(|&i| ids[i]).collect::<Vec<_>>().join(", ")
        ));
        out.extend(stuck.iter().map(|&i| list[i]));
    }
    (out, loops)
}

impl Plugins {
    /// The plugins, put in run order ([`ordered`]). Of two with one id the first is kept and the
    /// other left out, which [`Plugins::order_problems`] reports: a package named like
    /// another plugin must never stop the app from starting.
    pub fn new(all: Vec<&'static dyn Plugin>) -> Self {
        let mut seen = std::collections::BTreeSet::new();
        let mut dropped = Vec::new();
        let all: Vec<_> = all
            .into_iter()
            .filter(|p| {
                let id = p.info().id;
                let first = seen.insert(id);
                if !first {
                    dropped.push(format!("two plugins are called '{id}': the second is left out"));
                }
                first
            })
            .collect();
        let (all, mut loops) = ordered(all);
        loops.extend(dropped);
        Plugins {
            all,
            alone: false,
            loops,
        }
    }

    /// One plugin by itself, taking what it requires as there: in its sandbox, where Lorewright
    /// outside has already seen to that.
    pub fn alone(plugin: &'static dyn Plugin) -> Self {
        Plugins {
            all: vec![plugin],
            alone: true,
            loops: Vec::new(),
        }
    }

    /// What went wrong putting the plugins in order (after/before loops); empty when nothing did.
    pub fn order_problems(&self) -> &[String] {
        &self.loops
    }

    pub fn all(&self) -> &[&'static dyn Plugin] {
        &self.all
    }

    pub fn get(&self, id: &str) -> Option<&'static dyn Plugin> {
        self.all.iter().copied().find(|p| p.info().id == id)
    }

    /// The ones the vault has on, and whose required plugins are on too.
    pub fn enabled<'a>(&'a self, settings: &'a Settings) -> impl Iterator<Item = &'static dyn Plugin> + 'a {
        self.all
            .iter()
            .copied()
            .filter(|p| self.runs(settings, p.info().id))
    }

    /// Whether a plugin runs: switched on, with everything it requires running.
    pub fn runs(&self, settings: &Settings, id: &str) -> bool {
        self.needs_missing(settings, id).is_empty() && self.get(id).is_some_and(|p| settings.is_on(&p.info()))
    }

    /// What a plugin requires that isn't running (off, missing, or itself held back), by id.
    pub fn needs_missing(&self, settings: &Settings, id: &str) -> Vec<&'static str> {
        let mut seen = Vec::new();
        self.missing_from(settings, id, &mut seen)
    }

    fn missing_from(&self, settings: &Settings, id: &str, seen: &mut Vec<String>) -> Vec<&'static str> {
        if self.alone || seen.iter().any(|s| s == id) {
            return Vec::new();
        }
        seen.push(id.to_string());
        let Some(p) = self.get(id) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for need in p.requires() {
            let ok = self.get(need).is_some_and(|q| settings.is_on(&q.info()))
                && self.missing_from(settings, need, seen).is_empty();
            if !ok {
                out.push(*need);
            }
        }
        out
    }

    /// The plugins that require `id`, directly or through another.
    pub fn needed_by(&self, id: &str) -> Vec<&'static str> {
        let mut out: Vec<&'static str> = Vec::new();
        let mut todo = vec![id.to_string()];
        while let Some(x) = todo.pop() {
            for p in &self.all {
                let pid = p.info().id;
                if p.requires().contains(&x.as_str()) && !out.contains(&pid) {
                    out.push(pid);
                    todo.push(pid.to_string());
                }
            }
        }
        out
    }

    /// Switch a plugin on with everything it requires, or off. Returns the other plugins
    /// switched on with it.
    pub fn switch_on(&self, settings: &mut Settings, id: &str) -> Vec<&'static str> {
        let mut also = Vec::new();
        let mut todo = vec![id];
        while let Some(x) = todo.pop() {
            let Some(p) = self.get(x) else { continue };
            if p.is_package() && p.hides().is_some() {
                settings.keepers.insert(x.to_string());
            }
            if !settings.is_on(&p.info()) {
                settings.set(&p.info(), true);
                if x != id {
                    also.push(p.info().id);
                }
            }
            todo.extend(p.requires().iter().copied());
        }
        also
    }

    /// The names built-in plugins use for one kind of thing, switched on or not, each with its
    /// plugin: a package can't have them.
    fn built_in_names<T>(
        &self,
        list: impl Fn(&'static dyn Plugin) -> Vec<T>,
        names: impl Fn(&T) -> Vec<&'static str>,
    ) -> Vec<(&'static str, &'static str)> {
        let mut out = Vec::new();
        for p in self.all.iter().filter(|p| !p.is_package()) {
            for item in list(*p) {
                out.extend(names(&item).into_iter().map(|n| (n, p.info().id)));
            }
        }
        out
    }

    /// One kind of thing from the plugins in `on`, each with its plugin's id, keeping one per name
    /// and noting the rest in `clashes` (see [`Clash`]). Names are compared in any case.
    fn one_per_name<T>(
        &self,
        on: &[&'static dyn Plugin],
        what: &'static str,
        list: impl Fn(&'static dyn Plugin) -> Vec<T>,
        names: impl Fn(&T) -> Vec<&'static str>,
        clashes: &mut Vec<Clash>,
    ) -> Vec<(&'static str, T)> {
        // Packages from elsewhere are rare, so the built-in names are only gathered when one is on.
        let reserved = if on.iter().any(|p| p.is_package()) {
            self.built_in_names(&list, &names)
        } else {
            Vec::new()
        };
        let mut taken: Vec<(&'static str, &'static str)> = Vec::new();
        let mut out = Vec::new();
        for p in on {
            let id = p.info().id;
            for item in list(*p) {
                let mine = names(&item);
                let holder = |held: &[(&'static str, &'static str)]| {
                    held.iter()
                        .find(|(n, _)| mine.iter().any(|m| m.eq_ignore_ascii_case(n)))
                        .copied()
                };
                let before = p
                    .is_package()
                    .then(|| holder(&reserved))
                    .flatten()
                    .or_else(|| holder(&taken));
                if let Some((name, kept)) = before {
                    clashes.push(Clash {
                        what,
                        name: name.to_string(),
                        kept,
                        dropped: id,
                    });
                    continue;
                }
                taken.extend(mine.into_iter().map(|n| (n, id)));
                out.push((id, item));
            }
        }
        out
    }

    /// Every plugin's commands, switched on or not, without the ones whose name a built-in plugin
    /// has already: what `--help` and the command list are made from.
    pub fn all_commands(&self) -> Vec<(&'static dyn Plugin, Command)> {
        let reserved = self.built_in_names(|p| p.commands(), |c| vec![c.name]);
        self.all
            .iter()
            .flat_map(|p| p.commands().into_iter().map(move |c| (*p, c)))
            .filter(|(p, c)| !p.is_package() || !reserved.iter().any(|(n, _)| n.eq_ignore_ascii_case(c.name)))
            .collect()
    }

    /// Everything the switched-on plugins add, as one value, without installing any of it:
    /// what [`Plugins::install`] swaps in, and what a test can look at. Their settings hold the
    /// values the vault at `root` has, or the defaults with no vault.
    pub fn installed(&self, settings: &Settings, root: Option<&Path>) -> Installed {
        let on: Vec<&'static dyn Plugin> = self.enabled(settings).collect();
        let mut clashes = Vec::new();
        let c = &mut clashes;
        let commands = self.one_per_name(&on, "command", |p| p.commands(), |x| vec![x.name], c);
        let actions = self.one_per_name(&on, "action", |p| p.actions(), |x| vec![x.id], c);
        let exporters = self.one_per_name(&on, "exporter", |p| p.exporters(), |x| vec![x.name], c);
        let importers = self.one_per_name(&on, "importer", |p| p.importers(), |x| vec![x.name], c);
        let renderers = self.one_per_name(&on, "renderer", |p| p.renderers(), |x| vec![x.lang], c);
        let callouts = self.one_per_name(&on, "callout", |p| p.callouts(), |x| vec![x.name], c);
        // `--steps` takes a step's parts too, so they count as its names.
        let build_steps = self.one_per_name(
            &on,
            "build step",
            |p| p.build_steps(),
            |x| std::iter::once(x.name).chain(x.parts.iter().copied()).collect(),
            c,
        );
        let points: Vec<(&'static str, Point)> = on
            .iter()
            .flat_map(|p| {
                let plugin = p.info().id;
                p.points().into_iter().map(move |pt| (plugin, pt))
            })
            .collect();
        // A hook at another plugin's point is typed by that point, so the points are known first.
        let known = Snapshot {
            points: points.clone(),
            ..(*snapshot::current()).clone()
        };
        let hooks = snapshot::with(Arc::new(known), || {
            on.iter()
                .flat_map(|p| {
                    let plugin = p.info().id;
                    p.hooks()
                        .into_iter()
                        .map(move |hook| lorewright_core::hook::Installed { plugin, hook })
                })
                .collect()
        });
        fn things<T>(list: Vec<(&'static str, T)>) -> Vec<T> {
            list.into_iter().map(|(_, x)| x).collect()
        }
        let mut trouble = Vec::new();
        let mut values = |id| match root.map(|r| config::load(r, id)) {
            Some(Ok(v)) => v,
            Some(Err(e)) => {
                trouble.push(e);
                config::Values::new()
            }
            None => config::Values::new(),
        };
        let offers = Offers {
            running: on.iter().map(|p| p.info().id).collect(),
            exporters: things(exporters),
            importers: things(importers),
            callouts: things(callouts),
            contracts: {
                let mut all = owned(&on, |p| p.contracts());
                // The vault's choice of each goes first; the rest stay in plugin order.
                all.sort_by_key(|(id, c)| settings.contracts.get(c.name).is_none_or(|chosen| chosen != id));
                all
            },
            commands,
            build_steps,
            settings: on
                .iter()
                .map(|p| {
                    let id = p.info().id;
                    let schema = p.settings();
                    let values = values(id);
                    (id, config::PluginSettings { schema, values })
                })
                .collect(),
        };
        let core = Snapshot {
            rules: on.iter().flat_map(|p| p.check_rules()).collect(),
            types: on.iter().flat_map(|p| p.types()).collect(),
            // A world pack types even a vault with no `.types` of its own; other plugins' traits
            // (the knowledge plugin's claim) only join a vault that is typed already.
            world_pack: on
                .iter()
                .any(|p| p.info().kind == Kind::World && !p.types().is_empty()),
            hiders: on
                .iter()
                .filter_map(|p| {
                    let h = PluginHider(p.info().id, p.hides()?);
                    Some(Arc::new(h) as Arc<dyn lorewright_core::visibility::Hider>)
                })
                .collect(),
            actions: things(actions),
            points,
            hooks,
            renderers,
            cards: offers
                .callouts
                .iter()
                .filter_map(|c| Some((c.name, c.card?)))
                .collect(),
            live_blocks: live_blocks(&on),
            completers: owned(&on, |p| p.completions()),
            setting: Some(config::value),
            host: None,
        };
        Installed {
            core,
            offers,
            trouble,
            clashes,
        }
    }

    /// Swap in everything the switched-on plugins add, settings for the vault at `root`
    /// included: one [`Snapshot`] replaces the last, so nobody sees half of each. Call it before
    /// loading the schema. Returns the settings files that wouldn't read (those plugins are on
    /// their defaults).
    pub fn install(&self, settings: &Settings, root: Option<&Path>) -> Vec<String> {
        let mut new = self.installed(settings, root);
        let trouble = std::mem::take(&mut new.trouble);
        snapshot::install(new.into_snapshot());
        trouble
    }

    /// Ids in `plugins.toml` that no compiled plugin has: worth a warning, likely a typo.
    pub fn unknown<'a>(&self, settings: &'a Settings) -> Vec<&'a str> {
        settings
            .plugins
            .keys()
            .map(String::as_str)
            .filter(|id| self.get(id).is_none())
            .collect()
    }
}

/// The code blocks that panels stand in for, each drawn as Markdown by its own plugin's
/// [`note_view`].
fn live_blocks(on: &[&'static dyn Plugin]) -> Vec<(&'static str, LiveBlock)> {
    let mut out = Vec::new();
    for p in on {
        let langs = p.panels().into_iter().map(|s| s.block).filter(|b| !b.is_empty());
        for lang in langs.collect::<Vec<_>>() {
            let drawer = p.contracts().into_iter().find(|c| c.name == note_view::NAME);
            let draw = move |vault: &Vault, reader: Trust, note: Option<usize>, text: &str| {
                let drawer = drawer.as_ref().ok_or("its plugin only draws it in the app")?;
                let ask = note_view::Block {
                    lang: lang.into(),
                    text: text.into(),
                    note: note.map(|i| vault.notes[i].rel.clone()),
                };
                let ask = serde_json::to_string(&ask).map_err(|e| e.to_string())?;
                let schema = lorewright_core::Schema::load(&vault.root.join(".types")).ok();
                let seat = contract::Seat::new(vault, schema.as_ref()).reader(reader);
                let said = drawer.run(&seat, "draw", &ask).map_err(|e| e.to_string())?;
                serde_json::from_str(&said).map_err(|e| e.to_string())
            };
            out.push((p.info().id, LiveBlock::new(lang, Arc::new(draw))));
        }
    }
    out
}

/// What each plugin gives, with the id of the plugin it came from.
fn owned<T>(on: &[&'static dyn Plugin], list: impl Fn(&dyn Plugin) -> Vec<T>) -> Vec<(&'static str, T)> {
    on.iter()
        .flat_map(|p| {
            let id = p.info().id;
            list(*p).into_iter().map(move |x| (id, x))
        })
        .collect()
}

/// Everything the switched-on plugins add, built in one go by [`Plugins::installed`].
pub struct Installed {
    /// What the core uses. Its `host` is empty until [`Installed::into_snapshot`] fills it.
    pub core: Snapshot,
    /// What the CLI, the app and other plugins use.
    pub offers: Offers,
    /// Settings files that wouldn't read.
    pub trouble: Vec<String>,
    /// Names two plugins both wanted, and which got each.
    pub clashes: Vec<Clash>,
}

impl Installed {
    /// Both halves as the one value that is swapped in.
    pub fn into_snapshot(self) -> Snapshot {
        Snapshot {
            host: Some(Arc::new(self.offers)),
            ..self.core
        }
    }

    /// Run `f` with this installed on this thread only: how a test gets plugins of its own.
    pub fn with<T>(self, f: impl FnOnce() -> T) -> T {
        snapshot::with(self.into_snapshot().settled(), f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct A;
    impl Plugin for A {
        fn info(&self) -> Info {
            Info::new("a", "A", "", Kind::View)
        }
    }
    struct B;
    impl Plugin for B {
        fn info(&self) -> Info {
            Info::new("b", "B", "", Kind::Tool).off()
        }
    }

    #[test]
    fn switches_and_defaults() {
        let plugins = Plugins::new(vec![&A, &B]);
        let mut s = Settings::default();
        let on = |s: &Settings| plugins.enabled(s).map(|p| p.info().id).collect::<Vec<_>>();
        assert_eq!(on(&s), ["a"]);
        s.set(&B.info(), true);
        s.set(&A.info(), false);
        assert_eq!(on(&s), ["b"]);
        s.set(&A.info(), true);
        assert!(
            !s.plugins.contains_key("a"),
            "a switch back to the default is dropped"
        );
    }

    #[test]
    fn reads_and_writes_the_vault_file() {
        let root = std::env::temp_dir().join(format!("lw-plugins-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(Settings::load(&root).unwrap(), Settings::default());
        let mut s = Settings::default();
        s.set(&A.info(), false);
        s.plugins.insert("typo".into(), true);
        s.save(&root).unwrap();
        let back = Settings::load(&root).unwrap();
        assert_eq!(back, s);
        assert_eq!(Plugins::new(vec![&A, &B]).unknown(&back), ["typo"]);
        std::fs::write(settings_path(&root), "plugins = 3").unwrap();
        assert!(Settings::load(&root).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn one_id_per_plugin() {
        let p = Plugins::new(vec![&A, &B, &A]);
        assert_eq!(p.all().len(), 2);
        assert_eq!(
            p.order_problems(),
            ["two plugins are called 'a': the second is left out"]
        );
    }
}

#[cfg(test)]
mod order_tests {
    use super::*;

    struct P(&'static str, Order);
    struct Needs(&'static str, &'static [&'static str]);
    impl Plugin for Needs {
        fn info(&self) -> Info {
            Info::new(self.0, self.0, "", Kind::Tool)
        }
        fn requires(&self) -> &'static [&'static str] {
            self.1
        }
    }

    #[test]
    fn requirements_order_and_switch_together() {
        static TOP: Needs = Needs("top", &["mid"]);
        static MID: Needs = Needs("mid", &["base"]);
        static BASE: Needs = Needs("base", &[]);
        static LOST: Needs = Needs("lost", &["nowhere"]);
        let p = Plugins::new(vec![&TOP, &MID, &BASE, &LOST]);
        assert_eq!(ids(&p), ["base", "mid", "top", "lost"]);
        let mut s = Settings::default();
        let on = |s: &Settings| p.enabled(s).map(|x| x.info().id).collect::<Vec<_>>();
        assert_eq!(on(&s), ["base", "mid", "top"]);
        assert_eq!(p.needs_missing(&s, "lost"), ["nowhere"]);
        s.set(&BASE.info(), false);
        assert_eq!(on(&s), Vec::<&str>::new());
        assert_eq!(p.needs_missing(&s, "top"), ["mid"]);
        assert_eq!(p.needed_by("base"), ["mid", "top"]);
        assert_eq!(p.switch_on(&mut s, "top"), ["base"]);
        assert_eq!(on(&s), ["base", "mid", "top"]);
        p.installed(&s, None).with(|| {
            assert!(is_running("base") && !is_running("nobody"));
        });
        // It is off, and so is everything that requires it.
        s.set(&BASE.info(), false);
        p.installed(&s, None).with(|| {
            assert!(!is_running("base") && !is_running("top"));
        });
    }
    impl Plugin for P {
        fn info(&self) -> Info {
            Info::new(self.0, self.0, "", Kind::Tool)
        }
        fn order(&self) -> Order {
            self.1
        }
    }

    fn ids(p: &Plugins) -> Vec<&str> {
        p.all().iter().map(|p| p.info().id).collect()
    }

    #[test]
    fn after_and_before_rearrange_the_registry_order() {
        static A: P = P("a", Order::ANY.after(&["c"]));
        static B: P = P("b", Order::ANY);
        static C: P = P("c", Order::ANY.after(&["missing"]));
        static D: P = P("d", Order::ANY.before(&["b"]));
        let p = Plugins::new(vec![&A, &B, &C, &D]);
        assert_eq!(ids(&p), ["c", "a", "d", "b"]);
        assert!(p.order_problems().is_empty());
    }

    #[test]
    fn a_loop_is_reported_and_keeps_registry_order() {
        static X: P = P("x", Order::ANY.after(&["y"]));
        static Y: P = P("y", Order::ANY.after(&["x"]));
        static Z: P = P("z", Order::ANY);
        let p = Plugins::new(vec![&X, &Y, &Z]);
        assert_eq!(ids(&p), ["z", "x", "y"]);
        assert_eq!(p.order_problems().len(), 1);
        assert!(p.order_problems()[0].contains("x, y"));
    }
}

#[cfg(test)]
mod crash_tests {
    use super::*;
    use lorewright_core::{Vault, ops::Ops};

    struct Crashy;
    impl Plugin for Crashy {
        fn info(&self) -> Info {
            Info::new("crashy", "Crashy", "", Kind::Tool)
        }
        fn hides(&self) -> Option<Hides> {
            Some(&|_| panic!("on purpose"))
        }
    }

    #[test]
    fn each_boundary_turns_a_crash_into_an_error() {
        let vault = Vault::empty();
        let none = BTreeMap::new();

        let command = Command::new("boom", "", &|_, _| panic!("on purpose"));
        let cx = CommandCx::new(Path::new("."), &vault, None, "boom");
        let e = command.call(&cx, &[]).unwrap_err();
        assert_eq!(e, "the command 'boom' crashed (on purpose)");

        let step = BuildStep::new("half", "", &|_, ops| {
            ops.tx_mut().write("Half.md", "half a note");
            panic!("on purpose")
        });
        let cx = BuildCx {
            step: "half",
            steps: &[],
            notes: &[],
            dry_run: true,
        };
        let mut ops = Ops::new(&vault, None, "build");
        ops.tx_mut().write("Kept.md", "an earlier step's");
        let e = step.call(&cx, &mut ops).unwrap_err();
        assert_eq!(e, "the build step 'half' crashed (on purpose)");
        let files: Vec<String> = ops.plan().edits.into_iter().map(|e| e.rel).collect();
        assert_eq!(files, ["Kept.md"]);

        let exporter = Exporter::new("boom", "", &|_| panic!("on purpose"));
        let cx = ExportCx {
            vault: &vault,
            schema: None,
            notes: &[],
            reader: Trust::Public,
            bundle: "{}",
            exporter: "boom",
            options: &none,
        };
        assert!(
            exporter
                .call(&cx)
                .unwrap_err()
                .contains("exporter 'boom' crashed")
        );

        let importer = Importer::new("boom", "", &|_| panic!("on purpose"));
        let cx = ImportCx {
            vault: &vault,
            schema: None,
            source: Path::new("."),
            options: &none,
            importer: "boom",
        };
        assert!(
            importer
                .call(&cx)
                .unwrap_err()
                .contains("importer 'boom' crashed")
        );
    }

    fn write_then_fail(_: &BuildCx, ops: &mut Ops) -> Result<Vec<String>, String> {
        ops.tx_mut().write("Half.md", "half a note");
        Err("no map".into())
    }

    fn write_then_crash(_: &BuildCx, ops: &mut Ops) -> Result<Vec<String>, String> {
        ops.tx_mut().write("Half.md", "half a note");
        panic!("on purpose")
    }

    fn write_a_note(cx: &BuildCx, ops: &mut Ops) -> Result<Vec<String>, String> {
        ops.tx_mut().write(&format!("{}.md", cx.step), "a whole note");
        Ok(vec![format!("{}: done", cx.step)])
    }

    #[test]
    fn a_failing_build_step_leaves_the_rest_standing() {
        let step = |name, run| {
            let (parts, about) = (&[] as &[_], "");
            ("p", BuildStep::new(name, about, run).parts(parts))
        };
        let steps = [
            step("first", &write_a_note),
            step("fails", &write_then_fail),
            step("crashes", &write_then_crash),
            step("last", &write_a_note),
        ];
        let vault = Vault::empty();
        let build = |only: &[&str]| {
            let cx = BuildCx {
                step: "",
                steps: only,
                notes: &[],
                dry_run: true,
            };
            let mut ops = Ops::new(&vault, None, "build");
            let (lines, failed) = run_build_steps(&steps, &cx, &mut ops);
            let files: Vec<String> = ops.plan().edits.into_iter().map(|e| e.rel).collect();
            (lines, failed, files)
        };
        let (lines, failed, files) = build(&[]);
        assert_eq!(lines, ["first: done", "last: done"]);
        assert_eq!(files, ["first.md", "last.md"]);
        assert_eq!(
            failed,
            [
                ("fails", "no map".to_string()),
                (
                    "crashes",
                    "the build step 'crashes' crashed (on purpose)".to_string()
                ),
            ]
        );
        let (lines, failed, _) = build(&["last"]);
        assert_eq!(
            (lines.len(), failed.len()),
            (1, 0),
            "a step not asked for doesn't run"
        );
    }

    #[test]
    fn a_crashing_secret_keeper_hides_the_whole_note() {
        use lorewright_core::visibility::Hider as _;
        let hidden = PluginHider("crashy", Crashy.hides().unwrap()).hidden("one\ntwo");
        assert_eq!(hidden.len(), 1);
        assert_eq!((hidden[0].lines.clone(), hidden[0].from), (0..2, Trust::Shared));
    }
}

#[cfg(test)]
mod clash_tests {
    use super::*;

    /// A plugin with one of everything that has a name.
    struct Named {
        id: &'static str,
        name: &'static str,
        package: bool,
        order: Order,
    }

    impl Plugin for Named {
        fn info(&self) -> Info {
            Info::new(self.id, self.id, "", Kind::Tool)
        }
        fn is_package(&self) -> bool {
            self.package
        }
        fn order(&self) -> Order {
            self.order
        }
        fn commands(&self) -> Vec<Command> {
            vec![Command::new(self.name, "", &|_, _| Ok(String::new()))]
        }
        fn actions(&self) -> Vec<Action> {
            vec![Action::new(self.name, String::new(), "", &|_, _| {
                Ok(String::new())
            })]
        }
        fn exporters(&self) -> Vec<Exporter> {
            vec![Exporter::new(self.name, "", &|_| Ok(Vec::new()))]
        }
        fn importers(&self) -> Vec<Importer> {
            vec![Importer::new(self.name, "", &|_| Ok(Vec::new()))]
        }
        fn renderers(&self) -> Vec<lorewright_core::render::Renderer> {
            vec![lorewright_core::render::Renderer::new(self.name, "", &|_, _| {
                Ok(String::new())
            })]
        }
        fn callouts(&self) -> Vec<Callout> {
            vec![Callout::new(self.name, "", "").colour("").icon("")]
        }
        fn build_steps(&self) -> Vec<BuildStep> {
            vec![BuildStep::new(self.name, "", &|_, _| Ok(Vec::new())).parts(&["a-part"])]
        }
    }

    const FIRST: Order = Order::ANY.before(&["map"]);
    static MAP: Named = Named {
        id: "map",
        name: "maps",
        package: false,
        order: Order::ANY,
    };
    static ATLAS: Named = Named {
        id: "atlas",
        name: "Maps",
        package: false,
        order: FIRST,
    };
    static PIRATE: Named = Named {
        id: "pirate",
        name: "Maps",
        package: true,
        order: FIRST,
    };

    const KINDS: [&str; 7] = [
        "command",
        "action",
        "exporter",
        "importer",
        "renderer",
        "callout",
        "build step",
    ];

    /// Who has the command, and that one plugin has everything.
    fn holders(i: &Installed) -> Vec<&'static str> {
        let who: Vec<_> = i.offers.commands.iter().map(|(p, _)| *p).collect();
        assert_eq!(
            i.offers.build_steps.iter().map(|(p, _)| *p).collect::<Vec<_>>(),
            who
        );
        assert_eq!(i.core.renderers.iter().map(|(p, _)| *p).collect::<Vec<_>>(), who);
        for n in [
            i.core.actions.len(),
            i.offers.exporters.len(),
            i.offers.importers.len(),
            i.offers.callouts.len(),
        ] {
            assert_eq!(n, who.len());
        }
        who
    }

    fn clashes(i: &Installed, kept: &str, dropped: &str) {
        assert_eq!(i.clashes.iter().map(|c| c.what).collect::<Vec<_>>(), KINDS);
        assert!(i.clashes.iter().all(|c| c.kept == kept && c.dropped == dropped));
    }

    #[test]
    fn a_package_cannot_take_a_built_in_name() {
        let plugins = Plugins::new(vec![&MAP, &PIRATE]);
        assert_eq!(plugins.all()[0].info().id, "pirate", "it put itself first");
        let mut s = Settings::default();
        let i = plugins.installed(&s, None);
        assert_eq!(holders(&i), ["map"]);
        clashes(&i, "map", "pirate");
        assert_eq!(
            i.clashes[0].to_string(),
            "map and pirate both have the command 'maps': map keeps it, pirate's is left out"
        );
        assert!(plugins.installed(&s, None).with(|| command("Maps")).is_none());
        assert_eq!(plugins.all_commands().len(), 1);

        // Nor while the built-in one is off: its name would change hands when it comes back.
        s.set(&MAP.info(), false);
        let i = plugins.installed(&s, None);
        assert!(holders(&i).is_empty());
        clashes(&i, "map", "pirate");

        // A clash goes with the package's switch.
        s.set(&PIRATE.info(), false);
        assert!(plugins.installed(&s, None).clashes.is_empty());
    }

    #[test]
    fn between_equals_the_first_to_run_keeps_the_name() {
        let i = Plugins::new(vec![&MAP, &ATLAS]).installed(&Settings::default(), None);
        assert_eq!(holders(&i), ["atlas"]);
        clashes(&i, "atlas", "map");

        static OTHER: Named = Named {
            id: "other",
            name: "maps",
            package: true,
            order: Order::ANY,
        };
        let i = Plugins::new(vec![&PIRATE, &OTHER]).installed(&Settings::default(), None);
        assert_eq!(holders(&i), ["pirate"]);
        clashes(&i, "pirate", "other");
    }
}
