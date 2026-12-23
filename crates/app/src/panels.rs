//! The plugins' panels ([`Plugin::panels`]), and whose is shown where.
//!
//! Panels in one role share one place in the dock. Of the plugins that are on, the one the vault
//! names for the role has it (`[panels]` in `.lorewright/plugins.toml`, `map = "map-ink"`), or else
//! the first.
//!
//! A panel sits in the dock under the name its view had before 2.0, if it had one
//! ([`PanelSpec::was`]), so the layouts and workspaces people saved then still find it.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use gpui_kit::component::dock::DockPlacement;
use lorewright_panel::{Dock, PanelSpec};
use lorewright_panel_view::{Env, Seats};
use lorewright_plugin::{Job, Plugin};
use lorewright_plugin_ui::{Slot, Taker, Takes, ViewId};

/// A panel and the place it takes.
pub struct Offer {
    pub plugin: &'static str,
    plugin_name: &'static str,
    from: &'static dyn Plugin,
    /// Its name in the dock.
    pub panel: &'static str,
    pub spec: PanelSpec,
    pub home: DockPlacement,
    pub slots: Vec<Slot>,
    takes: Option<Takes>,
}

thread_local! {
    /// What [`all`] gives, made at its first use. Only the window's thread asks.
    static ALL: Cell<Option<&'static [Offer]>> = const { Cell::new(None) };
    /// The panels that are shown now ([`now_shown`]).
    static SHOWN: RefCell<Vec<&'static Offer>> = const { RefCell::new(Vec::new()) };
}

/// Every panel the plugins have, in button order: the built-in plugins', then the others'.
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
    let mut all: Vec<Offer> = Vec::new();
    for from in plugins {
        let info = from.info();
        for spec in from.panels() {
            let sits = all.iter().find(|o| o.spec.role == spec.role).map(|o| o.panel);
            let free = |name: &&str| all.iter().all(|o| o.panel != *name);
            let was = || spec.was.iter().copied().find(free);
            all.push(Offer {
                plugin: info.id,
                plugin_name: info.name,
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
}

impl Seating {
    /// The panels for this place whose plugins are on, in button order.
    fn could(&self, panel: &str) -> Vec<&'static Offer> {
        let here = all().iter().filter(|o| o.panel == panel);
        here.filter(|o| (self.on)(o.plugin)).collect()
    }

    /// The panel this place has. None when no plugin that is on has one.
    pub fn pick(&self, panel: &str) -> Option<&'static Offer> {
        let could = self.could(panel);
        let named = role(panel).and_then(|r| self.named.get(r));
        let first = could.first().copied();
        could
            .into_iter()
            .find(|o| named.is_some_and(|n| n == o.plugin))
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
                    plugins: could.into_iter().map(|o| o.plugin).collect(),
                    now: self.pick(o.panel).map_or("", |o| o.plugin),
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

/// The role of the panels that can sit in this place.
fn role(panel: &str) -> Option<&'static str> {
    all().iter().find(|o| o.panel == panel).map(|o| o.spec.role)
}

/// Tell [`takers`] which panels are shown.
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

/// Every panel's name in the dock and its places in the built-in workspaces.
pub fn places() -> Vec<(&'static str, Vec<Slot>)> {
    let mut out: Vec<(&'static str, Vec<Slot>)> = Vec::new();
    for o in all() {
        if out.iter().all(|(panel, _)| *panel != o.panel) {
            out.push((o.panel, o.slots.clone()));
        }
    }
    out
}

/// The panels on show that take queries, in button order.
pub fn takers() -> Vec<Taker> {
    let taker = |o: &&'static Offer| {
        Some(Taker {
            view: ViewId(o.panel),
            takes: o.takes?,
        })
    };
    SHOWN.with_borrow(|shown| shown.iter().filter_map(taker).collect())
}

/// What a note reaches the app by for the panels shown in it.
pub struct HostForNotes(pub Rc<crate::plugins::LoreHost>);

impl gpui_kit::Global for HostForNotes {}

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
        inline: None,
    }
}

struct InDock;

impl Seats for InDock {
    fn seat(&self, role: &str) -> Option<ViewId> {
        all()
            .iter()
            .find(|o| o.spec.role == role)
            .map(|o| ViewId(o.panel))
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
    fn panels_keep_the_names_saved_layouts_know() {
        let family = all().iter().find(|o| o.spec.role == "family").unwrap();
        assert_eq!(family.panel, "FamilyTree");
        assert_eq!(InDock.role(ViewId("FamilyTree")), "family");
        assert_eq!(InDock.seat("family"), Some(ViewId("FamilyTree")));
        let mut names: Vec<&str> = places().iter().map(|(n, _)| *n).collect();
        names.sort();
        // What layouts were saved with before 2.0: none of these may ever change.
        let before = [
            "CalendarView",
            "ClaimsView",
            "ContentBrowser",
            "Details",
            "FamilyTree",
            "GenView",
            "GraphView",
            "HandoutView",
            "HistoryView",
            "MapView",
            "Outliner",
            "SyncView",
            "TimelineView",
        ];
        let old: Vec<&str> = names.iter().copied().filter(|n| !n.contains('.')).collect();
        assert_eq!(old, before);
        names.dedup();
        assert_eq!(names.len(), places().len(), "two panels in one place");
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
        };
        let now = |s: &Seating| s.pick("MapView").map(|o| o.plugin);
        assert_eq!(now(&s), Some("map"), "the first that is on");
        let c = &s.choices()[0];
        assert_eq!((c.role, c.now), ("map", "map"));
        assert_eq!(c.plugins, ["map", "map-ink"]);

        s.named.insert("map".into(), "map-ink".into());
        assert_eq!(now(&s), Some("map-ink"));

        // One that is off, or gone, leaves the role to the others.
        s.on = Box::new(|id| id != "map-ink");
        assert_eq!(now(&s), Some("map"));
        assert!(s.choices().is_empty());
        s.on = Box::new(|id| id != "map");
        assert_eq!(now(&s), Some("map-ink"));
        s.on = Box::new(|_| false);
        assert_eq!(now(&s), None);
    }

    #[test]
    fn panels_on_show_that_take_queries_are_offered() {
        now_shown(all().iter().filter(|o| o.plugin != "timeline").collect());
        let mut labels: Vec<_> = takers().iter().map(|t| t.label(0)).collect();
        labels.sort();
        assert_eq!(
            labels,
            [
                "Show in browser",
                "Show in graph",
                "Show in table",
                "Show in the grid of beliefs",
                "Show on map",
                "Show on the system map",
                "Show on the task board"
            ]
        );
        now_shown(all().iter().collect());
        let timeline = takers().into_iter().find(|t| t.view.0 == "TimelineView");
        assert_eq!(timeline.unwrap().label(3), "Show 3 on timeline");
    }
}
