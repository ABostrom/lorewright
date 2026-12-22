//! The plugins' 2.0 panels ([`Plugin::panels`]). The built-in plugins' take the places of their old
//! views when "2.0 panels" is on in Settings. Experimental, so off until it is switched on. A plugin
//! that isn't built in has no old views, so its panels are always shown.
//!
//! Panels in one role share one place in the dock. Of the plugins that are on, the one the vault
//! names for the role has it (`[panels]` in `.lorewright/plugins.toml`, `map = "map-ink"`), or else
//! the first.
//!
//! A 2.0 panel sits in the dock under the old view's name, so layouts, workspaces and the buttons
//! that hand it queries stay as they are whichever of the two is shown.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering};

use gpui_kit::component::dock::DockPlacement;
use lorewright_panel::{Dock, PanelSpec};
use lorewright_panel_view::{Env, Seats};
use lorewright_plugin::{Job, Plugin};
use lorewright_plugin_ui::{Slot, Taker, Takes, ViewId};

/// A 2.0 panel and the place it takes.
pub struct Offer {
    pub plugin: &'static str,
    plugin_name: &'static str,
    /// Its plugin isn't a built-in one, whose panels wait for the setting.
    extra: bool,
    from: &'static dyn Plugin,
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

/// The built-in plugins run as their packages while it is on, so everything a vault uses is put in
/// again after this ([`crate::state::Lore::extensions_changed`]).
pub fn switch(on: bool) {
    ON.store(on, Ordering::Relaxed);
    crate::config::set_new_panels(on);
    use_packages();
    ALL.set(None);
}

/// Have the plugins run as their packages, or as they are built in, by the setting. Call before the
/// first of them is asked for.
pub fn use_packages() {
    lorewright_registry::packages::run_instead(on());
}

thread_local! {
    /// What [`all`] gives, made at its first use. Only the window's thread asks.
    static ALL: Cell<Option<&'static [Offer]>> = const { Cell::new(None) };
    /// The 2.0 panels that are shown now ([`now_shown`]).
    static SHOWN: RefCell<Vec<&'static Offer>> = const { RefCell::new(Vec::new()) };
}

/// Every 2.0 panel the plugins have, in button order: the built-in plugins', then the others'.
pub fn all() -> &'static [Offer] {
    ALL.get().unwrap_or_else(|| offer(lorewright_registry::every()))
}

/// After a package was installed or removed: load the packages again, and offer their panels.
pub fn packages_changed() {
    lorewright_registry::packages::reload();
    ALL.set(None);
}

