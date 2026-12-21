//! The `lorewright` command line. Every command reads or changes the vault through the same core
//! the app uses. Changes are planned in memory, checked, and written in one go (or not at all);
//! each one lands in the journal, so `lorewright undo` takes it back.
//!
//! Built for scripts and AI agents as much as people: narrow reads (`get --fields`, `--section`,
//! `outline`, `query --select`), bulk edits (`--where`), batches (`apply`), `--json` and `--dry-run`.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::PathBuf;
use std::process::ExitCode;

mod agents;
mod timeline;

use clap::{Parser, Subcommand};
use lorewright_core::fm::list_items;
use lorewright_core::note::{Note, links};
use lorewright_core::ops::Ops;
use lorewright_core::vault::Target;
use lorewright_core::{Finding, Gate, Journal, Schema, Vault, check};
use serde_json::{Value as Json, json};

#[derive(Parser)]
#[command(
    name = "lorewright",
    version,
    about = "Typed Markdown vault tools",
    long_about = "Typed Markdown vault tools: read, find, link, check and change the notes of a Lorewright vault.\n\nStart here (people and AI agents alike): `lorewright commands` lists every command with one line each, `lorewright <command> --help` explains one with examples, and `lorewright commands --json` gives all of it machine-readably. `lorewright agents --write` puts a skill for Claude, Codex and Gemini into the vault."
)]
struct Cli {
    /// The vault's repo root (holds docs/ and .types/).
    #[arg(long, global = true, default_value = ".")]
    root: PathBuf,
    /// Machine-readable output.
    #[arg(long, global = true)]
    json: bool,
    /// Show what a change would do (a diff) and write nothing.
    #[arg(long, global = true)]
    dry_run: bool,
    /// Write even if the checker would report more errors afterwards.
    #[arg(long, global = true)]
    force: bool,
    /// Only the essentials.
    #[arg(long, short, global = true)]
    quiet: bool,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum ExtCmd {
    /// The extensions installed on this computer, and where from.
    List,
    /// Build an extension folder's Rust code for wasm32-wasip2 into its extension.wasm.
    Build {
        /// The extension's folder (holds extension.toml).
        dir: PathBuf,
    },
    /// Build an extension folder and load it from there from now on, while you write it.
    InstallDev {
        /// The extension's folder.
        dir: PathBuf,
    },
    /// Install a built extension folder (extension.toml, extension.wasm, types/) for this user.
    Install {
        /// The built extension's folder.
        dir: PathBuf,
    },
    /// Remove an extension by id (a dev extension is only forgotten, never deleted).
    Uninstall {
        /// The extension's id.
        id: String,
    },
    /// The catalogue's extensions, and which are installed or have an update.
    Catalogue,
    /// Install (or update) an extension from the catalogue by id.
    Get {
        /// The extension's id in the catalogue.
        id: String,
    },
    /// Install every catalogue update for the extensions installed here.
    Update,
    /// Pack a built extension folder as <id>-<version>.tar.gz into a catalogue folder and add it to
    /// that folder's index.json (what the catalogue's CI runs).
    Pack {
        /// The built extension's folder.
        dir: PathBuf,
        /// The catalogue folder.
        #[arg(long)]
        out: PathBuf,
    },
}

#[derive(Subcommand)]
enum Cmd {
    /// Every command this vault has (built-in, plugins', extensions'), one line each; with --json,
    /// each one's usage, arguments, defaults, examples and what it changes. The place for an AI
    /// agent (or a script) to start.
    #[command(
        after_help = "Examples:\n  lorewright commands\n  lorewright commands --json\n  lorewright commands get --json"
    )]
    Commands {
        /// Only this command (`get`, `maps place`): its full help.
        name: Vec<String>,
    },
    /// The agent skill for this vault: a SKILL.md (the Agent Skills format Claude Code, Codex,
    /// Gemini CLI, Cursor and others read) and a reference.md listing every command in full.
    /// Prints the SKILL.md; --write puts the files into the vault: .claude/skills/lorewright/ for
    /// Claude, .agents/skills/lorewright/ for Codex and Gemini, and a short pointer block in
    /// AGENTS.md and GEMINI.md (a rerun replaces it and leaves the rest of the file alone).
    #[command(
        after_help = "Examples:\n  lorewright agents\n  lorewright agents --write\n  lorewright agents --write --for claude\n  lorewright agents --out skills/lorewright"
    )]
    Agents {
        /// Write the files into the vault (see --for).
        #[arg(long)]
        write: bool,
        /// Which agents to write for: claude, codex, gemini (default: all three).
        #[arg(long = "for", value_delimiter = ',')]
        for_: Vec<String>,
        /// Instead, write SKILL.md and reference.md into this folder.
        #[arg(long)]
        out: Option<PathBuf>,
        /// Leave out what this vault's plugins and extensions add: only the built-in commands and
        /// the plugins switched on by default (for a skill that ships with Lorewright).
        #[arg(long)]
        generic: bool,
    },
    /// Check notes against the trait schemas.
    #[command(
        after_help = "Examples:\n  lorewright check --summary\n  lorewright check --only Places --json\n  lorewright check --profile"
    )]
    Check {
        /// Counts only.
        #[arg(long)]
        summary: bool,
        /// Only findings whose path contains this text.
        #[arg(long, default_value = "")]
        only: String,
        /// Time loading the vault and each rule, slowest first, instead of listing findings.
        #[arg(long)]
        profile: bool,
    },
    /// Read a note: its fields, or just some of them, or one section of its body.
    #[command(
        after_help = "Examples:\n  lorewright get Millford --json\n  lorewright get Millford --fields province,size\n  lorewright get Millford --section History"
    )]
    Get {
        /// The note's name (or an alias). Case and apostrophes are forgiven.
        note: String,
        /// Comma-separated fields to show (default: all).
        #[arg(long, value_delimiter = ',')]
        fields: Vec<String>,
        /// Show only this section of the body (heading text).
        #[arg(long)]
        section: Option<String>,
        /// Include the whole body.
        #[arg(long)]
        body: bool,
    },
    /// A note's headings with line counts: a map of a long note before reading part of it.
    #[command(after_help = "Examples:\n  lorewright outline Millford")]
    Outline {
        /// The note's name.
        note: String,
    },
    /// Everything around a note in one go: fields, outline, links out, links in.
    #[command(after_help = "Examples:\n  lorewright context Millford --json")]
    Context {
        /// The note's name.
        note: String,
    },
    /// Find notes. `Character && house == [[House Vey]] && age > 16`.
    #[command(
        after_help = "Examples:\n  lorewright query 'settlement && province == [[Greyvale]]' --select size,population --json\n  lorewright query 'character && house == ''' --count\n  lorewright query --view Towns --limit 20"
    )]
    Query {
        /// The query. Leave it out with --view.
        #[arg(default_value = "")]
        expr: String,
        /// Run a saved view instead (by name).
        #[arg(long)]
        view: Option<String>,
        /// Comma-separated fields to print for each match.
        #[arg(long, value_delimiter = ',')]
        select: Vec<String>,
        /// Print only how many match.
        #[arg(long)]
        count: bool,
        /// At most this many matches (0: all).
        #[arg(long, default_value_t = 0)]
        limit: usize,
    },
    /// Set a field (lists take several values). Two-way links are kept in step.
    /// `set <note> <field> <values...>`, or `set <field> <values...> --where <query>`.
    #[command(
        after_help = "Examples:\n  lorewright set Millford province Greyvale\n  lorewright set Millford aliases \"Mill Ford\" \"The Ford\"\n  lorewright set status draft --where 'settlement && status == stub' --dry-run"
    )]
    Set {
        /// `<note> <field> <values...>`, or `<field> <values...>` with --where.
        #[arg(required = true)]
        args: Vec<String>,
        /// Every note this query matches (then leave out the note).
        #[arg(long = "where")]
        where_: Option<String>,
    },
    /// Add items to a list field. `add <note> <field> <items...>` or with --where.
    #[command(
        after_help = "Examples:\n  lorewright add Millford tags market river\n  lorewright add tags reviewed --where 'waterway'"
    )]
    Add {
        /// `<note> <field> <items...>`, or `<field> <items...>` with --where.
        #[arg(required = true)]
        args: Vec<String>,
        /// Every note this query matches (then leave out the note).
        #[arg(long = "where")]
        where_: Option<String>,
    },
    /// Remove items from a list field (or clear a scalar). Like `add`.
    #[command(
        after_help = "Examples:\n  lorewright remove Millford tags market\n  lorewright remove Millford province"
    )]
    Remove {
        /// `<note> <field> [<items...>]` (no items clears the field), or the same without the note
        /// with --where.
        #[arg(required = true)]
        args: Vec<String>,
        /// Every note this query matches (then leave out the note).
        #[arg(long = "where")]
        where_: Option<String>,
    },
    /// Rename a note and fix every link to it.
    #[command(after_help = "Examples:\n  lorewright rename Millford \"Mill Ford\" --alias --dry-run")]
    Rename {
        /// The note to rename.
        note: String,
        /// Its new name (also the file's name).
        new_name: String,
        /// Keep the old name as an alias.
        #[arg(long)]
        alias: bool,
    },
    /// Move a note to another folder (under docs/). Links are by name, so none change.
    #[command(
        after_help = "Examples:\n  lorewright move Millford Places/Greyvale\n  lorewright move Places/Towns --where 'settlement && size == town'"
    )]
    Move {
        /// `<note> <folder>`, or just `<folder>` with --where.
        #[arg(required = true)]
        args: Vec<String>,
        /// Every note this query matches (then leave out the note).
        #[arg(long = "where")]
        where_: Option<String>,
    },
    /// Rename or move a folder (under docs/) with every note in it. `move-folder Places World/Places`
    #[command(after_help = "Examples:\n  lorewright move-folder Places World/Places --dry-run")]
    MoveFolder {
        /// The folder under docs/.
        from: String,
        /// Its new path under docs/.
        to: String,
    },
    /// Make a note from its traits' templates. `new settlement "Ashford" --in Places --set province=Greyvale`
    #[command(
        after_help = "Examples:\n  lorewright new settlement Ashford --set province=Greyvale size=village\n  lorewright new character \"Aldric Vey\" --from \"House Vey\"\n  lorewright new region,feature \"Grey Wood\" --in Places"
    )]
    New {
        /// Comma-separated traits; the first decides the template's body.
        traits: String,
        /// The new note's name.
        name: String,
        /// Folder under docs/. Without it (or --from), where notes of its first trait mostly live.
        #[arg(long = "in", default_value = "")]
        folder: String,
        /// field=value, one or more (`--set race=Leonin house="House Medani"`); lists split on ';'.
        #[arg(long = "set", num_args = 1..)]
        sets: Vec<String>,
        /// Make it in the context of this note: a character from a house gets the house and
        /// affiliation, a settlement from a region gets the province and continent, and the
        /// folder is where that kind of note already lives nearest it.
        #[arg(long)]
        from: Option<String>,
    },
    /// Write a note's text: one section (`--section Description`, sub-sections included), or the
    /// whole body with --whole. The text is the last argument, or stdin when it is `-` or left out.
    /// --append adds to the end instead of replacing. A section the note lacks is added at the end.
    #[command(
        after_help = "Examples:\n  lorewright write Millford --section History \"Built where the old ford was.\"\n  lorewright write Millford --section History --append \"It burned in the third winter.\"\n  cat body.md | lorewright write Millford --whole -"
    )]
    Write {
        /// The note to write in.
        note: String,
        /// The heading whose section to write (its words, with or without the #s).
        #[arg(long)]
        section: Option<String>,
        /// Add to the end of the section (or body) instead of replacing it.
        #[arg(long)]
        append: bool,
        /// Replace the whole body (needed without --section, unless --append).
        #[arg(long)]
        whole: bool,
        /// The text (Markdown). `-` or left out: read it from stdin.
        text: Option<String>,
    },
    /// Add or drop traits.
    #[command(
        after_help = "Examples:\n  lorewright retype Millford --add landmark\n  lorewright retype --drop feature --where 'region && feature'"
    )]
    Retype {
        /// The note (leave it out with --where).
        #[arg(required_unless_present = "where_")]
        note: Option<String>,
        /// Comma-separated traits to add (their empty fields come with them).
        #[arg(long, value_delimiter = ',')]
        add: Vec<String>,
        /// Comma-separated traits to drop.
        #[arg(long, value_delimiter = ',')]
        drop: Vec<String>,
        /// Every note this query matches.
        #[arg(long = "where")]
        where_: Option<String>,
    },
    /// Run many commands as one change: a JSON-lines file (or - for stdin), one object a line,
    /// e.g. {"op":"set","note":"Millford","field":"province","values":["Greyvale"]}.
    ///
    /// Ops and their keys ("note" or "where" picks the notes, where it makes sense):
    /// set {field, values}; add / remove {field, items}; rename {note, to, alias?};
    /// move {folder}; new {traits, name, in?, set: {field: value}}; retype {add?, drop?};
    /// write {section?, text, append?, whole?}.
    #[command(
        after_help = "Examples:\n  lorewright apply plan.jsonl --dry-run\n  lorewright apply - < plan.jsonl"
    )]
    Apply {
        /// The JSON-lines file, or `-` for stdin.
        file: String,
    },
    /// Link targets with no note yet, most-linked first: the to-do list.
    #[command(after_help = "Examples:\n  lorewright missing --limit 10 --json")]
    Missing {
        /// How many to list.
        #[arg(long, default_value_t = 30)]
        limit: usize,
    },
    /// Notes nothing links to.
    #[command(after_help = "Examples:\n  lorewright orphans --only Places")]
    Orphans {
        /// Only notes whose path contains this text.
        #[arg(long, default_value = "")]
        only: String,
    },
    /// Notes that name this one (or an alias) in plain text without linking it. With --all, every
    /// note named somewhere without a link, most-mentioned first: the links still to make.
    #[command(
        after_help = "Examples:\n  lorewright mentions Greyvale\n  lorewright mentions Greyvale --first --link --dry-run\n  lorewright mentions --all --limit 20"
    )]
    Mentions {
        /// The note whose name to look for (leave out with --all).
        #[arg(required_unless_present = "all")]
        note: Option<String>,
        /// Every note in the vault, counted: how often each is named without a link. Counts only
        /// mentions written with a capital, so a note called Nature isn't credited with "nature".
        #[arg(long, conflicts_with_all = ["note", "link"])]
        all: bool,
        /// Only the first mention in each note, written with a capital, and only in notes that
        /// don't link it anywhere yet (the wiki habit: link a name the first time a note uses it).
        #[arg(long)]
        first: bool,
        /// Turn every mention listed into a link.
        #[arg(long)]
        link: bool,
        /// How many to list.
        #[arg(long, default_value_t = 50)]
        limit: usize,
    },
    /// Counts by trait, status and folder.
    #[command(after_help = "Examples:\n  lorewright stats --json")]
    Stats,
    /// The plugins built into this CLI that the vault has on (.lorewright/plugins.toml). Views
    /// live in the app, so only plugins that work without it are listed.
    #[command(
        after_help = "Examples:\n  lorewright plugins\n  lorewright plugins --on knowledge --off lore-rules"
    )]
    Plugins {
        /// Switch these on (plugin ids).
        #[arg(long, value_delimiter = ',')]
        on: Vec<String>,
        /// Switch these off.
        #[arg(long, value_delimiter = ',')]
        off: Vec<String>,
    },
    /// Every checker rule, its id and how loud it is in this vault (.lorewright/rules.toml).
    #[command(after_help = "Examples:\n  lorewright rules --json")]
    Rules,
    /// The callout types the switched-on plugins give meaning to (`[!truth]`...).
    #[command(
        after_help = "Examples:\n  lorewright callouts\n  lorewright callouts --css > .obsidian/snippets/lorewright.css"
    )]
    Callouts {
        /// Print an Obsidian CSS snippet that colours them instead.
        #[arg(long)]
        css: bool,
    },
    /// Each switched-on plugin's settings and this vault's values (.lorewright/plugins/<id>.toml);
    /// change one with --set, put a plugin back to its defaults with --reset.
    #[command(
        after_help = "Examples:\n  lorewright settings\n  lorewright settings stamp --set field=modified\n  lorewright settings stamp --reset"
    )]
    Settings {
        /// Only this plugin.
        plugin: Option<String>,
        /// key=value, checked against the setting (needs a plugin).
        #[arg(long)]
        set: Vec<String>,
        /// Put the plugin back to its defaults (needs a plugin).
        #[arg(long)]
        reset: bool,
    },
    /// The hook points where plugins step in, and which plugins answer at each, in the order
    /// they run; then any trouble (a hook that crashed, failed or ran slow).
    #[command(after_help = "Examples:\n  lorewright hooks\n  lorewright hooks --json")]
    Hooks,
    /// Extensions: plugins other people write, run sandboxed (docs/Extensions.md).
    #[command(subcommand)]
    Extension(ExtCmd),
    /// A command a plugin adds (`lorewright plugins` lists them).
    #[command(external_subcommand)]
    Plugin(Vec<String>),
    /// Bring generated parts up to date: the map at the top of each placed note, the World Map
    /// note, a report of where the map and notes disagree, then the vault's own steps
    /// (.lorewright/build.toml).
    #[command(
        after_help = "Examples:\n  lorewright build --dry-run\n  lorewright build --steps place-maps --note Millford"
    )]
    Build {
        /// Only these steps: maps (or its parts place-maps, world-map, map-report), scripts, and
        /// other plugins' steps such as kin-pairs (`lorewright plugins` lists them).
        #[arg(long, value_delimiter = ',')]
        steps: Vec<String>,
        /// Only redraw these notes' maps.
        #[arg(long = "note")]
        notes: Vec<String>,
    },
    /// Saved views: named queries kept with the vault in .lorewright/queries.toml.
    #[command(
        after_help = "Examples:\n  lorewright views list\n  lorewright views save Towns 'settlement && size >= town'\n  lorewright views run Towns --select size --json"
    )]
    Views {
        #[command(subcommand)]
        action: ViewCmd,
    },
    /// List recent changes made through Lorewright (newest first).
    #[command(after_help = "Examples:\n  lorewright history --limit 5")]
    History {
        /// How many changes to list.
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// Undo the newest change. Refuses if a file it touched has changed since.
    #[command(after_help = "Examples:\n  lorewright undo --dry-run\n  lorewright undo")]
    Undo {
        /// Drop the newest change from the undo list without writing anything (when its files
        /// were edited since, so undoing it would overwrite that).
        #[arg(long)]
        forget: bool,
    },
    /// Typed field access for Rust code that reads notes: writes a module with a function per field
    /// of every trait (`character::father(&note)`), so a field renamed in .types/ fails to compile
    /// where it is read. Prints it, or writes it to --out.
    #[command(after_help = "Examples:\n  lorewright types-rust --out src/fields.rs")]
    TypesRust {
        /// Write the module to this file instead of printing it.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Mend checker findings by id (from `check --json`): `fix one-way-link:3f9a2c1b` uses its first
    /// fixer, `fix one-way-link:3f9a2c1b=unlist` picks one. `--all` mends every finding that has a
    /// fixer, with its first. With --dry-run, shows the diff only.
    #[command(
        after_help = "Examples:\n  lorewright check --json\n  lorewright fix one-way-link:3f9a2c1b --dry-run\n  lorewright fix one-way-link:3f9a2c1b=unlist\n  lorewright fix --all --dry-run"
    )]
    Fix {
        /// Finding ids from `check --json`, each optionally `=<fixer>` (a fix or an action the
        /// finding names).
        ids: Vec<String>,
        /// Every finding that has a fixer, with its first.
        #[arg(long)]
        all: bool,
    },
    /// The actions the switched-on plugins offer: everywhere, or on one note. Run one with `act`.
    #[command(after_help = "Examples:\n  lorewright actions\n  lorewright actions Millford --json")]
    Actions {
        /// A note: list the actions offered on it.
        note: Option<String>,
    },
    /// Run a plugin's action as one checked, undoable change. With --dry-run, shows the diff only.
    #[command(
        after_help = "Examples:\n  lorewright act mark-stub --note Millford --dry-run\n  lorewright act claim-from-selection --note \"Aldric Vey\" --select \"the bridge fell\""
    )]
    Act {
        /// The action's id (`lorewright actions` lists them).
        id: String,
        /// The note it acts on.
        #[arg(long)]
        note: Option<String>,
        /// Text in the note's body to act on, as if selected (the first place it appears).
        #[arg(long)]
        select: Option<String>,
    },
    /// Make notes with the vault's generators and pipelines (the generators plugin). Shows the draft
    /// and its conflicts; nothing is written until --lock. Keep a draft between calls with --save and
    /// --request, changing it with --pin, --reroll, --off and --fix.
    #[command(
        after_help = "Examples:\n  lorewright gen list\n  lorewright gen village --from Greyvale --seed 7 --save draft.json\n  lorewright gen --request draft.json --reroll inn --save draft.json\n  lorewright gen --request draft.json --lock"
    )]
    Gen {
        /// A pipeline, generator or trait (`gen:<name>` for a generator that shares a pipeline's name).
        /// `list` lists them; `check` checks the vault's generator files.
        run: Option<String>,
        /// The note to start from (a city, a house...).
        #[arg(long)]
        from: Option<String>,
        /// Random seed, for a draft you can make again.
        #[arg(long)]
        seed: Option<u64>,
        /// Switch an optional stage off (repeatable).
        #[arg(long)]
        off: Vec<String>,
        /// Give a field by hand: key.field=value (values split on ';'). Repeatable.
        #[arg(long)]
        pin: Vec<String>,
        /// Reroll one draft by key (repeatable).
        #[arg(long)]
        reroll: Vec<String>,
        /// Apply a conflict's fixer: conflict=fixer (repeatable).
        #[arg(long)]
        fix: Vec<String>,
        /// Start from a saved request (JSON).
        #[arg(long)]
        request: Option<PathBuf>,
        /// Save the request (after the changes above) to a file.
        #[arg(long)]
        save: Option<PathBuf>,
        /// Write the drafts as notes, in one transaction.
        #[arg(long)]
        lock: bool,
        /// Make it at a point on the world map ("x,y" fractions): it reads its surroundings there,
        /// and locking in places it on the map.
        #[arg(long)]
        at: Option<String>,
        /// Dry-run it from every note with this trait and list the gaps in the lore it ran into.
        #[arg(long)]
        each: Option<String>,
    },
    /// What the world map knows about a point ("x,y" fractions): the region, rivers, coast,
    /// mountains and settlements around it. What a generator made there reads as `{here.*}`.
    #[command(after_help = "Examples:\n  lorewright here 0.42,0.31 --json")]
    Here {
        /// A point on the world map, "x,y" fractions of the picture (from the left, from the top).
        at: String,
    },
    /// Follow the painted map from one point to another (map fractions "x,y"), along pixels like
    /// those at the two ends: prints the corners as JSON, ready for the map file.
    #[command(after_help = "Examples:\n  lorewright trace 0.40,0.30 0.47,0.52")]
    Trace {
        /// Start point, "x,y" map fractions.
        from: String,
        /// End point, "x,y" map fractions.
        to: String,
        /// The place whose map to follow (default: the world map).
        #[arg(long)]
        map: Option<String>,
    },
    /// The vault's maps: the world map, and maps of single places (a city, a district).
    #[command(
        after_help = "Examples:\n  lorewright maps list\n  lorewright maps find Millford\n  lorewright maps place Greyvale \"Old Gate\" --near 0.5,0.5"
    )]
    Maps {
        #[command(subcommand)]
        action: MapCmd,
    },
    /// Dated notes in order (ages, events, lives), in the world's own dates.
    #[command(
        after_help = "Examples:\n  lorewright timeline --where character --from '2A 400' --to '2A 500' --json"
    )]
    Timeline {
        /// Only notes this query matches.
        #[arg(long = "where")]
        where_: Option<String>,
        /// From this date or note.
        #[arg(long)]
        from: Option<String>,
        /// Up to this date or note.
        #[arg(long)]
        to: Option<String>,
    },
    /// When a note happened: its date in world form, the absolute year, and how sure it is.
    #[command(after_help = "Examples:\n  lorewright when \"Fall of Ashford\" --json")]
    When {
        /// A dated note.
        note: String,
    },
    /// What happened between two dates or notes.
    #[command(after_help = "Examples:\n  lorewright between \"Fall of Ashford\" \"2A 500\" --where event")]
    Between {
        /// A date (`2A 450`, `11500`) or a dated note.
        a: String,
        /// Another date or dated note.
        b: String,
        /// Only notes this query matches.
        #[arg(long = "where")]
        where_: Option<String>,
    },
    /// Who was alive at a date (or during a note's span).
    #[command(after_help = "Examples:\n  lorewright alive '2A 450' --where 'house == [[House Vey]]'")]
    Alive {
        /// A date (`2A 450`) or a note, for its span.
        date: String,
        /// Only people this query matches.
        #[arg(long = "where")]
        where_: Option<String>,
    },
    /// Change a note's date.
    #[command(after_help = "Examples:\n  lorewright date set \"Fall of Ashford\" '2A 452' --dry-run")]
    Date {
        #[command(subcommand)]
        action: timeline::DateCmd,
    },
    /// Work on dates across the vault.
    #[command(after_help = "Examples:\n  lorewright dates migrate --dry-run")]
    Dates {
        #[command(subcommand)]
        action: timeline::DatesCmd,
    },
}

