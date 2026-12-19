//! The plugins built into this app, and the host their views talk to.

use gpui_kit::{App, Entity, Hsla, Subscription};
use lorewright_core::{Schema, Vault};
use lorewright_plugin_ui::{Host, HostEvent, HostRef, OnEvent, Plugin, Plugins, UiPlugin};

use crate::state::{Lore, LoreEvent};

/// Plugins with views, in the order their buttons appear.
pub fn with_views() -> Vec<&'static dyn UiPlugin> {
    vec![&lorewright_graph::GRAPH]
}

/// Every plugin compiled in, views or not.
pub fn all() -> Plugins {
    let mut list: Vec<&'static dyn Plugin> = Vec::new();
    for p in with_views() {
        list.push(p);
    }
    Plugins::new(list)
}

/// The app's side of the plugin interface: a thin wrapper round [`Lore`].
pub struct LoreHost {
    pub lore: Entity<Lore>,
}

impl LoreHost {
    pub fn shared(lore: Entity<Lore>) -> HostRef {
        std::rc::Rc::new(LoreHost { lore })
    }
}

impl Host for LoreHost {
    fn vault<'a>(&self, cx: &'a App) -> Option<&'a Vault> {
        self.lore.read(cx).vault.as_ref()
    }

    fn schema<'a>(&self, cx: &'a App) -> Option<&'a Schema> {
        self.lore.read(cx).schema.as_ref()
    }

    fn current(&self, cx: &App) -> Option<usize> {
        self.lore.read(cx).current
    }

    fn open_note(&self, i: usize, cx: &mut App) {
        self.lore.update(cx, |l, cx| l.open_note(i, cx));
    }

    fn subscribe(&self, cx: &mut App, f: OnEvent) -> Subscription {
        cx.subscribe(&self.lore, move |_, ev: &LoreEvent, cx| {
            f(
                match ev {
                    LoreEvent::VaultOpened => HostEvent::VaultOpened,
                    LoreEvent::NoteOpened => HostEvent::NoteOpened,
                    LoreEvent::NoteSaved => HostEvent::NoteSaved,
                    LoreEvent::Reloaded => HostEvent::Reloaded,
                    LoreEvent::QueryChosen(_) | LoreEvent::QueriesChanged | LoreEvent::ShowNote { .. } => {
                        HostEvent::Other
                    }
                },
                cx,
            )
        })
    }

    fn trait_colour(&self, name: &str) -> Hsla {
        crate::editor::trait_colour(name)
    }
}
