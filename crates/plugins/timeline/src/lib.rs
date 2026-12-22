//! The timeline plugin: history laid out on one axis. The calendar, world dates and layout are
//! `lorewright-calendar-model`'s, which the website reads too; [`cli`] is the `timeline`, `when`, `between`,
//! `alive`, `date` and `dates` commands. The Timeline panel is there twice while 2.0 is being built: as
//! plain data ([`panel`]) and as the app shows it by default ([`view`], behind the `ui` feature).

pub mod cli;
mod panel;
mod strip;
#[cfg(feature = "ui")]
pub mod view;

pub struct TimelinePlugin;

/// The plugin, for the app's and the CLI's lists.
pub static TIMELINE: TimelinePlugin = TimelinePlugin;

impl lorewright_plugin::Plugin for TimelinePlugin {
    fn info(&self) -> lorewright_plugin::Info {
        lorewright_plugin::Info {
            id: "timeline",
            name: "Timeline",
            about: "Ages, dates in the world's own form, and every dated note on one zoomable strip",
            kind: lorewright_plugin::Kind::View,
            on_by_default: true,
            experimental: false,
        }
    }

    fn commands(&self) -> Vec<lorewright_plugin::Command> {
        cli::commands()
    }

    fn panels(&self) -> Vec<lorewright_panel::PanelSpec> {
        vec![panel::spec()]
    }
}

#[cfg(feature = "ui")]
impl lorewright_plugin_ui::UiPlugin for TimelinePlugin {
    fn views(&self) -> Vec<lorewright_plugin_ui::ViewSpec> {
        vec![lorewright_plugin_ui::ViewSpec {
            panel: view::PANEL,
            label: "Timeline",
            tooltip: "Every dated note on one strip, by age",
            home: lorewright_plugin_ui::DockPlacement::Center,
            slots: const {
                &[lorewright_plugin_ui::Slot::new(
                    lorewright_plugin_ui::workspace::EVERYTHING,
                    lorewright_plugin_ui::DockPlacement::Center,
                )
                .order(2)]
            },
            takes: Some(lorewright_plugin_ui::Takes {
                place: "on timeline",
                about: "Draw only these notes on the Timeline",
                picked: true,
            }),
            make: view::make,
        }]
    }
}
