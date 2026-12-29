//! Draws plugins' panels (docs/Panels.md): a [`lorewright_panel::Node`] tree becomes widgets on the
//! window, and what the user does becomes [`lorewright_panel::Event`]s.

mod ask;
pub mod callouts;
pub mod canvas;
mod cells;
mod control;
mod draw;
pub mod drawings;
mod env;
mod hold;
mod keys;
mod list;
mod look;
pub mod maths;
mod over;
pub mod rtl;
pub mod runner;
mod safe;
pub mod store;
mod view;
pub mod wikilinks;
mod write;

pub use env::{Env, Inline, Seats, Topics};
pub use view::{PanelView, made};

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

/// What is being dragged, whichever panel it came from: `<kind>:<what>`, as
/// [`lorewright_panel::Drop`] has it. Every drag source in a panel uses it, and every widget or shape
/// with `accept` takes it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Carried {
    pub items: Vec<String>,
}

impl Carried {
    /// The items of the kinds listed, in order. Never a `file`: those come only from the desktop, so a
    /// panel that says it carries one is trying for a file it wasn't given.
    pub fn of_kinds(&self, kinds: &[String]) -> Vec<String> {
        let kind = |i: &String| i.split_once(':').map_or(String::new(), |(k, _)| k.to_string());
        self.items
            .iter()
            .filter(|i| kind(i) != "file" && kinds.contains(&kind(i)))
            .cloned()
            .collect()
    }
}

/// What follows the pointer: the one thing's name, or how many there are.
impl Render for Carried {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let says = match self.items.as_slice() {
            [one] => ask::named(one.split_once(':').map_or(one, |(_, w)| w)).to_string(),
            many => format!("{} things", many.len()),
        };
        div()
            .px_2()
            .py_1()
            .rounded_md()
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .text_sm()
            .child(says)
    }
}
