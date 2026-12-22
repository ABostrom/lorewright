//! Details: the current note's traits, fields, problems, backlinks and unlinked mentions, as a form.
//!
//! A core panel, on by default, and a plugin like any other: a vault can switch it off in
//! `.lorewright/plugins.toml`. What it shows is worked out in [`form`] and `lorewright-core`. [`panel`]
//! draws it.

use lorewright_plugin::{Info, Kind, Plugin};

pub mod form;
pub mod panel;

pub struct Details;

pub static DETAILS: Details = Details;

impl Plugin for Details {
    fn info(&self) -> Info {
        Info::new(
            "details",
            "Details",
            "The current note's traits and fields as a form, with its problems, backlinks and unlinked mentions",
            Kind::View,
        )
    }

    fn panels(&self) -> Vec<lorewright_panel::PanelSpec> {
        vec![panel::spec()]
    }
}
