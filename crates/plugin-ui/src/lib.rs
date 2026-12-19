//! How a plugin adds a panel (a view) to the desktop app.
//!
//! A view never sees the app's own state. It gets a [`Host`]: the open vault, the current note, a
//! way to open a note, and a feed of what changed. The app implements the host; a plugin's view
//! is an ordinary gpui panel that only talks to it. So a view can move between crates, or be
//! switched off, without the app knowing anything about it beyond its [`ViewSpec`].

use std::rc::Rc;
use std::sync::Arc;

pub use gpui_kit::component::dock::DockPlacement;
use gpui_kit::component::dock::{BasePanelView, DockArea, Panel, panel_handle};
use gpui_kit::{App, Context, Entity, Hsla, Subscription, Window};
use lorewright_core::{Schema, Vault};
pub use lorewright_plugin::{Info, Kind, Plugin, Plugins, Settings};

/// What happened in the app, as a view needs to know it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostEvent {
    /// A vault was opened or reopened: rebuild everything.
    VaultOpened,
    /// Another note became the current one.
    NoteOpened,
    /// The current note was saved.
    NoteSaved,
    /// Files changed underneath (a command, undo, another program).
    Reloaded,
    /// Something a view is unlikely to care about (saved queries and the like).
    Other,
}

impl HostEvent {
    /// The vault's notes or links may have changed.
    pub fn vault_changed(self) -> bool {
        matches!(
            self,
            HostEvent::VaultOpened | HostEvent::Reloaded | HostEvent::NoteSaved
        )
    }
}

/// What the app gives a plugin's view.
pub trait Host: 'static {
    fn vault<'a>(&self, cx: &'a App) -> Option<&'a Vault>;
    fn schema<'a>(&self, cx: &'a App) -> Option<&'a Schema>;
    /// Index into `vault.notes` of the note being edited.
    fn current(&self, cx: &App) -> Option<usize>;
    /// Make a note the current one (the editor opens it).
    fn open_note(&self, i: usize, cx: &mut App);
    /// Call `f` on every change. Keep the subscription for as long as the view lives.
    fn subscribe(&self, cx: &mut App, f: OnEvent) -> Subscription;
    /// The colour the app uses for a trait, so every view agrees.
    fn trait_colour(&self, name: &str) -> Hsla;
}

pub type HostRef = Rc<dyn Host>;
/// A view's change handler.
pub type OnEvent = Box<dyn Fn(HostEvent, &mut App)>;
pub type PanelRef = Arc<dyn BasePanelView>;
/// Takes a panel out of the dock. The dock needs the panel's own type for that, so the plugin
/// makes it while it still knows the type.
pub type Remover = Rc<dyn Fn(&mut DockArea, &mut Window, &mut Context<DockArea>)>;

/// A made panel, ready for the dock.
#[derive(Clone)]
pub struct MadeView {
    pub view: PanelRef,
    pub remove: Remover,
}

impl MadeView {
    pub fn new<P: Panel>(entity: Entity<P>) -> Self {
        let e = entity.clone();
        MadeView {
            view: panel_handle(entity),
            remove: Rc::new(move |area, window, cx| area.remove_panel(e.clone(), window, cx)),
        }
    }
}

/// One view a plugin adds.
#[derive(Clone, Copy)]
pub struct ViewSpec {
    /// The gpui panel name. Saved layouts remember panels by it, so never change it once shipped.
    pub panel: &'static str,
    /// Its name in the title bar and the Window menu.
    pub label: &'static str,
    pub tooltip: &'static str,
    /// Where it goes when it's opened and has no place yet.
    pub home: DockPlacement,
    /// Makes the panel. Called once, when the app starts.
    pub make: fn(HostRef, &mut Window, &mut App) -> MadeView,
}

/// A plugin with views. Plugins without views only implement [`Plugin`].
pub trait UiPlugin: Plugin {
    fn views(&self) -> Vec<ViewSpec>;
}
