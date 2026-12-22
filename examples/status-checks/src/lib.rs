//! An example Lorewright plugin about a note's `status:`, with most of what a plugin can bring: two
//! checker rules, an action that mends what one of them finds, a setting, a command and a small panel.

mod panel;

use lorewright_plugin_kit::core::Note;
use lorewright_plugin_kit::core::check::{Cx, Finding, Level, Rule};
use lorewright_plugin_kit::core::ops::Ops;
use lorewright_plugin_kit::panel::PanelSpec;
use lorewright_plugin_kit::plugin::{
    Action, ActionCx, CheckRule, Command, CommandCx, Info, Kind, Plugin, Setting, SettingKind, config,
};
use serde_json::json;

lorewright_plugin_kit::export!(STATUS_CHECKS);
pub static STATUS_CHECKS: StatusChecks = StatusChecks;

const ID: &str = "status-checks";

pub struct StatusChecks;

impl Plugin for StatusChecks {
    fn info(&self) -> Info {
        Info::new(
            ID,
            "Status checks",
            "Checks a note's status against what it holds: canon notes with no text, stubs that grew",
            Kind::Rules,
        )
    }

    fn check_rules(&self) -> Vec<&'static dyn CheckRule> {
        vec![&EmptyCanon, &GrownStub]
    }

    fn actions(&self) -> Vec<Action> {
        vec![
            Action::new(
                "mark-draft",
                "Mark as a draft",
                "set status to draft: it has outgrown being a stub",
                &mark_draft,
            )
            .when(&|cx| cx.note.is_some_and(|i| is_stub(&cx.vault.notes[i]))),
        ]
    }

    fn settings(&self) -> Vec<Setting> {
        let words = SettingKind::Number {
            min: Some(1.),
            max: None,
        };
        vec![
            Setting::new("words", "Words in a grown stub", words, "40")
                .help("a stub with this many words of text or more is reported"),
        ]
    }

    fn commands(&self) -> Vec<Command> {
        vec![
            Command::new(
                "stubs",
                "[<trait>]: the notes still marked as stubs, optionally of one trait",
                &stubs,
            )
            .help(
                "Arguments:\n  [<trait>]   only notes with this trait\n\
                 Examples:\n  lorewright stubs\n  lorewright stubs character --json",
            ),
        ]
    }

    fn panels(&self) -> Vec<PanelSpec> {
        vec![panel::spec()]
    }
}

struct EmptyCanon;

impl Rule for EmptyCanon {
    fn kind(&self) -> &'static str {
        "canon note with no text"
    }

    fn default_level(&self) -> Level {
        Level::Warning
    }

    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        let empty = |n: &&Note| status(n) == "canon" && words(n) == 0;
        let found = cx.vault.notes.iter().filter(empty);
        out.extend(found.map(|n| Finding::new(&n.rel, "marked canon but has no text yet")));
    }
}

struct GrownStub;

impl Rule for GrownStub {
    fn kind(&self) -> &'static str {
        "stub with text"
    }

    fn default_level(&self) -> Level {
        Level::Warning
    }

    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        let enough = enough_words();
        for n in cx.vault.notes.iter().filter(|n| is_stub(n)) {
            let words = words(n);
            if words >= enough {
                let says = format!("marked as a stub but has {words} words: draft?");
                let mut f = Finding::new(&n.rel, says);
                f.actions = vec!["mark-draft"];
                out.push(f);
            }
        }
    }
}

/// On the open note, or on the note of the finding it mends.
fn mark_draft(cx: &ActionCx, ops: &mut Ops) -> Result<String, String> {
    let note = &cx.vault.notes[cx.note.ok_or("open a note first")?];
    ops.set(&note.rel, "status", ["draft"])?;
    Ok(format!("{} is now a draft", note.stem))
}

fn stubs(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let mut names: Vec<&str> = (cx.vault.notes.iter())
        .filter(|n| is_stub(n) && args.first().is_none_or(|t| n.is_a(t)))
        .map(|n| n.stem.as_str())
        .collect();
    names.sort();
    Ok(if cx.json {
        json!({ "stubs": names }).to_string()
    } else if names.is_empty() {
        "No stubs.".into()
    } else {
        format!("{} stubs\n{}", names.len(), names.join("\n"))
    })
}

/// How many words make a stub a grown one, as this vault has it.
fn enough_words() -> usize {
    config::of(ID).get("words").unwrap_or(40)
}

fn status(n: &Note) -> String {
    n.value("status").unwrap_or_default().to_lowercase()
}

fn is_stub(n: &Note) -> bool {
    status(n) == "stub"
}

/// Words of prose in the text, leaving out headings, callout titles and Lorewright's map block.
fn words(n: &Note) -> usize {
    let mut in_block = false;
    let prose = n.body.lines().map(str::trim).filter(|l| {
        if l.starts_with("%%") {
            in_block = !in_block || l.ends_with("end %%");
            return false;
        }
        !in_block && !l.starts_with('#') && !l.starts_with("> [!")
    });
    prose.map(|l| l.split_whitespace().count()).sum()
}
