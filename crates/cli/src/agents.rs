//! What an AI agent (or a script) needs to drive the CLI without guessing.
//!
//! `lorewright commands` lists every command this vault has: the built-in ones (read from clap,
//! so they can't drift from the parser), the switched-on plugins'.
//! `--json` gives each one's usage, arguments, options, examples and what it changes.
//!
//! `lorewright agents` turns the same list into an agent skill: a `SKILL.md` (the open Agent
//! Skills format Claude Code, Codex, Gemini CLI, Cursor and others read) with a `reference.md`
//! beside it, and a short block in `AGENTS.md` / `GEMINI.md` pointing at it.

use std::path::Path;

use clap::{Arg, ArgAction, Command as ClapCommand};
use lorewright_plugin::Effect;
use serde_json::{Value as Json, json};

use crate::words::Words;

/// One command as an agent sees it.
#[derive(Debug, Clone)]
pub struct Entry {
    /// The words after `lorewright` (`get`, `maps place`).
    pub name: String,
    /// `lorewright get <note> [--fields <a,b>] ...`.
    pub usage: String,
    /// One line.
    pub summary: String,
    /// The rest of its help: details, without the examples.
    pub details: String,
    pub args: Vec<ArgInfo>,
    pub examples: Vec<String>,
    /// What it changes.
    pub effect: Effect,
    /// `built-in`, or the plugin that brings it.
    pub source: String,
    /// The group it is listed under.
    pub group: String,
    /// Whether the vault has its plugin switched on (built-ins always are).
    pub on: bool,
    /// Its arguments are declared with clap, so `args` holds them; otherwise `details` spells them
    /// out too.
    pub declared: bool,
}

#[derive(Debug, Clone)]
pub struct ArgInfo {
    /// `note`, or `--fields`.
    pub name: String,
    /// `positional`, `option` (takes a value) or `flag`.
    pub kind: &'static str,
    pub value: Option<String>,
    pub help: String,
    pub default: Option<String>,
    pub required: bool,
    pub repeatable: bool,
}

/// What a built-in command changes. A plugin's says so itself ([`lorewright_plugin::Command`]).
fn built_in_effect(name: &str) -> Effect {
    match name {
        "set" | "add" | "remove" | "rename" | "move" | "move-folder" | "new" | "write" | "retype"
        | "apply" | "undo" | "fix" | "build" | "views save" | "views rm" | "act" => Effect::Writes,
        "mentions" => Effect::WritesWith("--link"),
        "plugins" => Effect::WritesWith("--on/--off"),
        "agents" => Effect::FilesWith("--write"),
        "init" => Effect::Files,
        "settings" => Effect::FilesWith("--set/--reset"),
        "types-rust" => Effect::FilesWith("--out"),
        "package list" | "package catalogue" => Effect::Reads,
        "package new" | "package build" | "package pack" => Effect::Files,
        n if n.starts_with("package ") => Effect::Computer,
        _ => Effect::Reads,
    }
}

/// The groups the CLI's own commands are listed under, in reading order.
const BUILT_IN_GROUPS: &[&str] = &[
    "Start here",
    "Read and find",
    "Change notes",
    "Check and mend",
    "Build",
    "Packages",
    "Other",
];

fn group_of(name: &str) -> &'static str {
    let first = name.split(' ').next().unwrap_or(name);
    match first {
        "commands" | "init" | "agents" => "Start here",
        "get" | "outline" | "context" | "query" | "views" | "stats" | "missing" | "orphans" | "mentions" => {
            "Read and find"
        }
        "set" | "add" | "remove" | "rename" | "move" | "move-folder" | "new" | "write" | "retype"
        | "apply" | "history" | "undo" | "actions" | "act" => "Change notes",
        "check" | "rules" | "fix" | "plugins" | "settings" | "hooks" | "callouts" | "types-rust" => {
            "Check and mend"
        }
        "build" => "Build",
        "package" => "Packages",
        _ => "Other",
    }
}

/// Every plugin's commands, each name once. Two plugins may have one of the same name, as when one
/// stands in for the other: it is the one that is on here, as that is the one that runs.
pub fn plugin_commands(
    plugins: &lorewright_plugin::Plugins,
    settings: &lorewright_plugin::Settings,
) -> Vec<(&'static dyn lorewright_plugin::Plugin, lorewright_plugin::Command)> {
    let (on, off): (Vec<_>, Vec<_>) =
        (plugins.all_commands().into_iter().enumerate()).partition(|(_, (p, _))| settings.is_on(&p.info()));
    let mut names = std::collections::BTreeSet::new();
    let mut kept: Vec<_> = (on.into_iter().chain(off))
        .filter(|(_, (_, c))| names.insert(c.name.to_lowercase()))
        .collect();
    kept.sort_by_key(|(place, _)| *place);
    kept.into_iter().map(|(_, c)| c).collect()
}

