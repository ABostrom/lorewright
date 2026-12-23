//! Panels and workspaces. Every panel has a tab header and can be dragged to any side, split,
//! stacked as tabs, hidden and brought back from the Window menu. A workspace is a named
//! arrangement of them: a few come built in, and any arrangement can be saved under a name.
//!
//! Saved workspaces are the user's own, kept in the app's config folder (`workspaces.json`), not
//! in the vault.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::dock::{
    BasePanelView, DockArea, DockAreaState, DockLayout, DockPlacement, Panel, panel_handle,
};
use gpui_kit::*;
use lorewright_plugin_ui::{Slot, WorkspaceSpec, workspace};
use serde::{Deserialize, Serialize};

type Remover = Rc<dyn Fn(&mut DockArea, &mut Window, &mut Context<DockArea>)>;

/// One panel the app knows, and where it goes when it is shown again.
#[derive(Clone)]
pub struct PanelSlot {
    pub title: &'static str,
    pub home: DockPlacement,
    pub view: Arc<dyn BasePanelView>,
    remove: Remover,
}

impl PanelSlot {
    /// A panel a plugin made.
    pub fn from_view(made: lorewright_plugin_ui::MadeView, title: &'static str, home: DockPlacement) -> Self {
        PanelSlot {
            title,
            home,
            view: made.view,
            remove: made.remove,
        }
    }

    pub fn new<P: Panel>(entity: Entity<P>, title: &'static str, home: DockPlacement) -> Self {
        let e = entity.clone();
        PanelSlot {
            title,
            home,
            view: panel_handle(entity),
            remove: Rc::new(move |area, window, cx| area.remove_panel(e.clone(), window, cx)),
        }
    }

    /// Which region holds the panel, if any.
    pub fn placement(&self, area: &DockArea, cx: &App) -> Option<DockPlacement> {
        let id = self.view.panel_id(cx);
        [
            DockPlacement::Center,
            DockPlacement::Left,
            DockPlacement::Right,
            DockPlacement::Bottom,
        ]
        .into_iter()
        .find(|p| area.layout(*p).is_some_and(|t| t.find_panel_node(id).is_some()))
    }

    /// Held and on screen (its dock, if it sits in one, is open).
    pub fn is_shown(&self, area: &DockArea, cx: &App) -> bool {
        match self.placement(area, cx) {
            Some(DockPlacement::Center) => true,
            Some(p) => area.is_dock_open(p),
            None => false,
        }
    }

    /// Bring the panel to the front, putting it back in its home region if it was closed.
    pub fn show(&self, area: &mut DockArea, window: &mut Window, cx: &mut Context<DockArea>) {
        let place = match self.placement(area, cx) {
            Some(p) => p,
            None => {
                area.add_panel_view(self.view.clone(), self.home, None, window, cx);
                self.home
            }
        };
        if place != DockPlacement::Center && !area.is_dock_open(place) {
            area.toggle_dock(place, window, cx);
        }
        let id = self.view.panel_id(cx);
        area.select_panel(id, window, cx);
    }

    /// Take the panel off screen. The last panel of a side dock closes the dock instead, so the
    /// dock keeps its place and size for next time.
    pub fn hide(&self, area: &mut DockArea, window: &mut Window, cx: &mut Context<DockArea>) {
        let Some(place) = self.placement(area, cx) else {
            return;
        };
        let alone = area.layout(place).is_some_and(|t| t.panels().count() <= 1);
        if place != DockPlacement::Center && alone {
            if area.is_dock_open(place) {
                area.toggle_dock(place, window, cx);
            }
        } else {
            (self.remove)(area, window, cx);
        }
    }

    /// Take the panel out of the dock altogether (its plugin was switched off).
    pub fn take_out(&self, area: &mut DockArea, window: &mut Window, cx: &mut Context<DockArea>) {
        (self.remove)(area, window, cx)
    }

    pub fn toggle(&self, area: &mut DockArea, window: &mut Window, cx: &mut Context<DockArea>) {
        if self.is_shown(area, cx) {
            self.hide(area, window, cx)
        } else {
            self.show(area, window, cx)
        }
    }
}

/// The core panels' names. They are plugins (a vault can switch them off), but the app gives them
/// the main places: the side docks, the Panels list's head, and the F6 order.
pub const OUTLINER: &str = "Outliner";
pub const DETAILS: &str = "Details";
pub const BROWSER: &str = "ContentBrowser";
pub const CORE_PANELS: [&str; 3] = [OUTLINER, DETAILS, BROWSER];

/// The app's panels, by role, so the built-in workspaces can place them.
pub struct Panels {
    pub editor: PanelSlot,
    pub settings: PanelSlot,
    pub plugins_page: PanelSlot,
    pub problems: PanelSlot,
    /// Panels from the plugins the open vault has on, by panel name ("GraphView"), in button
    /// order: the core panels (Outliner, Details, Content Browser) first.
    pub plugins: Vec<(&'static str, PanelSlot)>,
}

impl Panels {
    /// In the order the Window menu lists them.
    pub fn all(&self) -> Vec<&PanelSlot> {
        let mut all = vec![&self.editor];
        all.extend(self.plugins.iter().map(|(_, s)| s));
        all.push(&self.problems);
        all.push(&self.plugins_page);
        all.push(&self.settings);
        all
    }

