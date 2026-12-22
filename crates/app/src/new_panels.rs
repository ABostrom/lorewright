//! The built-in plugins' 2.0 panels ([`Plugin::panels`]), which take the places of their old views
//! when "2.0 panels" is on in Settings. Experimental, so off until it is switched on.
//!
//! A 2.0 panel sits in the dock under the old view's name, so layouts, workspaces and the buttons
//! that hand it queries stay as they are whichever of the two is shown.

use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, OnceLock};

use gpui_kit::component::dock::DockPlacement;
use lorewright_panel::{Dock, PanelSpec};
use lorewright_panel_view::{Env, Seats};
use lorewright_plugin::Job;
use lorewright_plugin_ui::{Slot, Taker, Takes, ViewId};

/// A 2.0 panel and the place it takes.
pub struct Offer {
    pub plugin: &'static str,
    plugin_name: &'static str,
    /// Its name in the dock: the old view's that it replaces, else its role.
    pub panel: &'static str,
    pub spec: PanelSpec,
    pub home: DockPlacement,
    pub slots: Vec<Slot>,
    takes: Option<Takes>,
}

static ON: LazyLock<AtomicBool> = LazyLock::new(|| crate::config::new_panels().into());

/// Whether 2.0 panels are shown on this computer.
pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

pub fn switch(on: bool) {
    ON.store(on, Ordering::Relaxed);
    crate::config::set_new_panels(on);
}

/// Every 2.0 panel the built-in plugins have, in button order.
pub fn all() -> &'static [Offer] {
    static ALL: OnceLock<Vec<Offer>> = OnceLock::new();
    ALL.get_or_init(|| {
        let old: Vec<&'static str> = crate::plugins::with_views()
            .iter()
            .flat_map(|p| p.views())
            .map(|v| v.panel)
            .collect();
        lorewright_registry::built_in()
            .into_iter()
            .flat_map(|p| p.panels().into_iter().map(move |spec| (p.info(), spec)))
            .map(|(info, spec)| Offer {
                plugin: info.id,
                plugin_name: info.name,
                panel: spec
                    .was
                    .iter()
                    .copied()
                    .find(|w| old.contains(w))
                    .unwrap_or(spec.role),
                home: place(spec.home),
                slots: spec.slots.iter().map(slot).collect(),
                takes: spec.takes.as_ref().map(|t| Takes {
                    place: kept(&t.place),
                    about: kept(&t.about),
                    picked: t.picked,
                }),
                spec,
            })
            .collect()
    })
}

/// Words the app holds on to for as long as it runs; [`all`] asks for them once.
fn kept(words: &str) -> &'static str {
    Box::leak(words.into())
}

fn place(dock: Dock) -> DockPlacement {
    match dock {
        Dock::Left => DockPlacement::Left,
        Dock::Right => DockPlacement::Right,
        Dock::Bottom => DockPlacement::Bottom,
        Dock::Centre => DockPlacement::Center,
    }
}

fn slot(s: &lorewright_panel::Slot) -> Slot {
    Slot {
        workspace: kept(&s.workspace),
        dock: place(s.dock),
        stack: s.stack,
        order: s.order,
        height: s.height,
    }
}

/// Every panel's name in the dock and its places in the built-in workspaces. `new`: with the 2.0
/// panels in place of the views they replace.
pub fn places(new: bool) -> Vec<(&'static str, Vec<Slot>)> {
    let mut out: Vec<_> = crate::plugins::with_views()
        .into_iter()
        .flat_map(|p| p.views())
        .map(|v| (v.panel, v.slots.to_vec()))
        .collect();
    for o in all().iter().filter(|_| new) {
        match out.iter_mut().find(|(panel, _)| *panel == o.panel) {
            Some((_, slots)) => *slots = o.slots.clone(),
            None => out.push((o.panel, o.slots.clone())),
        }
    }
    out
}

/// `old`, the views that take queries, with the 2.0 panels that are on in place of theirs.
pub fn takers(mut old: Vec<Taker>, new: bool, running: impl Fn(&str) -> bool) -> Vec<Taker> {
    for o in all().iter().filter(|o| new && running(o.plugin)) {
        let view = ViewId(o.panel);
        let at = old.iter().position(|t| t.view == view);
        match (at, o.takes) {
            (Some(i), Some(takes)) => old[i].takes = takes,
            (Some(i), None) => drop(old.remove(i)),
            (None, Some(takes)) => old.push(Taker { view, takes }),
            (None, None) => {}
        }
    }
    old
}

/// What `offer`'s panel needs to be shown.
pub fn env(offer: &Offer, host: &Rc<crate::plugins::LoreHost>) -> Env {
    Env {
        host: host.clone(),
        seats: Rc::new(InDock),
        plugin: offer.plugin,
        plugin_name: offer.plugin_name,
        seat: offer.panel,
        shows_views: offer.panel == crate::workspaces::BROWSER,
        // A test's panels don't touch how the user left theirs.
        keeps: if cfg!(test) {
            None
        } else {
            crate::config::panels_folder()
        },
    }
}

struct InDock;

impl Seats for InDock {
    fn seat(&self, role: &str) -> Option<ViewId> {
        let new = all().iter().find(|o| o.spec.role == role);
        new.map(|o| ViewId(o.panel)).or_else(|| {
            let old = crate::plugins::with_views().into_iter().flat_map(|p| p.views());
            old.map(|v| ViewId(v.panel)).find(|v| v.0 == role)
        })
    }

    fn role(&self, seat: ViewId) -> String {
        let new = all().iter().find(|o| o.panel == seat.0);
        new.map_or(seat.0, |o| o.spec.role).into()
    }

    fn job(&self, plugin: &str, name: &str) -> Option<Job> {
        let owner = lorewright_registry::built_in()
            .into_iter()
            .find(|p| p.info().id == plugin)?;
        owner.jobs().into_iter().find(|j| j.name == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_panel_sits_where_the_old_view_did() {
        let family = all().iter().find(|o| o.spec.role == "family").unwrap();
        assert_eq!(family.panel, "FamilyTree");
        assert_eq!(InDock.role(ViewId("FamilyTree")), "family");
        assert_eq!(InDock.seat("family"), Some(ViewId("FamilyTree")));
        // One without a 2.0 panel goes by its name in the dock.
        assert_eq!(InDock.seat("MapView"), Some(ViewId("MapView")));

        let names = |new| -> Vec<&str> { places(new).iter().map(|(n, _)| *n).collect() };
        assert!(!names(false).contains(&"widget-gallery.all"));
        let mut new = names(true);
        assert!(new.contains(&"widget-gallery.all"));
        let n = new.len();
        new.sort();
        new.dedup();
        assert_eq!(new.len(), n, "two panels in one place");
    }

    /// Saved layouts and the buttons that hand queries over work the same with either.
    #[test]
    fn a_new_panel_does_for_the_old_view() {
        let old = crate::plugins::with_views();
        let old = || lorewright_plugin_ui::takers(&old, |_| true);
        let views = |t: Vec<Taker>| -> Vec<&str> { t.iter().map(|t| t.view.0).collect() };
        assert_eq!(views(takers(old(), true, |_| true)), views(old()));
        assert_eq!(takers(old(), false, |_| true), old());
        assert_eq!(takers(old(), true, |_| false), old());
    }
}
