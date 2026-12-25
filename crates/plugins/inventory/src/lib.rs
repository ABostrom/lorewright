//! Inventory: items as notes, and who or what holds each. An item's own fields say who has it and where
//! it lies, so an inventory is worked out from them and never written down twice.
//!
//! [`read`] works it out, [`rumours`] compares what is said of an item with it, [`write`] makes the changes, [`panel`] shows it and [`cli`] is the commands.

mod cli;
mod panel;
mod read;
mod rumours;
mod write;

use lorewright_panel::PanelSpec;
use lorewright_plugin::config::{Setting, SettingKind};
use lorewright_plugin::{Command, Info, Kind, Plugin};

pub struct InventoryPlugin;

pub static INVENTORY: InventoryPlugin = InventoryPlugin;

const ID: &str = "inventory";

/// What an item's history is made of, as fields.
const HISTORY: &str =
    "maker, created_by, made_at, made_for, origin, seen_at, bearers, historical_bearers, lost_in, sought_by";

/// The trait of a new item.
const ITEM: &str = "item";

impl Plugin for InventoryPlugin {
    fn info(&self) -> Info {
        Info::new(
            ID,
            "Inventory",
            "The items and goods of people, groups and places, with each item's history",
            Kind::View,
        )
        .experimental()
    }

    fn types(&self) -> Vec<&'static str> {
        vec![include_str!("../types/item.toml")]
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

    fn settings(&self) -> Vec<Setting> {
        let text =
            |key, label, default, help| Setting::new(key, label, SettingKind::Text, default).help(help);
        vec![
            text(
                "items",
                "Items",
                "item || artifact",
                "a query for the notes that are items",
            ),
            text(
                "owners",
                "Owner fields",
                "owner",
                "the person or group with the item",
            ),
            text(
                "places",
                "Location fields",
                "location, current_location",
                "the place the item is in",
            ),
            text(
                "goods",
                "Goods fields",
                "carries, stock",
                "lists on a holder's own note",
            ),
            text(
                "bearers",
                "Earlier holder fields",
                "bearers, historical_bearers",
                "the first one an item has takes whoever it moves on from",
            ),
            text("history", "History fields", HISTORY, "in the order shown"),
            text(
                "rarities",
                "Rarities",
                "common, uncommon, rare, very rare, legendary, artifact",
                "the commonest first",
            ),
            text(
                "people",
                "Traits of people",
                "character, person, creature, deity",
                "other holders are groups or places",
            ),
            text(
                "rumours",
                "Rumours",
                "account",
                "a query for the notes that tell something `about` an item",
            ),
        ]
    }
}
