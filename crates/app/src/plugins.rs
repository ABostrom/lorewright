//! The plugins built into this app, and the host their views talk to.

use std::any::{Any, TypeId};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::{App, Entity, Hsla, Subscription, Window};
use lorewright_core::{Schema, Vault};
use lorewright_plugin_ui::{
    Ask, Handoff, Host, HostEvent, HostRef, OnEvent, Plugins, Taker, UiPlugin, ViewId,
};

use crate::new_panels::Seating;
use crate::state::{Lore, LoreEvent};

/// Plugins with views, in the order their buttons appear.
pub fn with_views() -> Vec<&'static dyn UiPlugin> {
    lorewright_registry::with_views()
}

/// Every plugin compiled in, views or not, then the extensions installed on this computer.
pub fn all() -> Plugins {
    lorewright_registry::all()
}

/// The vault's plugin switches (`.lorewright/plugins.toml`); a file that won't read leaves every
/// plugin at its default.
pub fn settings(root: &std::path::Path) -> lorewright_plugin_ui::Settings {
    lorewright_plugin_ui::Settings::load(root).unwrap_or_else(|e| {
        log::warn!("plugins: {e}");
        Default::default()
    })
}

/// Which plugins run in the vault at `root` and whose panels it shows; every plugin at its default
/// with no vault.
pub fn seating(root: Option<&std::path::Path>) -> Seating {
    let (all, settings) = (all(), root.map(settings).unwrap_or_default());
    for id in all.unknown(&settings) {
        log::warn!("plugins.toml switches '{id}', but no plugin has that name");
    }
    Seating {
        named: settings.panels.clone(),
        on: Box::new(move |id| all.runs(&settings, id)),
        new: crate::new_panels::on(),
    }
}

/// Install everything the plugins this vault has on add, and their settings. Call before loading the
/// schema and the first check.
pub fn install(root: &std::path::Path) {
    let s = settings(root);
    let all = all();
    for e in lorewright_registry::install(&all, &s, Some(root)) {
        log::warn!("plugin settings: {e}");
    }
}

/// The app's side of the plugin interface: a thin wrapper round [`Lore`].
pub struct LoreHost {
    pub lore: Entity<Lore>,
    /// Views are being made for a vault that has just opened, so each is told it opened (it was
    /// made too late to hear that itself).
    pub opening: Cell<bool>,
}

impl LoreHost {
    pub fn new(lore: Entity<Lore>) -> Self {
        LoreHost {
            lore,
            opening: Cell::new(false),
        }
    }

    pub fn shared(lore: Entity<Lore>) -> HostRef {
        Rc::new(LoreHost::new(lore))
    }
}

