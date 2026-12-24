//! The `lorewright` command line. Every command reads or changes the vault through the same core
//! the app uses. Changes are planned in memory, checked, and written in one go (or not at all);
//! each one lands in the journal, so `lorewright undo` takes it back.
//!
//! Built for scripts and AI agents as much as people: narrow reads (`get --fields`, `--section`,
//! `outline`, `query --select`), bulk edits (`--where`), batches (`apply`), `--json` and `--dry-run`.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

mod agents;
mod find;
mod package;
mod part;
mod root;
mod words;

use find::{Ask, cmd_query, limit, print_names, say_doubts};
use part::Part;

use clap::{Parser, Subcommand};
use lorewright_core::fm::list_items;
use lorewright_core::mdlink::md_links;
use lorewright_core::misspelt::misspelt_mentions;
use lorewright_core::note::{Note, links, wikilinks};
use lorewright_core::ops::Ops;
use lorewright_core::search::{AllNames, Mention, all_unlinked_mentions, unlinked_mentions_in};
use lorewright_core::vault::Target;
use lorewright_core::{Gate, Journal, Schema, Vault, check};
use serde_json::{Value as Json, json};

#[derive(Parser)]
#[command(
    name = "lorewright",
    version,
    about = "Typed Markdown vault tools",
    long_about = "Typed Markdown vault tools: read, find, link, check and change the notes of a Lorewright vault.\n\nStart here (people and AI agents alike): `lorewright commands` lists every command with one line each, `lorewright <command> --help` explains one with examples, and `lorewright commands --json` gives all of it machine-readably. `lorewright agents --write` puts a skill for Claude, Codex and Gemini into the vault."
)]
struct Cli {
    /// The vault's folder: it holds .types/, and the notes in docs/ or, without one, anywhere in it.
    #[arg(long, global = true, default_value = ".", value_name = "path")]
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
enum Cmd {
    /// Every command this vault has (built-in and plugins'), one line each; with --json,
    /// each one's usage, arguments, defaults, examples and what it changes. The place for an AI
    /// agent (or a script) to start.
    #[command(
        after_help = "Examples:\n  lorewright commands\n  lorewright commands --json\n  lorewright commands get --json\n  lorewright commands timeline"
    )]
    Commands {
        /// Only this command (`get`, `maps place`), in full, or a group's (`graph`, `timeline`), a line each.
        name: Vec<String>,
    },
    /// Create a vault: a few traits in .types/, and for a wiki the worldbuilding plugins switched off.
    /// The folder may hold notes already, in docs/ or at its top level; they stay where they are.
    #[command(
        after_help = "Presets:\n  lore  character, event, faction, house, region, settlement\n  wiki  page, decision, guide, for documentation and notes on software\n\nExamples:\n  lorewright init\n  lorewright init --preset wiki --type page\n  lorewright --root ../handbook init --preset wiki --dry-run"
    )]
    Init {
        /// The preset: lore or wiki.
        #[arg(long, default_value = "lore", value_name = "lore|wiki")]
        preset: String,
        /// Give this trait to every note that has none (`lorewright undo` takes it back).
        #[arg(long = "type", value_name = "trait")]
        type_: Option<String>,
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
        #[arg(long = "for", value_delimiter = ',', value_name = "claude,codex,gemini")]
        for_: Vec<String>,
        /// Instead, write SKILL.md and reference.md into this folder.
        #[arg(long, value_name = "path")]
        out: Option<PathBuf>,
        /// Leave out what this vault's plugins add: only the built-in commands and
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
        #[arg(long, default_value = "", value_name = "path")]
        only: String,
        /// Time loading the vault and each rule, slowest first, instead of listing findings.
        #[arg(long)]
        profile: bool,
    },
    /// Read a note: all fields, chosen fields, or one section of its body.
    #[command(
        after_help = "Examples:\n  lorewright get Millford --json\n  lorewright get Millford --fields province,size\n  lorewright get Millford --fields province.ruler --names\n  lorewright get \"Aldric Vey\" --fields parents --follow 3 --names\n  lorewright get Millford Greyvale \"House Vey\" --fields status\n  lorewright get Millford --section History\n  lorewright get Millford --section History --brief\n  lorewright get Millford --section History --limit 20000 --from 212"
    )]
    Get {
        /// The note's name, an alias or its path. Case and apostrophes are forgiven. Several notes
        /// are answered one after another (with --json, as a list).
        #[arg(required = true)]
        note: Vec<String>,
        /// Comma-separated fields to show (default: all). `province.ruler` is a field of the note province links to.
        #[arg(long, value_delimiter = ',', value_name = "a,b")]
        fields: Vec<String>,
        /// Only what those fields hold, one a line: the names of the notes they link to.
        #[arg(long, requires = "fields", conflicts_with_all = ["section", "body", "brief", "limit", "from"])]
        names: bool,
        /// Follow those fields from note to note, this many links far; 0 goes on to the end.
        #[arg(long, value_name = "levels", requires = "fields", conflicts_with_all = ["section", "body", "brief", "limit", "from"])]
        follow: Option<usize>,
        /// Show only this section of the body (heading text).
        #[arg(long, value_name = "heading")]
        section: Option<String>,
        /// Include the whole body.
        #[arg(long)]
        body: bool,
        /// Only the opening of the section (or of the body), and the headings below it with their sizes.
        #[arg(long)]
        brief: bool,
        /// Stop at the last line end within this many characters, and say how to go on.
        #[arg(long, value_name = "characters")]
        limit: Option<usize>,
        /// Go on from this line, as the last answer or `outline --json` counts them.
        #[arg(long, value_name = "line")]
        from: Option<usize>,
    },
    /// A note's headings with the size of each section: a map of a long note before reading part of it.
    #[command(after_help = "Examples:\n  lorewright outline Millford")]
    Outline {
        /// The note's name.
        note: String,
    },
    /// A note's fields, outline, outgoing links and incoming links.
    #[command(after_help = "Examples:\n  lorewright context Millford --json")]
    Context {
        /// The note's name.
        note: String,
    },
    /// Find notes. `Character && house == [[House Vey]] && age > 16`.
    ///
    /// Besides their fields, every note has `name`, `path`, `traits`, `tags`, `body`, `links` (in its
    /// text), `links_to` (in its text and fields) and `links_in` (how many notes link to it), and
    /// `linked_from == [[Millford]]` finds what a note links to. `house.seat == [[Millford]]` asks
    /// the note that `house` links to. A trait, field or note that isn't there is said on stderr.
    #[command(
        after_help = "Examples:\n  lorewright query 'settlement && province == [[Greyvale]]' --select size,population --json\n  lorewright query 'character && house == ''' --count\n  lorewright query settlement --count-by province\n  lorewright query --sort -links_in --select links_in --limit 10\n  lorewright query 'links_to == [[Millford]] && links_to == [[House Vey]]'\n  lorewright query 'character && house.seat == [[Millford]]'\n  lorewright query --view Towns --limit 20"
    )]
    Query {
        /// The query. Leave it out with --view, or for every note with --sort, --count-by and the like.
        #[arg(default_value = "")]
        expr: String,
        /// Run a saved view instead (by name).
        #[arg(long, value_name = "name")]
        view: Option<String>,
        /// Comma-separated fields to print for each match.
        #[arg(long, value_delimiter = ',', value_name = "a,b")]
        select: Vec<String>,
        /// Print only how many match.
        #[arg(long)]
        count: bool,
        /// Print how many of the matches have each value of this field, the commonest first.
        #[arg(long, value_name = "field", conflicts_with_all = ["count", "select", "sort", "names"])]
        count_by: Option<String>,
        /// Sort by this field (-field: largest first). Numbers sort as numbers.
        #[arg(long, value_name = "field", allow_hyphen_values = true)]
        sort: Option<String>,
        /// Only names: the text is that already, so this is for a plain list with --json.
        #[arg(long, conflicts_with_all = ["count", "select"])]
        names: bool,
        /// At most this many matches (0: all).
        #[arg(long, default_value_t = 0, value_name = "n")]
        limit: usize,
    },
    /// Set a field (lists take several values). Two-way links are kept in step.
    /// `set <note> <field> <values...>`, or `set <field> <values...> --where <query>`.
    #[command(
        after_help = "Examples:\n  lorewright set Millford province Greyvale\n  lorewright set Millford aliases \"Mill Ford\" \"The Ford\"\n  lorewright set status draft --where 'settlement && status == stub' --dry-run"
    )]
    Set {
        /// `<note> <field> <values...>`, or `<field> <values...>` with --where.
        #[arg(required = true, allow_negative_numbers = true)]
        args: Vec<String>,
        /// Every note this query matches (then leave out the note).
        #[arg(long = "where", value_name = "query")]
        where_: Option<String>,
    },
    /// Add items to a list field. `add <note> <field> <items...>` or with --where.
    #[command(
        after_help = "Examples:\n  lorewright add Millford tags market river\n  lorewright add tags reviewed --where 'waterway'"
    )]
    Add {
        /// `<note> <field> <items...>`, or `<field> <items...>` with --where.
        #[arg(required = true, allow_negative_numbers = true)]
        args: Vec<String>,
        /// Every note this query matches (then leave out the note).
        #[arg(long = "where", value_name = "query")]
        where_: Option<String>,
    },
    /// Remove items from a list field (or clear a scalar). Like `add`.
    #[command(
        after_help = "Examples:\n  lorewright remove Millford tags market\n  lorewright remove Millford province"
    )]
    Remove {
        /// `<note> <field> [<items...>]` (no items clears the field), or the same without the note
        /// with --where.
        #[arg(required = true, allow_negative_numbers = true)]
        args: Vec<String>,
        /// Every note this query matches (then leave out the note).
        #[arg(long = "where", value_name = "query")]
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
    /// Move a note to another folder (under docs/). Links that name the old folder are mended.
    #[command(
        after_help = "Examples:\n  lorewright move Millford Places/Greyvale\n  lorewright move Places/Towns --where 'settlement && size == town'"
    )]
    Move {
        /// `<note> <folder>`, or just `<folder>` with --where.
        #[arg(required = true)]
        args: Vec<String>,
        /// Every note this query matches (then leave out the note).
        #[arg(long = "where", value_name = "query")]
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
        /// field=value, one or more (`--set size=village province="The High Downs"`); lists split on ';'.
        #[arg(long = "set", num_args = 1.., value_name = "field=value")]
        sets: Vec<String>,
        /// Make it in the context of this note: a character from a house gets the house and
        /// affiliation, a settlement from a region gets the province and continent, and the
        /// folder is where that kind of note already lives nearest it.
        #[arg(long, value_name = "note")]
        from: Option<String>,
        /// Write every field its traits have, the ones with no value too (`harbour: ''`).
        #[arg(long)]
        all_fields: bool,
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
        #[arg(long, value_name = "heading")]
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
    /// Add or remove traits.
    #[command(
        after_help = "Examples:\n  lorewright retype Millford --add landmark\n  lorewright retype --drop feature --where 'region && feature'"
    )]
    Retype {
        /// The note (leave it out with --where).
        #[arg(required_unless_present = "where_")]
        note: Option<String>,
        /// Comma-separated traits to add (their empty fields come with them).
        #[arg(long, value_delimiter = ',', value_name = "a,b")]
        add: Vec<String>,
        /// Comma-separated traits to drop.
        #[arg(long, value_delimiter = ',', value_name = "a,b")]
        drop: Vec<String>,
        /// Every note this query matches.
        #[arg(long = "where", value_name = "query")]
        where_: Option<String>,
    },
    /// Run many commands as one change: a JSON-lines file (or - for stdin), one object a line,
    /// e.g. {"op":"set","note":"Millford","field":"province","values":["Greyvale"]}.
    ///
    /// Ops and their keys ("note" or "where" picks the notes, where it makes sense):
    /// set {field, values}; add / remove {field, items}; rename {note, to, alias?};
    /// move {folder}; new {traits, name, in?, set: {field: value}, all_fields?};
    /// retype {add?, drop?}; write {section?, text, append?, whole?}.
    #[command(
        after_help = "Examples:\n  lorewright apply plan.jsonl --dry-run\n  lorewright apply - < plan.jsonl"
    )]
    Apply {
        /// The JSON-lines file, or `-` for stdin.
        file: String,
    },
    /// Link targets with no note, most-linked first.
    #[command(after_help = "Examples:\n  lorewright missing --limit 10 --json\n  lorewright missing --names")]
    Missing {
        /// How many to list (30 unless given, 0: all).
        #[arg(long, value_name = "n")]
        limit: Option<usize>,
        /// Only the names, one a line and all of them: the cheapest answer to read.
        #[arg(long)]
        names: bool,
    },
    /// Notes nothing links to.
    #[command(after_help = "Examples:\n  lorewright orphans --only Places\n  lorewright orphans --names")]
    Orphans {
        /// Only the names, not the paths.
        #[arg(long)]
        names: bool,
        /// How many to list (all unless given).
        #[arg(long, value_name = "n")]
        limit: Option<usize>,
        /// Only notes whose path contains this text.
        #[arg(long, default_value = "", value_name = "path")]
        only: String,
    },
    /// Notes that name this one (or an alias) in plain text without linking it. With --all, every
    /// note named somewhere without a link, most-mentioned first: the links still to make.
    #[command(
        after_help = "Examples:\n  lorewright mentions Greyvale\n  lorewright mentions Greyvale --names\n  lorewright mentions \"Aldric Vey\" --misspelt\n  lorewright mentions Greyvale --first --link --dry-run\n  lorewright mentions --all --limit 20"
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
        /// Only the names of the notes, one a line and all of them.
        #[arg(long, conflicts_with = "link")]
        names: bool,
        /// Also names with one mistake: a letter missing, extra or wrong, two swapped, or a space left out.
        #[arg(long, conflicts_with_all = ["all", "link"])]
        misspelt: bool,
        /// How many to list (50 unless given, 0: all).
        #[arg(long, value_name = "n")]
        limit: Option<usize>,
    },
    /// Counts by trait, status and folder.
    #[command(after_help = "Examples:\n  lorewright stats --json")]
    Stats,
    /// Every plugin, on or off for this vault (.lorewright/plugins.toml), and what each one adds here.
    /// A view's panel opens in the app.
    #[command(
        after_help = "Examples:\n  lorewright plugins\n  lorewright plugins --on knowledge --off lore-rules"
    )]
    Plugins {
        /// Switch these on (plugin ids).
        #[arg(long, value_delimiter = ',', value_name = "ids")]
        on: Vec<String>,
        /// Switch these off.
        #[arg(long, value_delimiter = ',', value_name = "ids")]
        off: Vec<String>,
        /// Start each one that runs from its package, to see that this Lorewright is whole.
        #[arg(long, conflicts_with_all = ["on", "off"])]
        check: bool,
    },
    /// Every checker rule, its id and its level in this vault (.lorewright/rules.toml).
    #[command(
        after_help = "Set levels in .lorewright/rules.toml, by id, as off, warning or error:\n  [rules]\n  broken-link-body = \"off\"\n\nExamples:\n  lorewright rules --json"
    )]
    Rules,
    /// The callout types the switched-on plugins give meaning to (`[!truth]`...).
    #[command(after_help = "Examples:\n  lorewright callouts\n  lorewright callouts --css > callouts.css")]
    Callouts {
        /// Print a CSS snippet that colours them in other Markdown apps instead.
        #[arg(long)]
        css: bool,
    },
    /// Each plugin's settings and this vault's values (.lorewright/plugins/<id>.toml);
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
    /// Packages: plugins of the 2.0 interface, run in a sandbox. Start one, build it, share it and
    /// install it (docs/Packages.md).
    #[command(subcommand)]
    Package(package::PackageCmd),
    /// A command a plugin adds (`lorewright plugins` lists them).
    #[command(external_subcommand)]
    Plugin(Vec<String>),
    /// Update generated content: runs each switched-on plugin's build steps
    /// (`lorewright plugins` lists them), then the vault's own (.lorewright/build.toml), as one
    /// checked change.
    #[command(after_help = "Examples:\n  lorewright build --dry-run\n  lorewright build --steps scripts")]
    Build {
        /// Only these steps: a plugin's by name, or one of its parts (`lorewright plugins` lists
        /// them), and scripts for the vault's own.
        #[arg(long, value_delimiter = ',', value_name = "a,b")]
        steps: Vec<String>,
        /// Only these notes, for the steps that can work on some.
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
        /// How many changes to list (0: all).
        #[arg(long, default_value_t = 20, value_name = "n")]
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
        #[arg(long, value_name = "path")]
        out: Option<PathBuf>,
    },
    /// Fix checker findings by id (from `check --json`): `fix one-way-link:3f9a2c1b` uses its first
    /// fix, `fix one-way-link:3f9a2c1b=unlist` picks one, and `=write-it:settlement` answers what a fix
    /// asks. `--all` mends every finding with a sure answer and leaves the ones where the fix is a guess.
    /// With --dry-run, shows the diff only.
    #[command(
        after_help = "Examples:\n  lorewright check --json\n  lorewright fix one-way-link:3f9a2c1b --dry-run\n  lorewright fix one-way-link:3f9a2c1b=unlist\n  lorewright fix broken-link-body:51c0d7e2=write-it:settlement\n  lorewright fix --all --dry-run"
    )]
    Fix {
        /// Finding ids from `check --json`, each optionally `=<fix>` (one of the `fixes` it lists).
        ids: Vec<String>,
        /// Every finding with a sure answer.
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
        #[arg(long, value_name = "a,b")]
        select: Option<String>,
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
        #[arg(long, value_delimiter = ',', value_name = "a,b")]
        select: Vec<String>,
        /// At most this many (0: all).
        #[arg(long, default_value_t = 0, value_name = "n")]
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
    /// The vault, held while a command changes it.
    held: std::cell::RefCell<Option<lorewright_core::tx::Lock>>,
    given: Given,
}