/// Every command: built-ins from clap, then each plugin's (switched on or not, marked).
pub fn catalogue(
    cli: &ClapCommand,
    plugins: &lorewright_plugin::Plugins,
    settings: &lorewright_plugin::Settings,
) -> Vec<Entry> {
    let mut out = Vec::new();
    for sub in cli.get_subcommands() {
        if sub.get_name() == "help" || sub.is_hide_set() {
            continue;
        }
        let from = Origin {
            source: "built-in".into(),
            group: group_of(sub.get_name()).into(),
            effect: &built_in_effect,
            on: true,
        };
        walk(sub, "", &[], &from, &mut out);
    }
    let built_in: std::collections::BTreeSet<String> = out.iter().map(|e| e.name.clone()).collect();
    for (p, c) in plugin_commands(plugins, settings) {
        let info = p.info();
        let on = settings.is_on(&info);
        if built_in.contains(c.name) {
            continue; // a built-in of the same name wins
        }
        let source = format!("plugin {}", info.id);
        let group = match c.group {
            "" => format!("{} (plugin)", info.name),
            g => g.to_string(),
        };
        if let Some(args) = c.args {
            let effect = |name: &str| {
                args.effects
                    .iter()
                    .find(|(sub, _)| name.strip_prefix(c.name).is_some_and(|r| r.trim_start() == *sub))
                    .map_or(c.effect, |(_, e)| *e)
            };
            let from = Origin {
                source,
                group,
                effect: &effect,
                on,
            };
            walk(&(args.clap)(), "", &[], &from, &mut out);
            continue;
        }
        let (args_part, summary) = c.usage_and_summary();
        let usage = format!("lorewright {} {}", c.name, args_part)
            .trim_end()
            .to_string();
        let (details, examples) = split_examples(c.help);
        out.push(Entry {
            name: c.name.to_string(),
            usage,
            summary: summary.clone(),
            args: parse_help_args(&details),
            details,
            examples,
            effect: c.effect,
            source,
            group,
            on,
            declared: false,
        });
    }
    out
}

/// Where a clap command comes from: what its entries say beyond what clap knows.
struct Origin<'a> {
    source: String,
    group: String,
    effect: &'a dyn Fn(&str) -> Effect,
    on: bool,
}

fn walk(cmd: &ClapCommand, prefix: &str, inherited: &[String], from: &Origin, out: &mut Vec<Entry>) {
    let name = if prefix.is_empty() {
        cmd.get_name().to_string()
    } else {
        format!("{prefix} {}", cmd.get_name())
    };
    let subs: Vec<&ClapCommand> = cmd
        .get_subcommands()
        .filter(|s| s.get_name() != "help" && !s.is_hide_set())
        .collect();
    let (_, mut examples) = split_examples(&cmd.get_after_help().map(|s| s.to_string()).unwrap_or_default());
    if !subs.is_empty() {
        // A group's examples go to the subcommands they use.
        for s in subs {
            walk(s, &name, &examples, from, out);
        }
        return;
    }
    if examples.is_empty() {
        let lead = format!("lorewright {name}");
        examples = inherited
            .iter()
            .filter(|x| *x == &lead || x.starts_with(&format!("{lead} ")))
            .cloned()
            .collect();
    }
    let about = cmd.get_about().map(|s| s.to_string()).unwrap_or_default();
    let long = cmd
        .get_long_about()
        .map(|s| s.to_string())
        .unwrap_or_else(|| about.clone());
    let summary = first_sentence(&about);
    let details = long
        .strip_prefix(&summary)
        .unwrap_or(&long)
        .trim_start_matches(['.', ' ', '\n'])
        .trim()
        .to_string();
    let args: Vec<ArgInfo> = cmd
        .get_arguments()
        .filter(|a| !a.is_global_set() && !a.is_hide_set() && a.get_id() != "help")
        .map(arg_info)
        .collect();
    out.push(Entry {
        usage: usage(&name, &args),
        summary,
        details,
        args,
        examples,
        effect: (from.effect)(&name),
        source: from.source.clone(),
        group: from.group.clone(),
        on: from.on,
        declared: true,
        name,
    });
}

fn first_sentence(s: &str) -> String {
    let s = s.trim();
    let mut from = 0;
    while let Some(i) = s[from..].find(". ").map(|i| i + from) {
        // "e.g. " and "i.e. " don't end a sentence.
        if s[..i].ends_with("e.g") || s[..i].ends_with("i.e") {
            from = i + 2;
            continue;
        }
        return s[..i].to_string();
    }
    s.trim_end_matches('.').to_string()
}