/// Make the list, which is kept for as long as the app runs, as packages are.
fn offer(plugins: Vec<&'static dyn Plugin>) -> &'static [Offer] {
    let old: Vec<&'static str> = old_views().map(|(_, panel)| panel).collect();
    let built_in: Vec<&str> = lorewright_registry::built_in()
        .iter()
        .map(|p| p.info().id)
        .collect();
    let mut all: Vec<Offer> = Vec::new();
    for from in plugins {
        let info = from.info();
        for spec in from.panels() {
            // Where another panel in its role sits, or the old view it replaces.
            let sits = all.iter().find(|o| o.spec.role == spec.role).map(|o| o.panel);
            let was = || spec.was.iter().copied().find(|w| old.contains(w));
            all.push(Offer {
                plugin: info.id,
                plugin_name: info.name,
                extra: !built_in.contains(&info.id),
                from,
                panel: sits.or_else(was).unwrap_or(spec.role),
                home: place(spec.home),
                slots: spec.slots.iter().map(slot).collect(),
                takes: spec.takes.as_ref().map(|t| Takes {
                    place: kept(&t.place),
                    about: kept(&t.about),
                    picked: t.picked,
                }),
                spec,
            });
        }
    }
    let all: &'static [Offer] = Vec::leak(all);
    ALL.set(Some(all));
    all
}

/// The old views, each with the plugin that has it.
fn old_views() -> impl Iterator<Item = (&'static str, &'static str)> {
    let with_views = crate::plugins::with_views().into_iter();
    with_views.flat_map(|p| p.views().into_iter().map(move |v| (p.info().id, v.panel)))
}

impl Offer {
    /// Whether both are the same panel of the same version of the same plugin.
    pub fn is_same(&self, other: &Offer) -> bool {
        self.plugin == other.plugin
            && self.spec.role == other.spec.role
            && std::ptr::addr_eq(self.from, other.from)
    }
}

/// What a vault's settings say of its plugins' panels.
pub struct Seating {
    /// Whether a plugin runs, by its id.
    pub on: Box<dyn Fn(&str) -> bool>,
    /// The plugin the vault names for a role.
    pub named: BTreeMap<String, String>,
    /// 2.0 panels of built-in plugins are shown.
    pub new: bool,
}

/// A panel for a place: the 2.0 one, or `None` for the old view.
type Make = Option<&'static Offer>;

impl Seating {
    /// The plugins that are on with a panel for this place, each with its panel, in button order.
    fn could(&self, panel: &str) -> Vec<(&'static str, Make)> {
        let offers = all().iter().filter(|o| o.panel == panel && (o.extra || self.new));
        let offers: Vec<_> = offers.collect();
        let mut out: Vec<(&'static str, Make)> = old_views()
            .filter(|(_, p)| *p == panel)
            .map(|(plugin, _)| (plugin, offers.iter().copied().find(|o| o.plugin == plugin)))
            .collect();
        for o in offers {
            if out.iter().all(|(plugin, _)| *plugin != o.plugin) {
                out.push((o.plugin, Some(o)));
            }
        }
        out.retain(|(plugin, _)| (self.on)(plugin));
        out
    }

    /// The plugin whose panel this place has, and the panel. None when no plugin that is on has one.
    pub fn pick(&self, panel: &str) -> Option<(&'static str, Make)> {
        let could = self.could(panel);
        let named = role(panel).and_then(|r| self.named.get(r));
        let first = could.first().copied();
        could
            .into_iter()
            .find(|(p, _)| named.is_some_and(|n| n == p))
            .or(first)
    }

    /// The places more than one plugin that is on has a panel for.
    pub fn choices(&self) -> Vec<Choice> {
        let mut out: Vec<Choice> = Vec::new();
        for o in all() {
            let could = self.could(o.panel);
            if could.len() > 1 && out.iter().all(|c| c.role != o.spec.role) {
                out.push(Choice {
                    role: o.spec.role,
                    title: o.spec.title,
                    plugins: could.into_iter().map(|(plugin, _)| plugin).collect(),
                    now: self.pick(o.panel).map_or("", |(plugin, _)| plugin),
                });
            }
        }
        out
    }
}

/// A role the user can pick a plugin for.
pub struct Choice {
    pub role: &'static str,
    /// What the panel is called.
    pub title: &'static str,
    /// The plugins' ids. The first has it if the vault names none.
    pub plugins: Vec<&'static str>,
    pub now: &'static str,
}

/// The role of the 2.0 panels that can sit in this place.
fn role(panel: &str) -> Option<&'static str> {
    all().iter().find(|o| o.panel == panel).map(|o| o.spec.role)
}

/// Tell [`takers`] which 2.0 panels are shown.
pub fn now_shown(offers: Vec<&'static Offer>) {
    SHOWN.set(offers);
}

/// Words the app holds on to for as long as it runs, as it does [`all`].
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
    for o in all().iter().filter(|o| new || o.extra) {
        match out.iter_mut().find(|(panel, _)| *panel == o.panel) {
            Some(_) if o.extra => {}
            Some((_, slots)) => *slots = o.slots.clone(),
            None => out.push((o.panel, o.slots.clone())),
        }
    }
    out
}