#[derive(Subcommand)]
enum MapCmd {
    /// Every map, nested under the map it sits in, with how many places each has.
    List,
    /// Give a place a map of its own from a picture: copies it to images/maps/ and starts
    /// maps/<place>.json (same format as the world map, keyed by note name).
    New {
        /// The note the map is of.
        place: String,
        /// The picture file.
        picture: PathBuf,
    },
    /// Put a note on a place's map as a point: at "x,y" (map fractions), or on a free spot of dry
    /// land near the middle (or near --near "x,y").
    Place {
        /// The place whose map it goes on.
        map: String,
        /// The note to place.
        name: String,
        /// Exactly here, "x,y" map fractions.
        #[arg(long)]
        at: Option<String>,
        /// On free dry land near "x,y".
        #[arg(long)]
        near: Option<String>,
    },
    /// Which maps a note is on, and where.
    Find {
        /// The note to look for.
        name: String,
    },
    /// Smart region fill: the outline of the painted region around "x,y" (map fractions), as an
    /// area's corners. With --save NAME it is written to the map as NAME's area.
    Fill {
        /// A point inside the region, "x,y" map fractions.
        at: String,
        /// The place whose map to fill on (default: the world map).
        #[arg(long)]
        map: Option<String>,
        /// How far the fill spreads into different colours (default 30).
        #[arg(long, default_value_t = 30.)]
        spread: f64,
        /// Write the outline as this note's area.
        #[arg(long)]
        save: Option<String>,
    },
}

#[derive(Subcommand)]
enum ViewCmd {
    /// Every saved view and its query.
    List,
    /// The notes a saved view finds, in the view's order.
    Run {
        /// The view's name.
        name: String,
        /// Comma-separated fields to print for each match.
        #[arg(long, value_delimiter = ',')]
        select: Vec<String>,
        /// At most this many (0: all).
        #[arg(long, default_value_t = 0)]
        limit: usize,
    },
    /// Save a query as a view (replaces a view of the same name).
    Save {
        /// The view's name.
        name: String,
        /// The query (`lorewright query --help`).
        query: String,
    },
    /// Delete a saved view.
    Rm {
        /// The view's name.
        name: String,
    },
}

type Res<T> = Result<T, String>;

struct Ctx {
    root: PathBuf,
    vault: Vault,
    schema: Option<Schema>,
    json: bool,
    dry_run: bool,
    force: bool,
    quiet: bool,
}

