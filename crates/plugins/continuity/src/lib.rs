//! Continuity: checker rules for dates and links that contradict each other, such as somebody at an event
//! after their death, or a title with two holders at once.
//!
//! What a vault's dates say comes from [`lorewright_calendar_model::limits`], through the same calendar file
//! and fields as the timeline. A rule reports only what no reading of the dates allows, so a missing, rough
//! or unreadable date is never a contradiction. Which fields link people to events and to each other are
//! settings, and a vault can add rules of its own ([`own`]).

mod own;
mod rules;
mod world;

use lorewright_plugin::config::{Setting, SettingKind};
use lorewright_plugin::{CheckRule, Info, Kind, Plugin};

const ID: &str = "continuity";

pub struct Continuity;

/// The plugin, for the registry.
pub static CONTINUITY: Continuity = Continuity;

/// The settings, by key.
mod key {
    pub const PARTICIPANTS: &str = "participants";
    pub const OVERLAP: &str = "overlap";
    pub const HOLDERS: &str = "holders";
    pub const CURRENT: &str = "current-holder";
    pub const STATUS: &str = "status";
    pub const UNDEAD: &str = "undead";
    pub const PARENT_AGE: &str = "parent-age";
    pub const SKIP: &str = "skip";
}

const SETTINGS: &[Setting] = &[
    Setting::new(
        key::PARTICIPANTS,
        "Participants",
        SettingKind::Text,
        "participants",
    )
    .help("fields of an event that link who took part, with commas between"),
    Setting::new(
        key::OVERLAP,
        "Overlapping dates",
        SettingKind::Text,
        "spouse, partners, friends, rivals, affiliation, house",
    )
    .help("fields that link two notes whose dates must overlap, with commas between"),
    Setting::new(key::HOLDERS, "Title holders", SettingKind::Text, "holders")
        .help("the field of a title that lists its holders, each with dates after the link if known"),
    Setting::new(
        key::CURRENT,
        "Current holder",
        SettingKind::Text,
        "current_holder",
    )
    .help("the field of a title that links its holder in the present day"),
    Setting::new(key::STATUS, "Living status", SettingKind::Text, "living_status")
        .help("the field that says whether somebody is living or deceased"),
    Setting::new(key::UNDEAD, "Undead statuses", SettingKind::Text, "undead")
        .help("living statuses of people who are still active after they die, with commas between"),
    Setting::new(
        key::PARENT_AGE,
        "Minimum age of a parent",
        SettingKind::Number {
            min: Some(0.),
            max: None,
        },
        "1",
    )
    .help("in years, when a child is born"),
    Setting::new(key::SKIP, "Skip notes", SettingKind::Text, "")
        .help("a query: notes it matches are left out, such as time travellers"),
];

impl Plugin for Continuity {
    fn info(&self) -> Info {
        Info::new(
            ID,
            "Continuity",
            "Checks for dates and links that contradict each other: lives, events, families and titles",
            Kind::Rules,
        )
        .experimental()
    }

    fn check_rules(&self) -> Vec<&'static dyn CheckRule> {
        rules::RULES.to_vec()
    }

    fn settings(&self) -> Vec<Setting> {
        SETTINGS.to_vec()
    }
}
