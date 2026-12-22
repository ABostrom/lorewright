//! The plugins' panels, which come and go with the plugins' switches. A plugin's panel is made when
//! the vault has the plugin on, and dropped, with everything it was listening to, when it is
//! switched off.
//!
//! In the dock, a dropped panel leaves a [`Vacant`] one in its tab: never drawn, but saved in the
//! layout under the same name. So the panel's place survives restarts and saved workspaces, and
//! switching the plugin back on puts a new panel exactly there.
//!
//! A panel can come in two makes, an old view and a 2.0 panel ([`crate::new_panels`]), which share
//! one place. The setting for 2.0 panels says which is made.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::dock::{
    BasePanel, BasePanelView, DockArea, InsertTarget, NodeId, PaneRef, PaneTree, Panel, PanelEvent, PanelId,
};
use gpui_kit::*;
use lorewright_plugin_ui::{Status, StatusButton, Unsaved, ViewSpec};

use crate::new_panels::{self, Offer};
use crate::plugins::LoreHost;
use crate::workspaces::{self, PanelSlot, Panels};

/// Keeps a switched-off plugin's place in the dock.
struct Vacant {
    panel: &'static str,
    focus_handle: FocusHandle,
}

impl EventEmitter<PanelEvent> for Vacant {}
impl Focusable for Vacant {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}
impl BasePanel for Vacant {
    /// The panel it stands in for, so a saved layout doesn't change with the switch.
    fn panel_name(&self) -> &'static str {
        self.panel
    }
    fn visible(&self, _: &App) -> bool {
        false
    }
}
impl Panel for Vacant {}
impl Render for Vacant {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// A panel that has been made.
struct Live {
    slot: PanelSlot,
    /// It is the 2.0 one.
    new: bool,
    /// Gives its status button, while it has one (then it has no plain button).
    status: Option<Status>,
    unsaved: Option<Unsaved>,
    _redraw: Option<Subscription>,
}

/// One panel a plugin offers, made or not.
struct Seat {
    plugin: &'static str,
    /// Its name in the dock.
    panel: &'static str,
    old: Option<ViewSpec>,
    new: Option<&'static Offer>,
    vacant: PanelSlot,
    live: Option<Live>,
    on: bool,
}

/// What a saved layout gets for each panel name: the panel, or the vacant one keeping its place.
type InDock = Rc<RefCell<HashMap<&'static str, Arc<dyn BasePanelView>>>>;

pub struct PluginPanels {
    host: Rc<LoreHost>,
    seats: Vec<Seat>,
    in_dock: InDock,
    /// Called when a panel with a status button redraws.
    redraw: Rc<dyn Fn(&mut App)>,
}

impl PluginPanels {
    /// Every panel the plugins offer, none of them made yet, known to the dock by name.
    pub fn new(host: Rc<LoreHost>, redraw: Rc<dyn Fn(&mut App)>, cx: &mut App) -> Self {
        let in_dock = InDock::default();
        let mut offered = Vec::new();
        for p in crate::plugins::with_views() {
            for old in p.views() {
                let new = new_panels::all().iter().find(|o| o.panel == old.panel);
                offered.push((p.info().id, old.panel, old.label, old.home, Some(old), new));
            }
        }
        for o in new_panels::all() {
            if offered.iter().all(|(_, panel, ..)| *panel != o.panel) {
                offered.push((o.plugin, o.panel, o.spec.title, o.home, None, Some(o)));
            }
        }
        let seat = |(plugin, panel, label, home, old, new)| {
            let vacant = cx.new(|cx| Vacant {
                panel,
                focus_handle: cx.focus_handle(),
            });
            let vacant = PanelSlot::new(vacant, label, home);
            in_dock.borrow_mut().insert(panel, vacant.view.clone());
            let views = in_dock.clone();
            gpui_kit::component::dock::register_panel(cx, panel, move |_, _, _| {
                views.borrow()[panel].clone()
            });
            Seat {
                plugin,
                panel,
                old,
                new,
                vacant,
                live: None,
                on: false,
            }
        };
        let seats = offered.into_iter().map(seat).collect();
        PluginPanels {
            host,
            seats,
            in_dock,
            redraw,
        }
    }