fn main() -> ExitCode {
    use clap::{CommandFactory, FromArgMatches};
    // The plugins' commands aren't clap's, so name them under the built-in ones.
    let mut extra = String::from(
        "Plugin commands (`lorewright <command> --help` for one; `lorewright plugins` for all):\n",
    );
    for p in plugins().all() {
        for c in p.commands() {
            let first = c.about.split(": ").last().unwrap_or(c.about);
            extra.push_str(&format!(
                "  {:<12} {}\n",
                c.name,
                first.split(". ").next().unwrap_or(first)
            ));
        }
    }
    let matches = Cli::command().after_help(extra).get_matches();
    let mut cli = match Cli::from_arg_matches(&matches) {
        Ok(c) => c,
        Err(e) => e.exit(),
    };
    lift_globals(&mut cli);
    let json = cli.json;
    match run(cli) {
        Ok(code) => code,
        Err(e) if json => {
            eprintln!("{}", json!({ "error": e }));
            ExitCode::from(2)
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}

/// A plugin's command reaches us as raw words, so the global options written after its name
/// (`lorewright kin Esk --json`) are still among them: take those out and set them, as clap does
/// for a built-in command.
fn lift_globals(cli: &mut Cli) {
    let Cmd::Plugin(words) = &mut cli.cmd else {
        return;
    };
    let mut kept = Vec::with_capacity(words.len());
    let mut it = std::mem::take(words).into_iter();
    while let Some(w) = it.next() {
        match w.as_str() {
            "--json" => cli.json = true,
            "--dry-run" => cli.dry_run = true,
            "--force" => cli.force = true,
            "--quiet" | "-q" => cli.quiet = true,
            "--root" => match it.next() {
                Some(r) => cli.root = PathBuf::from(r),
                None => kept.push(w),
            },
            _ => match w.strip_prefix("--root=") {
                Some(r) => cli.root = PathBuf::from(r),
                None => kept.push(w),
            },
        }
    }
    *words = kept;
}

/// Every plugin: the built-in ones (one list, shared with the app) and installed extensions.
fn plugins() -> lorewright_plugin::Plugins {
    lorewright_registry::all()
}

fn cmd_extension(e: &ExtCmd, json: bool) -> Res<ExitCode> {
    use lorewright_extension_host::{Extension, store};
    match e {
        ExtCmd::List => {
            let rows: Vec<_> = store::installed()
                .into_iter()
                .map(|i| (Extension::load(&i.dir, i.source), i))
                .collect();
            if json {
                let o: Vec<Json> = rows
                    .iter()
                    .map(|(m, i)| match m {
                        Ok(x) => json!({"id": i.id, "name": x.manifest.name, "version": x.manifest.version, "source": i.source.name(), "dir": i.dir, "code": x.wasm_path().is_some()}),
                        Err(err) => json!({"id": i.id, "source": i.source.name(), "dir": i.dir, "error": err}),
                    })
                    .collect();
                println!("{}", json!({"extensions": o, "folder": store::extensions_dir()}));
            } else if rows.is_empty() {
                println!("No extensions installed ({}).", store::extensions_dir().display());
            } else {
                for (m, i) in &rows {
                    match m {
                        Ok(x) => println!(
                            "{:<20} {:<8} {:<9} {}",
                            i.id,
                            x.manifest.version,
                            i.source.name(),
                            x.manifest.description
                        ),
                        Err(err) => {
                            println!("{:<20} {:<8} {:<9} not loaded: {err}", i.id, "?", i.source.name())
                        }
                    }
                }
            }
        }
        ExtCmd::Build { dir } => match store::build(dir)? {
            Some(p) => println!("Built {}", p.display()),
            None => println!("Data only: nothing to build."),
        },
        ExtCmd::InstallDev { dir } => {
            let m = store::dev_install(dir)?;
            println!(
                "Installed dev extension {} {} from {}",
                m.id,
                m.version,
                dir.display()
            );
        }
        ExtCmd::Install { dir } => {
            let m = store::install_built(dir)?;
            println!(
                "Installed {} {} into {}",
                m.id,
                m.version,
                store::install_dir(&m.id).display()
            );
        }
        ExtCmd::Uninstall { id } => {
            let from = store::uninstall(id)?;
            println!("Removed {id} ({})", from.name());
        }
        ExtCmd::Catalogue => {
            use lorewright_extension_host::catalogue::{self, Status};
            let src = catalogue::index_source();
            let index = catalogue::fetch(&src)?;
            let rows: Vec<_> = index
                .extensions
                .iter()
                .map(|e| (e, catalogue::status(e)))
                .collect();
            let word = |s: &Status| match s {
                Status::NotInstalled => "-".to_string(),
                Status::Installed => "installed".to_string(),
                Status::UpdateAvailable { installed } => format!("update from {installed}"),
                Status::Dev => "dev".to_string(),
            };
            if json {
                let o: Vec<Json> = rows
                    .iter()
                    .map(|(e, s)| json!({"id": e.id, "name": e.name, "version": e.version, "description": e.description, "provides": e.provides, "status": word(s), "runs_here": e.runs_here()}))
                    .collect();
                println!("{}", json!({"extensions": o, "index": src}));
            } else if rows.is_empty() {
                println!("The catalogue is empty ({src}).");
            } else {
                for (e, s) in &rows {
                    println!("{:<20} {:<8} {:<18} {}", e.id, e.version, word(s), e.description);
                }
            }
        }
        ExtCmd::Get { id } => {
            use lorewright_extension_host::catalogue;
            let src = catalogue::index_source();
            let index = catalogue::fetch(&src)?;
            let e = index
                .extensions
                .iter()
                .find(|e| &e.id == id)
                .ok_or_else(|| format!("the catalogue has no extension called '{id}'"))?;
            let m = catalogue::install(e, &src)?;
            println!("Installed {} {}", m.id, m.version);
        }
        ExtCmd::Update => {
            use lorewright_extension_host::catalogue::{self, Status};
            let src = catalogue::index_source();
            let index = catalogue::fetch(&src)?;
            let mut n = 0;
            for e in &index.extensions {
                if let Status::UpdateAvailable { installed } = catalogue::status(e) {
                    let m = catalogue::install(e, &src)?;
                    println!("Updated {} {installed} -> {}", m.id, m.version);
                    n += 1;
                }
            }
            if n == 0 {
                println!("Every installed extension is up to date.");
            }
        }
        ExtCmd::Pack { dir, out } => {
            let e = lorewright_extension_host::catalogue::pack(dir, out)?;
            println!(
                "Packed {} {} as {} (sha256 {}); index: {}",
                e.id,
                e.version,
                out.join(&e.archive).display(),
                e.sha256,
                out.join("index.json").display()
            );
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// Stop with a clear message when a command's plugin is switched off for this vault.
fn need(root: &std::path::Path, id: &str) -> Res<()> {
    let all = plugins();
    let p = all.get(id).ok_or_else(|| format!("no plugin called '{id}'"))?;
    if lorewright_plugin::Settings::load(root)?.is_on(&p.info()) {
        Ok(())
    } else {
        Err(format!(
            "the {id} plugin is off for this vault (lorewright plugins --on {id})"
        ))
    }
}

fn run(cli: Cli) -> Res<ExitCode> {
    if let Cmd::Extension(e) = &cli.cmd {
        return cmd_extension(e, cli.json);
    }
    // These need no vault: they describe the CLI (and read plugin switches if there is one).
    match &cli.cmd {
        Cmd::Commands { name } => return cmd_commands(&cli, name),
        Cmd::Agents {
            write,
            for_,
            out,
            generic,
        } => return cmd_agents(&cli, *write, for_, out.as_deref(), *generic),
        Cmd::Plugin(words) if words.iter().skip(1).any(|a| a == "--help" || a == "-h") => {
            return cmd_commands(&cli, &words[..1]);
        }
        _ => {}
    }
    let vault = Vault::open(&cli.root).map_err(|e| format!("{}: {e}", cli.root.display()))?;
    // The vault's switched-on plugins add their checker rules and traits.
    {
        let switches = lorewright_plugin::Settings::load(&cli.root)?;
        let all = plugins();
        all.install(&switches);
        for e in all.install_settings(&switches, &cli.root) {
            eprintln!("warning: {e}");
        }
    }
    let types = cli.root.join(".types");
    let schema = if types.is_dir() || lorewright_core::types::world_pack() {
        Some(Schema::load(&types)?)
    } else {
        None
    };
    let cx = Ctx {
        root: cli.root.clone(),
        vault,
        schema,
        json: cli.json,
        dry_run: cli.dry_run,
        force: cli.force,
        quiet: cli.quiet,
    };
    match cli.cmd {
        Cmd::Check { profile: true, .. } => cmd_check_profile(&cx),
        Cmd::Check { summary, only, .. } => cmd_check(&cx, summary, &only),
        Cmd::Get {
            note,
            fields,
            section,
            body,
        } => cmd_get(&cx, &note, &fields, section.as_deref(), body),
        Cmd::Outline { note } => cmd_outline(&cx, &note),
        Cmd::Context { note } => cmd_context(&cx, &note),
        Cmd::Query {
            expr,
            view,
            select,
            count,
            limit,
        } => {
            let expr = match view {
                Some(name) => view_query(&cx, &name)?,
                None if expr.trim().is_empty() => return Err("give a query, or --view <name>".into()),
                None => expr,
            };
            cmd_query(&cx, &expr, &select, count, limit)
        }
        Cmd::Views { action } => cmd_views(&cx, action),
        Cmd::Set { args, where_ } => {
            let (note, field, rest) = split_args(&args, where_.is_some(), "field")?;
            change(&cx, &format!("set {field}"), |ops| {
                for n in targets(ops, note.as_deref(), where_.as_deref())? {
                    if !cx.force {
                        ops.check_field(&n, &field)?;
                    }
                    ops.set(&n, &field, &rest)?;
                }
                Ok(())
            })
        }
        Cmd::Add { args, where_ } => {
            let (note, field, rest) = split_args(&args, where_.is_some(), "field")?;
            change(&cx, &format!("add to {field}"), |ops| {
                for n in targets(ops, note.as_deref(), where_.as_deref())? {
                    if !cx.force {
                        ops.check_field(&n, &field)?;
                    }
                    ops.add(&n, &field, &rest)?;
                }
                Ok(())
            })
        }
        Cmd::Remove { args, where_ } => {
            let (note, field, rest) = split_args(&args, where_.is_some(), "field")?;
            change(&cx, &format!("remove from {field}"), |ops| {
                for n in targets(ops, note.as_deref(), where_.as_deref())? {
                    ops.remove(&n, &field, &rest)?;
                }
                Ok(())
            })
        }
        Cmd::Rename {
            note,
            new_name,
            alias,
        } => change(&cx, &format!("rename {note} to {new_name}"), |ops| {
            ops.rename(&note, &new_name, alias)
        }),
        Cmd::MoveFolder { from, to } => change(&cx, &format!("move folder {from} to {to}"), |ops| {
            ops.move_folder(&from, &to)
        }),
        Cmd::Move { args, where_ } => {
            let (note, folder, _) = split_args(&args, where_.is_some(), "folder")?;
            change(&cx, &format!("move to {folder}"), |ops| {
                for n in targets(ops, note.as_deref(), where_.as_deref())? {
                    ops.move_to(&n, &folder)?;
                }
                Ok(())
            })
        }
        Cmd::New {
            traits,
            name,
            folder,
            sets,
            from,
        } => change(&cx, &format!("new {name}"), |ops| {
            let fields = parse_sets(&sets)?;
            let traits: Vec<String> = traits
                .split(',')
                .map(|t| t.trim().to_lowercase())
                .filter(|t| !t.is_empty())
                .collect();
            let mut folder = folder.clone();
            if folder.is_empty()
                && from.is_none()
                && let Some(first) = traits.first()
            {
                folder = ops.usual_folder(first);
                if !folder.is_empty() && !cx.quiet {
                    eprintln!("in {folder}, where most {first} notes live (--in or --from to choose)");
                }
            }
            ops.create_from(&traits, &name, &folder, fields, from.as_deref())
                .map(|_| ())
        }),
        Cmd::Write {
            note,
            section,
            append,
            whole,
            text,
        } => {
            if section.is_none() && !append && !whole {
                return Err("say which part: --section <heading>, --append (to the end), or --whole (the entire body)".into());
            }
            let text = match text.as_deref() {
                Some(t) if t != "-" => t.to_string(),
                _ => {
                    let mut t = String::new();
                    std::io::stdin()
                        .read_to_string(&mut t)
                        .map_err(|e| e.to_string())?;
                    t
                }
            };
            let mode = if append {
                lorewright_core::ops::Write::Append
            } else {
                lorewright_core::ops::Write::Replace
            };
            let label = match &section {
                Some(h) => format!("write {note}: {h}"),
                None => format!("write {note}"),
            };
            change(&cx, &label, |ops| {
                ops.write_text(&note, section.as_deref(), &text, mode)
            })
        }
        Cmd::Retype {
            note,
            add,
            drop,
            where_,
        } => change(&cx, "retype", |ops| {
            for n in targets(ops, note.as_deref(), where_.as_deref())? {
                ops.retype(&n, &add, &drop)?;
            }
            Ok(())
        }),
        Cmd::Apply { file } => cmd_apply(&cx, &file),
        Cmd::Build { steps, notes } => cmd_build(&cx, &steps, &notes),
        Cmd::Missing { limit } => cmd_missing(&cx, limit),
        Cmd::Orphans { only } => cmd_orphans(&cx, &only),
        Cmd::Mentions {
            all: true,
            first,
            limit,
            ..
        } => cmd_mentions_all(&cx, first, limit),
        Cmd::Mentions {
            note,
            link,
            first,
            limit,
            ..
        } => cmd_mentions(&cx, note.as_deref().unwrap_or_default(), link, first, limit),
        Cmd::Stats => cmd_stats(&cx),
        Cmd::Plugins { on, off } => cmd_plugins(&cx, &on, &off),
        Cmd::Callouts { css } => cmd_callouts(&cx, css),
        Cmd::Hooks => cmd_hooks(&cx),
        Cmd::Settings { plugin, set, reset } => cmd_settings(&cx, plugin.as_deref(), &set, reset),
        Cmd::Rules => cmd_rules(&cx),
        Cmd::Extension(_) | Cmd::Commands { .. } | Cmd::Agents { .. } => {
            unreachable!("handled before the vault opens")
        }
        Cmd::Plugin(words) => {
            let (name, args) = words.split_first().ok_or("no command given")?;
            let settings = lorewright_plugin::Settings::load(&cx.root)?;
            let command = plugins()
                .command(&settings, name)
                .ok_or_else(|| format!("no command '{name}' (lorewright --help, lorewright plugins)"))?;
            let pcx = lorewright_plugin::CommandCx {
                root: &cx.root,
                vault: &cx.vault,
                schema: cx.schema.as_ref(),
                json: cx.json,
                dry_run: cx.dry_run,
                force: cx.force,
                quiet: cx.quiet,
                command: name,
            };
            let out = (command.run)(&pcx, args)?;
            if !out.is_empty() {
                println!("{}", out.trim_end());
            }
            Ok(ExitCode::SUCCESS)
        }
        Cmd::TypesRust { out } => {
            let schema = cx.schema.as_ref().ok_or("no .types/ folder")?;
            let code = lorewright_core::typed::rust_module(schema);
            match out {
                Some(p) => std::fs::write(&p, code).map_err(|e| format!("{}: {e}", p.display()))?,
                None => print!("{code}"),
            }
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Fix { ids, all } => {
            let schema = cx
                .schema
                .as_ref()
                .ok_or("no .types/ folder: nothing to check against")?;
            let findings = check(&cx.vault, schema);
            // Each picked finding with the action that mends it (a field fix or a plugin's).
            let mut picked: Vec<(Finding, lorewright_core::Action)> = Vec::new();
            for (kind, items) in &findings {
                for f in items {
                    let id = f.id(kind);
                    let want = ids.iter().find_map(|w| {
                        let (i, fixer) = w
                            .split_once('=')
                            .map(|(a, b)| (a, Some(b)))
                            .unwrap_or((w.as_str(), None));
                        (i == id).then_some(fixer)
                    });
                    let fixer = match (want, all) {
                        (Some(x), _) => x,
                        (None, true) => None,
                        (None, false) => continue,
                    };
                    let offered = lorewright_core::action::for_finding(f);
                    let action = match fixer {
                        Some(name) => offered
                            .into_iter()
                            .find(|x| x.id == name)
                            .ok_or(format!("{id} has no fixer called '{name}'"))?,
                        None => match offered.into_iter().next() {
                            Some(x) => x,
                            None if all => continue,
                            None => return Err(format!("{id} has no fixer: mend it by hand")),
                        },
                    };
                    picked.push((f.clone(), action));
                }
            }
            if picked.is_empty() {
                return Err(if all {
                    "nothing to fix".into()
                } else {
                    "no finding with that id (run check --json)".into()
                });
            }
            let (vault, schema) = (&cx.vault, cx.schema.as_ref());
            change(&cx, "fix", move |ops| {
                for (f, a) in &picked {
                    let mut acx = lorewright_core::ActionCx::new(vault, schema, f_note(vault, f), a.id);
                    acx.finding = Some(f);
                    let said = lorewright_core::action::run(a, &acx, ops)?;
                    ops.log.push(said);
                }
                Ok(())
            })
        }
        Cmd::Actions { note } => {
            let i = match &note {
                Some(n) => Some(note_index(&cx.vault, n)?),
                None => None,
            };
            let acx = lorewright_core::ActionCx::new(&cx.vault, cx.schema.as_ref(), i, "");
            let list = lorewright_core::action::offered(&acx);
            if cx.json {
                let v: Vec<Json> = list
                    .iter()
                    .map(|a| json!({"id": a.id, "label": a.label, "about": a.about}))
                    .collect();
                println!("{}", Json::Array(v));
            } else if list.is_empty() {
                println!("no actions{}", if i.is_some() { " for this note" } else { "" });
            } else {
                let w = list.iter().map(|a| a.id.len()).max().unwrap_or(0);
                for a in &list {
                    println!("{:w$}  {}: {}", a.id, a.label, a.about);
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Act { id, note, select } => {
            let action = lorewright_core::action::get(&id)
                .ok_or(format!("no action called '{id}' (lorewright actions)"))?;
            let i = match &note {
                Some(n) => Some(note_index(&cx.vault, n)?),
                None => None,
            };
            let selection = match &select {
                Some(text) => {
                    let n = i.ok_or("--select needs --note")?;
                    let body = &cx.vault.notes[n].body;
                    let at = body
                        .find(text.as_str())
                        .ok_or(format!("'{text}' isn't in the note's text"))?;
                    Some(at..at + text.len())
                }
                None => None,
            };
            let (vault, schema) = (&cx.vault, cx.schema.as_ref());
            change(&cx, &format!("act {id}"), move |ops| {
                let mut acx = lorewright_core::ActionCx::new(vault, schema, i, action.id);
                acx.selection = selection;
                let said = lorewright_core::action::run(&action, &acx, ops)?;
                ops.log.push(said);
                Ok(())
            })
        }
        Cmd::Gen {
            run,
            from,
            seed,
            off,
            pin,
            reroll,
            fix,
            request,
            save,
            lock,
            at,
            each,
        } => {
            let g = lorewright_gen::Generators::new(&cx.root);
            match run.as_deref() {
                Some("list") => {
                    let cat = g.catalog()?;
                    if cx.json {
                        println!("{}", serde_json::to_string(&cat).map_err(|e| e.to_string())?);
                    } else {
                        for e in cat {
                            println!("{:<10} {:<24} {}", e.kind, e.id, e.description);
                        }
                    }
                    return Ok(ExitCode::SUCCESS);
                }
                Some("check") => {
                    let problems = g.check(cx.schema.as_ref())?;
                    for p in &problems {
                        println!("{p}");
                    }
                    return Ok(if problems.is_empty() {
                        ExitCode::SUCCESS
                    } else {
                        ExitCode::from(1)
                    });
                }
                _ => {}
            }
            let mut req: lorewright_gen::pipeline::Request = match &request {
                Some(p) => serde_json::from_str(&std::fs::read_to_string(p).map_err(|e| e.to_string())?)
                    .map_err(|e| format!("{}: {e}", p.display()))?,
                None => lorewright_gen::pipeline::Request {
                    seed: lorewright_gen::Rng::from_time().next_u64(),
                    ..Default::default()
                },
            };
            if let Some(r) = run {
                req.run = r;
            }
            if req.run.is_empty() {
                return Err("name a pipeline or generator (or `list`)".into());
            }
            if from.is_some() {
                req.from = from;
            }
            if let Some(s) = seed {
                req.seed = s;
            }
            if let Some(a) = &at {
                req.at = Some(point(a)?);
            }
            for o in off {
                if !req.off.contains(&o) {
                    req.off.push(o);
                }
            }
            for p in pin {
                let (target, value) = p
                    .split_once('=')
                    .ok_or(format!("--pin wants key.field=value: {p}"))?;
                let (key, field) = target
                    .rsplit_once('.')
                    .ok_or(format!("--pin wants key.field=value: {p}"))?;
                let values = value
                    .split(';')
                    .map(|v| v.trim().to_string())
                    .filter(|v| !v.is_empty())
                    .collect();
                req = lorewright_gen::pipeline::pin(&req, key, field, values);
            }
            for k in reroll {
                req = g.reroll(&req, &k);
            }
            for f in fix {
                let (c, fixer) = f
                    .split_once('=')
                    .ok_or(format!("--fix wants conflict=fixer: {f}"))?;
                req = g.fix(&req, c, fixer)?;
            }
            if let Some(p) = &save {
                std::fs::write(p, serde_json::to_string_pretty(&req).map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())?;
            }
            if let Some(t) = &each {
                // Every gap, with the notes that ran into it.
                let mut gaps: std::collections::BTreeMap<String, Vec<String>> = Default::default();
                let starts: Vec<String> = cx
                    .vault
                    .notes
                    .iter()
                    .filter(|n| n.components.iter().any(|c| c == t))
                    .map(|n| n.stem.clone())
                    .collect();
                for s in &starts {
                    let mut r = req.clone();
                    r.from = Some(s.clone());
                    let mut ops = Ops::new(&cx.vault, cx.schema.as_ref(), "gen gaps");
                    match g.run(&mut ops, &r) {
                        Ok(out) => {
                            for m in &out.drafts {
                                for gap in &m.draft.gaps {
                                    let e = gaps.entry(gap.clone()).or_default();
                                    if !e.contains(s) {
                                        e.push(s.clone());
                                    }
                                }
                            }
                        }
                        Err(e) => gaps.entry(format!("can't run: {e}")).or_default().push(s.clone()),
                    }
                }
                if cx.json {
                    println!("{}", serde_json::to_string(&gaps).map_err(|e| e.to_string())?);
                } else {
                    for (gap, from) in &gaps {
                        println!("{gap}  ({})", from.join(", "));
                    }
                    println!("{} gap(s) from {} {t} note(s)", gaps.len(), starts.len());
                }
                return Ok(ExitCode::SUCCESS);
            }
            if lock {
                let label = format!("gen {}", req.run);
                let gen_ref = &g;
                let req_ref = &req;
                return change(&cx, &label, move |ops| {
                    let out = gen_ref.run(ops, req_ref)?;
                    if let Some(c) = out.conflicts.iter().find(|c| c.rule == "unnamed") {
                        return Err(format!("{}: name it or reroll it before locking in", c.message));
                    }
                    ops.log.push(format!(
                        "made {}",
                        out.drafts
                            .iter()
                            .map(|m| m.draft.name.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    ));
                    // On the maps in the same change, so --dry-run shows it and undo takes it back.
                    let placed = gen_ref.place(ops, req_ref, &out)?;
                    if !placed.is_empty() {
                        ops.log.push(format!("placed {} on the map", placed.join(", ")));
                    }
                    Ok(())
                });
            }
            let mut ops = Ops::new(&cx.vault, cx.schema.as_ref(), "gen preview");
            let out = g.run(&mut ops, &req)?;
            let plan = ops.plan();
            if cx.json {
                println!(
                    "{}",
                    json!({"request": req, "drafts": out.drafts, "conflicts": out.conflicts,
                           "errors_before": plan.errors_before, "errors_after": plan.errors_after})
                );
            } else {
                for m in &out.drafts {
                    let d = &m.draft;
                    let name = if d.name.is_empty() {
                        "(no name)"
                    } else {
                        d.name.as_str()
                    };
                    println!("{:<12} {name}  [{}] in {}", m.key, d.traits.join(", "), d.folder);
                    for (k, v) in &d.fields {
                        if k != "status" {
                            println!("{:<12}   {k}: {}", "", v.join("; "));
                        }
                    }
                }
                for c in &out.conflicts {
                    println!("! {}  {}  (fix: {})", c.id, c.message, c.fixers.join(", "));
                }
                let mut gaps: Vec<&String> = out.drafts.iter().flat_map(|m| &m.draft.gaps).collect();
                gaps.sort();
                gaps.dedup();
                for g in gaps {
                    println!("? gap: {g}");
                }
                if plan.errors_after > plan.errors_before {
                    println!(
                        "! vault check: {} new error(s) once written",
                        plan.errors_after - plan.errors_before
                    );
                }
                println!("seed {}. Nothing written: add --lock to write it.", req.seed);
            }
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Here { at } => {
            let at = point(&at)?;
            let files = lorewright_map::Config::load(&cx.root)?
                .map_files(&cx.root)
                .ok_or("this vault has no world map")?;
            let map = lorewright_map::map::load(&files.data)?;
            let ops = Ops::new(&cx.vault, cx.schema.as_ref(), "here");
            let img = lorewright_map::trace::open(&files.image).ok();
            let h = lorewright_gen::here::here_with(&ops, &map, img.as_ref(), at);
            if cx.json {
                println!("{}", serde_json::to_string(&h.facts).map_err(|e| e.to_string())?);
            } else {
                for (k, v) in &h.facts {
                    println!("{k}: {}", v.join("; "));
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Maps { action } => cmd_maps(&cx, action),
        Cmd::Trace { from, to, map } => {
            let (a, b) = (xy(&from)?, xy(&to)?);
            let image = pick_map(&cx, map.as_deref())?.image;
            let img = lorewright_map::trace::open(&image)?;
            let pts: Vec<[f64; 2]> = lorewright_map::trace::trace(&img, a, b)
                .into_iter()
                .map(|p| [(p[0] * 1e4).round() / 1e4, (p[1] * 1e4).round() / 1e4])
                .collect();
            println!("{}", serde_json::to_string(&pts).unwrap());
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Timeline { where_, from, to } => {
            need(&cx.root, "timeline")?;
            timeline::cmd_timeline(&cx, where_.as_deref(), from.as_deref(), to.as_deref())
        }
        Cmd::When { note } => {
            need(&cx.root, "timeline")?;
            timeline::cmd_when(&cx, &note)
        }
        Cmd::Between { a, b, where_ } => {
            need(&cx.root, "timeline")?;
            timeline::cmd_between(&cx, &a, &b, where_.as_deref())
        }
        Cmd::Alive { date, where_ } => {
            need(&cx.root, "timeline")?;
            timeline::cmd_alive(&cx, &date, where_.as_deref())
        }
        Cmd::Date { action } => {
            need(&cx.root, "timeline")?;
            timeline::cmd_date(&cx, action)
        }
        Cmd::Dates { action } => {
            need(&cx.root, "timeline")?;
            timeline::cmd_dates(&cx, action)
        }
        Cmd::History { limit } => {
            let journal = Journal::for_vault(&cx.root).map_err(|e| e.to_string())?;
            let entries: Vec<_> = journal.entries().into_iter().rev().take(limit).collect();
            if cx.json {
                let out: Vec<Json> = entries
                    .iter()
                    .map(|e| json!({"id": e.id, "at": e.at, "label": e.label, "files": e.edits.iter().map(|x| &x.rel).collect::<Vec<_>>()}))
                    .collect();
                println!("{}", Json::Array(out));
            } else {
                for e in entries {
                    let files: Vec<&str> = e.edits.iter().map(|x| x.rel.as_str()).collect();
                    println!("{}  {}  ({})", e.id, e.label, files.join(", "));
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Undo { forget } => {
            let journal = Journal::for_vault(&cx.root).map_err(|e| e.to_string())?;
            if forget {
                return match journal.forget_newest().map_err(|e| e.to_string())? {
                    Some(e) => {
                        println!("forgot {}: {} (nothing written)", e.id, e.label);
                        Ok(ExitCode::SUCCESS)
                    }
                    None => {
                        eprintln!("nothing to forget");
                        Ok(ExitCode::from(1))
                    }
                };
            }
            match journal.undo(&cx.vault) {
                Ok(e) => {
                    println!("undid {}: {} ({} file(s))", e.id, e.label, e.edits.len());
                    Ok(ExitCode::SUCCESS)
                }
                Err(e) => {
                    eprintln!("nothing undone: {e}");
                    if matches!(e, lorewright_core::tx::TxError::Conflict(_)) {
                        eprintln!(
                            "(it was edited since this change; `undo --forget` drops this step and keeps the file as it is)"
                        );
                    }
                    Ok(ExitCode::from(1))
                }
            }
        }
    }
}

// ---------- changes ----------

/// `[note] <first> <rest...>`: the note is left out when --where picks the notes.
fn split_args(args: &[String], has_where: bool, what: &str) -> Res<(Option<String>, String, Vec<String>)> {
    let mut it = args.iter().cloned();
    let note = if has_where { None } else { it.next() };
    let first = it.next().ok_or_else(|| format!("missing {what}"))?;
    Ok((note, first, it.collect()))
}

/// The notes a command acts on: one by name, or every match of `--where`.
fn targets(ops: &Ops, note: Option<&str>, where_: Option<&str>) -> Res<Vec<String>> {
    match (note, where_) {
        (_, Some(q)) => Ok(ops.query(q)?.into_iter().map(|n| n.rel).collect()),
        (Some(n), None) => Ok(vec![n.to_string()]),
        (None, None) => Err("name a note or give --where".into()),
    }
}

fn parse_sets(sets: &[String]) -> Res<Vec<(String, Vec<String>)>> {
    sets.iter()
        .map(|s| {
            let (k, v) = s
                .split_once('=')
                .ok_or_else(|| format!("--set wants field=value, got '{s}'"))?;
            let vals = if v.trim().is_empty() {
                vec![]
            } else {
                v.split(';').map(|x| x.trim().to_string()).collect()
            };
            Ok((k.trim().to_string(), vals))
        })
        .collect()
}

/// Plan a change, show it, and (unless --dry-run) commit it through the journal.
fn change(cx: &Ctx, label: &str, f: impl FnOnce(&mut Ops) -> Res<()>) -> Res<ExitCode> {
    let mut ops = Ops::new(&cx.vault, cx.schema.as_ref(), label);
    f(&mut ops)?;
    let log = std::mem::take(&mut ops.log);
    let plan = ops.plan();
    let files: Vec<String> = plan.edits.iter().map(|e| e.rel.clone()).collect();
    let (before, after) = (plan.errors_before, plan.errors_after);
    if plan.is_empty() {
        report(cx, "unchanged", &log, &files, before, after, None);
        return Ok(ExitCode::SUCCESS);
    }
    if cx.dry_run {
        let diff = plan.diff();
        report(cx, "dry-run", &log, &files, before, after, Some(&diff));
        return Ok(ExitCode::SUCCESS);
    }
    let journal = Journal::for_vault(&cx.root).map_err(|e| e.to_string())?;
    let gate = if cx.force { Gate::Warn } else { Gate::Block };
    match plan.commit(gate, Some(&journal)) {
        Ok(_) => {
            report(cx, "written", &log, &files, before, after, None);
            Ok(ExitCode::SUCCESS)
        }
        Err(e) => {
            report(cx, "refused", &log, &files, before, after, None);
            eprintln!("{e}");
            Ok(ExitCode::from(1))
        }
    }
}

fn report(
    cx: &Ctx,
    status: &str,
    log: &[String],
    files: &[String],
    before: usize,
    after: usize,
    diff: Option<&str>,
) {
    if cx.json {
        let mut o = json!({"status": status, "files": files, "did": log, "errors_before": before, "errors_after": after});
        if let Some(d) = diff {
            o["diff"] = json!(d);
        }
        println!("{o}");
        return;
    }
    if let Some(d) = diff {
        print!("{d}");
    }
    if !cx.quiet {
        for l in log {
            println!("{l}");
        }
    }
    let delta = if after != before {
        format!(", errors {before} -> {after}")
    } else {
        String::new()
    };
    println!("{status}: {} file(s){delta}", files.len());
}

#[derive(Default)]
struct Step {
    op: String,
    fields: BTreeMap<String, Json>,
}

impl Step {
    fn s(&self, k: &str) -> Res<String> {
        match self.fields.get(k) {
            Some(Json::String(s)) => Ok(s.clone()),
            Some(v) => Ok(v.to_string()),
            None => Err(format!("{}: missing \"{k}\"", self.op)),
        }
    }
    fn opt(&self, k: &str) -> Option<String> {
        self.s(k).ok()
    }
    fn list(&self, k: &str) -> Vec<String> {
        match self.fields.get(k) {
            Some(Json::Array(a)) => a
                .iter()
                .map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string()))
                .collect(),
            Some(Json::String(s)) => vec![s.clone()],
            Some(Json::Null) | None => vec![],
            Some(v) => vec![v.to_string()],
        }
    }
}

fn cmd_apply(cx: &Ctx, file: &str) -> Res<ExitCode> {
    let mut text = String::new();
    if file == "-" {
        std::io::stdin()
            .read_to_string(&mut text)
            .map_err(|e| e.to_string())?;
    } else {
        text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
    }
    let mut steps = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        let v: Json = serde_json::from_str(line).map_err(|e| format!("line {}: {e}", i + 1))?;
        let Json::Object(map) = v else {
            return Err(format!("line {}: want an object", i + 1));
        };
        let mut step = Step::default();
        for (k, v) in map {
            if k == "op" {
                step.op = v.as_str().unwrap_or_default().to_string();
            } else {
                step.fields.insert(k, v);
            }
        }
        steps.push((i + 1, step));
    }
    change(cx, &format!("apply {} step(s)", steps.len()), |ops| {
        for (line, st) in &steps {
            let at = |e: String| format!("line {line} ({}): {e}", st.op);
            let names = targets(ops, st.opt("note").as_deref(), st.opt("where").as_deref());
            match st.op.as_str() {
                "set" => {
                    let f = st.s("field").map_err(at)?;
                    for n in names.map_err(at)? {
                        ops.set(&n, &f, &st.list("values")).map_err(at)?;
                    }
                }
                "add" | "remove" => {
                    let f = st.s("field").map_err(at)?;
                    for n in names.map_err(at)? {
                        if st.op == "add" {
                            ops.add(&n, &f, &st.list("items")).map_err(at)?;
                        } else {
                            ops.remove(&n, &f, &st.list("items")).map_err(at)?;
                        }
                    }
                }
                "rename" => {
                    let alias = matches!(st.fields.get("alias"), Some(Json::Bool(true)));
                    ops.rename(&st.s("note").map_err(at)?, &st.s("to").map_err(at)?, alias)
                        .map_err(at)?;
                }
                "move" => {
                    let folder = st.s("folder").map_err(at)?;
                    for n in names.map_err(at)? {
                        ops.move_to(&n, &folder).map_err(at)?;
                    }
                }
                "new" => {
                    let mut fields = Vec::new();
                    if let Some(Json::Object(m)) = st.fields.get("set") {
                        for (k, v) in m {
                            let vals = match v {
                                Json::Array(a) => a
                                    .iter()
                                    .map(|x| x.as_str().unwrap_or_default().to_string())
                                    .collect(),
                                Json::String(s) if s.is_empty() => vec![],
                                Json::String(s) => vec![s.clone()],
                                other => vec![other.to_string()],
                            };
                            fields.push((k.clone(), vals));
                        }
                    }
                    ops.create(
                        &st.list("traits"),
                        &st.s("name").map_err(at)?,
                        &st.opt("in").unwrap_or_default(),
                        &fields,
                    )
                    .map_err(at)?;
                }
                "write" => {
                    let mode = if matches!(st.fields.get("append"), Some(Json::Bool(true))) {
                        lorewright_core::ops::Write::Append
                    } else {
                        lorewright_core::ops::Write::Replace
                    };
                    let section = st.opt("section");
                    if section.is_none()
                        && mode == lorewright_core::ops::Write::Replace
                        && !matches!(st.fields.get("whole"), Some(Json::Bool(true)))
                    {
                        return Err(at("say \"section\", \"append\": true or \"whole\": true".into()));
                    }
                    for n in names.map_err(at)? {
                        ops.write_text(&n, section.as_deref(), &st.s("text").map_err(at)?, mode)
                            .map_err(at)?;
                    }
                }
                "retype" => {
                    for n in names.map_err(at)? {
                        ops.retype(&n, &st.list("add"), &st.list("drop")).map_err(at)?;
                    }
                }
                other => {
                    return Err(at(format!(
                        "unknown op '{other}' (set, add, remove, rename, move, new, retype, write)"
                    )));
                }
            }
        }
        Ok(())
    })
}

// ---------- reads ----------

/// A note's index in the vault, found the way every command finds one.
fn note_index(vault: &Vault, name: &str) -> Res<usize> {
    let t = links(name)
        .first()
        .cloned()
        .unwrap_or_else(|| name.trim().to_string());
    if let Some(i) = vault.index_of(&t) {
        return Ok(i);
    }
    match vault.resolve(&t) {
        Some(Target::Note(i)) => Ok(i),
        _ => Err(format!("no note called '{t}'")),
    }
}

/// The note a finding is on, if it is on one.
fn f_note(vault: &Vault, f: &Finding) -> Option<usize> {
    vault.index_of(&f.rel)
}

fn find<'c>(cx: &'c Ctx, name: &str) -> Res<&'c Note> {
    let t = links(name)
        .first()
        .cloned()
        .unwrap_or_else(|| name.trim().to_string());
    if let Some(i) = cx.vault.index_of(&t) {
        return Ok(&cx.vault.notes[i]);
    }
    match cx.vault.resolve(&t) {
        Some(Target::Note(i)) => Ok(&cx.vault.notes[i]),
        _ => {
            let lower = t.to_lowercase();
            cx.vault
                .notes
                .iter()
                .find(|n| {
                    n.field("aliases")
                        .map(|a| list_items(a).iter().any(|x| x.to_lowercase() == lower))
                        .unwrap_or(false)
                })
                .ok_or_else(|| match cx.vault.suggest(&t) {
                    Some(s) => format!("no note called '{t}' (did you mean '{s}'?)"),
                    None => format!("no note called '{t}'"),
                })
        }
    }
}

fn field_json(raw: &str) -> Json {
    let raw = raw.trim();
    if raw.starts_with('[') || raw.starts_with('-') || raw.contains('\n') {
        json!(list_items(raw))
    } else {
        json!(lorewright_core::note::scalar(raw))
    }
}

fn field_text(raw: &str) -> String {
    match field_json(raw) {
        Json::Array(a) => a.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join("; "),
        Json::String(s) => s,
        v => v.to_string(),
    }
}

fn note_fields(n: &Note, only: &[String]) -> Vec<(String, String)> {
    if only.is_empty() {
        n.meta.clone()
    } else {
        only.iter()
            .map(|k| (k.clone(), n.field(k).unwrap_or("").to_string()))
            .collect()
    }
}

/// Headings in a body: (level, text, start line, line count).
use lorewright_core::ops::headings as outline;

fn section<'b>(body: &'b str, name: &str) -> Option<String> {
    let lines: Vec<&'b str> = body.lines().collect();
    let want = name.trim().trim_start_matches('#').trim().to_lowercase();
    outline(body)
        .into_iter()
        .find(|h| h.1.to_lowercase() == want)
        .map(|h| lines[h.2..h.2 + h.3].join("\n"))
}

fn cmd_get(cx: &Ctx, name: &str, fields: &[String], sec: Option<&str>, body: bool) -> Res<ExitCode> {
    let n = find(cx, name)?;
    let text = match sec {
        Some(s) => Some(section(&n.body, s).ok_or_else(|| format!("{}: no section '{s}'", n.stem))?),
        None if body => Some(n.body.trim().to_string()),
        None => None,
    };
    let fs = if sec.is_some() && fields.is_empty() {
        vec![]
    } else {
        note_fields(n, fields)
    };
    if cx.json {
        let mut o = json!({"name": n.stem, "path": n.rel, "traits": n.components});
        let mut m = serde_json::Map::new();
        for (k, v) in &fs {
            m.insert(k.clone(), field_json(v));
        }
        o["fields"] = Json::Object(m);
        if let Some(t) = text {
            o["text"] = json!(t);
        }
        println!("{o}");
    } else {
        if sec.is_none() || !fields.is_empty() {
            println!("{} ({})", n.stem, n.rel);
            for (k, v) in &fs {
                println!("{k}: {}", field_text(v));
            }
        }
        if let Some(t) = text {
            println!("{t}");
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_outline(cx: &Ctx, name: &str) -> Res<ExitCode> {
    let n = find(cx, name)?;
    let o = outline(&n.body);
    if cx.json {
        let v: Vec<Json> = o
            .iter()
            .map(|h| json!({"level": h.0, "heading": h.1, "line": h.2 + 1, "lines": h.3}))
            .collect();
        println!(
            "{}",
            json!({"name": n.stem, "path": n.rel, "lines": n.body.lines().count(), "headings": v})
        );
    } else {
        println!("{} ({} lines)", n.rel, n.body.lines().count());
        for h in o {
            println!("{}{} ({})", "  ".repeat(h.0.saturating_sub(1)), h.1, h.3);
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_context(cx: &Ctx, name: &str) -> Res<ExitCode> {
    let n = find(cx, name)?;
    let i = cx.vault.index_of(&n.rel).ok_or("note vanished")?;
    let mut out_links: Vec<String> = Vec::new();
    let mut missing: Vec<String> = Vec::new();
    for t in links(&n.body) {
        // A path-style link (`[[Races/Kyojin/Leonin/Leonin]]`) is listed by the note's name.
        let (t, list) = match cx.vault.resolve(&t) {
            Some(Target::Note(j)) => (cx.vault.notes[j].stem.clone(), &mut out_links),
            Some(_) => (t, &mut out_links),
            None => (t, &mut missing),
        };
        if !list.iter().any(|x| x.eq_ignore_ascii_case(&t)) {
            list.push(t);
        }
    }
    let back: Vec<String> = cx
        .vault
        .backlinks(i)
        .iter()
        .map(|&j| cx.vault.notes[j].stem.clone())
        .collect();
    let heads: Vec<String> = outline(&n.body)
        .into_iter()
        .map(|h| format!("{} {}", "#".repeat(h.0), h.1))
        .collect();
    let fields: Vec<(String, String)> = n
        .meta
        .iter()
        .filter(|(_, v)| !field_text(v).is_empty())
        .cloned()
        .collect();
    if cx.json {
        let mut m = serde_json::Map::new();
        for (k, v) in &fields {
            m.insert(k.clone(), field_json(v));
        }
        println!(
            "{}",
            json!({"name": n.stem, "path": n.rel, "traits": n.components, "fields": m, "headings": heads,
                   "links_out": out_links, "unwritten": missing, "linked_from": back})
        );
    } else {
        println!("{} ({}) [{}]", n.stem, n.rel, n.components.join(", "));
        for (k, v) in &fields {
            println!("{k}: {}", field_text(v));
        }
        println!("headings: {}", heads.join(" | "));
        println!("links out: {}", out_links.join(", "));
        if !missing.is_empty() {
            println!("unwritten: {}", missing.join(", "));
        }
        println!("linked from ({}): {}", back.len(), back.join(", "));
    }
    Ok(ExitCode::SUCCESS)
}

/// A `--select` column: a field, or one of the query's pseudo-fields (`name`, `path`, `traits`,
/// `tags`, `links`), which aren't frontmatter keys.
fn select_json(n: &Note, k: &str) -> Json {
    use lorewright_core::query::values;
    match k {
        "name" | "path" => json!(values(n, k).into_iter().next().unwrap_or_default()),
        "traits" | "components" | "tags" | "tag" | "links" => json!(values(n, k)),
        _ => field_json(n.field(k).unwrap_or("")),
    }
}

fn cmd_query(cx: &Ctx, expr: &str, select: &[String], count: bool, limit: usize) -> Res<ExitCode> {
    let ops = Ops::new(&cx.vault, cx.schema.as_ref(), "query");
    let mut hits = ops.query(expr)?;
    const PSEUDO: [&str; 8] = [
        "name",
        "path",
        "traits",
        "components",
        "tags",
        "tag",
        "links",
        "body",
    ];
    for k in select {
        if !PSEUDO.contains(&k.as_str()) && !hits.is_empty() && hits.iter().all(|n| n.field(k).is_none()) {
            eprintln!("note: none of the {} match(es) has a field '{k}'", hits.len());
        }
    }
    hits.sort_by_key(|n| n.stem.to_lowercase());
    let total = hits.len();
    if limit > 0 {
        hits.truncate(limit);
    }
    if count {
        println!(
            "{}",
            if cx.json {
                json!({"count": total}).to_string()
            } else {
                total.to_string()
            }
        );
        return Ok(ExitCode::SUCCESS);
    }
    if cx.json {
        let v: Vec<Json> = hits
            .iter()
            .map(|n| {
                let mut o = json!({"name": n.stem, "path": n.rel});
                for k in select {
                    o[k] = select_json(n, k);
                }
                o
            })
            .collect();
        println!("{}", Json::Array(v));
    } else {
        for n in &hits {
            if select.is_empty() {
                println!("{}", n.stem);
            } else {
                let cols: Vec<String> = select
                    .iter()
                    .map(|k| match select_json(n, k) {
                        Json::Array(a) => a.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join("; "),
                        Json::String(s) => s,
                        v => v.to_string(),
                    })
                    .collect();
                println!("{}\t{}", n.stem, cols.join("\t"));
            }
        }
        if !cx.quiet && limit > 0 && total > hits.len() {
            println!("... {} more", total - hits.len());
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_missing(cx: &Ctx, limit: usize) -> Res<ExitCode> {
    let mut counts: BTreeMap<String, (String, usize, Vec<String>)> = BTreeMap::new();
    for n in &cx.vault.notes {
        let fm: String = n
            .meta
            .iter()
            .map(|(_, v)| v.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let mut seen = Vec::new();
        for t in links(&n.body).into_iter().chain(links(&fm)) {
            if cx.vault.resolve(&t).is_some() || seen.contains(&t.to_lowercase()) {
                continue;
            }
            seen.push(t.to_lowercase());
            let e = counts
                .entry(t.to_lowercase())
                .or_insert_with(|| (t.clone(), 0, vec![]));
            e.1 += 1;
            if e.2.len() < 5 {
                e.2.push(n.stem.clone());
            }
        }
    }
    let mut v: Vec<_> = counts.into_values().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let total = v.len();
    v.truncate(limit);
    if cx.json {
        let o: Vec<Json> = v
            .iter()
            .map(|(t, c, from)| json!({"name": t, "links": c, "from": from}))
            .collect();
        println!("{}", json!({"total": total, "missing": o}));
    } else {
        for (t, c, from) in &v {
            println!("{c:>3}  {t}  <- {}", from.join(", "));
        }
        if !cx.quiet {
            println!("{total} unwritten link targets");
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_orphans(cx: &Ctx, only: &str) -> Res<ExitCode> {
    let v: Vec<&Note> = (0..cx.vault.notes.len())
        .filter(|&i| cx.vault.notes[i].rel.contains(only) && cx.vault.backlinks(i).is_empty())
        .map(|i| &cx.vault.notes[i])
        .collect();
    if cx.json {
        let o: Vec<Json> = v.iter().map(|n| json!({"name": n.stem, "path": n.rel})).collect();
        println!("{}", Json::Array(o));
    } else {
        for n in &v {
            println!("{}", n.rel);
        }
        if !cx.quiet {
            println!("{} orphans", v.len());
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// Unlinked mentions of note `i`; with `first`, only the first in each note that doesn't link `i`
/// anywhere yet.
fn mentions_of(
    vault: &lorewright_core::Vault,
    i: usize,
    first: bool,
    limit: usize,
) -> Vec<lorewright_core::search::Mention> {
    let all = lorewright_core::search::unlinked_mentions(vault, i, if first { usize::MAX } else { limit });
    if !first {
        return all;
    }
    // Linking by habit is for names, so "map" or "nature" in lower case is left alone.
    let all: Vec<_> = all
        .into_iter()
        .filter(|m| m.said.chars().next().is_some_and(char::is_uppercase))
        .collect();
    let mut done = std::collections::BTreeSet::new();
    all.into_iter()
        .filter(|m| {
            let n = &vault.notes[m.hit.note];
            let links_it = std::iter::once(n.body.as_str())
                .chain(n.meta.iter().map(|(_, val)| val.as_str()))
                .flat_map(lorewright_core::note::links)
                .any(|t| vault.resolve(&t) == Some(Target::Note(i)));
            !links_it && done.insert(m.hit.note)
        })
        .take(limit)
        .collect()
}

fn cmd_mentions_all(cx: &Ctx, first: bool, limit: usize) -> Res<ExitCode> {
    let v = &cx.vault;
    let mut rows: Vec<(usize, usize, usize)> = (0..v.notes.len())
        .filter_map(|i| {
            let found: Vec<_> = mentions_of(v, i, first, usize::MAX)
                .into_iter()
                .filter(|m| m.said.chars().next().is_some_and(char::is_uppercase))
                .collect();
            let notes: std::collections::BTreeSet<usize> = found.iter().map(|m| m.hit.note).collect();
            (!found.is_empty()).then_some((i, found.len(), notes.len()))
        })
        .collect();
    rows.sort_by_key(|&(i, n, _)| (std::cmp::Reverse(n), v.notes[i].stem.to_lowercase()));
    let total = rows.len();
    if cx.json {
        let o: Vec<Json> = rows
            .iter()
            .take(limit)
            .map(|&(i, n, k)| json!({"name": v.notes[i].stem, "path": v.notes[i].rel, "mentions": n, "notes": k}))
            .collect();
        println!("{}", json!({"total": total, "named": o}));
        return Ok(ExitCode::SUCCESS);
    }
    for &(i, n, k) in rows.iter().take(limit) {
        println!(
            "{n:>4}  {}  (in {k} note{})",
            v.notes[i].stem,
            if k == 1 { "" } else { "s" }
        );
    }
    if !cx.quiet {
        println!(
            "{total} notes named without a link{}; `lorewright mentions <note>` lists where",
            if total > limit {
                format!(" ({} more: --limit)", total - limit)
            } else {
                String::new()
            }
        );
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_mentions(cx: &Ctx, name: &str, link: bool, first: bool, limit: usize) -> Res<ExitCode> {
    let note = find(cx, name)?;
    let i = cx.vault.index_of(&note.rel).ok_or("note not found")?;
    let found = mentions_of(&cx.vault, i, first, limit);
    if link {
        let target = note.stem.clone();
        return change(cx, &format!("link mentions of {target}"), |ops| {
            for m in &found {
                let rel = cx.vault.notes[m.hit.note].rel.clone();
                ops.link_mention(&rel, m.hit.line, &m.said, &target)?;
            }
            Ok(())
        });
    }
    if cx.json {
        let o: Vec<Json> = found
            .iter()
            .map(|m| {
                let n = &cx.vault.notes[m.hit.note];
                json!({"name": n.stem, "path": n.rel, "line": m.hit.line, "said": m.said, "text": m.hit.text})
            })
            .collect();
        println!("{}", Json::Array(o));
    } else {
        for m in &found {
            let n = &cx.vault.notes[m.hit.note];
            println!("{}:{}  {}", n.stem, m.hit.line, m.hit.text);
        }
        if !cx.quiet {
            println!("{} unlinked mentions", found.len());
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_stats(cx: &Ctx) -> Res<ExitCode> {
    let mut traits: BTreeMap<String, usize> = BTreeMap::new();
    let mut status: BTreeMap<String, usize> = BTreeMap::new();
    let mut folders: BTreeMap<String, usize> = BTreeMap::new();
    for n in &cx.vault.notes {
        for c in &n.components {
            *traits.entry(c.clone()).or_default() += 1;
        }
        if n.components.is_empty() {
            *traits.entry("(none)".into()).or_default() += 1;
        }
        let s = n.field("status").map(field_text).unwrap_or_default();
        *status
            .entry(if s.is_empty() { "(none)".into() } else { s })
            .or_default() += 1;
        let top = n.rel.split('/').take(2).collect::<Vec<_>>();
        let folder = if top.len() > 1 {
            top[0].to_string()
        } else {
            "(root)".into()
        };
        *folders.entry(folder).or_default() += 1;
    }
    let errors = cx
        .schema
        .as_ref()
        .map(|s| lorewright_core::check::error_count(&check(&cx.vault, s)));
    if cx.json {
        println!(
            "{}",
            json!({"notes": cx.vault.notes.len(), "traits": traits, "status": status, "folders": folders, "errors": errors})
        );
    } else {
        println!(
            "{} notes, {} checker errors",
            cx.vault.notes.len(),
            errors.map(|e| e.to_string()).unwrap_or("?".into())
        );
        let line = |m: &BTreeMap<String, usize>| {
            let mut v: Vec<_> = m.iter().collect();
            v.sort_by(|a, b| b.1.cmp(a.1));
            v.iter()
                .map(|(k, c)| format!("{k} {c}"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        println!("traits: {}", line(&traits));
        println!("status: {}", line(&status));
        println!("folders: {}", line(&folders));
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_build(cx: &Ctx, steps: &[String], notes: &[String]) -> Res<ExitCode> {
    let want: Vec<&str> = steps.iter().map(String::as_str).collect();
    let mut ops = Ops::new(&cx.vault, cx.schema.as_ref(), "build");
    // Every step is a plugin's (the map plugin draws the maps), in one transaction.
    let base = lorewright_plugin::BuildCx {
        step: "",
        steps: &want,
        notes,
        dry_run: cx.dry_run,
    };
    let settings = lorewright_plugin::Settings::load(&cx.root)?;
    for p in plugins().enabled(&settings) {
        for s in p.build_steps() {
            let bcx = lorewright_plugin::BuildCx { step: s.name, ..base };
            if bcx.runs(&s) {
                for l in (s.run)(&bcx, &mut ops)? {
                    println!("{l}");
                }
            }
        }
    }
    let plan = ops.plan();
    let files: Vec<String> = plan.edits.iter().map(|e| e.rel.clone()).collect();
    if plan.is_empty() {
        println!("notes: up to date");
    } else if cx.dry_run {
        println!("notes: {} would change", files.len());
    } else {
        let journal = Journal::for_vault(&cx.root).map_err(|e| e.to_string())?;
        let gate = if cx.force { Gate::Warn } else { Gate::Block };
        plan.commit(gate, Some(&journal)).map_err(|e| e.to_string())?;
        println!("notes: {} updated", files.len());
    }
    if !cx.dry_run && (want.is_empty() || want.contains(&"scripts")) {
        for l in build_scripts(&cx.root)? {
            println!("{l}");
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// The vault's own steps, `[[step]]` in `.lorewright/build.toml`:
///
/// ```toml
/// [[step]]
/// name = "Export"
/// run = "python scripts/export.py"
/// ```
///
/// Run in its root, in order, after the plugins' steps. Stops at the first failure.
fn build_scripts(root: &std::path::Path) -> Res<Vec<String>> {
    #[derive(serde::Deserialize, Default)]
    struct Config {
        #[serde(default, rename = "step")]
        steps: Vec<Step>,
    }
    #[derive(serde::Deserialize)]
    struct Step {
        name: String,
        run: String,
    }
    let p = root.join(".lorewright/build.toml");
    let cfg: Config = match std::fs::read_to_string(&p) {
        Ok(t) => toml::from_str(&t).map_err(|e| format!("{}: {e}", p.display()))?,
        Err(_) => Config::default(),
    };
    let mut lines = Vec::new();
    for s in cfg.steps {
        let (sh, flag) = if cfg!(windows) {
            ("cmd", "/C")
        } else {
            ("sh", "-c")
        };
        let st = std::process::Command::new(sh)
            .arg(flag)
            .arg(&s.run)
            .current_dir(root)
            .status()
            .map_err(|e| format!("{}: {e}", s.name))?;
        if !st.success() {
            return Err(format!("step '{}' failed ({st})", s.name));
        }
        lines.push(format!("{}: ok", s.name));
    }
    Ok(lines)
}

fn cmd_settings(cx: &Ctx, only: Option<&str>, set: &[String], reset: bool) -> Res<ExitCode> {
    use lorewright_plugin::config;
    let all = plugins();
    let switches = lorewright_plugin::Settings::load(&cx.root)?;
    if !set.is_empty() || reset {
        let id = only.ok_or("name the plugin: lorewright settings <plugin> --set key=value")?;
        let p = all.get(id).ok_or_else(|| format!("no plugin called '{id}'"))?;
        let schema = p.settings();
        if reset {
            if !cx.dry_run {
                config::reset(&cx.root, id)?;
            }
            println!("{id}: back to its defaults");
        }
        for kv in set {
            let (k, v) = kv
                .split_once('=')
                .ok_or_else(|| format!("'{kv}': write key=value"))?;
            if cx.dry_run {
                let s = schema
                    .iter()
                    .find(|s| s.key == k.trim())
                    .ok_or_else(|| format!("{id} has no setting '{}'", k.trim()))?;
                println!("{id}.{} would be {}", k.trim(), s.kind.check(v)?);
            } else {
                let stored = config::set(&cx.root, id, &schema, k.trim(), v)?;
                println!("{id}.{} = {stored}", k.trim());
            }
        }
        return Ok(ExitCode::SUCCESS);
    }
    let mut out = Vec::new();
    for p in all.all() {
        let info = p.info();
        if only.is_some_and(|o| o != info.id) || p.settings().is_empty() {
            continue;
        }
        let values = config::load(&cx.root, info.id)?;
        let rows: Vec<_> = p
            .settings()
            .into_iter()
            .map(|s| {
                let v = values.get(s.key).cloned();
                (s, v)
            })
            .collect();
        out.push((info, switches.is_on(&info), rows));
    }
    if cx.json {
        let o: Vec<Json> = out
            .iter()
            .map(|(i, on, rows)| {
                let r: Vec<Json> = rows
                    .iter()
                    .map(|(s, v)| {
                        let choices = match s.kind {
                            lorewright_plugin::SettingKind::Choice(c) => c.to_vec(),
                            _ => Vec::new(),
                        };
                        json!({"key": s.key, "label": s.label, "help": s.help, "kind": s.kind.word(),
                               "choices": choices, "default": s.default,
                               "value": v.clone().unwrap_or_else(|| s.default.to_string()), "set": v.is_some()})
                    })
                    .collect();
                json!({"plugin": i.id, "on": on, "settings": r})
            })
            .collect();
        println!("{}", json!({"plugins": o}));
        return Ok(ExitCode::SUCCESS);
    }
    if out.is_empty() {
        println!(
            "{}",
            match only {
                Some(id) => format!("{id} has no settings"),
                None => "no plugin has settings".into(),
            }
        );
    }
    for (i, on, rows) in &out {
        println!("{}{}", i.id, if *on { "" } else { " (off)" });
        for (s, v) in rows {
            let shown = match v {
                Some(v) => v.clone(),
                None => format!("{} (default)", s.default),
            };
            println!("  {:<14} {:<18} {}", s.key, shown, s.help);
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_callouts(cx: &Ctx, css: bool) -> Res<ExitCode> {
    let list = lorewright_plugin::callouts();
    if css {
        print!("{}", lorewright_plugin::obsidian_css(&list));
    } else if cx.json {
        let o: Vec<Json> = list
            .iter()
            .map(|c| json!({"name": c.name, "label": c.label, "colour": c.colour, "icon": c.icon, "about": c.about}))
            .collect();
        println!("{}", json!({"callouts": o}));
    } else {
        for c in &list {
            println!("[!{:<9}] {:<14} {}", c.name, c.label, c.about);
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_plugins(cx: &Ctx, on: &[String], off: &[String]) -> Res<ExitCode> {
    let all = plugins();
    let mut settings = lorewright_plugin::Settings::load(&cx.root)?;
    let mut said = Vec::new();
    for id in on {
        all.get(id).ok_or_else(|| format!("no plugin called '{id}'"))?;
        let also = all.switch_on(&mut settings, id);
        if !also.is_empty() {
            said.push(format!("{id} needs {}: switched on too", also.join(", ")));
        }
    }
    for id in off {
        let p = all.get(id).ok_or_else(|| format!("no plugin called '{id}'"))?;
        settings.set(&p.info(), false);
        let held: Vec<&str> = all
            .needed_by(id)
            .into_iter()
            .filter(|d| all.get(d).is_some_and(|q| settings.is_on(&q.info())))
            .collect();
        if !held.is_empty() {
            let verb = if held.len() == 1 { "needs" } else { "need" };
            said.push(format!("{} {verb} {id}, so off while it is", held.join(", ")));
        }
    }
    if !(on.is_empty() && off.is_empty()) && !cx.dry_run {
        settings.save(&cx.root)?;
    }
    let rows: Vec<_> = all
        .all()
        .iter()
        .map(|p| (p.info(), all.runs(&settings, p.info().id)))
        .collect();
    if cx.json {
        let o: Vec<Json> = rows
            .iter()
            .map(|(i, on)| json!({"id": i.id, "name": i.name, "kind": i.kind.name(), "on": on, "experimental": i.experimental,
                "requires": all.get(i.id).map(|p| p.requires().to_vec()).unwrap_or_default(),
                "waiting_for": all.needs_missing(&settings, i.id), "about": i.about}))
            .collect();
        println!("{}", json!({"plugins": o}));
    } else {
        for (i, on) in &rows {
            println!(
                "{:<4} {:<14} {:<6} {}",
                if *on { "on" } else { "off" },
                i.id,
                i.kind.name(),
                {
                    let mut about = i.about.to_string();
                    if i.experimental {
                        about = format!("(experimental) {about}");
                    }
                    let missing = all.needs_missing(&settings, i.id);
                    if settings.is_on(i) && !missing.is_empty() {
                        about = format!("(waiting for {}) {about}", missing.join(", "));
                    }
                    about
                }
            );
        }
        for l in &said {
            println!("note: {l}");
        }
        for l in all.order_problems() {
            println!("note: {l}");
        }
        for p in all.enabled(&settings) {
            for c in p.commands() {
                println!("     lorewright {:<10} {}", c.name, c.about);
            }
            for s in p.build_steps() {
                let parts = if s.parts.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", s.parts.join(", "))
                };
                println!("     build step {:<10} {}{parts}", s.name, s.about);
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_hooks(cx: &Ctx) -> Res<ExitCode> {
    use lorewright_core::hook::{self, Kind};
    let all = plugins();
    let settings = lorewright_plugin::Settings::load(&cx.root)?;
    let order: Vec<&str> = all.enabled(&settings).map(|p| p.info().id).collect();
    let rows: Vec<(&hook::Point, Vec<String>)> = hook::POINTS
        .iter()
        .map(|p| {
            let who = if p.kind == Kind::Collect {
                Vec::new()
            } else {
                hook::at(p.name).iter().map(|h| h.plugin.to_string()).collect()
            };
            (p, who)
        })
        .collect();
    let trouble = hook::troubles();
    if cx.json {
        let points: Vec<Json> = rows
            .iter()
            .map(|(p, who)| json!({"point": p.name, "kind": p.kind.word(), "about": p.about, "plugins": who}))
            .collect();
        let t: Vec<Json> = trouble
            .iter()
            .map(|t| json!({"point": t.point, "plugin": t.plugin, "what": t.what}))
            .collect();
        println!(
            "{}",
            json!({"order": order, "points": points, "problems": all.order_problems(), "trouble": t})
        );
        return Ok(ExitCode::SUCCESS);
    }
    println!("Plugins run in this order: {}", order.join(", "));
    for l in all.order_problems() {
        println!("note: {l}");
    }
    for (p, who) in &rows {
        let by = match p.kind {
            Kind::Collect => "every plugin, in the order above".to_string(),
            _ if who.is_empty() => "nobody yet".to_string(),
            _ => who.join(" -> "),
        };
        println!(
            "{:<18} {:<8} {}\n{:<27}{}",
            p.name,
            p.kind.word(),
            p.about,
            "",
            by
        );
    }
    for t in &trouble {
        println!("trouble at {}: {} {}", t.point, t.plugin, t.what);
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_rules(cx: &Ctx) -> Res<ExitCode> {
    use lorewright_core::check::{Level, levels, rules, slug};
    let set = levels(&cx.root)?;
    let rows: Vec<_> = rules()
        .iter()
        .map(|r| {
            let id = slug(r.kind());
            let level = set.get(&id).copied().unwrap_or(r.default_level());
            (id, r.kind(), level, set.contains_key(&slug(r.kind())))
        })
        .collect();
    let name = |l: Level| match l {
        Level::Off => "off",
        Level::Warning => "warning",
        Level::Error => "error",
    };
    if cx.json {
        let o: Vec<Json> = rows
            .iter()
            .map(|(id, kind, l, set)| json!({"id": id, "kind": kind, "level": name(*l), "set_by_vault": set}))
            .collect();
        println!("{}", json!({"rules": o}));
    } else {
        for (id, _, l, set) in &rows {
            println!(
                "{:<26} {}{}",
                id,
                name(*l),
                if *set { " (set in rules.toml)" } else { "" }
            );
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_check(cx: &Ctx, summary: bool, only: &str) -> Res<ExitCode> {
    let schema = cx
        .schema
        .as_ref()
        .ok_or("no .types/ folder: nothing to check against")?;
    let findings = check(&cx.vault, schema);
    let mut total = 0;
    let mut out = serde_json::Map::new();
    for kind in lorewright_core::check::order() {
        let items: Vec<_> = findings
            .get(kind)
            .into_iter()
            .flatten()
            .filter(|f| f.rel.contains(only))
            .collect();
        total += items.len();
        if items.is_empty() {
            continue;
        }
        if cx.json {
            out.insert(
                kind.to_string(),
                json!(
                    items
                        .iter()
                        .map(|f| {
                            json!({
                                "id": f.id(kind),
                                "path": f.rel,
                                "message": f.message,
                                "fixers": lorewright_core::action::for_finding(f).iter().map(|a| a.id).collect::<Vec<_>>(),
                            })
                        })
                        .collect::<Vec<_>>()
                ),
            );
            continue;
        }
        println!("\n## {kind} ({})", items.len());
        if summary {
            continue;
        }
        for f in items {
            println!("- {}: {}", f.rel, f.message);
        }
    }
    if cx.json {
        println!("{}", json!({"total": total, "findings": out}));
    } else {
        let typed = cx.vault.notes.iter().filter(|n| !n.components.is_empty()).count();
        println!(
            "\n{} notes, {typed} with components, {total} findings",
            cx.vault.notes.len()
        );
    }
    Ok(if total > 0 {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

/// `check --profile`: where a full check spends its time.
fn cmd_check_profile(cx: &Ctx) -> Res<ExitCode> {
    use std::time::Instant;
    let t = Instant::now();
    let vault = Vault::open(&cx.root).map_err(|e| e.to_string())?;
    let load = t.elapsed();
    let t = Instant::now();
    let schema = Schema::load(&cx.root.join(".types"))?;
    let types = t.elapsed();
    let levels = check::levels(&cx.root).unwrap_or_default();
    let t = Instant::now();
    let (_, mut times) = check::run_timed(&check::rules(), &levels, &vault, &schema);
    let total = t.elapsed();
    times.sort_by_key(|t| std::cmp::Reverse(t.took));
    let ms = |d: std::time::Duration| d.as_secs_f64() * 1000.0;
    if cx.json {
        let parts: Vec<Json> = times
            .iter()
            .map(|t| json!({"part": t.part, "ms": ms(t.took), "found": t.found}))
            .collect();
        println!(
            "{}",
            json!({"notes": vault.notes.len(), "load_ms": ms(load), "types_ms": ms(types), "check_ms": ms(total), "parts": parts})
        );
    } else {
        println!("{} notes", vault.notes.len());
        println!("{:>9.1} ms  read the vault", ms(load));
        println!("{:>9.1} ms  read .types", ms(types));
        println!("{:>9.1} ms  check, of which:", ms(total));
        for t in &times {
            println!("{:>12.1} ms  {} ({} found)", ms(t.took), t.part, t.found);
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn view_query(cx: &Ctx, name: &str) -> Res<String> {
    lorewright_core::views::load(&cx.root)
        .into_iter()
        .find(|v| v.name.eq_ignore_ascii_case(name))
        .map(|v| v.query)
        .ok_or_else(|| format!("no saved view called {name:?} (see `lorewright views list`)"))
}

/// "x,y" as map fractions.
fn xy(s: &str) -> Res<[f64; 2]> {
    let v: Vec<f64> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    (v.len() == 2 && v.iter().all(|c| (0.0..=1.0).contains(c)))
        .then(|| [v[0], v[1]])
        .ok_or(format!("expected x,y as fractions of the map (0 to 1): {s}"))
}

/// The map of `place`, or the world map.
fn pick_map(cx: &Ctx, place: Option<&str>) -> Res<lorewright_map::atlas::MapInfo> {
    let atlas = lorewright_map::atlas::Atlas::load(&cx.root);
    let i = match place {
        Some(p) => atlas.of_place(p).ok_or(format!("{p} has no map of its own"))?,
        None => 0,
    };
    atlas.maps.get(i).cloned().ok_or("this vault has no map".into())
}

fn cmd_maps(cx: &Ctx, action: MapCmd) -> Res<ExitCode> {
    use lorewright_map::{atlas, fill, map};
    let rel = |p: &std::path::Path| {
        p.strip_prefix(&cx.root)
            .unwrap_or(p)
            .to_string_lossy()
            .replace('\\', "/")
    };
    match action {
        MapCmd::List => {
            let a = atlas::Atlas::load(&cx.root);
            if cx.json {
                let out: Vec<Json> = a
                    .maps
                    .iter()
                    .map(|m| {
                        json!({"name": m.name, "of": m.of, "data": rel(&m.data), "image": rel(&m.image),
                               "parent": m.parent.map(|p| a.maps[p].name.clone()), "places": m.names.len()})
                    })
                    .collect();
                println!("{}", Json::Array(out));
            } else {
                fn show(a: &atlas::Atlas, i: usize, depth: usize, rel: &dyn Fn(&std::path::Path) -> String) {
                    let m = &a.maps[i];
                    println!(
                        "{}{}  ({} places, {})",
                        "  ".repeat(depth),
                        m.name,
                        m.names.len(),
                        rel(&m.data)
                    );
                    for c in a.children(i) {
                        show(a, c, depth + 1, rel);
                    }
                }
                if !a.maps.is_empty() {
                    show(&a, 0, 0, &rel);
                }
            }
        }
        MapCmd::New { place, picture } => {
            if !matches!(
                cx.vault.resolve(&place),
                Some(lorewright_core::vault::Target::Note(_))
            ) {
                return Err(format!("no note called {place}: make the note first"));
            }
            if cx.dry_run {
                println!(
                    "would copy {} and write {}",
                    picture.display(),
                    rel(&atlas::file_for(&cx.root, &place))
                );
                return Ok(ExitCode::SUCCESS);
            }
            let data = atlas::create(&cx.root, &place, &picture)?;
            println!("{place} has a map: {}", rel(&data));
        }
        MapCmd::Place {
            map: of,
            name,
            at,
            near,
        } => {
            let m = pick_map(cx, Some(&of))?;
            let at = match at {
                Some(a) => {
                    let a = xy(&a)?;
                    let mut feats = map::load(&m.data)?;
                    if let Some(f) = feats.get(&name) {
                        return Err(format!("{name} is already on {of}'s map, at {:?}", f.label_at()));
                    }
                    feats.insert(name.clone(), map::Feature::Point { at: a });
                    if !cx.dry_run {
                        map::save(&m.data, &feats)?;
                    }
                    a
                }
                None if cx.dry_run => {
                    let feats = map::load(&m.data)?;
                    let img = lorewright_map::trace::open(&m.image).ok();
                    let near = near.as_deref().map(xy).transpose()?.unwrap_or([0.5, 0.5]);
                    atlas::free_spot(&feats, img.as_ref(), near, 0.04)
                }
                None => {
                    let near = near.as_deref().map(xy).transpose()?;
                    atlas::place_new(&cx.root, &of, &name, near)?
                }
            };
            println!(
                "{name} on {of}'s map at {:.4},{:.4}{}",
                at[0],
                at[1],
                if cx.dry_run { " (dry run)" } else { "" }
            );
        }
        MapCmd::Find { name } => {
            let a = atlas::Atlas::load(&cx.root);
            let mut out = Vec::new();
            for i in a.holding(&name) {
                let feats = map::load(&a.maps[i].data)?;
                if let Some(f) = feats.get(&name) {
                    let at = f.label_at();
                    out.push(json!({"map": a.maps[i].name, "at": [at[0], at[1]]}));
                    if !cx.json {
                        println!("{}: {:.4},{:.4}", a.maps[i].name, at[0], at[1]);
                    }
                }
            }
            if let Some(i) = a.of_place(&name)
                && !cx.json
            {
                println!("has its own map: {}", rel(&a.maps[i].data));
            }
            if cx.json {
                println!(
                    "{}",
                    json!({"on": out, "own_map": a.of_place(&name).map(|i| rel(&a.maps[i].data))})
                );
            } else if out.is_empty() && a.of_place(&name).is_none() {
                println!("{name} is on no map");
            }
        }
        MapCmd::Fill {
            at,
            map: of,
            spread,
            save,
        } => {
            let m = pick_map(cx, of.as_deref())?;
            let img = lorewright_map::trace::open(&m.image)?;
            let f = fill::fill(&img, xy(&at)?, spread, 0.35)?;
            if let Some(name) = save {
                let mut feats = map::load(&m.data)?;
                let label = feats.get(&name).and_then(|f| match f {
                    map::Feature::Area { label, .. } | map::Feature::Line { label, .. } => *label,
                    _ => None,
                });
                feats.insert(
                    name.clone(),
                    map::Feature::Area {
                        parts: vec![f.corners.clone()],
                        label,
                    },
                );
                if !cx.dry_run {
                    map::save(&m.data, &feats)?;
                }
                println!(
                    "{name}: {} corners, {:.1}% of the map{}",
                    f.corners.len(),
                    f.share * 100.,
                    if cx.dry_run { " (dry run)" } else { "" }
                );
            } else {
                println!("{}", serde_json::to_string(&f.corners).unwrap());
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_views(cx: &Ctx, action: ViewCmd) -> Res<ExitCode> {
    use lorewright_core::browse;
    use lorewright_core::views::{self, View};
    let mut all = views::load(&cx.root);
    match action {
        ViewCmd::List => {
            if cx.json {
                let v: Vec<Json> = all
                    .iter()
                    .map(|v| json!({"name": v.name, "query": v.query}))
                    .collect();
                println!("{}", Json::Array(v));
            } else if all.is_empty() {
                println!("no saved views");
            } else {
                for v in &all {
                    println!("{}\t{}", v.name, v.query);
                }
            }
        }
        ViewCmd::Run { name, select, limit } => {
            let v = all
                .iter()
                .find(|v| v.name.eq_ignore_ascii_case(&name))
                .ok_or_else(|| format!("no saved view called {name:?}"))?;
            let Some(state) = &v.state else {
                return cmd_query(cx, &v.query, &select, false, limit);
            };
            // A view made in the browser: run it the way the browser does, so the order matches.
            let config = browse::Config::load(&cx.root);
            let bcx = browse::Ctx::new(&cx.vault.notes, cx.schema.as_ref(), &config);
            let out = browse::run(&bcx, state);
            if let Some(e) = out.errors.values().next() {
                return Err(e.clone());
            }
            let mut hits = out.results;
            if limit > 0 {
                hits.truncate(limit);
            }
            if cx.json {
                let v: Vec<Json> = hits
                    .iter()
                    .map(|&i| {
                        let n = &cx.vault.notes[i];
                        let mut o = json!({"name": n.stem, "path": n.rel});
                        for k in &select {
                            o[k] = field_json(n.field(k).unwrap_or(""));
                        }
                        o
                    })
                    .collect();
                println!("{}", Json::Array(v));
            } else {
                for &i in &hits {
                    let n = &cx.vault.notes[i];
                    let extra: Vec<String> = select.iter().map(|k| browse::cell(n, k)).collect();
                    if extra.is_empty() {
                        println!("{}", n.stem);
                    } else {
                        println!("{}\t{}", n.stem, extra.join("\t"));
                    }
                }
            }
        }
        ViewCmd::Save { name, query } => {
            lorewright_core::query::parse(&query)?;
            let view = View {
                name: name.clone(),
                query,
                state: None,
            };
            match all.iter_mut().find(|v| v.name.eq_ignore_ascii_case(&name)) {
                Some(v) => *v = view,
                None => all.push(view),
            }
            if !cx.dry_run {
                views::save(&cx.root, &all)?;
            }
            if !cx.quiet {
                println!("saved view {name:?}");
            }
        }
        ViewCmd::Rm { name } => {
            let before = all.len();
            all.retain(|v| !v.name.eq_ignore_ascii_case(&name));
            if all.len() == before {
                return Err(format!("no saved view called {name:?}"));
            }
            if !cx.dry_run {
                views::save(&cx.root, &all)?;
            }
            if !cx.quiet {
                println!("deleted view {name:?}");
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// "x,y" map fractions.
fn point(s: &str) -> Result<[f64; 2], String> {
    let (x, y) = s.split_once(',').ok_or(format!("a point is \"x,y\": {s}"))?;
    let f = |v: &str| {
        v.trim()
            .parse::<f64>()
            .map_err(|_| format!("a point is \"x,y\": {s}"))
    };
    Ok([f(x)?, f(y)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn global_options_after_a_plugin_command_are_lifted() {
        let mut cli = Cli::parse_from([
            "lorewright",
            "kin",
            "Esk",
            "--json",
            "--root=/v",
            "--up",
            "1",
            "-q",
        ]);
        lift_globals(&mut cli);
        assert!(cli.json && cli.quiet && !cli.dry_run);
        assert_eq!(cli.root, PathBuf::from("/v"));
        let Cmd::Plugin(words) = &cli.cmd else {
            panic!("kin is a plugin's command")
        };
        assert_eq!(words, &["kin", "Esk", "--up", "1"]);
    }
}

/// The plugin switches of the vault at `root`, or the defaults when it has none (or isn't one).
fn settings_or_default(root: &std::path::Path) -> lorewright_plugin::Settings {
    lorewright_plugin::Settings::load(root).unwrap_or_default()
}

fn catalogue(cli: &Cli, generic: bool) -> Vec<agents::Entry> {
    use clap::CommandFactory;
    let settings = if generic {
        lorewright_plugin::Settings::default()
    } else {
        settings_or_default(&cli.root)
    };
    let all = if generic {
        lorewright_plugin::Plugins::new(lorewright_registry::built_in())
    } else {
        plugins()
    };
    let built_in: Vec<&str> = lorewright_registry::built_in()
        .iter()
        .map(|p| p.info().id)
        .collect();
    let mut list = agents::catalogue(&Cli::command(), &all, &settings, &|id| !built_in.contains(&id));
    if generic {
        list.retain(|e| e.on);
    }
    list
}

fn cmd_commands(cli: &Cli, name: &[String]) -> Res<ExitCode> {
    use clap::CommandFactory;
    let list = catalogue(cli, false);
    if !name.is_empty() {
        let want = name.join(" ");
        let found: Vec<&agents::Entry> = list
            .iter()
            .filter(|e| e.name == want || e.name.starts_with(&format!("{want} ")))
            .collect();
        if found.is_empty() {
            let names: Vec<&str> = list.iter().map(|e| e.name.as_str()).collect();
            let near = names
                .iter()
                .min_by_key(|n| agents::distance(n, &want))
                .map(|n| format!(" (did you mean '{n}'?)"))
                .unwrap_or_default();
            return Err(format!(
                "no command '{want}'{near}: `lorewright commands` lists them"
            ));
        }
        if cli.json {
            let v: Vec<Json> = found.iter().map(|e| agents::to_json(e)).collect();
            println!(
                "{}",
                if v.len() == 1 {
                    v[0].clone()
                } else {
                    Json::Array(v)
                }
            );
        } else {
            let text: Vec<String> = found.iter().map(|e| agents::full_text(e)).collect();
            print!("{}", text.join("\n"));
        }
        return Ok(ExitCode::SUCCESS);
    }
    if cli.json {
        let globals: Vec<Json> = agents::global_options(&Cli::command())
            .iter()
            .map(|a| json!({"name": a.name, "kind": a.kind, "value": a.value, "help": a.help, "default": a.default}))
            .collect();
        println!(
            "{}",
            json!({
                "program": "lorewright",
                "version": env!("CARGO_PKG_VERSION"),
                "global_options": globals,
                "effects": {
                    "read": "changes nothing",
                    "write": "changes notes in the vault: checked first, refused (exit 1) if it adds checker errors, journalled so `lorewright undo` takes it back; --dry-run prints the diff instead",
                    "files": "writes files outside the notes (an export, a website, a handout)",
                    "git": "commits, pulls or pushes the vault's git repository",
                    "computer": "installs or removes extensions on this computer",
                },
                "exit_codes": {"0": "done", "1": "a change was refused, or check found errors", "2": "the command failed: the message is on stderr (as {\"error\": ...} with --json)"},
                "commands": list.iter().map(agents::to_json).collect::<Vec<_>>(),
            })
        );
    } else {
        print!("{}", agents::text_list(&list));
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_agents(
    cli: &Cli,
    write: bool,
    targets: &[String],
    out: Option<&std::path::Path>,
    generic: bool,
) -> Res<ExitCode> {
    use clap::CommandFactory;
    let list = catalogue(cli, generic);
    let vault = (!generic).then(|| agents::vault_name(&cli.root)).flatten();
    let skill = agents::skill_md(&list, vault.as_deref());
    let reference = agents::reference_md(&list, &agents::global_options(&Cli::command()));
    let files: Vec<(PathBuf, String)> = if let Some(dir) = out {
        vec![
            (dir.join("SKILL.md"), skill.clone()),
            (dir.join("reference.md"), reference.clone()),
        ]
    } else if write {
        if !cli.root.join("docs").is_dir() && !generic {
            return Err(format!(
                "{} has no docs/ folder: run this from the vault's root, or pass --root",
                cli.root.display()
            ));
        }
        let targets: Vec<String> = if targets.is_empty() {
            agents::TARGETS.iter().map(|t| t.to_string()).collect()
        } else {
            targets.iter().map(|t| t.trim().to_lowercase()).collect()
        };
        if let Some(bad) = targets.iter().find(|t| !agents::TARGETS.contains(&t.as_str())) {
            return Err(format!("no agent '{bad}': claude, codex or gemini"));
        }
        let read = |rel: &str| std::fs::read_to_string(cli.root.join(rel)).ok();
        agents::files_for(&targets, &skill, &reference, &read)
            .into_iter()
            .map(|(rel, text)| (cli.root.join(rel), text))
            .collect()
    } else {
        print!("{skill}");
        return Ok(ExitCode::SUCCESS);
    };
    let mut written = Vec::new();
    for (path, text) in &files {
        let same = std::fs::read_to_string(path).ok().as_deref() == Some(text.as_str());
        if !cli.dry_run && !same {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            }
            std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        let shown = path
            .strip_prefix(&cli.root)
            .unwrap_or(path)
            .display()
            .to_string()
            .replace('\\', "/");
        written.push((
            shown,
            if same {
                "unchanged"
            } else if cli.dry_run {
                "would write"
            } else {
                "written"
            },
        ));
    }
    if cli.json {
        let v: Vec<Json> = written
            .iter()
            .map(|(p, s)| json!({"path": p, "status": s}))
            .collect();
        println!("{}", Json::Array(v));
    } else {
        for (p, s) in &written {
            println!("{s:<11} {p}");
        }
    }
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod agent_tests {
    use super::*;
    use clap::CommandFactory;

    fn generic() -> Vec<agents::Entry> {
        let cli = Cli::try_parse_from(["lorewright", "commands"]).unwrap();
        catalogue(&cli, true)
    }

    /// An agent learns the CLI from its help, so every command must explain its arguments and
    /// show how it is used.
    #[test]
    fn every_command_explains_itself() {
        let mut missing = Vec::new();
        for e in generic() {
            if e.summary.is_empty() {
                missing.push(format!("{}: no summary", e.name));
            }
            if e.source == "built-in" {
                for a in &e.args {
                    if a.help.trim().is_empty() {
                        missing.push(format!("{}: {} has no help", e.name, a.name));
                    }
                }
                let trivial = e.args.is_empty()
                    || e.name.starts_with("extension ")
                    || e.name.starts_with("maps ")
                    || e.name.starts_with("views ");
                if e.examples.is_empty() && !trivial {
                    missing.push(format!("{}: no examples", e.name));
                }
            } else if e.details.is_empty() || e.examples.is_empty() {
                missing.push(format!("{} ({}): no help or no examples", e.name, e.source));
            }
        }
        assert!(missing.is_empty(), "{}", missing.join("\n"));
    }

    /// `skills/lorewright/` in the repository is the skill for any vault, written by
    /// `lorewright agents --generic --out skills/lorewright`. Run the tests with
    /// `LOREWRIGHT_BLESS=1` to rewrite it after changing a command.
    #[test]
    fn shipped_skill_is_up_to_date() {
        let list = generic();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills/lorewright");
        let want = [
            ("SKILL.md", agents::skill_md(&list, None)),
            (
                "reference.md",
                agents::reference_md(&list, &agents::global_options(&Cli::command())),
            ),
        ];
        for (file, text) in want {
            let path = dir.join(file);
            if std::env::var_os("LOREWRIGHT_BLESS").is_some() {
                std::fs::create_dir_all(&dir).unwrap();
                std::fs::write(&path, &text).unwrap();
                continue;
            }
            let have = std::fs::read_to_string(&path)
                .unwrap_or_default()
                .replace("\r\n", "\n");
            assert!(
                have == text,
                "{} is out of date: run `LOREWRIGHT_BLESS=1 cargo test -p lorewright shipped_skill`",
                path.display()
            );
        }
    }
}