fn arg_info(a: &Arg) -> ArgInfo {
    let positional = a.is_positional();
    let takes_value = matches!(a.get_action(), ArgAction::Set | ArgAction::Append);
    let id = a.get_id().as_str().trim_end_matches('_');
    // What a value is called comes from the argument itself: its `value_name`, or its own name.
    let value = (takes_value && !positional).then(|| {
        a.get_value_names()
            .and_then(|v| v.first())
            .map(|v| v.to_string().to_lowercase())
            .unwrap_or_else(|| id.to_string())
    });
    let default: Vec<String> = a
        .get_default_values()
        .iter()
        .map(|v| v.to_string_lossy().to_string())
        .collect();
    let name = if positional {
        a.get_id().to_string().trim_end_matches('_').replace('_', "-")
    } else {
        format!("--{}", a.get_long().unwrap_or(a.get_id().as_str()))
    };
    ArgInfo {
        name,
        kind: if positional {
            "positional"
        } else if takes_value {
            "option"
        } else {
            "flag"
        },
        value,
        help: a
            .get_long_help()
            .or(a.get_help())
            .map(|h| h.to_string())
            .unwrap_or_default(),
        default: (!default.is_empty() && default.iter().any(|d| !d.is_empty())).then(|| default.join(",")),
        required: a.is_required_set(),
        repeatable: matches!(a.get_action(), ArgAction::Append)
            || a.get_num_args().is_some_and(|n| n.max_values() > 1),
    }
}

fn usage(name: &str, args: &[ArgInfo]) -> String {
    // Commands whose words mean different things by position read better spelled out.
    let spelled = match name {
        "set" => Some("<note> <field> <values>... | lorewright set <field> <values>... --where <query>"),
        "add" => Some("<note> <field> <items>... | lorewright add <field> <items>... --where <query>"),
        "remove" => {
            Some("<note> <field> [<items>...] | lorewright remove <field> [<items>...] --where <query>")
        }
        "move" => Some("<note> <folder> | lorewright move <folder> --where <query>"),
        _ => None,
    };
    if let Some(s) = spelled {
        return format!("lorewright {name} {s}");
    }
    let mut u = format!("lorewright {name}");
    for a in args.iter().filter(|a| a.kind == "positional") {
        let dots = if a.repeatable { "..." } else { "" };
        if a.required {
            u.push_str(&format!(" <{}>{dots}", a.name));
        } else {
            u.push_str(&format!(" [<{}>{dots}]", a.name));
        }
    }
    for a in args.iter().filter(|a| a.kind != "positional") {
        let v = match (&a.value, a.kind) {
            (Some(v), "option") => format!(" <{v}>"),
            _ => String::new(),
        };
        if a.required {
            u.push_str(&format!(" {}{v}", a.name));
        } else {
            u.push_str(&format!(" [{}{v}]", a.name));
        }
    }
    u
}

/// Split help text at its `Examples:` (or `Example:`) line: the text before, and each example.
pub fn split_examples(help: &str) -> (String, Vec<String>) {
    let mut details = Vec::new();
    let mut examples = Vec::new();
    let mut in_examples = false;
    for line in help.lines() {
        let t = line.trim();
        if t == "Examples:" || t == "Example:" {
            in_examples = true;
            continue;
        }
        if in_examples && !t.is_empty() {
            examples.push(t.to_string());
        } else if !in_examples {
            details.push(line);
        }
    }
    (details.join("\n").trim().to_string(), examples)
}

/// A plugin's help lists its arguments and options as `  <name>   what it is` under
/// `Arguments:` / `Options:`; read those back out.
fn parse_help_args(help: &str) -> Vec<ArgInfo> {
    let mut out = Vec::new();
    let mut section = "";
    for line in help.lines() {
        let t = line.trim_end();
        match t.trim() {
            "Arguments:" => {
                section = "positional";
                continue;
            }
            "Options:" => {
                section = "option";
                continue;
            }
            _ => {}
        }
        if !line.starts_with("  ") {
            section = "";
            continue;
        }
        if section.is_empty() {
            continue;
        }
        let body = t.trim_start();
        let (lhs, help) = match body.find("  ") {
            Some(i) => (&body[..i], body[i..].trim()),
            None => (body, ""),
        };
        if section == "positional" {
            for w in lhs.split_whitespace() {
                let required = w.starts_with('<');
                let name = w.trim_matches(['<', '>', '[', ']', '.']).to_string();
                out.push(ArgInfo {
                    name,
                    kind: "positional",
                    value: None,
                    help: help.to_string(),
                    default: None,
                    required,
                    repeatable: w.ends_with("..."),
                });
            }
        } else {
            let mut words = lhs.split_whitespace();
            let Some(flag) = words.next() else { continue };
            let flag = flag.trim_end_matches(',');
            let value: Option<String> = words.next().map(|v| v.trim_matches(['<', '>']).to_string());
            let default = help
                .split("(default ")
                .nth(1)
                .and_then(|r| r.split(')').next())
                .map(|d| d.to_string());
            out.push(ArgInfo {
                name: flag.split('|').next().unwrap_or(flag).to_string(),
                kind: if value.is_some() && value.as_deref().is_some_and(|v| !v.starts_with("--")) {
                    "option"
                } else {
                    "flag"
                },
                value: value.filter(|v| !v.starts_with("--")),
                help: help.to_string(),
                default,
                required: false,
                repeatable: help.contains("repeatable"),
            });
        }
    }
    out
}

