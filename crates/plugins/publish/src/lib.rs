//! The publish plugin: keep a vault in step with its git remote. What changed, pick what to send,
//! commit and push it; pull in what changed elsewhere. [`git`] and [`sync`] are plain git for any
//! host, [`github`] is GitHub's own part, [`commands`] are the CLI's `status`, `pull`, `publish` and
//! `sync`, and the desktop panel is in [`view`] behind the `ui` feature.

use lorewright_plugin::{Command, Info, Kind, Plugin};

pub mod commands;
pub mod git;
pub mod github;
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
}

#[cfg(feature = "ui")]
impl lorewright_plugin_ui::UiPlugin for Publish {
    fn views(&self) -> Vec<lorewright_plugin_ui::ViewSpec> {
        vec![lorewright_plugin_ui::ViewSpec {
            panel: "SyncView",
            label: "Publish and Pull",
            tooltip: "Publish your changes to GitHub, or pull in changes made elsewhere",
            home: lorewright_plugin_ui::DockPlacement::Center,
            make: view::make,
        }]
    }
}