    /// Make the panels of the plugins that are on and drop the others, each keeping its place in
    /// the dock. `new` shows the 2.0 panels where there are any. `opened` says a vault was just
    /// opened, which new panels are then told.
    pub fn follow(
        &mut self,
        on: impl Fn(&str) -> bool,
        new: bool,
        opened: bool,
        area: &Entity<DockArea>,
        window: &mut Window,
        cx: &mut App,
    ) {
        for seat in &mut self.seats {
            let make = match (seat.new.filter(|_| new), &seat.old) {
                (Some(new), _) => Some(Make::New(new)),
                (None, Some(old)) => Some(Make::Old(old)),
                (None, None) => None,
            };
            seat.on = make.is_some() && on(seat.plugin);
            if let Some(make) = make.filter(|_| seat.on) {
                // The other make goes, unless it holds work that isn't saved.
                let other = |l: &mut Live| l.new != make.is_new() && (opened || !l.holds_work(cx));
                let before = match seat.live.take_if(other) {
                    Some(live) => live.slot,
                    None => seat.vacant.clone(),
                };
                let live = seat.live.get_or_insert_with(|| {
                    self.host.opening.set(opened);
                    let live = make.live(&self.host, &self.redraw, window, cx);
                    self.host.opening.set(false);
                    live
                });
                self.in_dock
                    .borrow_mut()
                    .insert(seat.panel, live.slot.view.clone());
                area.update(cx, |area, cx| swap(area, &before, &live.slot, window, cx));
            } else if let Some(live) = &seat.live {
                self.in_dock
                    .borrow_mut()
                    .insert(seat.panel, seat.vacant.view.clone());
                area.update(cx, |area, cx| swap(area, &live.slot, &seat.vacant, window, cx));
                // Work not saved yet waits, out of sight, for the plugin to come back on. It
                // belongs to this vault, so opening another lets it go.
                if opened || !live.holds_work(cx) {
                    seat.live = None;
                }
            }
        }
    }

    /// The panels of the plugins that are on, by panel name, in button order.
    pub fn on(&self) -> Vec<(&'static str, PanelSlot)> {
        self.seats
            .iter()
            .filter(|s| s.on)
            .filter_map(|s| Some((s.panel, s.live.as_ref()?.slot.clone())))
            .collect()
    }

    /// `panels` for laying out a built-in workspace: the core panels keep their places in it even
    /// while they are switched off.
    pub fn for_layout(&self, panels: &Panels) -> Panels {
        let mut out = Panels {
            editor: panels.editor.clone(),
            settings: panels.settings.clone(),
            plugins_page: panels.plugins_page.clone(),
            plugins: panels.plugins.clone(),
        };
        for s in self.seats.iter().filter(|s| !s.on) {
            if workspaces::CORE_PANELS.contains(&s.panel) {
                out.plugins.push((s.panel, s.vacant.clone()));
            }
        }
        out
    }

