//! The plugins built into this app, and the host their views talk to.

use gpui_kit::{App, Entity, Hsla, Subscription};
use lorewright_core::{Schema, Vault};
use lorewright_plugin_ui::{Host, HostEvent, HostRef, OnEvent, Plugin, Plugins, UiPlugin};

use crate::state::{Lore, LoreEvent};

/// Plugins with views, in the order their buttons appear.
pub fn with_views() -> Vec<&'static dyn UiPlugin> {
    vec![
        &lorewright_map::MAP,
        &lorewright_graph::GRAPH,
        &lorewright_lineage::LINEAGE,
        &lorewright_knowledge::KNOWLEDGE,
        &lorewright_generate::GENERATE,
        &lorewright_timeline::TIMELINE,
        &lorewright_handout::HANDOUT,
        &lorewright_calendar::CALENDAR,
        &lorewright_publish::PUBLISH,
    ]
}

/// Every plugin compiled in, views or not.
pub fn all() -> Plugins {
    let mut list: Vec<&'static dyn Plugin> = Vec::new();
    for p in with_views() {
        list.push(p);
    }
    list.push(&lorewright_lore_rules::LORE_RULES);
    list.push(&lorewright_gm_notes::GM_NOTES);
    list.push(&lorewright_ties::TIES);
    list.push(&lorewright_roles::ROLES);
    list.push(&lorewright_export::EXPORT);
    list.push(&lorewright_rpg_pack::RPG_PACK);
    // Extensions installed on this computer: their checks, commands and types join the rest,
    // and Settings switches them like any other plugin.
    for e in lorewright_extension_host::all() {
        list.push(e);
    }
    Plugins::new(list)
}

/// The vault's plugin switches (`.lorewright/plugins.toml`); a file that won't read leaves every
/// plugin at its default.
pub fn settings(root: &std::path::Path) -> lorewright_plugin_ui::Settings {
    lorewright_plugin_ui::Settings::load(root).unwrap_or_else(|e| {
        log::warn!("plugins: {e}");
        Default::default()
    })
}

/// Give the checker the rules of the plugins this vault has on. Call before the first check.
pub fn install(root: &std::path::Path) {
    all().install(&settings(root));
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

    fn root(&self, cx: &App) -> Option<std::path::PathBuf> {
        self.lore.read(cx).root()
    }

    fn reload_from_disk(&self, cx: &mut App) {
        self.lore.update(cx, |l, cx| {
            // Stay on the same note even if files were added or removed around it.
            let keep = l
                .current
                .and_then(|i| l.vault.as_ref().map(|v| v.notes[i].rel.clone()));
            l.reload_from_disk(keep, cx)
        });
    }

    fn run(&self, label: &str, f: lorewright_plugin_ui::Change<'_>, cx: &mut App) -> Result<String, String> {
        self.lore.update(cx, |l, cx| l.run(label, f, cx))
    }

    fn undo(&self, cx: &mut App) -> Result<String, String> {
        self.lore
            .update(cx, |l, cx| l.undo(cx))
            .map_err(|e| e.to_string())
    }

    fn map_point(&self, cx: &App) -> Option<[f64; 2]> {
        self.lore.read(cx).map_point
    }

    fn set_map_point(&self, at: Option<[f64; 2]>, cx: &mut App) {
        self.lore.update(cx, |l, cx| {
            l.map_point = at;
            cx.notify();
        });
    }

    fn hand_query(&self, panel: &str, query: String, cx: &mut App) {
        self.lore.update(cx, |l, cx| l.hand_query(panel, query, cx));
    }

    fn take_query(&self, panel: &str, cx: &mut App) -> Option<String> {
        self.lore.update(cx, |l, _| l.take_query(panel))
    }

    fn take_written(&self, cx: &mut App) -> Vec<String> {
        self.lore.update(cx, |l, _| l.take_written())
    }

    fn heading_font(&self, cx: &App) -> gpui_kit::SharedString {
        crate::look::heading_font(cx)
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

    fn show_note(&self, i: usize, cx: &mut App) {
        self.lore.update(cx, |l, cx| l.show_note(i, cx));
    }

    fn subscribe(&self, cx: &mut App, f: OnEvent) -> Subscription {
        cx.subscribe(&self.lore, move |_, ev: &LoreEvent, cx| {
            f(
                match ev {
                    LoreEvent::VaultOpened => HostEvent::VaultOpened,
                    LoreEvent::NoteOpened => HostEvent::NoteOpened,
                    LoreEvent::NoteSaved => HostEvent::NoteSaved,
                    LoreEvent::Reloaded => HostEvent::Reloaded,
                    LoreEvent::QueryHandedTo(_) => HostEvent::QueryHandedOver,
                    LoreEvent::QueryChosen(_)
                    | LoreEvent::QueriesChanged
                    | LoreEvent::PluginsChanged
                    | LoreEvent::ShowNote { .. }
                    | LoreEvent::OpenTab(_)
                    | LoreEvent::TabClosed => HostEvent::Other,
                },
                cx,
            )
        })
    }

    fn trait_colour(&self, name: &str) -> Hsla {
        crate::editor::trait_colour(name)
    }
}