pub fn to_json(e: &Entry) -> Json {
    json!({
        "name": e.name,
        "usage": e.usage,
        "summary": e.summary,
        "details": e.details,
        "arguments": e.args.iter().map(|a| {
            let mut j = json!({"name": a.name, "kind": a.kind, "help": a.help, "required": a.required, "repeatable": a.repeatable});
            if let Some(v) = &a.value { j["value"] = json!(v); }
            if let Some(d) = &a.default { j["default"] = json!(d); }
            j
        }).collect::<Vec<_>>(),
        "examples": e.examples,
        "effect": e.effect.name(),
        "effect_with": e.effect.flag(),
        "source": e.source,
        "group": e.group,
        "on": e.on,
    })
}

/// The options every command takes.
pub fn global_options(cli: &ClapCommand) -> Vec<ArgInfo> {
    cli.get_arguments()
        .filter(|a| a.is_global_set())
        .map(arg_info)
        .collect()
}

/// The command list as text: one line each, grouped.
pub fn text_list(list: &[Entry]) -> String {
    let mut s = String::from(
        "Every lorewright command. `lorewright <command> --help` explains one; `--json` here gives all of it.\n",
    );
    let width = list.iter().map(|e| e.name.len()).max().unwrap_or(10).min(20);
    for g in groups(list) {
        s.push_str(&format!("\n{g}\n"));
        for e in list.iter().filter(|e| e.group == g) {
            let off = if e.on { "" } else { " (plugin off in this vault)" };
            s.push_str(&format!("  {:<width$}  {}{off}\n", e.name, e.summary));
        }
    }
    s.push_str("\nEvery command takes --root <vault>, --json, --dry-run, --force and -q.\n");
    s
}

/// The groups, in the order they are listed: the built-in commands' own in reading order, then
/// the ones the plugins' commands name, in the plugins' order.
fn groups(list: &[Entry]) -> Vec<String> {
    let mut g: Vec<String> = Vec::new();
    for e in list {
        if !g.contains(&e.group) {
            g.push(e.group.clone());
        }
    }
    g.sort_by_key(|x| {
        BUILT_IN_GROUPS
            .iter()
            .position(|o| o == x)
            .unwrap_or(BUILT_IN_GROUPS.len())
    });
    g
}

/// One command written out in full, as `--help` for a plugin command and in reference.md.
pub fn full_text(e: &Entry) -> String {
    let mut s = format!("{}\n\nUsage: {}\n", e.summary, e.usage);
    if !e.details.is_empty() {
        s.push_str(&format!("\n{}\n", e.details));
    }
    if e.declared && !e.args.is_empty() {
        s.push('\n');
        for a in &e.args {
            s.push_str(&format!("  {:<22} {}\n", arg_label(a), arg_help(a)));
        }
    }
    if !e.examples.is_empty() {
        s.push_str("\nExamples:\n");
        for x in &e.examples {
            s.push_str(&format!("  {x}\n"));
        }
    }
    s.push_str(&format!("\nChanges: {}\nFrom: {}", effect_words(e), e.source));
    if !e.on {
        s.push_str(" (switched off in this vault: `lorewright plugins --on <id>`)");
    }
    s.push('\n');
    s
}

fn arg_label(a: &ArgInfo) -> String {
    match a.kind {
        "positional" => format!("<{}>", a.name),
        "option" => format!("{} <{}>", a.name, a.value.as_deref().unwrap_or("value")),
        _ => a.name.clone(),
    }
}

