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
    /// Panels from the plugins the open vault has on, by panel name ("GraphView"), in button
    /// order: the core panels (Outliner, Details, Content Browser) first.
    pub plugins: Vec<(&'static str, PanelSlot)>,
}

impl Panels {
    /// In the order the Window menu lists them.
    pub fn all(&self) -> Vec<&PanelSlot> {
        let mut all = vec![&self.editor];
        all.extend(self.plugins.iter().map(|(_, s)| s));
        all.push(&self.plugins_page);
        all.push(&self.settings);
        all
    }

    /// A plugin's panel, if that plugin is on.
    pub fn plugin(&self, panel: &str) -> Option<&PanelSlot> {
        self.plugins.iter().find(|(p, _)| *p == panel).map(|(_, s)| s)
    }
}

/// The workspaces that ship with the app.
pub const BUILT_IN: &[(&str, &str)] = &[
    (
        "Writing",
        "Outliner, note, details; the content browser tucked away",
    ),
    (
        "Everything",
        "Every main panel on screen at once, each in its own tab",
    ),
    (
        "Map",
        "The map in the middle, with the note and its details beside it",
    ),
    ("Focus", "Only the note"),
];

fn tabs(panels: &[&PanelSlot], cx: &App) -> DockLayout {
    panels
        .iter()
        .fold(DockLayout::tabs(), |t, p| t.panel_view(p.view.clone(), cx))
}

fn one(p: &PanelSlot, cx: &App) -> DockLayout {
    DockLayout::v_split().child(tabs(&[p], cx), None)
}

/// A panel that may be switched off: an empty dock when it is.
fn maybe(p: Option<&PanelSlot>, cx: &App) -> DockLayout {
    DockLayout::v_split().child(tabs(&p.into_iter().collect::<Vec<_>>(), cx), None)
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
    let (outliner, details, browser) = (p.plugin(OUTLINER), p.plugin(DETAILS), p.plugin(BROWSER));
    // (centre, left, right, bottom, which docks are open)
    let (center, left, right, bottom, open): (DockLayout, DockLayout, DockLayout, DockLayout, [bool; 3]) =
        match name {
            "Writing" => (
                one(&p.editor, cx),
                maybe(outliner, cx),
                maybe(details, cx),
                maybe(browser, cx),
                [true, true, false],
            ),
            "Everything" => (
                DockLayout::v_split().child(
                    tabs(
                        &[&p.editor]
                            .into_iter()
                            .chain(p.plugin("MapView"))
                            .chain(p.plugin("TimelineView"))
                            .collect::<Vec<_>>(),
                        cx,
                    ),
                    None,
                ),
                match p.plugin("GraphView") {
                    Some(graph) => DockLayout::v_split()
                        .child(tabs(&outliner.into_iter().collect::<Vec<_>>(), cx), None)
                        .child(tabs(&[graph], cx), Some(px(320.))),
                    None => maybe(outliner, cx),
                },
                DockLayout::v_split()
                    .child(tabs(&details.into_iter().collect::<Vec<_>>(), cx), None)
                    .child(
                        tabs(
                            &p.plugin("GenView")
                                .into_iter()
                                .chain(p.plugin("ClaimsView"))
                                .chain(p.plugin("SyncView"))
                                .collect::<Vec<_>>(),
                            cx,
                        ),
                        Some(px(300.)),
                    ),
                maybe(browser, cx),
                [true, true, true],
            ),
            "Map" => (
                // With the map plugin off, the note takes the middle.
                one(p.plugin("MapView").unwrap_or(&p.editor), cx),
                maybe(outliner, cx),
                DockLayout::v_split()
                    .child(tabs(&[&p.editor], cx), None)
                    .child(tabs(&details.into_iter().collect::<Vec<_>>(), cx), Some(px(280.))),
                maybe(browser, cx),
                [false, true, false],
            ),
            "Focus" => (
                one(&p.editor, cx),
                maybe(outliner, cx),
                maybe(details, cx),
                maybe(browser, cx),
                [false, false, false],
            ),
            _ => return false,
        };
    area.set_center(center, window, cx);
    let sizes = match name {
        "Map" => [px(240.), px(440.), px(220.)],
        _ => [px(280.), px(320.), px(240.)],
    };
    for (((place, layout), want_open), size) in [Left, Right, Bottom]
        .into_iter()
        .zip([left, right, bottom])
        .zip(open)
        .zip(sizes)
    {
        area.set_dock(place, layout, window, cx);
        area.set_dock_size(place, size, window, cx);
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
    if n.is_empty() || BUILT_IN.iter().any(|(b, _)| b.eq_ignore_ascii_case(n)) {
        return None;
    }
    Some(n.to_string())
}

#[cfg(test)]
mod tests {
    use super::{Saved, clean_name, fresh_name, fresh_name_among};

    #[test]
    fn names() {
        assert_eq!(clean_name("  Session night "), Some("Session night".into()));
        assert_eq!(clean_name("writing"), None);
        assert_eq!(clean_name("   "), None);
        assert_eq!(fresh_name(&Saved::default()), "Workspace 1");
        assert_eq!(fresh_name_among(|n| n == "Workspace 1"), "Workspace 2");
    }
}
