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

mod site_extras;
mod timeline;

use clap::{Parser, Subcommand};
use lorewright_core::fm::list_items;
use lorewright_core::note::{Note, links};
use lorewright_core::ops::Ops;
use lorewright_core::vault::Target;
use lorewright_core::{Gate, Journal, Schema, Vault, check};
use serde_json::{Value as Json, json};

#[derive(Parser)]
#[command(name = "lorewright", version, about = "Typed Markdown vault tools")]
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
enum Cmd {
    /// Check notes against the trait schemas.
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
    Get {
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
    Outline { note: String },
    /// Everything around a note in one go: fields, outline, links out, links in.
    Context { note: String },
    /// Find notes. `Character && house == [[House Vey]] && age > 16`.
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
        #[arg(long, default_value_t = 0)]
        limit: usize,
    },
    /// Set a field (lists take several values). Two-way links are kept in step.
    /// `set <note> <field> <values...>`, or `set <field> <values...> --where <query>`.
    Set {
        #[arg(required = true)]
        args: Vec<String>,
        /// Every note this query matches (then leave out the note).
        #[arg(long = "where")]
        where_: Option<String>,
    },
    /// Add items to a list field. `add <note> <field> <items...>` or with --where.
    Add {
        #[arg(required = true)]
        args: Vec<String>,
        /// Every note this query matches (then leave out the note).
        #[arg(long = "where")]
        where_: Option<String>,
    },
    /// Remove items from a list field (or clear a scalar). Like `add`.
    Remove {
        #[arg(required = true)]
        args: Vec<String>,
        /// Every note this query matches (then leave out the note).
        #[arg(long = "where")]
        where_: Option<String>,
    },
    /// Rename a note and fix every link to it.
    Rename {
        note: String,
        new_name: String,
        /// Keep the old name as an alias.
        #[arg(long)]
        alias: bool,
    },
    /// Move a note to another folder (under docs/). Links are by name, so none change.
    Move {
        /// `<note> <folder>`, or just `<folder>` with --where.
        #[arg(required = true)]
        args: Vec<String>,
        #[arg(long = "where")]
        where_: Option<String>,
    },
    /// Rename or move a folder (under docs/) with every note in it. `move-folder Places World/Places`
    MoveFolder { from: String, to: String },
    /// Make a note from its traits' templates. `new settlement "Ashford" --in Places --set province=Greyvale`
    New {
        /// Comma-separated traits; the first decides the template's body.
        traits: String,
        name: String,
        /// Folder under docs/.
        #[arg(long = "in", default_value = "")]
        folder: String,
        /// field=value (repeat; lists split on ';').
        #[arg(long = "set")]
        sets: Vec<String>,
        /// Make it in the context of this note: a character from a house gets the house and
        /// affiliation, a settlement from a region gets the province and continent, and the
        /// folder is where that kind of note already lives nearest it.
        #[arg(long)]
        from: Option<String>,
    },
    /// Add or drop traits.
    Retype {
        #[arg(required_unless_present = "where_")]
        note: Option<String>,
        #[arg(long, value_delimiter = ',')]
        add: Vec<String>,
        #[arg(long, value_delimiter = ',')]
        drop: Vec<String>,
        #[arg(long = "where")]
        where_: Option<String>,
    },
    /// Run many commands as one change: a JSON-lines file (or - for stdin), one object a line,
    /// e.g. {"op":"set","note":"Millford","field":"province","values":["Greyvale"]}.
    Apply { file: String },
    /// Link targets with no note yet, most-linked first: the to-do list.
    Missing {
        #[arg(long, default_value_t = 30)]
        limit: usize,
    },
    /// Notes nothing links to.
    Orphans {
        #[arg(long, default_value = "")]
        only: String,
    },
    /// Notes that name this one (or an alias) in plain text without linking it.
    Mentions {
        note: String,
        /// Turn every mention listed into a link.
        #[arg(long)]
        link: bool,
        #[arg(long, default_value_t = 50)]
        limit: usize,
    },
    /// Counts by trait, status and folder.
    Stats,
    /// The plugins built into this CLI that the vault has on (.lorewright/plugins.toml). Views
    /// live in the app, so only plugins that work without it are listed.
    Plugins {
        /// Switch these on (plugin ids).
        #[arg(long, value_delimiter = ',')]
        on: Vec<String>,
        /// Switch these off.
        #[arg(long, value_delimiter = ',')]
        off: Vec<String>,
    },
    /// Every checker rule, its id and how loud it is in this vault (.lorewright/rules.toml).
    Rules,
    /// A command a plugin adds (`lorewright plugins` lists them).
    #[command(external_subcommand)]
    Plugin(Vec<String>),
    /// Bring generated parts up to date: the map at the top of each placed note, the World Map
    /// note, a report of where the map and notes disagree, then the vault's own steps
    /// (.lorewright/build.toml).
    Build {
        /// Only these steps: maps (or its parts place-maps, world-map, map-report), scripts, and
        /// other plugins' steps such as kin-pairs (`lorewright plugins` lists them).
        #[arg(long, value_delimiter = ',')]
        steps: Vec<String>,
        /// Only redraw these notes' maps.
        #[arg(long = "note")]
        notes: Vec<String>,
    },
    /// Write the vault as a website: the browser app, every note as HTML, the map and pictures.
    /// `--public` keeps the wiki's hiding rules (no Story/, no `publish: false` notes, no
    /// "Behind the screen" callouts).
    Site {
        /// Folder to write the site into.
        #[arg(long, default_value = "site")]
        out: PathBuf,
        #[arg(long)]
        public: bool,
        /// The site's title (default: the vault folder's name).
        #[arg(long)]
        title: Option<String>,
        /// GitHub repository (owner/name) the app's Edit button saves to.
        #[arg(long)]
        repo: Option<String>,
        #[arg(long, default_value = "master")]
        branch: String,
    },
    /// Saved views: named queries kept with the vault in .lorewright/queries.toml.
    Views {
        #[command(subcommand)]
        action: ViewCmd,
    },
    /// List recent changes made through Lorewright (newest first).
    History {
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// Undo the newest change. Refuses if a file it touched has changed since.
    Undo {
        /// Drop the newest change from the undo list without writing anything (when its files
        /// were edited since, so undoing it would overwrite that).
        #[arg(long)]
        forget: bool,
    },
    /// Typed field access for Rust code that reads notes: writes a module with a function per field
    /// of every trait (`character::father(&note)`), so a field renamed in .types/ fails to compile
    /// where it is read. Prints it, or writes it to --out.
    TypesRust {
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Mend checker findings by id (from `check --json`): `fix one-way-link:3f9a2c1b` uses its first
    /// fixer, `fix one-way-link:3f9a2c1b=unlist` picks one. `--all` mends every finding that has a
    /// fixer, with its first. With --dry-run, shows the diff only.
    Fix {
        ids: Vec<String>,
        #[arg(long)]
        all: bool,
    },
    /// Make notes with the vault's generators and pipelines (the generators plugin). Shows the draft
    /// and its conflicts; nothing is written until --lock. Keep a draft between calls with --save and
    /// --request, changing it with --pin, --reroll, --off and --fix.
    Gen {
        /// A pipeline, generator or trait (`gen:<name>` for a generator that shares a pipeline's name).
        /// `list` lists them; `check` checks the vault's generator files.
        run: Option<String>,
        /// The note to start from (a city, a house...).
        #[arg(long)]
        from: Option<String>,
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
    /// The titles a character's roles give them, worded by `.lorewright/roles.toml` for who they are
    /// and what the role is of ("Reeve of Old Ashstead"). Without a note: every character with a role.
    Titles { note: Option<String> },
    /// Family around a person: parents and children (stored both ways), partners, and worked-out kin.
    Kin {
        note: String,
        /// Generations up.
        #[arg(long, default_value_t = 2)]
        up: usize,
        /// Generations down.
        #[arg(long, default_value_t = 2)]
        down: usize,
    },
    /// What a is to b by blood or marriage ("first cousin", "sibling's spouse"), with the links used.
    Relation { a: String, b: String },
    /// The shortest chain of links between two notes, either way along each link.
    Path {
        a: String,
        b: String,
        /// Only through these fields (comma-separated), e.g. parents,children,spouse.
        #[arg(long)]
        via: Option<String>,
    },
    /// Every tie a note has: its links out, the links in, and worked-out kin.
    Ties { note: String },
    /// Partners, kin and friends who stand on rival sides, with why.
    Tensions,
    /// Who stands with a faction or house; with two, who stands with both or has kin across.
    Sides { a: String, b: Option<String> },
    /// What the world map knows about a point ("x,y" fractions): the region, rivers, coast,
    /// mountains and settlements around it. What a generator made there reads as `{here.*}`.
    Here { at: String },
    /// Follow the painted map from one point to another (map fractions "x,y"), along pixels like
    /// those at the two ends: prints the corners as JSON, ready for the map file.
    Trace {
        from: String,
        to: String,
        /// The place whose map to follow (default: the world map).
        #[arg(long)]
        map: Option<String>,
    },
    /// The vault's maps: the world map, and maps of single places (a city, a district).
    Maps {
        #[command(subcommand)]
        action: MapCmd,
    },
    /// What has changed in the vault's git repository, and how far it is from the remote.
    Status,
    /// Bring in what changed on the remote (fast-forward, or merge).
    Pull,
    /// Commit the given files (paths from the vault's root) and push them to the remote.
    /// Without files, pushes what is already committed. Other changes stay uncommitted.
    Publish {
        #[arg(short, long, default_value = "Edits in Lorewright")]
        message: String,
        files: Vec<String>,
    },
    /// One sync round: move stale git locks aside, bring in what changed elsewhere (leaving a
    /// safety ref), commit the given files, and push if the checker finds no errors. Never forces.
    Sync {
        #[arg(short, long, default_value = "")]
        message: String,
        /// Only bring changes in; don't push.
        #[arg(long)]
        no_push: bool,
        /// List the safety refs left before changes came in, instead of syncing.
        #[arg(long)]
        refs: bool,
        /// Files to commit (paths from the vault's root). Nothing else is committed.
        files: Vec<String>,
    },
    /// Dated notes in order (ages, events, lives), in the world's own dates.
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
    When { note: String },
    /// What happened between two dates or notes.
    Between {
        a: String,
        b: String,
        #[arg(long = "where")]
        where_: Option<String>,
    },
    /// Who was alive at a date (or during a note's span).
    Alive {
        date: String,
        #[arg(long = "where")]
        where_: Option<String>,
    },
    /// Change a note's date.
    Date {
        #[command(subcommand)]
        action: timeline::DateCmd,
    },
    /// Work on dates across the vault.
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
    New { place: String, picture: PathBuf },
    /// Put a note on a place's map as a point: at "x,y" (map fractions), or on a free spot of dry
    /// land near the middle (or near --near "x,y").
    Place {
        /// The place whose map it goes on.
        map: String,
        name: String,
        #[arg(long)]
        at: Option<String>,
        #[arg(long)]
        near: Option<String>,
    },
    /// Which maps a note is on, and where.
    Find { name: String },
    /// Smart region fill: the outline of the painted region around "x,y" (map fractions), as an
    /// area's corners. With --save NAME it is written to the map as NAME's area.
    Fill {
        at: String,
        /// The place whose map to fill on (default: the world map).
        #[arg(long)]
        map: Option<String>,
        /// How far the fill spreads into different colours (default 30).
        #[arg(long, default_value_t = 30.)]
        spread: f64,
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
        name: String,
        /// Comma-separated fields to print for each match.
        #[arg(long, value_delimiter = ',')]
        select: Vec<String>,
        #[arg(long, default_value_t = 0)]
        limit: usize,
    },
    /// Save a query as a view (replaces a view of the same name).
    Save { name: String, query: String },
    /// Delete a saved view.
    Rm { name: String },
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
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}

/// The plugins built into the CLI: the ones with no UI.
fn plugins() -> lorewright_plugin::Plugins {
    lorewright_plugin::Plugins::new(vec![
        // First, so its map steps run first in `lorewright build`.
        &lorewright_map::MAP,
        &lorewright_lore_rules::LORE_RULES,
        &lorewright_publish::PUBLISH,
        &lorewright_lineage::LINEAGE,
        &lorewright_knowledge::KNOWLEDGE,
        &lorewright_timeline::TIMELINE,
        &lorewright_export::EXPORT,
        &lorewright_handout::HANDOUT,
        &lorewright_calendar::CALENDAR,
        &lorewright_rpg_pack::RPG_PACK,
    ])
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
    let vault = Vault::open(&cli.root).map_err(|e| format!("{}: {e}", cli.root.display()))?;
    // The vault's switched-on plugins add their checker rules and traits.
    plugins().install(&lorewright_plugin::Settings::load(&cli.root)?);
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
            ops.create_from(&traits, &name, &folder, fields, from.as_deref())
                .map(|_| ())
        }),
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
        Cmd::Site {
            out,
            public,
            title,
            repo,
            branch,
        } => cmd_site(&cx, &out, public, title, repo, branch),
        Cmd::Missing { limit } => cmd_missing(&cx, limit),
        Cmd::Orphans { only } => cmd_orphans(&cx, &only),
        Cmd::Mentions { note, link, limit } => cmd_mentions(&cx, &note, link, limit),
        Cmd::Stats => cmd_stats(&cx),
        Cmd::Plugins { on, off } => cmd_plugins(&cx, &on, &off),
        Cmd::Rules => cmd_rules(&cx),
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
            };
            let out = (command.run)(&pcx, args)?;
            if !out.is_empty() {
                println!("{}", out.trim_end());
            }
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Status => {
            need(&cx.root, "publish")?;
            let s = lorewright_publish::git::status(&cx.root)?;
            if cx.json {
                let changes: Vec<Json> = s
                    .changes
                    .iter()
                    .map(|c| serde_json::json!({"path": c.path, "change": c.word()}))
                    .collect();
                println!(
                    "{}",
                    serde_json::json!({"branch": s.branch, "remote": s.remote.map(|r| r.0),
                        "ahead": s.ahead, "behind": s.behind, "changes": changes})
                );
            } else {
                let remote = s.remote.map(|r| r.0).unwrap_or_else(|| "no remote".into());
                println!("{} -> {remote}: {} ahead, {} behind", s.branch, s.ahead, s.behind);
                for c in &s.changes {
                    println!("{:8} {}", c.word(), c.path);
                }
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
            let mut picked: Vec<lorewright_core::check::Fix> = Vec::new();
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
                    let fix = match fixer {
                        Some(name) => f
                            .fixes
                            .iter()
                            .find(|x| x.name == name)
                            .ok_or(format!("{id} has no fixer called '{name}'"))?,
                        None => match f.fixes.first() {
                            Some(x) => x,
                            None if all => continue,
                            None => return Err(format!("{id} has no fixer: mend it by hand")),
                        },
                    };
                    picked.push(fix.clone());
                }
            }
            let found = picked.len();
            if found == 0 {
                return Err(if all {
                    "nothing to fix".into()
                } else {
                    "no finding with that id (run check --json)".into()
                });
            }
            change(&cx, "fix", move |ops| {
                for f in &picked {
                    let v = std::slice::from_ref(&f.value);
                    match f.op {
                        "add" => ops.add(&f.rel, &f.field, v)?,
                        "remove" => ops.remove(&f.rel, &f.field, v)?,
                        _ => ops.set(&f.rel, &f.field, v)?,
                    }
                }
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
        Cmd::Titles { note } => {
            let roles = lorewright_core::roles::Roles::load(&cx.root)?;
            let mut out: Vec<(String, Vec<String>)> = Vec::new();
            for n in &cx.vault.notes {
                if let Some(want) = &note
                    && !n.stem.eq_ignore_ascii_case(want.trim_matches(['[', ']']))
                {
                    continue;
                }
                let t = roles.titles(&cx.vault, n);
                if !t.is_empty() {
                    out.push((n.stem.clone(), t));
                }
            }
            if cx.json {
                println!("{}", serde_json::to_string(&out).map_err(|e| e.to_string())?);
            } else {
                for (n, t) in &out {
                    println!("{n}: {}", t.join("; "));
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Kin { note, up, down } => cmd_kin(&cx, &note, up, down),
        Cmd::Relation { a, b } => cmd_relation(&cx, &a, &b),
        Cmd::Path { a, b, via } => cmd_path(&cx, &a, &b, via.as_deref()),
        Cmd::Ties { note } => cmd_ties(&cx, &note),
        Cmd::Tensions => cmd_tensions(&cx),
        Cmd::Sides { a, b } => cmd_sides(&cx, &a, b.as_deref()),
        Cmd::Here { at } => {
            let at = point(&at)?;
            let files = lorewright_build::Config::load(&cx.root)?
                .map_files(&cx.root)
                .ok_or("this vault has no world map")?;
            let map = lorewright_build::map::load(&files.data)?;
            let ops = Ops::new(&cx.vault, cx.schema.as_ref(), "here");
            let img = lorewright_build::trace::open(&files.image).ok();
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
            let img = lorewright_build::trace::open(&image)?;
            let pts: Vec<[f64; 2]> = lorewright_build::trace::trace(&img, a, b)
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
        Cmd::Pull => {
            println!("{}", {
                need(&cx.root, "publish")?;
                lorewright_publish::git::pull(&cx.root)?
            });
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Publish { message, files } => {
            println!("{}", {
                need(&cx.root, "publish")?;
                lorewright_publish::git::publish(&cx.root, &files, &message)?
            });
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Sync {
            message,
            no_push,
            refs,
            files,
        } => {
            need(&cx.root, "publish")?;
            use lorewright_publish::sync;
            if refs {
                let r = sync::safety_refs(&cx.root);
                if cx.json {
                    println!("{}", json!(r));
                } else if r.is_empty() {
                    println!("no safety refs yet");
                } else {
                    for (name, sha, subject) in r {
                        println!("{name}  {sha}  {subject}");
                    }
                }
                return Ok(ExitCode::SUCCESS);
            }
            let round = sync::Round {
                commit: files,
                message,
                push: !no_push,
            };
            let rep = sync::sync_once(&cx.root, &round, &|root| {
                let Ok(v) = Vault::open(root) else { return 1 };
                match Schema::load(&root.join(".types")) {
                    Ok(s) => check(&v, &s).values().flatten().filter(|f| !f.warning).count(),
                    Err(_) => 0,
                }
            })?;
            if cx.json {
                println!("{}", serde_json::to_string(&rep).map_err(|e| e.to_string())?);
            } else {
                println!("{}", rep.line());
                if let Some(r) = &rep.safety_ref {
                    println!("before: {r} (lorewright sync --refs)");
                }
            }
            Ok(ExitCode::SUCCESS)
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
                "retype" => {
                    for n in names.map_err(at)? {
                        ops.retype(&n, &st.list("add"), &st.list("drop")).map_err(at)?;
                    }
                }
                other => {
                    return Err(at(format!(
                        "unknown op '{other}' (set, add, remove, rename, move, new, retype)"
                    )));
                }
            }
        }
        Ok(())
    })
}

// ---------- reads ----------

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
fn outline(body: &str) -> Vec<(usize, String, usize, usize)> {
    let lines: Vec<&str> = body.lines().collect();
    let mut out: Vec<(usize, String, usize, usize)> = Vec::new();
    let mut fence = false;
    for (i, l) in lines.iter().enumerate() {
        if l.trim_start().starts_with("```") {
            fence = !fence;
        }
        if fence {
            continue;
        }
        let level = l.chars().take_while(|&c| c == '#').count();
        if (1..=6).contains(&level) && l[level..].starts_with(' ') {
            out.push((level, l[level..].trim().to_string(), i, 0));
        }
    }
    for k in 0..out.len() {
        let end = out[k + 1..]
            .iter()
            .find(|h| h.0 <= out[k].0)
            .map(|h| h.2)
            .unwrap_or(lines.len());
        out[k].3 = end - out[k].2;
    }
    out
}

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
        let resolved = cx.vault.resolve(&t).is_some();
        let list = if resolved { &mut out_links } else { &mut missing };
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
        .map(|h| format!("{}{}", "#".repeat(h.0), h.1))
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

fn cmd_query(cx: &Ctx, expr: &str, select: &[String], count: bool, limit: usize) -> Res<ExitCode> {
    let ops = Ops::new(&cx.vault, cx.schema.as_ref(), "query");
    let mut hits = ops.query(expr)?;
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
                    o[k] = field_json(n.field(k).unwrap_or(""));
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
                    .map(|k| field_text(n.field(k).unwrap_or("")))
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

fn cmd_mentions(cx: &Ctx, name: &str, link: bool, limit: usize) -> Res<ExitCode> {
    let note = find(cx, name)?;
    let i = cx.vault.index_of(&note.rel).ok_or("note not found")?;
    let found = lorewright_core::search::unlinked_mentions(&cx.vault, i, limit);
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
    let bcx = lorewright_plugin::BuildCx {
        steps: &want,
        notes,
        dry_run: cx.dry_run,
    };
    let settings = lorewright_plugin::Settings::load(&cx.root)?;
    for p in plugins().enabled(&settings) {
        for s in p.build_steps() {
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
        for l in lorewright_build::scripts(&cx.root)? {
            println!("{l}");
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_plugins(cx: &Ctx, on: &[String], off: &[String]) -> Res<ExitCode> {
    let all = plugins();
    let mut settings = lorewright_plugin::Settings::load(&cx.root)?;
    for (ids, state) in [(on, true), (off, false)] {
        for id in ids {
            let p = all.get(id).ok_or_else(|| format!("no plugin called '{id}'"))?;
            settings.set(&p.info(), state);
        }
    }
    if !(on.is_empty() && off.is_empty()) && !cx.dry_run {
        settings.save(&cx.root)?;
    }
    let rows: Vec<_> = all
        .all()
        .iter()
        .map(|p| (p.info(), settings.is_on(&p.info())))
        .collect();
    if cx.json {
        let o: Vec<Json> = rows
            .iter()
            .map(|(i, on)| json!({"id": i.id, "name": i.name, "kind": i.kind.name(), "on": on, "about": i.about}))
            .collect();
        println!("{}", json!({"plugins": o}));
    } else {
        for (i, on) in &rows {
            println!(
                "{:<4} {:<14} {:<6} {}",
                if *on { "on" } else { "off" },
                i.id,
                i.kind.name(),
                i.about
            );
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
                                "fixers": f.fixes.iter().map(|x| x.name).collect::<Vec<_>>(),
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

fn cmd_site(
    cx: &Ctx,
    out: &std::path::Path,
    public: bool,
    title: Option<String>,
    repo: Option<String>,
    branch: String,
) -> Result<ExitCode, String> {
    let title = title.unwrap_or_else(|| {
        let root = cx.root.canonicalize().unwrap_or_else(|_| cx.root.clone());
        root.file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Lore".into())
    });
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    // Every map: the world map, then maps of single places, each picture shrunk into files/.
    let atlas = lorewright_build::atlas::Atlas::load(&cx.root);
    let mut maps = Vec::new();
    for (k, m) in atlas.maps.iter().enumerate() {
        let text = std::fs::read_to_string(&m.data).map_err(|e| format!("{}: {e}", m.data.display()))?;
        let v: Json = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", m.data.display()))?;
        let file = if k == 0 {
            "files/world-map.jpg".to_string()
        } else {
            format!("files/map-{k}.jpg")
        };
        let size = lorewright_build::preview(&m.image, &out.join(&file), 4096)?;
        maps.push(lorewright_site::Map {
            name: m.name.clone(),
            of: m.of.clone(),
            parent: m.parent,
            image: file,
            size,
            features: v.get("features").cloned().unwrap_or(Json::Null),
        });
    }
    let opts = lorewright_site::Options {
        public,
        title,
        repo,
        branch,
        thumbnail: Some(Box::new(|from, to, max| {
            lorewright_build::preview(from, to, max).map(|_| ())
        })),
        extras: Some(site_extras::extras(&cx.vault, out, public)?),
    };
    let s = lorewright_site::export(&cx.vault, out, &opts, maps)?;
    if cx.json {
        println!(
            "{}",
            json!({"notes": s.notes, "hidden": s.hidden, "files": s.files, "wasm": s.wasm, "out": out})
        );
    } else if !cx.quiet {
        println!(
            "wrote {} notes{} and {} pictures to {}{}",
            s.notes,
            if s.hidden > 0 {
                format!(" ({} kept off the public site)", s.hidden)
            } else {
                String::new()
            },
            s.files,
            out.display(),
            if s.wasm {
                ""
            } else {
                " (without WebAssembly: queries and the edit preview are off)"
            }
        );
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
fn pick_map(cx: &Ctx, place: Option<&str>) -> Res<lorewright_build::atlas::MapInfo> {
    let atlas = lorewright_build::atlas::Atlas::load(&cx.root);
    let i = match place {
        Some(p) => atlas.of_place(p).ok_or(format!("{p} has no map of its own"))?,
        None => 0,
    };
    atlas.maps.get(i).cloned().ok_or("this vault has no map".into())
}

fn cmd_maps(cx: &Ctx, action: MapCmd) -> Res<ExitCode> {
    use lorewright_build::{atlas, fill, map};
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
                    let img = lorewright_build::trace::open(&m.image).ok();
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
            let img = lorewright_build::trace::open(&m.image)?;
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

// ---- Tracing ties (read-only) ----

fn graph_find(g: &lorewright_core::kin::Graph, name: &str) -> Res<usize> {
    g.find(name).ok_or_else(|| format!("no note called '{name}'"))
}

fn emit(cx: &Ctx, json: Json, text: impl FnOnce() -> String) -> Res<ExitCode> {
    if cx.json {
        println!("{json}");
    } else {
        let t = text();
        if !t.is_empty() {
            println!("{t}");
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn hops_text(hops: &[lorewright_core::kin::Hop]) -> String {
    let mut out = String::new();
    for (k, h) in hops.iter().enumerate() {
        if k == 0 {
            out.push_str(&h.from);
        }
        match h.dir.as_str() {
            "out" => out.push_str(&format!(" -{}-> {}", h.field, h.to)),
            _ => out.push_str(&format!(" <-{}- {}", h.field, h.to)),
        }
    }
    out
}

fn cmd_kin(cx: &Ctx, note: &str, up: usize, down: usize) -> Res<ExitCode> {
    let g = lorewright_core::kin::Graph::build(&cx.vault);
    let i = graph_find(&g, note)?;
    fn tree(
        g: &lorewright_core::kin::Graph,
        i: usize,
        depth: usize,
        next: &dyn Fn(usize) -> Vec<usize>,
        seen: &mut Vec<usize>,
    ) -> Json {
        let mut kids = Vec::new();
        if depth > 0 {
            for j in next(i) {
                if !seen.contains(&j) {
                    seen.push(j);
                    kids.push(tree(g, j, depth - 1, next, seen));
                }
            }
        }
        let partners: Vec<String> = g.partners(i).into_iter().map(|p| g.name(p)).collect();
        json!({"name": g.name(i), "partners": partners, "next": kids})
    }
    let ups = tree(&g, i, up, &|x| g.parents(x), &mut vec![i]);
    let downs = tree(&g, i, down, &|x| g.children(x), &mut vec![i]);
    let siblings: Vec<String> = g.siblings(i).into_iter().map(|x| g.name(x)).collect();
    let j = json!({"note": g.name(i), "partners": downs["partners"], "siblings": siblings,
        "ancestors": ups["next"], "descendants": downs["next"]});
    emit(cx, j.clone(), || {
        fn lines(v: &Json, pad: usize, out: &mut Vec<String>) {
            for n in v.as_array().into_iter().flatten() {
                let partners = n["partners"]
                    .as_array()
                    .map(|p| p.iter().filter_map(Json::as_str).collect::<Vec<_>>().join(", "));
                let with = match partners {
                    Some(p) if !p.is_empty() => format!("  (with {p})"),
                    _ => String::new(),
                };
                out.push(format!(
                    "{}{}{with}",
                    "  ".repeat(pad),
                    n["name"].as_str().unwrap_or("")
                ));
                lines(&n["next"], pad + 1, out);
            }
        }
        let mut out = vec![g.name(i)];
        let p = j["partners"]
            .as_array()
            .map(|p| p.iter().filter_map(Json::as_str).collect::<Vec<_>>().join(", "))
            .unwrap_or_default();
        if !p.is_empty() {
            out.push(format!("partners: {p}"));
        }
        if !siblings.is_empty() {
            out.push(format!("siblings (worked out): {}", siblings.join(", ")));
        }
        if j["ancestors"].as_array().is_some_and(|a| !a.is_empty()) {
            out.push("ancestors:".into());
            lines(&j["ancestors"], 1, &mut out);
        }
        if j["descendants"].as_array().is_some_and(|a| !a.is_empty()) {
            out.push("descendants:".into());
            lines(&j["descendants"], 1, &mut out);
        }
        if out.len() == 1 {
            out.push("no kin written (parents, children, spouse)".into());
        }
        out.join("\n")
    })
}

fn cmd_relation(cx: &Ctx, a: &str, b: &str) -> Res<ExitCode> {
    let g = lorewright_core::kin::Graph::build(&cx.vault);
    let (ia, ib) = (graph_find(&g, a)?, graph_find(&g, b)?);
    match g.relation(ia, ib) {
        Some(r) => emit(cx, serde_json::to_value(&r).map_err(|e| e.to_string())?, || {
            let through = r
                .through
                .as_ref()
                .map(|t| format!(" (through {t})"))
                .unwrap_or_default();
            format!(
                "{} is {}'s {}{through}\n{}",
                g.name(ia),
                g.name(ib),
                r.term,
                hops_text(&r.path)
            )
        }),
        None => emit(cx, Json::Null, || {
            format!("{} and {} are not kin by what's written", g.name(ia), g.name(ib))
        }),
    }
}

fn cmd_path(cx: &Ctx, a: &str, b: &str, via: Option<&str>) -> Res<ExitCode> {
    let g = lorewright_core::kin::Graph::build(&cx.vault);
    let (ia, ib) = (graph_find(&g, a)?, graph_find(&g, b)?);
    let fields: Vec<String> = via
        .map(|v| {
            v.split(',')
                .map(|f| f.trim().to_lowercase())
                .filter(|f| !f.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let refs: Vec<&str> = fields.iter().map(String::as_str).collect();
    let hops = g.path(ia, ib, via.map(|_| refs.as_slice()));
    match hops {
        Some(h) => emit(cx, serde_json::to_value(&h).map_err(|e| e.to_string())?, || {
            hops_text(&h)
        }),
        None => emit(cx, Json::Null, || {
            format!("no chain of links from {} to {}", g.name(ia), g.name(ib))
        }),
    }
}

fn cmd_ties(cx: &Ctx, note: &str) -> Res<ExitCode> {
    let g = lorewright_core::kin::Graph::build(&cx.vault);
    let i = graph_find(&g, note)?;
    let ties = g.ties(i);
    emit(
        cx,
        serde_json::to_value(&ties).map_err(|e| e.to_string())?,
        || {
            let mut by: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
            for t in &ties {
                by.entry((t.dir.clone(), t.field.clone()))
                    .or_default()
                    .push(t.note.clone());
            }
            by.iter()
                .map(|((dir, f), ns)| {
                    let label = match dir.as_str() {
                        "out" => format!("{f}:"),
                        "in" => format!("named in {f} by:"),
                        _ => format!("{f} (worked out):"),
                    };
                    format!("{label} {}", ns.join(", "))
                })
                .collect::<Vec<_>>()
                .join("\n")
        },
    )
}

fn cmd_tensions(cx: &Ctx) -> Res<ExitCode> {
    let g = lorewright_core::kin::Graph::build(&cx.vault);
    let t = g.tensions();
    emit(cx, serde_json::to_value(&t).map_err(|e| e.to_string())?, || {
        if t.is_empty() {
            return "no ties across rival sides".into();
        }
        t.iter()
            .map(|x| format!("{} and {} ({}): {}", x.a, x.b, x.tie, x.why))
            .collect::<Vec<_>>()
            .join("\n")
    })
}

fn cmd_sides(cx: &Ctx, a: &str, b: Option<&str>) -> Res<ExitCode> {
    let g = lorewright_core::kin::Graph::build(&cx.vault);
    let ia = graph_find(&g, a)?;
    let ma = g.members(ia);
    let names = |v: &[usize]| v.iter().map(|&x| g.name(x)).collect::<Vec<_>>();
    let Some(b) = b else {
        let m = names(&ma);
        return emit(cx, json!({"side": g.name(ia), "members": m}), || {
            format!("{} ({}): {}", g.name(ia), m.len(), m.join(", "))
        });
    };
    let ib = graph_find(&g, b)?;
    let mb = g.members(ib);
    let both: Vec<usize> = ma.iter().copied().filter(|x| mb.contains(x)).collect();
    let mut across: Vec<Json> = Vec::new();
    for &x in &ma {
        for &y in &mb {
            if x != y
                && !both.contains(&x)
                && !both.contains(&y)
                && let Some(r) = g.relation(x, y)
            {
                across.push(json!({"a": g.name(x), "b": g.name(y), "term": r.term}));
            }
        }
    }
    let rivals = g.rivals(ia, ib);
    let j = json!({"a": g.name(ia), "b": g.name(ib), "rivals": rivals,
        "a_members": names(&ma), "b_members": names(&mb), "both": names(&both), "kin_across": across});
    emit(cx, j, || {
        let mut out = vec![format!(
            "{} ({}) and {} ({}){}",
            g.name(ia),
            ma.len(),
            g.name(ib),
            mb.len(),
            if rivals { ": rivals" } else { "" }
        )];
        if !both.is_empty() {
            out.push(format!("with both: {}", names(&both).join(", ")));
        }
        for k in &across {
            out.push(format!(
                "kin across: {} is {}'s {}",
                k["a"].as_str().unwrap_or(""),
                k["b"].as_str().unwrap_or(""),
                k["term"].as_str().unwrap_or("")
            ));
        }
        out.join("\n")
    })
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