fn arg_help(a: &ArgInfo) -> String {
    let mut extra = Vec::new();
    if let Some(d) = &a.default {
        extra.push(format!("default {d}"));
    }
    if a.repeatable {
        extra.push("repeatable".to_string());
    }
    let help = a.help.split_whitespace().collect::<Vec<_>>().join(" ");
    if extra.is_empty() {
        help
    } else {
        format!("{help} ({})", extra.join(", ")).trim_start().to_string()
    }
}

fn effect_words(e: &Entry) -> String {
    let what = match e.effect {
        Effect::Reads => "nothing (read only)",
        Effect::Writes | Effect::WritesWith(_) => {
            "notes in the vault (checked, journalled: `lorewright undo` takes it back; --dry-run shows the diff)"
        }
        Effect::Files | Effect::FilesWith(_) => "files outside the notes",
        Effect::Git => "the git repository (commits, pulls or pushes)",
        Effect::Computer => "what is installed on this computer",
    };
    match e.effect.flag() {
        Some(flag) => format!("{what}, only with {flag}; otherwise nothing"),
        None => what.to_string(),
    }
}

/// How many single-letter edits turn one word into the other, for "did you mean".
pub fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (prev + usize::from(ca != *cb)).min(row[j] + 1).min(cur + 1);
            prev = cur;
        }
    }
    row[b.len()]
}

/// Where each agent looks.
pub const TARGETS: &[&str] = &["claude", "codex", "gemini"];

/// The running plugins' own recipes for the skill, each with its plugin's name.
pub fn plugin_recipes(
    plugins: &lorewright_plugin::Plugins,
    settings: &lorewright_plugin::Settings,
) -> Vec<(&'static str, &'static str)> {
    plugins
        .enabled(settings)
        .map(|p| (p.info().name, p.recipes()))
        .filter(|(_, lines)| !lines.is_empty())
        .collect()
}

