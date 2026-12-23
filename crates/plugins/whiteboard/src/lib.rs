//! Whiteboard: a free canvas for notes, plain cards, pictures and groups, with arrows between them.
//!
//! A board is a `.canvas` file among the notes, in the open format Obsidian uses. [`canvas`] reads and writes
//! it, keeping what it doesn't know; [`files`] finds the boards and keeps their cards on their notes when
//! those are renamed or moved. [`panel`] is the board to work on, drawn by [`draw`], with [`side`]
//! beside it, and [`cli`] is the commands.

mod canvas;
mod cli;
mod draw;
mod files;
mod panel;
mod side;

use lorewright_core::hook::{self, Handler, Hook};
use lorewright_panel::PanelSpec;
use lorewright_plugin::config::{Setting, SettingKind};
use lorewright_plugin::{CheckRule, Command, Info, Kind, Plugin};

pub struct Whiteboard;

pub static WHITEBOARD: Whiteboard = Whiteboard;

const ID: &str = "whiteboard";

/// How big a new card is, one that shows a note, and a new group.
const CARD: (f64, f64) = (240., 100.);
const NOTE: (f64, f64) = (260., 120.);
const GROUP: (f64, f64) = (560., 320.);

fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

impl Plugin for Whiteboard {
    fn info(&self) -> Info {
        Info::new(
            ID,
            "Whiteboard",
            "A free canvas for notes, cards and arrows, kept as .canvas files that Obsidian opens too",
            Kind::View,
        )
        .experimental()
    }

    fn panels(&self) -> Vec<PanelSpec> {
        vec![panel::spec()]
    }

    fn commands(&self) -> Vec<Command> {
        cli::commands()
    }

    fn recipes(&self) -> &'static str {
        cli::RECIPES
    }

    fn check_rules(&self) -> Vec<&'static dyn CheckRule> {
        vec![&files::Gone]
    }

    fn hooks(&self) -> Vec<Hook> {
        let follow = || Handler::Event(&files::follow);
        vec![
            Hook::new(hook::NOTE_RENAMED, follow()),
            Hook::new(hook::NOTE_MOVED, follow()),
        ]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::new("folder", "Folder for new boards", SettingKind::Text, "")
                .help("empty: where most boards are already, or else Boards"),
        ]
    }
}