    /// A plugin's panel, if that plugin is on.
    pub fn plugin(&self, panel: &str) -> Option<&PanelSlot> {
        self.plugins.iter().find(|(p, _)| *p == panel).map(|(_, s)| s)
    }
}

/// In menu order.
const OWN: &[WorkspaceSpec] = &[
    WorkspaceSpec {
        name: workspace::WRITING,
        about: "Outliner, note, details; the content browser tucked away",
        note: DockPlacement::Center,
        open: [true, true, false],
        sizes: SIZES,
    },
    WorkspaceSpec {
        name: workspace::EVERYTHING,
        about: "Every main panel on screen at once, each in its own tab",
        note: DockPlacement::Center,
        open: [true, true, true],
        sizes: SIZES,
    },
    WorkspaceSpec {
        name: workspace::MAP,
        about: "The map in the middle, with the note and its details beside it",
        note: DockPlacement::Right,
        open: [false, true, false],
        sizes: [240., 440., 220.],
    },
    WorkspaceSpec {
        name: workspace::FOCUS,
        about: "Only the note",
        note: DockPlacement::Center,
        open: [false, false, false],
        sizes: SIZES,
    },
];
const SIZES: [f32; 3] = [280., 320., 280.];

/// The built-in workspaces for these panels' places. The one built round the map is there while a panel
/// is in the middle of it, whichever plugin that is of.
fn specs(places: &[(&str, Vec<Slot>)]) -> Vec<WorkspaceSpec> {
    let map = (places.iter().flat_map(|(_, slots)| slots))
        .any(|s| s.workspace == workspace::MAP && s.dock == DockPlacement::Center);
    let on = |w: &&WorkspaceSpec| map || w.name != workspace::MAP;
    OWN.iter().filter(on).copied().collect()
}

/// The built-in workspaces on offer.
pub fn built_in(p: &Panels) -> Vec<WorkspaceSpec> {
    let mut places = crate::panels::places();
    places.retain(|(panel, _)| p.plugin(panel).is_some());
    specs(&places)
}

/// The view's place in `workspace`: its slot there, else the one it has in any.
fn slot_in(slots: &[Slot], workspace: &str) -> Option<Slot> {
    let named = |n: &str| slots.iter().find(|s| s.workspace == n).copied();
    named(workspace).or_else(|| named(workspace::ANY))
}

/// One dock's stacks of tabs, top to bottom, each with its views in order and its height.
/// `note` heads the top stack, if it goes in this dock.
fn stacks<T>(dock: DockPlacement, note: Option<T>, views: Vec<(Slot, T)>) -> Vec<(Vec<T>, Option<f32>)> {
    let mut here: Vec<_> = views.into_iter().filter(|(s, _)| s.dock == dock).collect();
    here.sort_by_key(|(s, _)| (s.stack, s.order));
    // The top stack is there even when empty: it's where the dock's next panel goes.
    let mut out = vec![(note.into_iter().collect::<Vec<_>>(), None)];
    let mut stack = 0;
    for (s, v) in here {
        if s.stack != stack {
            stack = s.stack;
            out.push((Vec::new(), None));
        }
        if let Some((tabs, height)) = out.last_mut() {
            tabs.push(v);
            // The top stack takes what the others leave.
            if stack > 0 {
                *height = height.or(s.height);
            }
        }
    }
    out
}

/// Lay out a built-in workspace. False if there is no such name.
pub fn apply_built_in(
    name: &str,
    p: &Panels,
    area: &mut DockArea,
    window: &mut Window,
    cx: &mut Context<DockArea>,
) -> bool {
    use DockPlacement::*;
    let Some(spec) = built_in(p).into_iter().find(|w| w.name == name) else {
        return false;
    };
    let views: Vec<(Slot, &PanelSlot)> = crate::panels::places()
        .into_iter()
        .filter_map(|(panel, slots)| Some((slot_in(&slots, name)?, p.plugin(panel)?)))
        .collect();
    let layout = |dock: DockPlacement, cx: &App| {
        let note = (spec.note == dock).then_some(&p.editor);
        stacks(dock, note, views.clone())
            .into_iter()
            .fold(DockLayout::v_split(), |split, (tabs, height)| {
                let tabs = tabs
                    .iter()
                    .fold(DockLayout::tabs(), |t, p| t.panel_view(p.view.clone(), cx));
                split.child(tabs, height.map(px))
            })
    };
    let center = layout(Center, cx);
    area.set_center(center, window, cx);
    for ((place, want_open), size) in [Left, Right, Bottom].into_iter().zip(spec.open).zip(spec.sizes) {
        let dock = layout(place, cx);
        area.set_dock(place, dock, window, cx);
        area.set_dock_size(place, px(size), window, cx);
        if area.is_dock_open(place) != want_open {
            area.toggle_dock(place, window, cx);
        }
    }
    true
}

/// The user's saved workspaces, and the one in use.
#[derive(Default, Serialize, Deserialize)]
pub struct Saved {
    #[serde(default)]
    pub active: Option<String>,
    #[serde(default)]
    pub saved: BTreeMap<String, DockAreaState>,
}

fn file() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("Lorewright").join("workspaces.json"))
}