/// What a command reads from its standard input, read before the vault is held: others would wait for as
/// long as the text takes to come.
#[derive(Default)]
struct Given(String);

impl Given {
    fn read(cmd: &Cmd) -> Res<Given> {
        let mut text = String::new();
        let asks = match cmd {
            Cmd::Write {
                text,
                section,
                append,
                whole,
                ..
            } => (section.is_some() || *append || *whole) && text.as_deref().is_none_or(|t| t == "-"),
            Cmd::Apply { file } => file == "-",
            _ => false,
        };
        if asks {
            (std::io::stdin().read_to_string(&mut text)).map_err(|e| e.to_string())?;
        }
        Ok(Given(text))
    }
}

impl Ctx {
    /// The same, as a plugin's command `name` gets it.
    fn plugin<'a>(&'a self, name: &'a str) -> lorewright_plugin::CommandCx<'a> {
        lorewright_plugin::CommandCx::new(&self.root, &self.vault, self.schema.as_ref(), name)
            .json(self.json)
            .dry_run(self.dry_run)
            .force(self.force)
            .quiet(self.quiet)
    }
}

/// Leave quietly when whoever reads our output has had enough, as in `lorewright stats | head -1`:
/// `println!` panics then, and its message would read as Lorewright having crashed.
fn stop_when_nobody_reads() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let said = info.payload_as_str().unwrap_or_default();
        if said.starts_with("failed printing to stdout") {
            std::process::exit(0);
        }
        usual(info);
    }));
}