impl Host for LoreHost {
    fn vault<'a>(&self, cx: &'a App) -> Option<&'a Vault> {
        self.lore.read(cx).vault.as_deref()
    }

    fn shared_vault(&self, cx: &App) -> Option<(Arc<Vault>, Option<Arc<Schema>>)> {
        let l = self.lore.read(cx);
        Some((l.vault.clone()?, l.schema.clone()))
    }

    fn root(&self, cx: &App) -> Option<std::path::PathBuf> {
        self.lore.read(cx).root()
    }

    fn reload_from_disk(&self, cx: &mut App) {
        self.lore.update(cx, |l, cx| l.reload_here(cx));
    }

    fn run(&self, label: &str, f: lorewright_plugin_ui::Change<'_>, cx: &mut App) -> Result<String, String> {
        self.lore.update(cx, |l, cx| l.run(label, f, cx))
    }

    fn undo(&self, cx: &mut App) -> Result<String, String> {
        self.lore
            .update(cx, |l, cx| l.undo(cx))
            .map_err(|e| e.to_string())
    }

    fn hand(&self, to: ViewId, what: Handoff, cx: &mut App) {
        let Handoff::Query(query) = what else {
            log::warn!("{} was handed something it can't take", to.0);
            return;
        };
        self.lore.update(cx, |l, cx| l.hand_query(to.0, query, cx));
    }

    fn takers(&self, _: &App) -> Vec<Taker> {
        let on = lorewright_plugin_ui::is_running;
        let old = lorewright_plugin_ui::takers(&with_views(), on);
        crate::new_panels::takers(old)
    }

    fn take(&self, me: ViewId, cx: &mut App) -> Option<Handoff> {
        self.lore
            .update(cx, |l, _| l.take_query(me.0))
            .map(Handoff::Query)
    }

    fn shared_value(&self, ty: TypeId, cx: &App) -> Option<Rc<dyn Any>> {
        self.lore.read(cx).shared.get(&ty).cloned()
    }

    fn set_shared_value(&self, ty: TypeId, value: Option<Rc<dyn Any>>, cx: &mut App) {
        self.lore.update(cx, |l, cx| {
            match value {
                Some(v) => l.shared.insert(ty, v),
                None => l.shared.remove(&ty),
            };
            cx.notify();
        });
    }

    fn take_written(&self, cx: &mut App) -> Vec<String> {
        self.lore.update(cx, |l, _| l.take_written())
    }

    fn heading_font(&self, cx: &App) -> gpui_kit::SharedString {
        crate::look::heading_font(cx)
    }

    fn schema<'a>(&self, cx: &'a App) -> Option<&'a Schema> {
        self.lore.read(cx).schema.as_deref()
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
        let f = Rc::new(f);
        if self.opening.get() {
            let f = f.clone();
            cx.defer(move |cx| f(HostEvent::VaultOpened, cx));
        }
        cx.subscribe(&self.lore, move |_, ev: &LoreEvent, cx| {
            f(
                match ev {
                    LoreEvent::VaultOpened => HostEvent::VaultOpened,
                    LoreEvent::NoteOpened => HostEvent::NoteOpened,
                    LoreEvent::NoteSaved { .. } => HostEvent::NoteSaved,
                    LoreEvent::Reloaded => HostEvent::Reloaded,
                    LoreEvent::QueryHandedTo(_) => HostEvent::QueryHandedOver,
                    LoreEvent::QueryChosen(k) => HostEvent::ViewChosen(*k),
                    LoreEvent::QueriesChanged => HostEvent::ViewsChanged,
                    LoreEvent::PluginSettings => HostEvent::SettingsChanged,
                    LoreEvent::Checked { .. } => HostEvent::Checked,
                    LoreEvent::PluginsChanged
                    | LoreEvent::NotSaved(_)
                    | LoreEvent::ShowDraft(_)
                    | LoreEvent::Said(_)
                    | LoreEvent::ShowNote { .. }
                    | LoreEvent::OpenTab(_)
                    | LoreEvent::TabClosed => HostEvent::Other,
                },
                cx,
            )
        })
    }

    fn open_in_tab(&self, i: usize, cx: &mut App) {
        self.lore.update(cx, |_, cx| cx.emit(LoreEvent::OpenTab(i)));
    }

    fn ask(&self, what: Ask, window: &mut Window, cx: &mut App) {
        let lore = self.lore.clone();
        let rel_of = |i: usize, cx: &App| {
            lore.read(cx)
                .vault
                .as_ref()
                .and_then(|v| v.notes.get(i))
                .map(|n| n.rel.clone())
        };
        match what {
            Ask::NewNote { like } => crate::new_note::open(lore, like, window, cx),
            Ask::NewNamed(text) => crate::switcher::open_new_named(lore, &text, window, cx),
            Ask::NewIn(folder) => crate::switcher::open_new_in(lore, &folder, window, cx),
            Ask::Rename(i) => {
                lore.update(cx, |l, cx| l.open_note(i, cx));
                crate::note_actions::rename(lore, window, cx);
            }
            Ask::Move(i) => {
                if let Some(rel) = rel_of(i, cx) {
                    crate::note_actions::move_note(lore, rel, window, cx);
                }
            }
            Ask::MoveFolder(folder) => crate::note_actions::move_folder(lore, folder, window, cx),
            Ask::Delete(i) => {
                lore.update(cx, |l, cx| l.open_note(i, cx));
                crate::note_actions::delete(lore, window, cx);
            }
        }
    }

    fn run_warned(
        &self,
        label: &str,
        f: lorewright_plugin_ui::Change<'_>,
        cx: &mut App,
    ) -> Result<String, String> {
        self.lore
            .update(cx, |l, cx| l.run_gated(label, lorewright_core::Gate::Warn, f, cx))
    }

    fn findings<'a>(&self, rel: &str, cx: &'a App) -> &'a [(&'static str, String, bool)] {
        self.lore
            .read(cx)
            .problems
            .get(rel)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    fn saved_views<'a>(&self, cx: &'a App) -> Option<&'a lorewright_core::views::Saved> {
        Some(&self.lore.read(cx).views)
    }

    fn edit_views(&self, f: Box<dyn FnOnce(&mut lorewright_core::views::Saved) + '_>, cx: &mut App) {
        self.lore.update(cx, |l, cx| l.edit_views(f, cx));
    }

    fn choose_view(&self, k: usize, cx: &mut App) {
        self.lore.update(cx, |l, cx| l.choose_query(k, cx));
    }

    fn trait_colour(&self, name: &str) -> Hsla {
        crate::look::trait_colour(name)
    }
}

#[cfg(test)]
mod tests {
    /// Panels are found by name, and follow one plugin's switch.
    #[test]
    fn each_panel_has_one_plugin() {
        let mut names: Vec<_> = super::with_views()
            .iter()
            .flat_map(|p| p.views())
            .map(|v| v.panel)
            .collect();
        let n = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), n, "two plugins offer the same panel");
    }
}