/// `old`, the views that take queries, with the 2.0 panels that are shown in place of theirs.
pub fn takers(old: Vec<Taker>) -> Vec<Taker> {
    SHOWN.with_borrow(|shown| with_new(old, shown))
}

fn with_new(mut old: Vec<Taker>, shown: &[&'static Offer]) -> Vec<Taker> {
    for o in shown {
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
        role(seat.0).unwrap_or(seat.0).into()
    }

    fn job(&self, plugin: &str, name: &str) -> Option<Job> {
        let owner = crate::plugins::all().get(plugin)?;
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
        // Those without a 2.0 panel go by their name in the dock.
        let old = crate::plugins::with_views().into_iter().flat_map(|p| p.views());
        for v in old.filter(|v| all().iter().all(|o| o.panel != v.panel)) {
            assert_eq!(InDock.seat(v.panel), Some(ViewId(v.panel)));
        }

        let names = |new| -> Vec<&str> { places(new).iter().map(|(n, _)| *n).collect() };
        assert!(!names(false).contains(&"widget-gallery.all"));
        let mut new = names(true);
        assert!(new.contains(&"widget-gallery.all"));
        let n = new.len();
        new.sort();
        new.dedup();
        assert_eq!(new.len(), n, "two panels in one place");
    }

    /// A plugin with nothing but a panel in the map's role.
    struct Ink;
    impl Plugin for Ink {
        fn info(&self) -> lorewright_plugin::Info {
            lorewright_plugin::Info::new("map-ink", "Ink map", "", lorewright_plugin::Kind::Tool)
        }
        fn panels(&self) -> Vec<PanelSpec> {
            let own = lorewright_registry::built_in();
            let graph = own.iter().find(|p| p.info().id == "graph").unwrap();
            vec![{
                let mut spec = graph.panels().remove(0);
                spec.role = "map";
                spec.title = "Map";
                spec.was = &["MapView"];
                spec
            }]
        }
    }

    #[test]
    fn the_vault_picks_whose_panel_a_role_has() {
        static INK: Ink = Ink;
        let mut plugins = lorewright_registry::built_in();
        plugins.push(&INK);
        offer(plugins);
        let mut s = Seating {
            on: Box::new(|_| true),
            named: Default::default(),
            new: false,
        };
        let now = |s: &Seating| s.pick("MapView").map(|(plugin, _)| plugin);
        assert_eq!(now(&s), Some("map"), "the first that is on");
        let c = &s.choices()[0];
        assert_eq!((c.role, c.now), ("map", "map"));
        assert_eq!(c.plugins, ["map", "map-ink"]);

        s.named.insert("map".into(), "map-ink".into());
        assert_eq!(now(&s), Some("map-ink"));
        let (_, make) = s.pick("MapView").unwrap();
        assert!(make.is_some(), "its panel is shown whatever the setting");

        // One that is off, or gone, leaves the role to the others.
        s.on = Box::new(|id| id != "map-ink");
        assert_eq!(now(&s), Some("map"));
        assert!(s.choices().is_empty());
        s.on = Box::new(|id| id != "map");
        assert_eq!(now(&s), Some("map-ink"));
        s.on = Box::new(|_| false);
        assert_eq!(now(&s), None);
    }

    /// Saved layouts and the buttons that hand queries over work the same with either. A new panel may
    /// take a query where the old view took none, as the map does.
    #[test]
    fn a_new_panel_does_for_the_old_view() {
        let old = crate::plugins::with_views();
        let old = || lorewright_plugin_ui::takers(&old, |_| true);
        let views = |t: Vec<Taker>| -> Vec<&str> { t.iter().map(|t| t.view.0).collect() };
        let new: Vec<_> = all().iter().filter(|o| !o.extra).collect();
        let with = views(with_new(old(), &new));
        assert!(views(old()).iter().all(|v| with.contains(v)), "{with:?}");
        assert!(with.contains(&"MapView"));
    }
}