/// Windows gives a program's first thread 1 MiB of stack, an eighth of what Linux and a Mac do, and a
/// debug build needs more than that to put its commands together. So all have the same.
fn main() -> ExitCode {
    let work = std::thread::Builder::new().stack_size(8 << 20).spawn(start);
    match work.map(std::thread::JoinHandle::join) {
        Ok(Ok(code)) => code,
        // It has already said why.
        Ok(Err(_)) => ExitCode::from(101),
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}

fn start() -> ExitCode {
    use clap::{CommandFactory, FromArgMatches};
    stop_when_nobody_reads();
    // The plugins' commands that declare their arguments join the built-in ones, so clap checks them
    // and writes their help; the others are named under them.
    let mut extra = String::from(
        "Plugin commands (`lorewright <command> --help` for one; `lorewright plugins` for all):\n",
    );
    let all = plugins();
    let mut command = Cli::command();
    let mut declared = Vec::new();
    for (_, c) in agents::plugin_commands(&all, &switches_here(std::env::args().collect())) {
        if command.find_subcommand(c.name).is_some() {
            continue; // that name is taken: `lorewright plugins` says by whom
        }
        if let Some(args) = c.args {
            command = command.subcommand((args.clap)());
            declared.push(c.name);
            continue;
        }
        let first = c.about.split(": ").last().unwrap_or(c.about);
        extra.push_str(&format!(
            "  {:<12} {}\n",
            c.name,
            first.split(". ").next().unwrap_or(first)
        ));
    }
    let command = command.after_help(extra);
    let mut words: Vec<String> = std::env::args().collect();
    let matches = command.clone().try_get_matches_from(&words).or_else(|e| {
        let unknown = e.kind() == clap::error::ErrorKind::UnknownArgument;
        words = unknown.then(|| with_dashed_names(&words)).flatten().ok_or(e)?;
        command.try_get_matches_from(&words)
    });
    let matches = matches.unwrap_or_else(|e| e.exit());
    let parsed = if matches.subcommand_name().is_some_and(|n| declared.contains(&n)) {
        // Its words are good; `run` gets them as they are, like any plugin command's.
        Cli::try_parse_from(&words)
    } else {
        Cli::from_arg_matches(&matches)
    };
    let mut cli = match parsed {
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

/// Which plugins are on in the vault these arguments are about, before they are checked: how to check
/// them hangs on it. A file that can't be read is complained of later, by the command.
fn switches_here(words: Vec<String>) -> lorewright_plugin::Settings {
    let after = |(i, w): (usize, &String)| match w.strip_prefix("--root")? {
        "" => words.get(i + 1).cloned(),
        rest => rest.strip_prefix('=').map(String::from),
    };
    let root = words.iter().enumerate().find_map(after);
    lorewright_plugin::Settings::load(Path::new(root.as_deref().unwrap_or("."))).unwrap_or_default()
}

/// Whether the command typed changes notes, as its entry in `lorewright commands` says.
fn changes_notes(words: &[String]) -> bool {
    use clap::CommandFactory;
    let typed: Vec<&str> = words
        .iter()
        .map(String::as_str)
        .enumerate()
        .filter(|(i, w)| !w.starts_with('-') && (*i == 0 || words[i - 1] != "--root"))
        .map(|(_, w)| w)
        .collect();
    let settings = lorewright_plugin::Settings::default();
    let list = agents::catalogue(&Cli::command(), &plugins(), &settings);
    let is = |e: &&agents::Entry| typed.starts_with(&e.name.split(' ').collect::<Vec<_>>());
    list.iter().find(is).is_some_and(|e| match e.effect {
        lorewright_plugin::Effect::Writes => true,
        lorewright_plugin::Effect::WritesWith(flags) => {
            flags.split('/').any(|f| words.iter().any(|w| w == f))
        }
        _ => false,
    })
}

/// The words again where one of them is taken for an option and is the name of a note (`get -Vel`), with
/// the `--` that says so. None where no note is called that.
fn with_dashed_names(words: &[String]) -> Option<Vec<String>> {
    let root = words
        .iter()
        .position(|w| w == "--root")
        .and_then(|i| words.get(i + 1));
    let vault = Vault::open(Path::new(root.map_or(".", String::as_str))).ok()?;
    let dashed = |w: &String| w.starts_with('-') && !w.starts_with("--");
    let at = words
        .iter()
        .position(|w| dashed(w) && vault.resolve(w).is_some())?;
    let mut out = words.to_vec();
    if out[at..].iter().any(|w| w.starts_with("--")) {
        // The options after it would be names too, so it goes last: right where it is the only one.
        if !["get", "outline", "context", "mentions"].contains(&words[at - 1].as_str()) {
            return None;
        }
        let name = out.remove(at);
        out.extend(["--".to_string(), name]);
    } else {
        out.insert(at, "--".into());
    }
    Some(out)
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
            "--" => {
                kept.push(w);
                kept.extend(it.by_ref());
            }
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

/// Every plugin: the built-in ones (one list, shared with the app) and those installed.
fn plugins() -> lorewright_plugin::Plugins {
    lorewright_registry::all()
}

fn run(cli: Cli) -> Res<ExitCode> {
    if let Cmd::Package(p) = &cli.cmd {
        return package::run(p, cli.json);
    }
    // These need no vault: they describe the CLI (and read plugin switches if there is one).
    match &cli.cmd {
        Cmd::Commands { name } => return cmd_commands(&cli, name),
        Cmd::Init { preset, type_ } => return cmd_init(&cli, preset, type_.as_deref()),
        Cmd::Agents {
            write,
            for_,
            out,
            generic,
        } => return cmd_agents(&cli, *write, for_, out.as_deref(), *generic),
        Cmd::Plugins { check: true, .. } => return check_packages(cli.json),
        Cmd::Plugin(words) if words.iter().skip(1).any(|a| a == "--help" || a == "-h") => {
            return cmd_commands(&cli, &words[..1]);
        }
        _ => {}
    }
    // One change at a time, from reading the notes to writing them: agents run commands side by side.
    let words: Vec<String> = std::env::args().skip(1).collect();
    let changes = !cli.dry_run && changes_notes(&words);
    let given = Given::read(&cli.cmd)?;
    let mut held = None;
    let mut taken_back = None;
    if changes && cli.root.is_dir() {
        let journal = Journal::for_vault(&cli.root).map_err(|e| e.to_string())?;
        let docs = lorewright_core::vault::docs_of(&cli.root);
        let mut lock = (journal.lock(&docs, Duration::from_secs(30))).map_err(|e| e.to_string())?;
        taken_back = lock.taken_back.take();
        held = Some(lock);
    } else if cli.root.is_dir() {
        taken_back = lorewright_core::tx::take_back_unfinished(&cli.root);
    }
    if let Some(what) = taken_back {
        eprintln!("note: {what}");
    }
    let vault = Vault::open(&cli.root).map_err(|e| format!("{}: {e}", cli.root.display()))?;
    // The vault's switched-on plugins add their checker rules and traits.
    {
        let switches = lorewright_plugin::Settings::load(&cli.root)?;
        let all = plugins();
        for e in lorewright_registry::install(&all, &switches, Some(&cli.root)) {
            eprintln!("warning: {e}");
        }
    }
    let named = std::env::args().any(|a| a == "--root" || a.starts_with("--root="));
    if !named && let Some(why) = root::doubt(&cli.root, &vault) {
        if changes && !cli.force {
            return Err(format!(
                "{why}. Nothing was changed: say which with --root <folder> (--root . for this one)"
            ));
        }
        if !cli.quiet {
            eprintln!("note: {why}. Say which with --root <folder>");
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
        held: held.into(),
        given,
    };
    match cli.cmd {
        Cmd::Check { profile: true, .. } => cmd_check_profile(&cx),
        Cmd::Check { summary, only, .. } => cmd_check(&cx, summary, &only),
        Cmd::Get {
            note,
            fields,
            names,
            follow: Some(levels),
            ..
        } => cmd_get_follow(&cx, &note, &fields, levels, names),
        Cmd::Get {
            note,
            fields,
            names: true,
            ..
        } => cmd_get_names(&cx, &note, &fields),
        Cmd::Get {
            note,
            fields,
            names: _,
            follow: _,
            section,
            body,
            brief,
            limit,
            from,
        } => {
            let show = Shown {
                section: section.as_deref(),
                body,
                brief,
                limit,
                from,
            };
            cmd_get(&cx, &note, &fields, &show)
        }
        Cmd::Outline { note } => cmd_outline(&cx, &note),
        Cmd::Context { note } => cmd_context(&cx, &note),
        Cmd::Query {
            expr,
            view,
            select,
            count,
            count_by,
            sort,
            names,
            limit,
        } => {
            let ask = Ask {
                select,
                count,
                count_by,
                sort,
                names,
                limit,
            };
            let every = ask.names || ask.count || ask.count_by.is_some() || ask.sort.is_some();
            let expr = match view {
                Some(name) => view_query(&cx, &name)?,
                None if expr.trim().is_empty() && !every && ask.select.is_empty() => {
                    return Err("give a query, or --view <name>".into());
                }
                None => expr,
            };
            cmd_query(&cx, &expr, &ask)
        }
        Cmd::Views { action } => cmd_views(&cx, action),
        Cmd::Set { args, where_ } => {
            let (note, field, rest) = split_args(&args, where_.is_some(), "field")?;
            if rest.is_empty() {
                return Err(no_value(note.as_deref(), &field));
            }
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
                let notes = targets(ops, note.as_deref(), where_.as_deref())?;
                ops.move_all(notes, &folder)
            })
        }
        Cmd::New {
            traits,
            name,
            folder,
            sets,
            from,
            all_fields,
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
            let given: Vec<String> = fields.iter().map(|(field, _)| field.clone()).collect();
            let note = ops.create_from(&traits, &name, &folder, fields, from.as_deref())?;
            if !all_fields {
                ops.drop_unset(&note, &given.iter().map(String::as_str).collect::<Vec<_>>())?;
            }
            Ok(())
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
                _ if cx.given.0.trim().is_empty() => {
                    return Err(
                        "no text came in, so nothing was changed; to empty that part, give \"\" as the text"
                            .into(),
                    );
                }
                _ => cx.given.0.clone(),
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
        Cmd::Missing { limit: n, names } => cmd_missing(&cx, limit(n, 30, names), names),
        Cmd::Orphans {
            only,
            names,
            limit: n,
        } => cmd_orphans(&cx, &only, names, limit(n, 0, true)),
        Cmd::Mentions {
            all: true,
            first,
            limit: n,
            names,
            ..
        } => cmd_mentions_all(&cx, first, limit(n, 50, names), names),
        Cmd::Mentions {
            note,
            link,
            first,
            limit: n,
            names,
            misspelt,
            ..
        } => {
            let note = note.unwrap_or_default();
            let which = Find { first, misspelt };
            if names {
                return cmd_mentions_names(&cx, &note, which, limit(n, 50, names));
            }
            cmd_mentions(&cx, &note, link, which, limit(n, 50, false))
        }
        Cmd::Stats => cmd_stats(&cx),
        Cmd::Plugins { on, off, .. } => cmd_plugins(&cx, &on, &off),
        Cmd::Callouts { css } => cmd_callouts(&cx, css),
        Cmd::Hooks => cmd_hooks(&cx),
        Cmd::Settings { plugin, set, reset } => cmd_settings(&cx, plugin.as_deref(), &set, reset),
        Cmd::Rules => cmd_rules(&cx),
        Cmd::Package(_) | Cmd::Commands { .. } | Cmd::Agents { .. } | Cmd::Init { .. } => {
            unreachable!("handled before the vault opens")
        }
        Cmd::Plugin(words) => {
            let (name, args) = words.split_first().ok_or("no command given")?;
            let command = lorewright_plugin::command(name).ok_or_else(|| {
                let commands = plugins().all_commands();
                match commands
                    .iter()
                    .find(|(_, c)| c.name == name)
                    .map(|(p, _)| p.info().id)
                {
                    Some(id) => {
                        format!("the {id} plugin is off for this vault (lorewright plugins --on {id})")
                    }
                    None => {
                        use clap::CommandFactory;
                        let cli = Cli::command();
                        let mut all: Vec<&str> = cli.get_subcommands().map(|c| c.get_name()).collect();
                        all.extend(commands.iter().map(|(_, c)| c.name));
                        let meant = match find::meant(name, &all) {
                            Some(m) => format!("did you mean `lorewright {m}`? "),
                            None => String::new(),
                        };
                        format!("no command '{name}'. {meant}(`lorewright commands` lists them all)")
                    }
                }
            })?;
            let pcx = cx.plugin(name);
            let out = command.call(&pcx, args);
            for line in pcx.warnings.take() {
                eprintln!("{line}");
            }
            if std::env::var_os("LOREWRIGHT_LOG").is_some() {
                for (plugin, line) in lorewright_registry::take_log() {
                    eprintln!("[{plugin}] {line}");
                }
            }
            let out = out?;
            if !out.is_empty() {
                println!("{}", out.trim_end());
            }
            Ok(ExitCode::from(pcx.exit.get()))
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
            let schema = cx.schema.as_ref().ok_or(NO_TRAITS)?;
            let findings = check(&cx.vault, schema);
            use lorewright_core::action::{self, Pick};
            let mut picked: Vec<Pick> = Vec::new();
            for (kind, items) in &findings {
                for f in items {
                    let id = f.id(kind);
                    let want = ids.iter().find_map(|w| {
                        let (i, fixer) = w
                            .split_once('=')
                            .map_or((w.as_str(), None), |(a, b)| (a, Some(b)));
                        (i == id).then_some(fixer)
                    });
                    let pick = match want {
                        Some(Some(name)) => Pick::named(f, name),
                        Some(None) => match action::for_finding(f).first() {
                            Some(first) => Pick::named(f, first.id),
                            None => Err("nothing here can fix it: mend it by hand".into()),
                        },
                        None => match action::sure(f).filter(|_| all) {
                            Some(sure) => Pick::named(f, sure.id),
                            None => continue,
                        },
                    };
                    picked.push(pick.map_err(|e| format!("{id}: {e}"))?);
                }
            }
            if picked.is_empty() {
                return Err(if all {
                    "nothing to fix by itself (check --json lists the fixes to pick from)".into()
                } else {
                    "no finding with that id (run check --json)".into()
                });
            }
            change(&cx, "fix", move |ops| {
                let mut said = Vec::new();
                if all {
                    let (done, left) = action::mend(&picked, ops);
                    if done.is_empty() {
                        return Err(left.join("\n"));
                    }
                    said.extend(done);
                    said.extend(left.into_iter().map(|l| format!("left alone: {l}")));
                } else {
                    for p in &picked {
                        said.push(p.run(ops)?);
                    }
                }
                ops.log.extend(said);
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
        Cmd::History { limit } => {
            let journal = Journal::for_vault(&cx.root).map_err(|e| e.to_string())?;
            let entries: Vec<_> = journal
                .entries()
                .into_iter()
                .rev()
                .take(find::limit(Some(limit), 0, false))
                .collect();
            if cx.json {
                let out: Vec<Json> = entries
                    .iter()
                    .map(|e| json!({"id": e.id, "at": e.at, "label": e.label, "files": e.edits.iter().map(|x| &x.rel).collect::<Vec<_>>()}))
                    .collect();
                println!("{}", Json::Array(out));
            } else if entries.is_empty() {
                println!("no changes yet");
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

/// What `set` says when it is given no value. It reads like a question, so it mustn't blank the field.
fn no_value(note: Option<&str>, field: &str) -> String {
    let (read, clear) = match note {
        Some(n) => (
            format!("lorewright get \"{n}\" --fields {field}"),
            format!("lorewright remove \"{n}\" {field}"),
        ),
        None => (
            format!("lorewright query <query> --select {field}"),
            format!("lorewright remove {field} --where <query>"),
        ),
    };
    format!("no value for '{field}', so nothing changed. To read it: {read}. To clear it: {clear}")
}

/// The notes a command acts on: one by name, or every match of `--where`.
fn targets(ops: &Ops, note: Option<&str>, where_: Option<&str>) -> Res<Vec<String>> {
    match (note, where_) {
        (_, Some(q)) => {
            let plan = lorewright_core::query::parse(q)
                .map(|e| lorewright_core::query::plan(e, ops.vault(), ops.schema()))?;
            say_doubts(&plan.doubts);
            Ok(ops.query(q)?.into_iter().map(|n| n.rel).collect())
        }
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
    let pcx = cx.plugin("");
    let said = pcx.report_change(label, f)?;
    for line in pcx.warnings.take() {
        eprintln!("{line}");
    }
    println!("{said}");
    Ok(ExitCode::from(pcx.exit.get()))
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
    let text = match file {
        "-" => cx.given.0.clone(),
        _ => std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?,
    };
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
                        ops.set(&n, &f, st.list("values")).map_err(at)?;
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
                    ops.move_all(names.map_err(at)?, &folder).map_err(at)?;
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
                    let note = ops
                        .create(
                            &st.list("traits"),
                            &st.s("name").map_err(at)?,
                            &st.opt("in").unwrap_or_default(),
                            &fields,
                        )
                        .map_err(at)?;
                    if !matches!(st.fields.get("all_fields"), Some(Json::Bool(true))) {
                        let given: Vec<&str> = fields.iter().map(|(field, _)| field.as_str()).collect();
                        ops.drop_unset(&note, &given).map_err(at)?;
                    }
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

fn find<'c>(cx: &'c Ctx, name: &str) -> Res<&'c Note> {
    let i = lorewright_plugin::find_note(&cx.vault, name)?;
    let n = &cx.vault.notes[i];
    // A bare name that two notes have picks the first: say which that was, and what else there is.
    if !name.contains(['/', '\\']) && !cx.quiet {
        let same = |o: &&Note| o.stem.eq_ignore_ascii_case(&n.stem) && o.rel != n.rel;
        let others: Vec<&str> = cx
            .vault
            .notes
            .iter()
            .filter(same)
            .map(|o| o.rel.as_str())
            .collect();
        if !others.is_empty() {
            eprintln!(
                "note: this is {}; the same name is also at {}",
                n.rel,
                others.join(", ")
            );
        }
    }
    Ok(n)
}

fn field_json(raw: &str) -> Json {
    let inside = lorewright_core::fm::nested(raw);
    if !inside.is_empty() {
        let fields = inside.iter().map(|(k, v)| (k.clone(), field_json(v)));
        return Json::Object(fields.collect());
    }
    let raw = raw.trim();
    if raw.starts_with(['|', '>']) && raw.contains('\n') {
        json!(list_items(raw).concat())
    } else if raw.starts_with('[') || lorewright_core::fm::is_list(raw) {
        json!(list_items(raw))
    } else {
        json!(lorewright_core::note::scalar(raw))
    }
}

fn field_text(raw: &str) -> String {
    find::text(&field_json(raw))
}

/// Which part of the body `get` shows.
struct Shown<'a> {
    section: Option<&'a str>,
    body: bool,
    brief: bool,
    limit: Option<usize>,
    from: Option<usize>,
}

/// What a note's fields hold, bare: the names of the notes they link to, and any other value as it is.
fn cmd_get_names(cx: &Ctx, names: &[String], fields: &[String]) -> Res<ExitCode> {
    let mut all = Vec::new();
    for name in names {
        let n = find(cx, name)?;
        let i = cx.vault.index_of(&n.rel).ok_or("note not found")?;
        all.extend(find::names_in(cx, i, fields));
    }
    print_names(cx, all.iter().map(String::as_str), usize::MAX);
    Ok(ExitCode::SUCCESS)
}

/// Where fields lead, link after link: `province` to the region, and on to the region's own province.
fn cmd_get_follow(
    cx: &Ctx,
    names: &[String],
    fields: &[String],
    levels: usize,
    only_names: bool,
) -> Res<ExitCode> {
    let mut all = Vec::new();
    for name in names {
        let n = find(cx, name)?;
        let i = cx.vault.index_of(&n.rel).ok_or("note not found")?;
        all.push((n, find::follow(cx, i, fields, levels)));
    }
    if only_names {
        let found = all.iter().flat_map(|(_, found)| found);
        print_names(cx, found.map(|r| r.name.as_str()), usize::MAX);
    } else if cx.json {
        let one = |(n, found): &(&Note, Vec<find::Reached>)| {
            let found: Vec<Json> = (found.iter())
                .map(|r| json!({"name": r.name, "field": r.field, "from": r.from, "level": r.level}))
                .collect();
            json!({"name": n.stem, "path": n.rel, "follow": found})
        };
        let mut all: Vec<Json> = all.iter().map(one).collect();
        println!(
            "{}",
            if all.len() > 1 {
                Json::Array(all)
            } else {
                all.remove(0)
            }
        );
    } else {
        for (n, found) in &all {
            println!("{} ({})", n.stem, n.rel);
            for r in found {
                let from = if r.level == 1 {
                    String::new()
                } else {
                    format!(" (from {})", r.from)
                };
                println!("{} {}: {}{from}", r.level, r.field, r.name);
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_get(cx: &Ctx, names: &[String], fields: &[String], show: &Shown) -> Res<ExitCode> {
    let answer = |name: &String| get(cx, name, fields, show);
    let all: Vec<GetAnswer> = names.iter().map(answer).collect::<Res<_>>()?;
    let list = names.len() > 1;
    if cx.json {
        let mut all: Vec<Json> = all.into_iter().map(|a| a.json).collect();
        println!("{}", if list { Json::Array(all) } else { all.remove(0) });
    } else {
        for a in all {
            print!("{}", a.text);
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// What `get` says of one note, both ways of saying it.
struct GetAnswer {
    json: Json,
    text: String,
}

fn get(cx: &Ctx, name: &str, fields: &[String], show: &Shown) -> Res<GetAnswer> {
    use std::fmt::Write;
    let n = find(cx, name)?;
    let part = match show.section {
        Some(s) => Some(Part::section(&n.body, s).ok_or_else(|| format!("{}: no section '{s}'", n.stem))?),
        None if show.body || show.brief || show.limit.is_some() || show.from.is_some() => {
            Some(Part::whole(&n.body))
        }
        None => None,
    };
    let (part, below) = match part.map(|p| p.brief(&n.body)) {
        Some((opening, below)) if show.brief => (Some(opening), below),
        _ => (part, Vec::new()),
    };
    let part = match (part, show.from) {
        (Some(p), Some(from)) => Some(p.starting(from)?),
        (p, _) => p,
    };
    let (part, rest) = match (part, show.limit) {
        (Some(p), Some(limit)) => {
            let (some, rest) = p.at_most(&n.body, limit);
            (Some(some), rest)
        }
        (p, _) => (p, None),
    };
    let text = part.map(|p| p.text(&n.body));
    let fs = if text.is_some() && !show.body && fields.is_empty() {
        vec![]
    } else {
        let i = cx.vault.index_of(&n.rel).ok_or("note not found")?;
        find::fields(cx, i, fields)
    };
    let json = {
        let mut o = json!({"name": n.stem, "path": n.rel, "traits": n.traits});
        let mut m = serde_json::Map::new();
        for (k, v) in &fs {
            m.insert(k.clone(), v.clone());
        }
        o["fields"] = Json::Object(m);
        if let Some(t) = &text {
            o["text"] = json!(t);
        }
        if let Some(r) = &rest {
            o["more"] = json!({"from": r.from, "chars": r.chars});
        }
        if show.brief {
            o["headings"] = headings_json(&below);
        }
        o
    };
    let mut out = String::new();
    // Writing to a string can't fail.
    let _ = (|| -> std::fmt::Result {
        if text.is_none() || show.body || !fields.is_empty() {
            writeln!(out, "{} ({})", n.stem, n.rel)?;
            for (k, v) in &fs {
                writeln!(out, "{k}: {}", find::text(v))?;
            }
        }
        if let Some(t) = text {
            writeln!(out, "{}", if show.brief { t.trim_end() } else { &t })?;
        }
        if let Some(r) = rest {
            writeln!(out, "... {} more: --from {}", part::characters(r.chars), r.from)?;
        }
        if !below.is_empty() {
            write!(out, "\nBelow it:\n{}", part::listed(&below))?;
        }
        Ok(())
    })();
    Ok(GetAnswer { json, text: out })
}

fn headings_json(headings: &[part::Heading]) -> Json {
    let one = |h: &part::Heading| json!({"level": h.0, "heading": h.1, "line": h.2, "lines": h.3.lines, "chars": h.3.chars});
    headings.iter().map(one).collect()
}

fn cmd_outline(cx: &Ctx, name: &str) -> Res<ExitCode> {
    let n = find(cx, name)?;
    let o = part::outline(&n.body);
    let all = part::Size {
        lines: n.body.lines().count(),
        chars: n.body.chars().count(),
    };
    if cx.json {
        println!(
            "{}",
            json!({"name": n.stem, "path": n.rel, "lines": all.lines, "chars": all.chars, "headings": headings_json(&o)})
        );
    } else {
        println!("{} ({all})", n.rel);
        print!("{}", part::listed(&o));
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_context(cx: &Ctx, name: &str) -> Res<ExitCode> {
    let n = find(cx, name)?;
    let i = cx.vault.index_of(&n.rel).ok_or("note vanished")?;
    let mut out_links: Vec<String> = Vec::new();
    let mut missing: Vec<String> = Vec::new();
    let named = wikilinks(&n.body)
        .into_iter()
        .map(|t| (cx.vault.resolve_from(i, &t), t));
    let md = md_links(&n.body).into_iter();
    let md = md.map(|l| (cx.vault.led_to(i, &l).map(Target::Note), l.name));
    let there: Vec<_> = named.chain(md.filter(|(to, _)| to.is_some())).collect();
    let not = cx.vault.unwritten(n).into_iter().map(|t| (None, t));
    for (to, t) in there.into_iter().filter(|(to, _)| to.is_some()).chain(not) {
        // A path-style link (`[[Races/Korrin/Lowkin/Lowkin]]`) is listed by the note's name.
        let (t, list) = match to {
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
    let heads: Vec<String> = lorewright_core::ops::headings(&n.body)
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
            json!({"name": n.stem, "path": n.rel, "traits": n.traits, "fields": m, "headings": heads,
                   "links_out": out_links, "unwritten": missing, "linked_from": back})
        );
    } else {
        println!("{} ({}) [{}]", n.stem, n.rel, n.traits.join(", "));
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

fn cmd_missing(cx: &Ctx, limit: usize, names: bool) -> Res<ExitCode> {
    let mut counts: BTreeMap<String, (String, usize, Vec<String>)> = BTreeMap::new();
    for (i, n) in cx.vault.notes.iter().enumerate() {
        let fm: String = n
            .meta
            .iter()
            .map(|(_, v)| v.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let mut seen = Vec::new();
        let fields = links(&fm).into_iter();
        let fields = fields.filter(|t| cx.vault.resolve_from(i, t).is_none());
        for t in cx.vault.unwritten(n).into_iter().chain(fields) {
            if seen.contains(&t.to_lowercase()) {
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
    if names {
        print_names(cx, v.iter().map(|(t, ..)| t.as_str()), limit);
        return Ok(ExitCode::SUCCESS);
    }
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

fn cmd_orphans(cx: &Ctx, only: &str, names: bool, limit: usize) -> Res<ExitCode> {
    let linked = cx.vault.linked_to();
    let v: Vec<&Note> = (cx.vault.notes.iter().zip(linked))
        .filter(|(n, linked)| !linked && n.rel.contains(only))
        .map(|(n, _)| n)
        .collect();
    if names {
        print_names(cx, v.iter().map(|n| n.stem.as_str()), limit);
        return Ok(ExitCode::SUCCESS);
    }
    let shown = v.iter().take(limit);
    if cx.json {
        let o: Vec<Json> = shown.map(|n| json!({"name": n.stem, "path": n.rel})).collect();
        println!("{}", Json::Array(o));
    } else {
        for n in shown {
            println!("{}", n.rel);
        }
        if !cx.quiet {
            println!("{} orphan{}", v.len(), if v.len() == 1 { "" } else { "s" });
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// Which mentions `mentions` lists.
#[derive(Clone, Copy)]
struct Find {
    /// The first in each note only.
    first: bool,
    /// Those with a mistake in the name too.
    misspelt: bool,
}

/// The unlinked mentions of note `i`, and whether each has a mistake in the name.
fn mentions_of(vault: &Vault, i: usize, which: Find, limit: usize) -> Vec<(Mention, bool)> {
    let names = AllNames::of(vault);
    let most = if which.first || which.misspelt {
        usize::MAX
    } else {
        limit
    };
    let mut all: Vec<(Mention, bool)> = Vec::new();
    let right = unlinked_mentions_in(vault, &names, i, most);
    all.extend(right.into_iter().map(|m| (m, false)));
    if which.misspelt {
        let wrong = misspelt_mentions(vault, &names, i);
        all.extend(wrong.into_iter().map(|m| (m, true)));
        // One a line, the right name before the wrong one.
        all.sort_by_key(|(m, wrong)| (m.hit.note, m.hit.line, *wrong));
        all.dedup_by_key(|(m, _)| (m.hit.note, m.hit.line));
    }
    if which.first {
        all = first_in_each(vault, all, i);
    }
    all.truncate(limit);
    all
}

/// The first mention of note `i` in each note that doesn't link it anywhere yet.
fn first_in_each(vault: &Vault, all: Vec<(Mention, bool)>, i: usize) -> Vec<(Mention, bool)> {
    // Linking by habit is for names, so "map" or "nature" in lower case is left alone.
    let all: Vec<_> = all
        .into_iter()
        .filter(|(m, _)| m.said.chars().next().is_some_and(char::is_uppercase))
        .collect();
    let mut done = std::collections::BTreeSet::new();
    all.into_iter()
        .filter(|(m, _)| {
            let n = &vault.notes[m.hit.note];
            let links_it = std::iter::once(n.body.as_str())
                .chain(n.meta.iter().map(|(_, val)| val.as_str()))
                .flat_map(lorewright_core::note::links)
                .any(|t| vault.resolve(&t) == Some(Target::Note(i)));
            !links_it && done.insert(m.hit.note)
        })
        .collect()
}

fn cmd_mentions_all(cx: &Ctx, first: bool, limit: usize, only_names: bool) -> Res<ExitCode> {
    let v = &cx.vault;
    let every = all_unlinked_mentions(v);
    let mut rows: Vec<(usize, usize, usize)> = (every.into_iter().enumerate())
        .filter_map(|(i, all)| {
            let mut all: Vec<_> = all.into_iter().map(|m| (m, false)).collect();
            if first {
                all = first_in_each(v, all, i);
            }
            let found: Vec<_> = all
                .into_iter()
                .map(|(m, _)| m)
                .filter(|m| m.said.chars().next().is_some_and(char::is_uppercase))
                .collect();
            let notes: std::collections::BTreeSet<usize> = found.iter().map(|m| m.hit.note).collect();
            (!found.is_empty()).then_some((i, found.len(), notes.len()))
        })
        .collect();
    rows.sort_by_key(|&(i, n, _)| (std::cmp::Reverse(n), v.notes[i].stem.to_lowercase()));
    if only_names {
        print_names(cx, rows.iter().map(|r| v.notes[r.0].stem.as_str()), limit);
        return Ok(ExitCode::SUCCESS);
    }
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

fn cmd_mentions_names(cx: &Ctx, name: &str, which: Find, limit: usize) -> Res<ExitCode> {
    let note = find(cx, name)?;
    let i = cx.vault.index_of(&note.rel).ok_or("note not found")?;
    let found = mentions_of(&cx.vault, i, which, usize::MAX);
    let notes = found
        .iter()
        .map(|(m, _)| cx.vault.notes[m.hit.note].stem.as_str());
    print_names(cx, notes, limit);
    Ok(ExitCode::SUCCESS)
}

fn cmd_mentions(cx: &Ctx, name: &str, link: bool, which: Find, limit: usize) -> Res<ExitCode> {
    let note = find(cx, name)?;
    let i = cx.vault.index_of(&note.rel).ok_or("note not found")?;
    let found = mentions_of(&cx.vault, i, which, limit);
    if link {
        let target = note.stem.clone();
        return change(cx, &format!("link mentions of {target}"), |ops| {
            for (m, _) in &found {
                let rel = cx.vault.notes[m.hit.note].rel.clone();
                ops.link_mention(&rel, m.hit.line, &m.said, &target)?;
            }
            Ok(())
        });
    }
    if cx.json {
        let o: Vec<Json> = found
            .iter()
            .map(|(m, wrong)| {
                let n = &cx.vault.notes[m.hit.note];
                let mut o = json!({"name": n.stem, "path": n.rel, "line": m.hit.line, "said": m.said, "text": m.hit.text});
                if which.misspelt {
                    o["misspelt"] = json!(wrong);
                }
                o
            })
            .collect();
        println!("{}", Json::Array(o));
    } else {
        for (m, wrong) in &found {
            let n = &cx.vault.notes[m.hit.note];
            let spelt = if *wrong {
                format!("  [{}]", m.said)
            } else {
                String::new()
            };
            println!("{}:{}  {}{spelt}", n.stem, m.hit.line, m.hit.text);
        }
        if !cx.quiet {
            let wrong = found.iter().filter(|(_, wrong)| *wrong).count();
            let wrong = if which.misspelt {
                format!(", {wrong} misspelt")
            } else {
                String::new()
            };
            println!("{} unlinked mentions{wrong}", found.len());
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_stats(cx: &Ctx) -> Res<ExitCode> {
    let mut traits: BTreeMap<String, usize> = BTreeMap::new();
    let mut status: BTreeMap<String, usize> = BTreeMap::new();
    let mut folders: BTreeMap<String, usize> = BTreeMap::new();
    for n in &cx.vault.notes {
        for c in &n.traits {
            *traits.entry(c.clone()).or_default() += 1;
        }
        if n.traits.is_empty() {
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
        .map(|s| lorewright_core::check::error_count(&lorewright_core::check::check_errors(&cx.vault, s)));
    if cx.json {
        println!(
            "{}",
            json!({"notes": cx.vault.notes.len(), "traits": traits, "status": status, "folders": folders, "errors": errors})
        );
    } else {
        match errors {
            Some(errors) => println!("{} notes, {errors} checker errors", cx.vault.notes.len()),
            None => println!("{} notes, not checked: {NO_TRAITS}", cx.vault.notes.len()),
        }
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
    // Every step is a plugin's (the map plugin draws the maps), in one transaction. One that fails
    // is left out, and said at the end.
    let bcx = lorewright_plugin::BuildCx::new("", &want, notes, cx.dry_run);
    let steps = lorewright_plugin::build_steps();
    let (lines, failed) = lorewright_plugin::run_build_steps(&steps, &bcx, &mut ops);
    for l in lines {
        println!("{l}");
    }
    let mut trouble: Vec<String> = failed
        .into_iter()
        .map(|(step, why)| format!("step '{step}' failed and was left out: {why}"))
        .collect();
    let plan = ops.plan();
    let files: Vec<String> = plan.edits.iter().map(|e| e.rel.clone()).collect();
    if plan.is_empty() {
        println!("notes: up to date");
    } else if cx.dry_run {
        println!("notes: {} would change", files.len());
    } else {
        let journal = Journal::for_vault(&cx.root).map_err(|e| e.to_string())?;
        let gate = if cx.force { Gate::Warn } else { Gate::Block };
        let worse = plan.worse();
        match plan.commit(gate, Some(&journal)) {
            Ok(_) => println!("notes: {} updated", files.len()),
            Err(e) => {
                // The scripts read the notes, so they don't run on ones that weren't brought up to date.
                trouble.push(match (&e, worse) {
                    (lorewright_core::tx::TxError::Worse { .. }, Some(why)) => why,
                    _ => e.to_string(),
                });
                return Err(trouble.join("\n"));
            }
        }
    }
    // The scripts may run lorewright themselves, and those take their own turns.
    cx.held.take();
    if !cx.dry_run
        && (want.is_empty() || want.contains(&"scripts"))
        && let Err(e) = build_scripts(&cx.root)
    {
        trouble.push(e);
    }
    if trouble.is_empty() {
        Ok(ExitCode::SUCCESS)
    } else {
        Err(trouble.join("\n"))
    }
}

/// The vault's own steps, `[[step]]` in `.lorewright/build.toml`:
///
/// ```toml
/// [[step]]
/// name = "Export"
/// run = "python scripts/export.py"
/// ```
///
/// Run in its root, in order, after the plugins' steps (even if one of those failed). Stops at the
/// first script that fails, as a later one may need what it makes.
fn build_scripts(root: &std::path::Path) -> Res<()> {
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
    for s in cfg.steps {
        let st = shell(&s.run)
            .current_dir(root)
            .status()
            .map_err(|e| format!("{}: {e}", s.name))?;
        if !st.success() {
            return Err(format!("step '{}' failed ({st})", s.name));
        }
        println!("{}: ok", s.name);
    }
    Ok(())
}

/// `line`, to run as it stands in the system's own shell.
#[cfg(windows)]
fn shell(line: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut c = std::process::Command::new("cmd");
    // As an argument its quotes would arrive with backslashes, which cmd takes for text. With /S cmd
    // drops the outer pair and nothing else.
    c.raw_arg(format!("/S /C \"{line}\""));
    c
}

/// `line`, to run as it stands in the system's own shell.
#[cfg(not(windows))]
fn shell(line: &str) -> std::process::Command {
    let mut c = std::process::Command::new("sh");
    c.arg("-c").arg(line);
    c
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
        print!("{}", lorewright_plugin::callout_css(&list));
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

/// `plugins --check`: start every package that came with Lorewright, and name the ones it lacks.
fn check_packages(json: bool) -> Res<ExitCode> {
    use lorewright_registry::packages;
    let packages: Vec<_> = lorewright_registry::bundled()
        .iter()
        .filter_map(|p| packages::running(p.info().id))
        .collect();
    let missing = packages::missing();
    let tried: Vec<_> = packages.iter().map(|p| (p, p.try_out())).collect();
    let whole = missing.is_empty() && tried.iter().all(|(_, r)| r.is_ok());
    if json {
        let rows: Vec<Json> = tried
            .iter()
            .map(|(p, r)| json!({"id": p.manifest.id, "version": p.manifest.version, "error": r.as_ref().err()}))
            .collect();
        println!("{}", json!({"packages": rows, "missing": missing}));
    } else {
        for (p, r) in &tried {
            let how = r.as_ref().err().map_or("starts", |why| why);
            println!("{:<14} {:<14} {how}", p.manifest.id, p.manifest.version);
        }
        if !missing.is_empty() {
            println!(
                "No package here, so the built-in copy runs: {}",
                missing.join(", ")
            );
        }
    }
    Ok(match whole {
        true => ExitCode::SUCCESS,
        false => ExitCode::FAILURE,
    })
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
    let mut installed = all.installed(&settings, None);
    // The CLI's own commands come before any plugin's.
    let own = <Cli as clap::CommandFactory>::command();
    let clashes = &mut installed.clashes;
    installed.offers.commands.retain(|(plugin, c)| {
        let free = own.find_subcommand(c.name).is_none();
        if !free {
            clashes.push(lorewright_plugin::Clash {
                what: "command",
                name: c.name.to_string(),
                kept: "lorewright",
                dropped: plugin,
            });
        }
        free
    });
    if cx.json {
        let o: Vec<Json> = rows
            .iter()
            .map(|(i, on)| json!({"id": i.id, "name": i.name, "kind": i.kind.name(), "on": on, "experimental": i.experimental,
                "package": lorewright_registry::packages::running(i.id).map(|p| &p.manifest.version),
                "requires": all.get(i.id).map(|p| p.requires().to_vec()).unwrap_or_default(),
                "waiting_for": all.needs_missing(&settings, i.id), "about": i.about}))
            .collect();
        let clashes: Vec<Json> = installed
            .clashes
            .iter()
            .map(|c| json!({"what": c.what, "name": c.name, "kept": c.kept, "dropped": c.dropped}))
            .collect();
        println!("{}", json!({"plugins": o, "clashes": clashes}));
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
        let packed = |i: &&str| lorewright_registry::packages::running(i).is_some();
        let packed = rows.iter().map(|(i, _)| i.id).filter(packed).count();
        if packed > 0 {
            println!("note: {packed} run as packages, not as built in (`--check` starts each)");
        }
        for l in all.order_problems() {
            println!("note: {l}");
        }
        for c in &installed.clashes {
            println!("note: {c}");
        }
        for (id, _) in &rows {
            let id = id.id;
            for (_, c) in installed.offers.commands.iter().filter(|(p, _)| *p == id) {
                println!("     lorewright {:<10} {}", c.name, c.about);
            }
            for (_, s) in installed.offers.build_steps.iter().filter(|(p, _)| *p == id) {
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
    let rows: Vec<(&str, hook::Point, Vec<String>)> = hook::points()
        .into_iter()
        .map(|(owner, p)| {
            let who = if p.kind == Kind::Collect {
                Vec::new()
            } else {
                hook::at(p.name).iter().map(|h| h.plugin.to_string()).collect()
            };
            (owner, p, who)
        })
        .collect();
    let trouble = hook::troubles();
    if cx.json {
        let points: Vec<Json> = rows
            .iter()
            .map(|(owner, p, who)| json!({"point": p.name, "kind": p.kind.word(), "about": p.about, "owner": if owner.is_empty() { "core" } else { owner }, "plugins": who}))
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
    for (owner, p, who) in &rows {
        let about = if owner.is_empty() {
            p.about.to_string()
        } else {
            format!("{} ({owner}'s)", p.about)
        };
        let by = match p.kind {
            Kind::Collect => "every plugin, in the order above".to_string(),
            _ if who.is_empty() => "nobody yet".to_string(),
            _ => who.join(" -> "),
        };
        println!("{:<18} {:<8} {}\n{:<27}{}", p.name, p.kind.word(), about, "", by);
    }
    for t in &trouble {
        println!("trouble at {}: {} {}", t.point, t.plugin, t.what);
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_rules(cx: &Ctx) -> Res<ExitCode> {
    use lorewright_core::check::{Level, levels, rules, slug};
    let trouble = lorewright_core::check::levels_trouble(&cx.root);
    let set = levels(&cx.root).unwrap_or_default();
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
        println!("{}", json!({"rules": o, "trouble": trouble}));
    } else {
        trouble.iter().for_each(|t| eprintln!("{t}"));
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

/// What to do about a vault with no `.types/`.
const NO_TRAITS: &str = "this vault has no traits yet: `lorewright init` adds a few to start with";

fn cmd_check(cx: &Ctx, summary: bool, only: &str) -> Res<ExitCode> {
    let schema = cx.schema.as_ref().ok_or(NO_TRAITS)?;
    let findings = check(&cx.vault, schema);
    for t in lorewright_core::check::levels_trouble(&cx.root) {
        eprintln!("{t}");
    }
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
                            let offered = lorewright_core::action::for_finding(f);
                            json!({
                                "id": f.id(kind),
                                "path": f.rel,
                                "message": f.message,
                                "guess": f.guess,
                                "fixers": offered.iter().map(|a| a.id).collect::<Vec<_>>(),
                                "fixes": offered.iter().map(|a| json!({"id": a.id, "does": a.label})).collect::<Vec<_>>(),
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
        let typed = cx.vault.notes.iter().filter(|n| !n.traits.is_empty()).count();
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
                let ask = Ask {
                    select,
                    limit,
                    ..Ask::default()
                };
                return cmd_query(cx, &v.query, &ask);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_after_a_double_dash_are_left_alone() {
        let mut cli = Cli::parse_from(["lorewright", "when", "-q", "--", "--json"]);
        lift_globals(&mut cli);
        assert!(cli.quiet && !cli.json);
        let Cmd::Plugin(words) = &cli.cmd else {
            panic!("when is a plugin's command")
        };
        assert_eq!(words, &["when", "--", "--json"]);
    }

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

/// The plugins the agent files describe and their switches: this vault's, or (`generic`) the
/// built-in ones as they come.
fn agent_plugins(cli: &Cli, generic: bool) -> (lorewright_plugin::Plugins, lorewright_plugin::Settings) {
    if generic {
        (
            lorewright_plugin::Plugins::new(lorewright_registry::built_in()),
            Default::default(),
        )
    } else {
        (plugins(), settings_or_default(&cli.root))
    }
}

fn catalogue(cli: &Cli, generic: bool) -> Vec<agents::Entry> {
    use clap::CommandFactory;
    let (all, settings) = agent_plugins(cli, generic);
    let mut list = agents::catalogue(&Cli::command(), &all, &settings);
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
        let in_group = |e: &&agents::Entry| agents::group_name(&e.group).eq_ignore_ascii_case(&want);
        let named = list
            .iter()
            .any(|e| e.name == want || e.name.starts_with(&format!("{want} ")));
        if !named && list.iter().any(|e| in_group(&e)) {
            let group: Vec<agents::Entry> = list.iter().filter(in_group).cloned().collect();
            match cli.json {
                true => println!("{}", Json::Array(group.iter().map(agents::to_json).collect())),
                false => print!("{}", agents::text_lines(&group).trim_start()),
            }
            return Ok(ExitCode::SUCCESS);
        }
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
            // `timeline` is a command, and the name of a group with others in it.
            let group: Vec<agents::Entry> = list.iter().filter(in_group).cloned().collect();
            if group.len() > found.len() {
                print!("{}", agents::text_lines(&group));
            }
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
                    "computer": "makes, installs or removes plugins on this computer",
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

fn cmd_init(cli: &Cli, preset: &str, type_: Option<&str>) -> Res<ExitCode> {
    let traits = lorewright_starter::traits(preset);
    if let Some(t) = type_.filter(|t| !traits.is_empty() && !traits.contains(t)) {
        return Err(format!(
            "the {preset} preset has no trait '{t}': {}",
            traits.join(", ")
        ));
    }
    let vault = Vault::open(&cli.root).map_err(|e| format!("{}: {e}", cli.root.display()))?;
    let bare: Vec<String> = (vault.notes.iter())
        .filter(|n| n.traits.is_empty())
        .map(|n| n.rel.clone())
        .collect();
    let plain = !bare.is_empty() && type_.is_none();
    let files = lorewright_starter::write(&cli.root, preset, plain, cli.dry_run)?;
    let found = if plain {
        lorewright_starter::suggest(&vault, preset)
    } else {
        Vec::new()
    };
    if cli.json {
        let suggested: Vec<Json> = (found.iter())
            .map(|s| json!({"folder": s.folder, "trait": s.trait_, "sure": s.sure, "notes": s.notes.len()}))
            .collect();
        println!(
            "{}",
            json!({"status": if cli.dry_run { "dry-run" } else { "written" }, "files": files, "traits": traits,
                   "notes": vault.notes.len(), "without_traits": bare.len(), "suggested": suggested})
        );
    } else {
        for f in &files {
            println!("{} {f}", if cli.dry_run { "would write" } else { "written    " });
        }
    }
    let (n, s) = (bare.len(), if bare.len() == 1 { "" } else { "s" });
    match type_ {
        _ if bare.is_empty() => {}
        Some(t) if cli.dry_run => eprintln!("{n} note{s} without a trait would become `{t}`"),
        Some(t) => {
            // Opened again, so the change is planned on the vault as it is now.
            let cx = Ctx {
                root: cli.root.clone(),
                schema: Some(Schema::load(&cli.root.join(".types"))?),
                vault: Vault::open(&cli.root).map_err(|e| format!("{}: {e}", cli.root.display()))?,
                json: cli.json,
                dry_run: false,
                force: cli.force,
                quiet: cli.quiet,
                held: None.into(),
                given: Given::default(),
            };
            return change(&cx, "init", |ops| {
                for rel in &bare {
                    ops.retype(rel, &[t.to_string()], &[])?;
                }
                Ok(())
            });
        }
        None => {
            eprintln!(
                "{n} note{s} without a trait. That's fine: `lorewright check` leaves them be (.lorewright/rules.toml)."
            );
            if found.is_empty() {
                eprintln!(
                    "To give one a trait: lorewright retype <note> --add {}",
                    traits[0]
                );
            } else {
                eprintln!("Going by their folders, these could have one:");
            }
            for s in &found {
                eprintln!(
                    "  lorewright retype --add {} --where 'path contains \"{}/\"'   # {}{}",
                    s.trait_,
                    s.folder,
                    s.notes.len(),
                    if s.sure { "" } else { ", a guess" }
                );
            }
        }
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
    let (all, settings) = agent_plugins(cli, generic);
    let words = match (generic, Schema::load(&cli.root.join(".types"))) {
        (false, Ok(schema)) => {
            let notes = Vault::open(&cli.root).map_err(|e| format!("{}: {e}", cli.root.display()))?;
            words::Words::of(&notes, &schema)
        }
        _ => words::Words::world(),
    };
    let recipes = agents::plugin_recipes(&all, &settings);
    let skill = agents::skill_md(&list, &recipes, &words, vault.as_deref());
    let reference = agents::reference_md(&list, &agents::global_options(&Cli::command()));
    let files: Vec<(PathBuf, String)> = if let Some(dir) = out {
        vec![
            (dir.join("SKILL.md"), skill.clone()),
            (dir.join("reference.md"), reference.clone()),
        ]
    } else if write {
        let is_vault = ["docs", ".types", ".lorewright"]
            .iter()
            .any(|d| cli.root.join(d).is_dir());
        if !is_vault && !generic {
            return Err(format!(
                "{} has no docs/, .types/ or .lorewright/ folder: run this from the vault's root, or pass --root",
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
            if e.declared {
                for a in &e.args {
                    if a.help.trim().is_empty() {
                        missing.push(format!("{}: {} has no help", e.name, a.name));
                    }
                }
                let trivial =
                    e.args.is_empty() || e.name.starts_with("maps ") || e.name.starts_with("views ");
                if e.examples.is_empty() && !trivial {
                    missing.push(format!("{}: no examples", e.name));
                }
            } else if e.details.is_empty() || e.examples.is_empty() {
                missing.push(format!("{} ({}): no help or no examples", e.name, e.source));
            }
        }
        assert!(missing.is_empty(), "{}", missing.join("\n"));
    }

    /// A plugin command that declares its arguments is named as its clap definition is, and the
    /// sub-commands it gives an effect exist.
    #[test]
    fn declared_plugin_commands_match_their_definitions() {
        for p in lorewright_registry::built_in() {
            for c in p.commands() {
                let Some(args) = c.args else { continue };
                let clap = (args.clap)();
                assert_eq!(clap.get_name(), c.name);
                assert!(
                    Cli::command().find_subcommand(c.name).is_none(),
                    "{} is built in too",
                    c.name
                );
                for (sub, _) in args.effects {
                    assert!(clap.find_subcommand(sub).is_some(), "{} has no '{sub}'", c.name);
                }
                clap.debug_assert();
            }
        }
    }

    /// Where two plugins have a command of one name, it is the one that is on that is explained, and
    /// that the words after it are checked by.
    #[test]
    fn a_command_is_the_plugins_that_is_on() {
        static INK: Named = Named("map-ink");
        static MAP: Named = Named("map");
        struct Named(&'static str);
        impl lorewright_plugin::Plugin for Named {
            fn info(&self) -> lorewright_plugin::Info {
                {
                    let mut new_info =
                        lorewright_plugin::Info::new(self.0, self.0, "", lorewright_plugin::Kind::View);
                    new_info.on_by_default = true;
                    new_info.experimental = false;
                    new_info
                }
            }
            fn commands(&self) -> Vec<lorewright_plugin::Command> {
                vec![{
                    let mut new_command =
                        lorewright_plugin::Command::new("maps", "", &|_, _| Ok(String::new()));
                    new_command.help = "";
                    new_command.effect = lorewright_plugin::Effect::Reads;
                    new_command.group = "";
                    new_command
                }]
            }
        }
        let all = lorewright_plugin::Plugins::new(vec![&MAP, &INK]);
        let whose = |on: &str| -> Vec<&str> {
            let on: lorewright_plugin::Settings = toml::from_str(on).unwrap();
            let all = agents::plugin_commands(&all, &on);
            all.iter().map(|(p, _)| p.info().id).collect()
        };
        assert_eq!(whose(""), ["map"], "the first, as when it is run");
        assert_eq!(whose("[plugins]\nmap = false"), ["map-ink"]);
        assert_eq!(whose("[plugins]\nmap = false\nmap-ink = false"), ["map"]);
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join(".lorewright")).unwrap();
        std::fs::write(
            dir.path().join(".lorewright/plugins.toml"),
            "[plugins]\nmap = false\n",
        )
        .unwrap();
        let root = dir.path().to_str().unwrap();
        for words in [
            vec!["maps", "--root", root],
            vec![&format!("--root={root}"), "maps", "--help"],
        ] {
            let on = switches_here(words.iter().map(|w| w.to_string()).collect());
            assert!(!on.is_on(&lorewright_plugin::Plugin::info(&MAP)));
        }
    }

    /// `skills/lorewright/` in the repository is the skill for any vault, written by
    /// `lorewright agents --generic --out skills/lorewright`. Run the tests with
    /// `LOREWRIGHT_BLESS=1` to rewrite it after changing a command.
    #[test]
    fn shipped_skill_is_up_to_date() {
        let list = generic();
        let cli = Cli::try_parse_from(["lorewright", "agents"]).unwrap();
        let (all, settings) = agent_plugins(&cli, true);
        let recipes = agents::plugin_recipes(&all, &settings);
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills/lorewright");
        let want = [
            (
                "SKILL.md",
                agents::skill_md(&list, &recipes, &words::Words::world(), None),
            ),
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