    /// The panels that keep a status button in place of a plain one, by name, with the button
    /// while they show it.
    pub fn statuses(&self, cx: &App) -> Vec<(&'static str, Option<StatusButton>)> {
        let live = self.seats.iter().filter(|s| s.on);
        live.filter_map(|s| {
            let live = s.live.as_ref()?;
            let button = live.status.as_ref()?(cx);
            // A 2.0 panel may give one or not. It keeps its plain button for as long as it doesn't.
            (!live.new || button.is_some()).then_some((s.panel, button))
        })
        .collect()
    }
}

impl Live {
    fn holds_work(&self, cx: &App) -> bool {
        self.unsaved.as_ref().is_some_and(|f| f(cx))
    }
}

/// Which of a seat's panels to make.
enum Make<'a> {
    Old(&'a ViewSpec),
    New(&'static Offer),
}

impl Make<'_> {
    fn is_new(&self) -> bool {
        matches!(self, Make::New(_))
    }

    fn live(
        &self,
        host: &Rc<LoreHost>,
        redraw: &Rc<dyn Fn(&mut App)>,
        window: &mut Window,
        cx: &mut App,
    ) -> Live {
        let (made, label, home) = match self {
            Make::Old(v) => ((v.make)(host.clone(), window, cx), v.label, v.home),
            Make::New(o) => {
                let made = lorewright_panel_view::made(o.spec.clone(), new_panels::env(o, host), window, cx);
                (made, o.spec.title, o.home)
            }
        };
        let status = made.status.clone();
        let unsaved = made.unsaved.clone();
        // A panel with a status button redraws the bars when it changes.
        let _redraw = status.is_some().then(|| {
            let redraw = redraw.clone();
            (made.observe)(cx, Box::new(move |cx| redraw(cx)))
        });
        Live {
            slot: PanelSlot::from_view(made, label, home),
            new: self.is_new(),
            status,
            unsaved,
            _redraw,
        }
    }
}

/// Every tab group in a region, with the panel each one shows.
fn shown(tree: &PaneTree) -> Vec<(NodeId, PanelId)> {
    let mut out = Vec::new();
    tree.root().walk(&mut |n| {
        if let PaneRef::Tabs { panels, active_ix } = n.kind()
            && let Some(p) = panels.get(active_ix)
        {
            out.push((n.id(), *p));
        }
    });
    out
}

/// Put `new` in the tab `old` has, and take `old` out. Every group goes on showing the tab it
/// showed. Nothing happens if `old` isn't in the dock.
fn swap(
    area: &mut DockArea,
    old: &PanelSlot,
    new: &PanelSlot,
    window: &mut Window,
    cx: &mut Context<DockArea>,
) {
    let Some(place) = old.placement(area, cx) else {
        return;
    };
    let (old_id, new_id) = (old.view.panel_id(cx), new.view.panel_id(cx));
    let Some(tree) = area.layout(place) else { return };
    let before = shown(tree);
    let Some(node) = tree.find_panel_node(old_id) else {
        return;
    };
    let ix = tree.find_node(node).and_then(|n| match n.kind() {
        PaneRef::Tabs { panels, .. } => panels.iter().position(|p| *p == old_id),
        PaneRef::Split { .. } => None,
    });
    area.add_panel_view(new.view.clone(), place, None, window, cx);
    let target = InsertTarget::Tabs {
        node,
        ix,
        activate: false,
    };
    area.move_panel(new_id, target, window, cx);
    old.take_out(area, window, cx);
    // The dock only adds a panel as the tab on show, so put back what each group showed.
    for (_, panel) in before {
        area.select_panel(if panel == old_id { new_id } else { panel }, window, cx);
    }
}

#[cfg(test)]
mod tests {
    // Rust's own, not the one `gpui_kit::*` brings in, which would expand itself forever.
    use core::prelude::v1::test;

    use gpui_kit::component::dock::{DockLayout, DockPlacement, DockSkin};

    use super::*;
    use crate::state::Lore;

    /// The panels in a region's tab groups by name, each group with the tab it shows.
    fn tabs(area: &DockArea, place: DockPlacement, cx: &App) -> Vec<(Vec<&'static str>, usize)> {
        let name = |id: &PanelId| area.panel(*id).map_or("?", |p| p.panel_name(cx));
        let mut out = Vec::new();
        area.layout(place).unwrap().root().walk(&mut |n| {
            if let PaneRef::Tabs { panels, active_ix } = n.kind() {
                out.push((panels.iter().map(name).collect(), active_ix));
            }
        });
        out
    }

    fn slot(p: &PluginPanels, panel: &str) -> PanelSlot {
        let on = p.on();
        on.iter().find(|(n, _)| *n == panel).unwrap().1.clone()
    }

    #[gpui_kit::test]
    fn panels_come_and_go_with_the_switches(cx: &mut TestAppContext) {
        cx.update(gpui_kit::component::init);
        let window = cx.add_empty_window();
        window.update(|window, cx| {
            let lore = cx.new(|_| Lore::new());
            let (area, _skin) = DockSkin::dock_area("test", Some(1), window, cx);
            let host = Rc::new(LoreHost::new(lore));
            let mut p = PluginPanels::new(host, Rc::new(|_| {}), cx);
            p.follow(|_| true, false, false, &area, window, cx);

            // Two groups in the middle: Family is the second group's middle tab, on show.
            let layout = |names: &[&str], active, cx: &App| {
                names
                    .iter()
                    .fold(DockLayout::tabs(), |t, n| t.panel_view(slot(&p, n).view, cx))
                    .active_index(active)
            };
            let first = layout(&["MapView", "TimelineView"], 0, cx);
            let second = layout(&["GraphView", "FamilyTree", "ClaimsView"], 1, cx);
            area.update(cx, |area, cx| {
                let both = DockLayout::h_split().child(first, None).child(second, None);
                area.set_center(both, window, cx);
            });
            let before = tabs(area.read(cx), DockPlacement::Center, cx);
            assert_eq!(before.len(), 2);
            let family = slot(&p, "FamilyTree").view.view().downgrade();

            // Off: the place is kept, the panel isn't.
            p.follow(|id| id != "lineage", false, false, &area, window, cx);
            assert_eq!(tabs(area.read(cx), DockPlacement::Center, cx), before);
            assert!(p.on().iter().all(|(n, _)| *n != "FamilyTree"));
            let saved = area.read(cx).dump(cx);

            // On again, after the layout was saved and loaded: a new panel in the same tab.
            area.update(cx, |area, cx| area.load(saved, window, cx)).unwrap();
            p.follow(|_| true, false, false, &area, window, cx);
            assert_eq!(tabs(area.read(cx), DockPlacement::Center, cx), before);
            let again = slot(&p, "FamilyTree");
            assert!(again.is_shown(area.read(cx), cx));
            assert_ne!(Some(again.view.view()), family.upgrade());
        });
    }