pub fn load() -> Saved {
    file()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn store(s: &Saved) {
    let Some(path) = file() else { return };
    if let Ok(text) = serde_json::to_string_pretty(s) {
        let _ = std::fs::create_dir_all(path.parent().unwrap());
        let _ = std::fs::write(path, text);
    }
}

/// A name nobody has used yet: "Workspace 2", "Workspace 3"...
pub fn fresh_name(s: &Saved) -> String {
    fresh_name_among(|n| s.saved.contains_key(n))
}

fn fresh_name_among(taken: impl Fn(&str) -> bool) -> String {
    (1..)
        .map(|n| format!("Workspace {n}"))
        .find(|n| !taken(n))
        .unwrap()
}

/// Tidy a typed name: trimmed, and never a built-in one (those can't be overwritten).
pub fn clean_name(typed: &str) -> Option<String> {
    let n = typed.trim();
    // A plugin's workspace keeps its name while the plugin is off, so it can come back.
    let taken = specs(&crate::panels::places());
    if n.is_empty() || taken.iter().any(|w| w.name.eq_ignore_ascii_case(n)) {
        return None;
    }
    Some(n.to_string())
}

#[cfg(test)]
mod tests {
    use super::{Saved, Slot, clean_name, fresh_name, fresh_name_among, slot_in, specs, stacks, workspace};
    use gpui_kit::component::dock::DockPlacement::{self, *};

    /// The panels in one dock of a workspace, with every plugin on: `Note` and panel names.
    fn dock(name: &str, dock: DockPlacement) -> Vec<(Vec<&'static str>, Option<f32>)> {
        let spec = specs(&crate::panels::places())
            .into_iter()
            .find(|w| w.name == name)
            .unwrap();
        let views = crate::panels::places()
            .into_iter()
            .filter_map(|(panel, slots)| Some((slot_in(&slots, name)?, panel)))
            .collect();
        stacks(dock, (spec.note == dock).then_some("Note"), views)
    }

    #[test]
    fn workspaces_hold_what_the_plugins_say() {
        let names: Vec<_> = specs(&crate::panels::places()).iter().map(|w| w.name).collect();
        assert_eq!(names, ["Writing", "Everything", "Map", "Focus"]);
        for name in ["Writing", "Focus"] {
            assert_eq!(dock(name, Center), [(vec!["Note"], None)]);
            assert_eq!(dock(name, Left), [(vec!["Outliner"], None)]);
            assert_eq!(dock(name, Right), [(vec!["Details"], None)]);
            assert_eq!(dock(name, Bottom), [(vec!["ContentBrowser"], None)]);
        }
        assert_eq!(
            dock("Everything", Center),
            [(
                vec![
                    "Note",
                    "MapView",
                    "TimelineView",
                    "tasks.board",
                    "system-map.map",
                    "conversations.board",
                    "whiteboard.board",
                    "beliefs.board"
                ],
                None
            )]
        );
        assert_eq!(
            dock("Everything", Left),
            [(vec!["Outliner"], None), (vec!["GraphView"], Some(320.))]
        );
        assert_eq!(
            dock("Everything", Right),
            [
                (vec!["Details", "tasks.here"], None),
                (vec!["GenView", "ClaimsView", "SyncView"], Some(300.))
            ]
        );
        assert_eq!(dock("Map", Center), [(vec!["MapView"], None)]);
        assert_eq!(
            dock("Map", Right),
            [(vec!["Note"], None), (vec!["Details"], Some(280.))]
        );
    }

    #[test]
    fn a_workspace_without_a_plugin_goes_with_it() {
        let mut without_map = crate::panels::places();
        without_map.retain(|(panel, _)| *panel != "MapView");
        let names: Vec<_> = specs(&without_map).iter().map(|w| w.name).collect();
        assert_eq!(names, ["Writing", "Everything", "Focus"]);
        // Its dock keeps an empty top stack for the next panel.
        let graph = Slot::new(workspace::EVERYTHING, Left).under(320.);
        assert_eq!(
            stacks(Left, None, vec![(graph, "GraphView")]),
            [(vec![], None), (vec!["GraphView"], Some(320.))]
        );
    }

    #[test]
    fn names() {
        assert_eq!(clean_name("  Session night "), Some("Session night".into()));
        assert_eq!(clean_name("writing"), None);
        assert_eq!(clean_name("map"), None);
        assert_eq!(clean_name("   "), None);
        assert_eq!(fresh_name(&Saved::default()), "Workspace 1");
        assert_eq!(fresh_name_among(|n| n == "Workspace 1"), "Workspace 2");
    }
}
