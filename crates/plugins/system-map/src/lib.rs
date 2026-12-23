//! System map: an experimental plugin, off by default, that draws a project's systems from the notes
//! about them: a box for each, frames round those that belong together, and an arrow to what each uses.
//!
//! [`model`] reads the systems from the notes, [`facts`] asks other plugins which are behind their code
//! and what is still to be done on them, [`plan`] says where everything goes and [`draw`] draws it.
//! [`panel`] and [`cli`] show it, and [`block`] is the map inside a note.

mod block;
mod cli;
mod draw;
mod facts;
mod model;
mod panel;
mod plan;

use lorewright_core::check::{Cx, Finding, Level, Rule};
use lorewright_core::visibility::Trust;
use lorewright_panel::PanelSpec;
use lorewright_plugin::config::{Setting, SettingKind};
use lorewright_plugin::contract::{Contract, Use};
use lorewright_plugin::{CheckRule, Command, Info, Job, Kind, Plugin, note_view};

use model::{DEPENDS_ON, Fields, PART_OF, Systems, TALKS_TO};

pub struct SystemMap;

pub static SYSTEM_MAP: SystemMap = SystemMap;

const ID: &str = "system-map";

impl Plugin for SystemMap {
    fn info(&self) -> Info {
        Info::new(
            ID,
            "System map",
            "A project's systems and what each uses, drawn from its notes, with those that have fallen behind their code or have open tasks marked",
            Kind::View,
        )
        .experimental()
    }

    fn types(&self) -> Vec<&'static str> {
        vec![
            include_str!("../types/system.toml"),
            include_str!("../types/_common.toml"),
        ]
    }

    fn uses(&self) -> Vec<Use> {
        facts::uses()
    }

    fn contracts(&self) -> Vec<Contract> {
        vec![
            Contract::new(
                note_view::NAME,
                note_view::VERSION,
                "Draws a system-map block as a picture",
            )
            .answer(&note_view::DRAW, |seat, block| {
                let whole = seat.reader == Trust::Full;
                block::picture(&block.text, seat.vault, seat.schema, block.note.clone(), whole)
            }),
        ]
    }

    fn panels(&self) -> Vec<PanelSpec> {
        vec![panel::spec()]
    }

    fn jobs(&self) -> Vec<Job> {
        vec![panel::job()]
    }

    fn commands(&self) -> Vec<Command> {
        cli::commands()
    }

    fn recipes(&self) -> &'static str {
        cli::RECIPES
    }

    fn check_rules(&self) -> Vec<&'static dyn CheckRule> {
        vec![&Circles, &Alone, &GroupCircles]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::new("systems", "Which notes are systems", SettingKind::Text, "").help(
                "a query. Empty: the notes with the trait system, or without any, every page that covers code",
            ),
            Setting::new("depends-on", "Fields for what a system uses", SettingKind::Text, DEPENDS_ON)
                .help("fields that link to other systems, with commas between: each link is an arrow"),
            Setting::new("talks-to", "Headings for what a system uses, and why", SettingKind::Text, TALKS_TO)
                .help("a list under one says it line by line, `- [[Tides]]: asks how high the water is`: an arrow with words on it"),
            Setting::new("part-of", "Field for what a system belongs to", SettingKind::Text, PART_OF)
                .help("a link to a bigger system or another page, or a plain word: a frame on the map"),
        ]
    }
}

/// Systems that belong to each other, which a map can't draw.
struct Circles;

impl Rule for Circles {
    fn kind(&self) -> &'static str {
        "systems inside each other"
    }

    fn default_level(&self) -> Level {
        Level::Warning
    }

    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        let fields = Fields::set();
        let systems = match Systems::read(cx.vault, Some(cx.schema), &fields) {
            Ok(systems) => systems,
            Err(why) => return out.push(Finding::crash(why)),
        };
        for i in systems.circles {
            let why = format!("{} leads back to this note", fields.part_of);
            out.push(Finding::new(&cx.vault.notes[i].rel, why));
        }
    }
}

/// A system that uses nothing and that nothing uses.
struct Alone;

impl Rule for Alone {
    fn kind(&self) -> &'static str {
        "system with no links"
    }

    fn default_level(&self) -> Level {
        Level::Warning
    }

    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        // A setting that can't be read is told once, by the rule above.
        let Ok(systems) = Systems::read(cx.vault, Some(cx.schema), &Fields::set()) else {
            return;
        };
        // Where no page says what it uses, there is nothing to be left out of.
        if !systems.says_uses() {
            return;
        }
        for s in &systems.all {
            if s.uses.is_empty() && s.used_by.is_empty() && s.holds.is_none() {
                let why = "it says nothing of what it uses, and no other system says it uses this one";
                out.push(Finding::new(&s.note, why));
            }
        }
    }
}

/// Groups that use each other, so that none can be changed or understood without the rest.
struct GroupCircles;

impl Rule for GroupCircles {
    fn kind(&self) -> &'static str {
        "groups that use each other"
    }

    /// Many projects have such groups and are well as they are.
    fn default_level(&self) -> Level {
        Level::Off
    }

    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        let Ok(systems) = Systems::read(cx.vault, Some(cx.schema), &Fields::set()) else {
            return;
        };
        let name = |s: usize| &systems.all[s].name;
        for round in systems.group_circles() {
            let groups: Vec<&str> = (round.iter().map(|(g, _)| systems.groups[*g].name.as_str())).collect();
            let steps = round
                .iter()
                .map(|(_, (s, t))| format!("{} uses {}", name(*s), name(*t)));
            let steps: Vec<String> = steps.collect();
            let why = format!("{} use each other: {}", groups.join(", "), steps.join(", "));
            out.push(Finding::new(&systems.all[round[0].1.0].note, why));
        }
    }
}