/// The skill's main file. `recipes` are the running plugins' ([`plugin_recipes`]), and `words` what the
/// examples name.
pub fn skill_md(list: &[Entry], recipes: &[(&str, &str)], words: &Words, vault_name: Option<&str>) -> String {
    let mut s = words.fill(SKILL_HEAD);
    if let Some(v) = vault_name {
        s.push_str(&format!(
            "\nThis copy was written for the vault `{v}` by `lorewright agents --write`: it lists the commands its plugins add. Run that again after switching or installing plugins.\n"
        ));
    }
    s.push_str(&words.fill(SKILL_BODY));
    for (plugin, lines) in recipes {
        s.push_str(&format!(
            "\nWith the {plugin} plugin on:\n```\n{}\n```\n",
            lines.trim()
        ));
    }
    s.push_str(&words.fill(SKILL_REST));
    s.push_str("\n## Every command\n\nOne line each; `lorewright <command> --help` or [reference.md](reference.md) for the rest.\n");
    for g in groups(list) {
        s.push_str(&format!("\n### {g}\n\n"));
        for e in list.iter().filter(|e| e.group == g && e.on) {
            let mark = match e.effect {
                Effect::Reads => "",
                Effect::WritesWith(_) | Effect::FilesWith(_) => " *(changes with a flag)*",
                Effect::Writes => " *(changes notes)*",
                Effect::Files => " *(writes files)*",
                Effect::Git => " *(git)*",
                Effect::Computer => " *(installs)*",
            };
            s.push_str(&format!("- `{}`: {}{mark}\n", e.usage, e.summary));
        }
    }
    let off: Vec<&str> = list.iter().filter(|e| !e.on).map(|e| e.name.as_str()).collect();
    if !off.is_empty() {
        s.push_str(&format!(
            "\nSwitched off in this vault (`lorewright plugins` to see which plugin): {}.\n",
            off.iter()
                .map(|n| format!("`{n}`"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    s
}

/// Every command in full.
pub fn reference_md(list: &[Entry], globals: &[ArgInfo]) -> String {
    let mut s = String::from(
        "# lorewright command reference\n\nWritten by `lorewright agents` from the CLI itself. `lorewright commands --json` has the same, as JSON.\n\n## Options every command takes\n\n",
    );
    for a in globals {
        s.push_str(&format!("- `{}`: {}\n", arg_label(a), arg_help(a)));
    }
    for g in groups(list) {
        s.push_str(&format!("\n## {g}\n"));
        for e in list.iter().filter(|e| e.group == g) {
            s.push_str(&format!(
                "\n### {}\n\n{}\n\n```\n{}\n```\n",
                e.name, e.summary, e.usage
            ));
            if !e.details.is_empty() {
                if e.declared {
                    s.push_str(&format!("\n{}\n", e.details));
                } else {
                    s.push_str(&format!("\n```\n{}\n```\n", e.details));
                }
            }
            if e.declared && !e.args.is_empty() {
                s.push('\n');
                for a in &e.args {
                    s.push_str(&format!("- `{}`: {}\n", arg_label(a), arg_help(a)));
                }
            }
            if !e.examples.is_empty() {
                s.push_str("\n```\n");
                for x in &e.examples {
                    s.push_str(&format!("{x}\n"));
                }
                s.push_str("```\n");
            }
            s.push_str(&format!(
                "\nChanges: {}. From: {}{}.\n",
                effect_words(e),
                e.source,
                if e.on { "" } else { " (off in this vault)" }
            ));
        }
    }
    s
}

/// The block written into AGENTS.md / GEMINI.md, between markers so a rerun replaces it.
pub fn pointer_block(skill_dir: &str) -> String {
    format!(
        "{START}\n## Lorewright vault\n\nThis folder is a Lorewright vault: typed Markdown notes, schemas in `.types/`. Read and change it through the `lorewright` CLI, which keeps two-way links in step, checks every change and lets `lorewright undo` take it back. Read `{skill_dir}/SKILL.md` before working on notes; `lorewright commands` lists every command and `lorewright <command> --help` explains one.\n{END}\n"
    )
}

pub const START: &str =
    "<!-- lorewright:agents:start (written by `lorewright agents --write`; edits inside are replaced) -->";
pub const END: &str = "<!-- lorewright:agents:end -->";

/// Put `block` into `text` in place of an earlier one, or at the end.
pub fn splice(text: &str, block: &str) -> String {
    let start_tag = "<!-- lorewright:agents:start";
    if let (Some(a), Some(b)) = (text.find(start_tag), text.find(END))
        && a < b
    {
        let end = b + END.len();
        let end = if text[end..].starts_with('\n') {
            end + 1
        } else {
            end
        };
        return format!("{}{}{}", &text[..a], block, &text[end..]);
    }
    if text.trim().is_empty() {
        return block.to_string();
    }
    let sep = if text.ends_with("\n\n") {
        ""
    } else if text.ends_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    format!("{text}{sep}{block}")
}

/// The files `agents --write` makes for these targets, relative to the vault root.
pub fn files_for(
    targets: &[String],
    skill: &str,
    reference: &str,
    existing: &dyn Fn(&str) -> Option<String>,
) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let add_skill = |dir: &str, out: &mut Vec<(String, String)>| {
        out.push((format!("{dir}/SKILL.md"), skill.to_string()));
        out.push((format!("{dir}/reference.md"), reference.to_string()));
    };
    if targets.iter().any(|t| t == "claude") {
        add_skill(".claude/skills/lorewright", &mut out);
    }
    if targets.iter().any(|t| t == "codex" || t == "gemini") {
        add_skill(".agents/skills/lorewright", &mut out);
        let block = pointer_block(".agents/skills/lorewright");
        let mut docs = Vec::new();
        if targets.iter().any(|t| t == "codex") {
            docs.push("AGENTS.md");
        }
        if targets.iter().any(|t| t == "gemini") {
            docs.push("GEMINI.md");
        }
        for d in docs {
            let text = existing(d).unwrap_or_default();
            out.push((d.to_string(), splice(&text, &block)));
        }
    }
    out
}

/// The vault's folder name, for the skill's note.
pub fn vault_name(root: &Path) -> Option<String> {
    std::fs::canonicalize(root)
        .ok()?
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
}

const SKILL_HEAD: &str = r#"---
name: lorewright
description: Read, search, link and edit a Lorewright vault (an Obsidian-style wiki of typed Markdown notes@under@, with schemas in .types/) through the `lorewright` command line. Use it for any question about the vault's notes (@about@) and for every change to them.
---

# Working in a Lorewright vault
"#;

const SKILL_BODY: &str = r#"
A Lorewright vault is a folder of Markdown notes@folder@. Each note's frontmatter lists its
traits (`components: [@kind@]`), and each trait's schema in `.types/` says which fields it has
and what each link field must point at. Notes are linked by name (`[[Name]]`), and many links
come in pairs@pair@.

The `lorewright` CLI reads and changes the vault through the same core as the Lorewright app. It
plans each change in memory, checks it, keeps paired links in step, bumps `updated:`, writes it in
one go and records it so `lorewright undo` takes it back.

## Start

- Run it from the vault's root (@holding@), or pass `--root <path>`.
  On Windows the program may be `lorewright-cli.exe` (in `%LOCALAPPDATA%\Lorewright\current\`).
- `lorewright commands` lists every command this vault has, plugins' included.
  `lorewright <command> --help` explains one with examples. `lorewright commands --json` gives
  every command's usage, arguments, defaults, examples and what it changes, in one call.
- The vault may have its own instructions (CLAUDE.md, AGENTS.md, a README): they win over this.

## Rules

1. **Change notes through the CLI**, not by editing frontmatter by hand: `set`, `add`, `remove`,
   `new`, `rename`, `move`, `retype`, `write`. Hand edits skip the paired links, the checker and
   undo. Body prose may be edited by hand, but `write --section` is safer.
2. **Read narrow.** `context` or `outline` first, then `get --fields a,b` or `get --section
   <heading>`, and `query ... --select a,b`. `outline` gives each section's size: read a
   long one with `--brief`, or in parts with `--limit 20000` and the `--from` it ends with.
3. **Use `--json`** whenever you will parse the answer. A change prints
   `{"status": "written"|"dry-run"|"unchanged"|"refused", "files": [...], "did": [...],
   "errors_before": n, "errors_after": n}`, with `"why"` naming the new errors if it adds any.
4. **`--dry-run` first** for anything wide: `--where`, `apply`, `fix --all`, `rename`,
   `move-folder`, `mentions --link`. It prints the diff and writes nothing.
5. **Don't force past the checker.** A change that would add checker errors is refused (exit 1);
   fix the cause instead of adding `--force`. `lorewright check --summary` after a session of edits.
6. **Batch** many edits into one `apply` (JSON lines): one check, one undo.
7. **Don't invent.** Fill a field only with what the notes (or the person you work for) say.
   A blank field is better than a plausible guess that will read as settled fact.
8. Names, not paths: a note is found by its name or an alias, case and apostrophes forgiven.
   A miss suggests the nearest name ("did you mean").

## Recipes

Find something:
```
lorewright query '@kind@ && @link@ == [[@target@]]' --select @select@ --json
lorewright mentions @named@               # named in text but not linked
lorewright missing --limit 20                # linked but not written yet
```

Read a note:
```
lorewright context @note@ --json           # fields, headings, links out and in: one call
lorewright outline @note@                  # headings with line counts
lorewright get @note@ --fields @fields@
lorewright get @note@ --section @heading@
```

Make and change notes:
```
lorewright new @kind@ @new@ --set @link@=@targetarg@ @set@=@value@ --dry-run
lorewright new @other@ @newother@ --from @from@        # links and folder from context
lorewright write @new@ --section @heading@ "What to say there."
lorewright set @new@ @link@ @targetarg@                      # the @targetkind@'s @inverse@ list follows
lorewright add @new@ tags @tags@
lorewright set @bulk@ --where '@bulkwhere@' --dry-run
lorewright rename @new@ @renamed@ --alias                  # every link is rewritten
lorewright retype @new@ --add @extra@
lorewright undo                                               # take the last change back
```

Many changes as one (`lorewright apply --help` lists every op):
```
lorewright apply - <<'EOF'
{"op":"new","traits":["@kind@"],"name":"@plain@"@in@}
{"op":"set","note":"@plain@","field":"@link@","values":["@target@"]}
{"op":"write","note":"@plain@","whole":true,"text":"What there is to say."}
{"op":"add","where":"@bulkwhere@","field":"tags","items":["new"]}
EOF
```

Check and mend:
```
lorewright check --summary
lorewright check --only @only@ --json        # each finding has an id and its fixers
lorewright fix <id> --dry-run                # or fix <id>=<fixer>, or fix --all
```

Anything bigger, as a script. These commands are the whole interface, so there is no server to connect
to: read with `--json`, work out the changes in code, and send them as one `apply`:
```python
import json, subprocess

def lorewright(*args, stdin=None):
    done = subprocess.run(["lorewright", *args, "--json"], input=stdin, capture_output=True, text=True, encoding="utf-8")
    if done.returncode:
        raise SystemExit(done.stdout + done.stderr)
    return json.loads(done.stdout)

notes = lorewright("query", "@kind@ && !tags")
steps = [{"op": "add", "note": n["name"], "field": "tags", "items": ["to-sort"]} for n in notes]
print(lorewright("apply", "-", "--dry-run", stdin="\n".join(map(json.dumps, steps))))
```
"#;

/// What follows the recipes.
const SKILL_REST: &str = r#"
## Queries

`@query@`. A bare word is a trait test
(`@other@`) or a filled field (`status`); `Trait.field` tests both. Operators: `== != < <= > >=`,
`contains`, `in [a, b]`, `&& || !` and brackets. Links compare by target, numbers as numbers,
enums in their schema's order@atleast@. `field == ''` finds notes with no value.
Pseudo-fields: `name`, `path`, `traits`, `body`, `links`, `tags`. Saved views (`lorewright views
list`) are named queries: `--view <name>` wherever `--where` is taken.

## Output and exit codes

- `0`: done. `1`: a change was refused, or `check` found anything, warnings included. `2`: the command failed
  (`error: ...` on stderr; with `--json`, `{"error": "..."}` on stderr).
- Read commands print short text, or one JSON value with `--json`.
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_skills_own_recipes_use_built_in_commands_only() {
        // A plugin's commands may be off: its recipes come from the plugin (`Plugin::recipes`).
        let cli = <crate::Cli as clap::CommandFactory>::command();
        for l in (SKILL_BODY.lines())
            .chain(SKILL_REST.lines())
            .filter_map(|l| l.strip_prefix("lorewright "))
        {
            let name = l.split(' ').next().unwrap();
            assert!(
                cli.find_subcommand(name).is_some(),
                "`{name}` isn't a built-in command"
            );
        }
    }

    #[test]
    fn a_vault_of_other_kinds_of_note_has_examples_of_its_own() {
        let d = tempfile::tempdir().unwrap();
        lorewright_starter::write(d.path(), "wiki", false, false).unwrap();
        let note = |name: &str, text: &str| std::fs::write(d.path().join(name), text).unwrap();
        note(
            "Netcode.md",
            "---\ncomponents: [page]\n---\n# Netcode\n## Traps\nNone.\n",
        );
        note("Rollback.md", "---\ncomponents: [page]\n---\n");
        note("Use rollback.md", "---\ncomponents: [decision]\n---\n");
        let vault = lorewright_core::Vault::open(d.path()).unwrap();
        let schema = lorewright_core::Schema::load(&d.path().join(".types")).unwrap();
        let skill = skill_md(&[], &[], &Words::of(&vault, &schema), None);
        for l in [
            "lorewright get Netcode --section Traps",
            "lorewright new decision \"One more\" --from Netcode",
            "components: [page]",
        ] {
            assert!(skill.contains(l), "{l}\n{skill}");
        }
        for l in ["settlement", "Greyvale", "Ashford", "docs/", "@"] {
            assert!(!skill.contains(l), "{l}\n{skill}");
        }
        assert!(!Words::world().fill(SKILL_BODY).contains('@'));
    }

    #[test]
    fn plugin_recipes_use_the_plugins_own_commands_and_go_with_it() {
        let plugins = lorewright_plugin::Plugins::new(lorewright_registry::built_in());
        for p in plugins.all() {
            let own: Vec<&str> = p.commands().iter().map(|c| c.name).collect();
            for l in p.recipes().lines() {
                let words = l.strip_prefix("lorewright ").unwrap_or_else(|| panic!("{l}"));
                let ok = own
                    .iter()
                    .any(|c| words == *c || words.starts_with(&format!("{c} ")));
                assert!(ok, "{}: {l}", p.info().id);
            }
        }
        let mut settings = lorewright_plugin::Settings::default();
        assert!(
            skill_md(&[], &plugin_recipes(&plugins, &settings), &Words::world(), None)
                .contains("With the Graph plugin on:")
        );
        settings.set(&plugins.get("graph").unwrap().info(), false);
        let off = skill_md(&[], &plugin_recipes(&plugins, &settings), &Words::world(), None);
        assert!(!off.contains("lorewright refs"));
    }

    #[test]
    fn splice_replaces_an_earlier_block_and_keeps_the_rest() {
        let block = pointer_block(".agents/skills/lorewright");
        let once = splice("# My vault\n\nOwn rules.\n", &block);
        assert!(once.starts_with("# My vault\n\nOwn rules.\n\n<!-- lorewright"));
        let again = splice(&once, &pointer_block("x"));
        assert_eq!(again.matches("lorewright:agents:start").count(), 1);
        assert!(again.contains("`x/SKILL.md`"));
        assert!(again.starts_with("# My vault"));
    }

    #[test]
    fn examples_are_split_from_the_details() {
        let (d, x) = split_examples("Arguments:\n  <a>  one\nExamples:\n  lorewright a\n  lorewright b");
        assert_eq!(d, "Arguments:\n  <a>  one");
        assert_eq!(x, ["lorewright a", "lorewright b"]);
    }

    #[test]
    fn help_arguments_and_options_are_read_back() {
        let args = parse_help_args(
            "Arguments:\n  <a> <b>     two notes\nOptions:\n  --max n     how many (default 5)\n  --short     no quotes\nSome text.",
        );
        let names: Vec<&str> = args.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["a", "b", "--max", "--short"]);
        assert_eq!(args[2].kind, "option");
        assert_eq!(args[2].default.as_deref(), Some("5"));
        assert_eq!(args[3].kind, "flag");
    }
}
