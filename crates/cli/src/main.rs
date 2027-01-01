//! The `lorewright` command line. Every command reads or changes the vault through the same core
//! the app uses. Changes are planned in memory, checked, and written in one go (or not at all);
//! each one lands in the journal, so `lorewright undo` takes it back.
//!
//! Built for scripts and AI agents as much as people: narrow reads (`get --fields`, `--section`,
//! `outline`, `query --select`), bulk edits (`--where`), batches (`apply`), `--json` and `--dry-run`.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

mod agents;
mod apply;
mod args;
mod build;
mod change;
mod checks;
mod find;
mod package;
mod part;
mod plugins;
mod read;
mod root;
mod setup;
mod survey;
mod views;
mod words;

use apply::cmd_apply;
use args::{Cli, Cmd};
use build::cmd_build;
use change::{change, cmd_history, cmd_undo, no_value, parse_sets, split_args, targets};
use checks::{cmd_act, cmd_actions, cmd_check, cmd_check_profile, cmd_fix, cmd_rules};
use find::{Ask, cmd_query, limit};
use plugins::{check_packages, cmd_callouts, cmd_hooks, cmd_plugin, cmd_plugins, cmd_settings};
use read::{Shown, cmd_context, cmd_get, cmd_get_follow, cmd_get_names, cmd_outline};
use setup::{cmd_agents, cmd_commands, cmd_init};
use survey::{Find, cmd_mentions, cmd_mentions_all, cmd_mentions_names, cmd_missing, cmd_orphans, cmd_stats};
use views::{cmd_views, view_query};

use clap::Parser;
use lorewright_core::{Journal, Schema, Vault};
use serde_json::json;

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
        Cmd::Plugin(words) => cmd_plugin(&cx, &words),
        Cmd::TypesRust { out } => {
            let schema = cx.schema.as_ref().ok_or("no .types/ folder")?;
            let code = lorewright_core::typed::rust_module(schema);
            match out {
                Some(p) => std::fs::write(&p, code).map_err(|e| format!("{}: {e}", p.display()))?,
                None => print!("{code}"),
            }
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Fix { ids, all } => cmd_fix(&cx, &ids, all),
        Cmd::Actions { note } => cmd_actions(&cx, note.as_deref()),
        Cmd::Act { id, note, select } => cmd_act(&cx, &id, note.as_deref(), select.as_deref()),
        Cmd::History { limit } => cmd_history(&cx, limit),
        Cmd::Undo { forget } => cmd_undo(&cx, forget),
    }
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
