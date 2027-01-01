//! What can be typed: every built-in command and its options, which clap checks and writes the help of.

use std::path::PathBuf;

use clap::{Parser, Subcommand};

use crate::package;

#[derive(Parser)]
#[command(
    name = "lorewright",
    version,
    about = "Typed Markdown vault tools",
    long_about = "Typed Markdown vault tools: read, find, link, check and change the notes of a Lorewright vault.\n\nStart here (people and AI agents alike): `lorewright commands` lists every command with one line each, `lorewright <command> --help` explains one with examples, and `lorewright commands --json` gives all of it machine-readably. `lorewright agents --write` puts a skill for Claude, Codex and Gemini into the vault."
)]
pub struct Cli {
    /// The vault's folder: it holds .types/, and the notes in docs/ or, without one, anywhere in it.
    #[arg(long, global = true, default_value = ".", value_name = "path")]
    pub root: PathBuf,
    /// Machine-readable output.
    #[arg(long, global = true)]
    pub json: bool,
    /// Show what a change would do (a diff) and write nothing.
    #[arg(long, global = true)]
    pub dry_run: bool,
    /// Write even if the checker would report more errors afterwards.
    #[arg(long, global = true)]
    pub force: bool,
    /// Only the essentials.
    #[arg(long, short, global = true)]
    pub quiet: bool,
    #[command(subcommand)]
    pub cmd: Cmd,
}

#[derive(Subcommand)]
pub enum Cmd {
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
pub enum ViewCmd {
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
