//! Publish and Note history: two plugins over Lorewright's own git engine, which they ask through the
//! contracts `lorewright.sync` and `lorewright.history` (`lorewright-sync-api`).
//!
//! [`Publish`] keeps the vault in step with its git remote: what changed, pick what to send, and
//! bring in what changed elsewhere. [`History`], still experimental, has a note's saved versions:
//! compare them, put one back, bring back a deleted note. [`commands`] has both plugins' commands.

use lorewright_panel::{Answer, PanelSpec};
use lorewright_plugin::contract::{Problem, Use};
use lorewright_plugin::{Command, Info, Job, Kind, Plugin};
use lorewright_sync_api::{self as api, Done};
use serde::Serialize;
use serde::de::DeserializeOwned;

pub mod commands;
pub mod history;
mod history_panel;
mod panel;
pub mod settle;
mod settle_panel;

pub struct Publish;

/// The plugin, for the app's and the CLI's lists.
pub static PUBLISH: Publish = Publish;

impl Plugin for Publish {
    fn requires(&self) -> &'static [&'static str] {
        &["sync"]
    }

    fn info(&self) -> Info {
        Info::new(
            "publish",
            "Publish and pull",
            "Publish the vault to its git remote (GitHub or any other), and pull changes (uses your own git)",
            Kind::Tool,
        )
    }

    fn commands(&self) -> Vec<Command> {
        commands::all()
    }

    fn panels(&self) -> Vec<PanelSpec> {
        vec![panel::spec(), settle_panel::spec()]
    }

    fn jobs(&self) -> Vec<Job> {
        panel::jobs().into_iter().chain(settle_panel::jobs()).collect()
    }

    fn uses(&self) -> Vec<Use> {
        vec![api::LOOK.used("see what has changed, publish it, and bring in what changed elsewhere")]
    }
}

/// Note history: a note's versions from git, deleted notes, and what changed lately. Its own
/// plugin while it is experimental (off until a vault switches it on).
pub struct History;

pub static HISTORY: History = History;

impl Plugin for History {
    fn requires(&self) -> &'static [&'static str] {
        &["sync"]
    }

    fn info(&self) -> Info {
        Info::new(
            "history",
            "Note history",
            "Versions of each note from git: compare, restore, recover deleted notes, list recent changes",
            Kind::Tool,
        )
        .experimental()
    }

    fn commands(&self) -> Vec<Command> {
        commands::history()
    }

    fn panels(&self) -> Vec<PanelSpec> {
        vec![history_panel::spec()]
    }

    fn jobs(&self) -> Vec<Job> {
        history_panel::jobs()
    }

    fn uses(&self) -> Vec<Use> {
        vec![api::VERSIONS.used("read the saved versions of notes")]
    }
}

/// What a panel gave its job.
fn given<T: DeserializeOwned>(json: &str) -> Result<T, String> {
    serde_json::from_str(json).map_err(|e| e.to_string())
}

/// A job's result, as data for its panel.
fn answer(result: Result<impl Serialize, Problem>) -> Result<Answer, String> {
    let json = serde_json::to_string(&result.map_err(why)?).map_err(|e| e.to_string())?;
    Ok(Answer::new(String::new()).json(json))
}

/// A job's result, as a line to show.
fn tell(result: Result<Done, Problem>) -> Result<Answer, String> {
    let Done { line } = result.map_err(why)?;
    Ok(Answer::new(line))
}

/// Why Lorewright's git engine didn't do it.
fn why(problem: Problem) -> String {
    match problem {
        Problem::Unavailable => "The \"Git and sync\" plugin is off. Switch it on in Plugins.".into(),
        Problem::Failed(why) => why,
    }
}
