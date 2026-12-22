//! Publish and Note history: two plugins over Lorewright's own git engine, which they ask through the
//! contracts `lorewright.sync` and `lorewright.history` (`lorewright-sync-api`).
//!
//! [`Publish`] keeps the vault in step with its git remote: what changed, pick what to send, and
//! bring in what changed elsewhere. [`History`], still experimental, has a note's saved versions:
//! compare them, put one back, bring back a deleted note. [`commands`] has both plugins' commands.
//! The panels before 2.0 (`view`, `history_view`, behind the `ui` feature) run git themselves.

use lorewright_panel::{Answer, PanelSpec};
use lorewright_plugin::contract::{Problem, Use};
use lorewright_plugin::{Command, Info, Job, Kind, Plugin};
use lorewright_sync_api::{self as api, Done};
use serde::Serialize;
use serde::de::DeserializeOwned;

pub mod commands;
pub mod history;
mod history_panel;
#[cfg(feature = "ui")]
pub mod history_view;
mod panel;
#[cfg(feature = "ui")]
pub mod view;

pub struct Publish;

/// The plugin, for the app's and the CLI's lists.
pub static PUBLISH: Publish = Publish;

impl Plugin for Publish {
    fn requires(&self) -> &'static [&'static str] {
        &["sync"]
    }

    fn info(&self) -> Info {
        Info {
            id: "publish",
            name: "Publish and pull",
            about: "Publish the vault to its git remote (GitHub or any other), and pull in changes made elsewhere (uses your own git)",
            kind: Kind::Tool,
            on_by_default: true,
            experimental: false,
        }
    }

    fn commands(&self) -> Vec<Command> {
        commands::all()
    }

    fn panels(&self) -> Vec<PanelSpec> {
        vec![panel::spec()]
    }

    fn jobs(&self) -> Vec<Job> {
        panel::jobs()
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
        Info {
            id: "history",
            name: "Note history",
            about: "Every saved version of a note from git: compare, put one back, bring back deleted notes, see what changed lately",
            kind: Kind::Tool,
            on_by_default: false,
            experimental: true,
        }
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

#[cfg(feature = "ui")]
impl lorewright_plugin_ui::UiPlugin for History {
    fn views(&self) -> Vec<lorewright_plugin_ui::ViewSpec> {
        vec![lorewright_plugin_ui::ViewSpec {
            panel: "HistoryView",
            label: "History",
            tooltip: "Every saved version of the open note, deleted notes, and what changed lately",
            home: lorewright_plugin_ui::DockPlacement::Right,
            slots: &[],
            takes: None,
            make: history_view::make,
        }]
    }
}

#[cfg(feature = "ui")]
impl lorewright_plugin_ui::UiPlugin for Publish {
    fn views(&self) -> Vec<lorewright_plugin_ui::ViewSpec> {
        vec![lorewright_plugin_ui::ViewSpec {
            panel: "SyncView",
            label: "Publish and Pull",
            tooltip: "Publish your changes to GitHub, or pull in changes made elsewhere",
            home: lorewright_plugin_ui::DockPlacement::Center,
            slots: const {
                &[lorewright_plugin_ui::Slot::new(
                    lorewright_plugin_ui::workspace::EVERYTHING,
                    lorewright_plugin_ui::DockPlacement::Right,
                )
                .under(300.)
                .order(3)]
            },
            takes: None,
            make: view::make,
        }]
    }
}

/// What a panel gave its job.
fn given<T: DeserializeOwned>(json: &str) -> Result<T, String> {
    serde_json::from_str(json).map_err(|e| e.to_string())
}

/// A job's result, as data for its panel.
fn answer(result: Result<impl Serialize, Problem>) -> Result<Answer, String> {
    let json = serde_json::to_string(&result.map_err(why)?).map_err(|e| e.to_string())?;
    Ok(Answer {
        line: String::new(),
        json: Some(json),
    })
}

/// A job's result, as a line to show.
fn tell(result: Result<Done, Problem>) -> Result<Answer, String> {
    let Done { line } = result.map_err(why)?;
    Ok(Answer { line, json: None })
}

/// Why Lorewright's git engine didn't do it.
fn why(problem: Problem) -> String {
    match problem {
        Problem::Unavailable => "The \"Git and sync\" plugin is off. Switch it on in Plugins.".into(),
        Problem::Failed(why) => why,
    }
}
