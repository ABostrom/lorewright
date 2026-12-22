//! The timeline plugin: history laid out on one axis. The calendar, world dates and layout are
//! `lorewright-calendar-model`'s, which the website reads too; [`cli`] is the `timeline`, `when`, `between`,
//! `alive`, `date` and `dates` commands. [`panel`] is the Timeline panel.

pub mod cli;
mod panel;
mod strip;

pub struct TimelinePlugin;

/// The plugin, for the app's and the CLI's lists.
pub static TIMELINE: TimelinePlugin = TimelinePlugin;

impl lorewright_plugin::Plugin for TimelinePlugin {
    fn info(&self) -> lorewright_plugin::Info {
        lorewright_plugin::Info::new(
            "timeline",
            "Timeline",
            "Ages, dates in the world's own form, and every dated note on one zoomable strip",
            lorewright_plugin::Kind::View,
        )
    }

    fn commands(&self) -> Vec<lorewright_plugin::Command> {
        cli::commands()
    }

    fn panels(&self) -> Vec<lorewright_panel::PanelSpec> {
        vec![panel::spec()]
    }
}
