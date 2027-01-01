//! Commands that need no vault: what the command line has (`commands`), a new vault (`init`), and the
//! files that tell an agent of it (`agents`).

use std::path::PathBuf;
use std::process::ExitCode;

use lorewright_core::{Schema, Vault};
use serde_json::{Value as Json, json};

use crate::args::Cli;
use crate::change::change;
use crate::{Ctx, Given, Res, agents, plugins, words};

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

pub fn cmd_commands(cli: &Cli, name: &[String]) -> Res<ExitCode> {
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

pub fn cmd_init(cli: &Cli, preset: &str, type_: Option<&str>) -> Res<ExitCode> {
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

pub fn cmd_agents(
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
    use crate::switches_here;
    use clap::{CommandFactory, Parser};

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
