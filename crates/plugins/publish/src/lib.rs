//! The publish plugin: keep a vault in step with its git remote. What changed, pick what to send,
//! commit and push it; pull in what changed elsewhere. [`git`] and [`sync`] are plain git for any
//! host, [`github`] is GitHub's own part, [`commands`] are the CLI's `status`, `pull`, `publish` and
//! `sync`, and the desktop panel is in [`view`] behind the `ui` feature. [`History`] is a second,
//! experimental plugin from the same crate: a note's versions from git ([`history`]; its panel is
//! in `history_view`).

use lorewright_core::hook::Kind as HookKind;
use lorewright_plugin::{Command, Info, Kind, Plugin, Point};

pub mod commands;
pub mod git;
pub mod github;
pub mod history;
#[cfg(feature = "ui")]
pub mod history_view;
pub mod sync;
#[cfg(feature = "ui")]
pub mod view;

pub struct Publish;

/// The plugin, for the app's and the CLI's lists.
pub static PUBLISH: Publish = Publish;

impl Plugin for Publish {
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

    fn points(&self) -> Vec<Point> {
        vec![
            // A wrong yes can't be taken back once pushed: a gate that breaks refuses.
            Point::new(
                PUBLISH_BEFORE,
                HookKind::Gate,
                "before publish or sync pushes: refuse with a reason",
            )
            .refusing(),
            Point::new(PUBLISHED, HookKind::Event, "after publish or sync pushed"),
        ]
    }
}

/// Gate before `publish` or a sync pushes.
pub const PUBLISH_BEFORE: &str = "publish.before";
/// Event after a publish or sync pushed.
pub const PUBLISHED: &str = "publish.done";

/// Note history: a note's versions from git, deleted notes, and what changed lately. Its own
/// plugin while it is experimental (off until a vault switches it on); it shares this crate's git
/// plumbing.
pub struct History;

pub static HISTORY: History = History;

impl Plugin for History {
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
            make: history_view::make,
        }]
    }
}

#[cfg(feature = "ui")]
impl lorewright_plugin_ui::UiPlugin for Publish {
    fn views(&self) -> Vec<lorewright_plugin_ui::ViewSpec> {
        vec![
            lorewright_plugin_ui::ViewSpec {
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
                make: view::make,
            },
            lorewright_plugin_ui::ViewSpec {
                panel: "HistoryView",
                label: "History",
                tooltip: "Every saved version of the open note, deleted notes, and what changed lately",
                home: lorewright_plugin_ui::DockPlacement::Right,
                slots: &[],
                make: history_view::make,
            },
        ]
    }
}