    /// The setting for 2.0 panels swaps one make for the other in the same tab.
    #[gpui_kit::test]
    fn new_panels_take_the_old_ones_places(cx: &mut TestAppContext) {
        cx.update(gpui_kit::component::init);
        let window = cx.add_empty_window();
        window.update(|window, cx| {
            let lore = cx.new(|_| Lore::new());
            let (area, _skin) = DockSkin::dock_area("test", Some(1), window, cx);
            let mut p = PluginPanels::new(Rc::new(LoreHost::new(lore)), Rc::new(|_| {}), cx);
            p.follow(|_| true, false, false, &area, window, cx);
            let layout = ["GraphView", "FamilyTree", "ClaimsView"]
                .iter()
                .fold(DockLayout::tabs(), |t, n| t.panel_view(slot(&p, n).view, cx))
                .active_index(1);
            area.update(cx, |area, cx| area.set_center(layout, window, cx));
            let before = tabs(area.read(cx), DockPlacement::Center, cx);
            let is_new = |p: &PluginPanels, name: &str| {
                let seat = p.seats.iter().find(|s| s.panel == name).unwrap();
                seat.live.as_ref().map(|l| l.new)
            };
            assert_eq!(is_new(&p, "FamilyTree"), Some(false));
            assert_eq!(is_new(&p, "widget-gallery.all"), None);

            p.follow(|_| true, true, false, &area, window, cx);
            assert_eq!(is_new(&p, "FamilyTree"), Some(true));
            assert_eq!(is_new(&p, "MapView"), Some(false), "it has no 2.0 panel");
            assert!(p.on().iter().any(|(n, _)| *n == "widget-gallery.all"));
            assert_eq!(tabs(area.read(cx), DockPlacement::Center, cx), before);

            p.follow(|_| true, false, false, &area, window, cx);
            assert_eq!(is_new(&p, "FamilyTree"), Some(false));
            assert!(p.on().iter().all(|(n, _)| *n != "widget-gallery.all"));
            assert_eq!(tabs(area.read(cx), DockPlacement::Center, cx), before);
        });
    }

    /// A dropped panel is freed, whichever plugin made it: nothing it listens to keeps it alive.
    #[gpui_kit::test]
    fn switching_off_frees_every_panel(cx: &mut TestAppContext) {
        cx.update(gpui_kit::component::init);
        for new in [false, true] {
            frees_every_panel(new, cx);
        }
    }

    fn frees_every_panel(new: bool, cx: &mut TestAppContext) {
        let window = cx.add_empty_window();
        let (_p, _area, views) = window.update(|window, cx| {
            let lore = cx.new(|_| Lore::new());
            let (area, _skin) = DockSkin::dock_area("test", Some(1), window, cx);
            let mut p = PluginPanels::new(Rc::new(LoreHost::new(lore)), Rc::new(|_| {}), cx);
            p.follow(|_| true, new, false, &area, window, cx);
            let made = p.on();
            let all = p.seats.iter().filter(|s| new || s.old.is_some());
            assert_eq!(made.len(), all.count());
            let views: Vec<_> = made
                .iter()
                .map(|(n, s)| (*n, s.view.view().downgrade()))
                .collect();
            drop(made);
            p.follow(|_| false, new, false, &area, window, cx);
            (p, area, views)
        });
        window.run_until_parked();
        for (name, view) in views {
            assert!(
                view.upgrade().is_none(),
                "{name} is still held after its plugin went off"
            );
        }
    }
}
