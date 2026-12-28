//! Storyboard: a story as notes. Threads are what it follows, scenes are what happens, and each scene
//! says what it needs from the lore. From that comes a context: all that somebody needs to have read to
//! write the scene. The app never writes a word of a story: people do, or their agents.
//!
//! [`read`] reads a story's notes, [`lore`] takes one note of lore apart, [`context`] gathers what a
//! scene or a chapter needs, [`write`] makes the changes, [`board`] sets the scenes out by chapter and
//! thread, [`panel`] is what stands beside a note, and [`cli`] is the commands.

mod board;
mod cli;
mod context;
mod lore;
mod panel;
mod read;
mod write;

use lorewright_panel::PanelSpec;
use lorewright_plugin::config::{Setting, SettingKind};
use lorewright_plugin::{Command, Info, Job, Kind, Plugin};

pub struct Storyboard;

pub static STORYBOARD: Storyboard = Storyboard;

const ID: &str = "storyboard";

impl Plugin for Storyboard {
    fn info(&self) -> Info {
        Info::new(
            ID,
            "Storyboard",
            "Stories as threads, chapters and scenes, with the lore each scene needs",
            Kind::View,
        )
        .experimental()
    }

    fn types(&self) -> Vec<&'static str> {
        vec![
            include_str!("../types/story.toml"),
            include_str!("../types/story-thread.toml"),
            include_str!("../types/story-scene.toml"),
        ]
    }

    fn panels(&self) -> Vec<PanelSpec> {
        vec![board::spec(), panel::spec()]
    }

    fn jobs(&self) -> Vec<Job> {
        vec![panel::save_job()]
    }

    fn commands(&self) -> Vec<Command> {
        cli::commands()
    }

    fn recipes(&self) -> &'static str {
        cli::RECIPES
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::new("folder", "Folder for new stories", SettingKind::Text, "")
                .help("empty: where most stories are already, or else Stories"),
            Setting::new(
                "private",
                "Keep new stories off the public website",
                SettingKind::Flag,
                "true",
            )
            .help("a new story, scene or thread gets publish: false"),
        ]
    }
}
