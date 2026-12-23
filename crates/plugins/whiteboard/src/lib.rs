//! Whiteboard: a free canvas for notes, plain cards, pictures and groups, with arrows between them.
//!
//! A board is a `.canvas` file among the notes, in the open format Obsidian uses. [`canvas`] reads and writes
//! it, keeping what it doesn't know; [`files`] finds the boards and keeps their cards on their notes when
//! those are renamed or moved. [`panel`] is the board to work on, drawn by [`draw`], with [`side`]
//! beside it, [`block`] is a board inside a note, and [`cli`] is the commands.

mod block;
mod canvas;
mod cli;
mod draw;
mod files;
mod panel;
mod side;

use lorewright_core::hook::{self, Handler, Hook};
use lorewright_core::visibility::Trust;
use lorewright_panel::PanelSpec;
use lorewright_plugin::config::{Setting, SettingKind};
use lorewright_plugin::contract::Contract;
use lorewright_plugin::{CheckRule, Command, Info, Kind, Plugin, note_view};

pub struct Whiteboard;

pub static WHITEBOARD: Whiteboard = Whiteboard;

const ID: &str = "whiteboard";

/// How big a new card is, one that shows a note, and a new group.
const CARD: (f64, f64) = (240., 100.);
const NOTE: (f64, f64) = (260., 120.);
const GROUP: (f64, f64) = (560., 320.);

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

    fn contracts(&self) -> Vec<Contract> {
        vec![
            Contract::new(
                note_view::NAME,
                note_view::VERSION,
                "Draws a whiteboard block as a picture",
            )
            .answer(&note_view::DRAW, |seat, block| match seat.reader {
                Trust::Full => block::picture(&block.text, seat.vault),
                // A board is where its keeper thinks aloud, and has nowhere to say that others may see it.
                _ => Ok(String::new()),
            }),
        ]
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
