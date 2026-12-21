//! How a plugin adds a panel (a view) to the desktop app.
//!
//! A view never sees the app's own state. It gets a [`Host`]: the open vault, the current note, a
//! way to open a note, and a feed of what changed. The app implements the host; a plugin's view
//! is an ordinary gpui panel that only talks to it. So a view can move between crates, or be
//! switched off, without the app knowing anything about it beyond its [`ViewSpec`].

pub mod tasks;

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

pub use gpui_kit::component::IconName;
pub use gpui_kit::component::dock::DockPlacement;
use gpui_kit::component::dock::{BasePanelView, DockArea, Panel, panel_handle};
use gpui_kit::{App, Context, Entity, Hsla, SharedString, Subscription, Window, actions};

// The app's own actions that a view may also answer, so a key press reaches whichever has focus.
actions!(lorewright, [Save]);
use lorewright_core::{Schema, Vault};
pub use lorewright_plugin::{
    Audience, Callout, Hidden, Info, Kind, Plugin, Plugins, Settings, callout, callouts,
};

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
    /// Another view handed a query over (see [`Host::take_query`]).
    QueryHandedOver,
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
    /// The open vault's folder.
    fn root(&self, cx: &App) -> Option<PathBuf>;
    fn schema<'a>(&self, cx: &'a App) -> Option<&'a Schema>;
    /// Index into `vault.notes` of the note being edited.
    fn current(&self, cx: &App) -> Option<usize>;
    /// Make a note the current one (the editor opens it).
    fn open_note(&self, i: usize, cx: &mut App);
    /// Open a note and bring the note panel to the front, for a "read this note" button.
    fn show_note(&self, i: usize, cx: &mut App) {
        self.open_note(i, cx);
    }
    /// Call `f` on every change. Keep the subscription for as long as the view lives.
    fn subscribe(&self, cx: &mut App, f: OnEvent) -> Subscription;
    /// Read the vault from disk again, after something outside the app changed files (a pull).
    fn reload_from_disk(&self, cx: &mut App);
    /// The colour the app uses for a trait, so every view agrees.
    fn trait_colour(&self, name: &str) -> Hsla;
    /// The font the app uses for headings.
    fn heading_font(&self, cx: &App) -> SharedString;
    /// Make a change to the vault as one transaction, the way the app's own edits are made:
    /// `f` plans edits on `Ops`, the checker gates them, and they go in the journal (so Undo
    /// takes them back). Returns the change's summary, or why nothing was written.
    fn run(&self, label: &str, f: Change<'_>, cx: &mut App) -> Result<String, String>;
    /// Take back the last change made through the journal (the app's Ctrl Z for changes).
    /// Returns the change's label.
    fn undo(&self, cx: &mut App) -> Result<String, String>;
    /// The point last clicked on the world map, as fractions of the image, if any.
    fn map_point(&self, cx: &App) -> Option<[f64; 2]>;
    /// Remember a clicked point on the world map (the map view does, so Generate can make a
    /// place there).
    fn set_map_point(&self, at: Option<[f64; 2]>, cx: &mut App);
    /// Show `query` in another view, by its panel name ("ContentBrowser" for the content
    /// browser), and bring that view forward.
    fn hand_query(&self, panel: &str, query: String, cx: &mut App);
    /// The query another view handed to `panel`, if one is waiting (after
    /// [`HostEvent::QueryHandedOver`]).
    fn take_query(&self, panel: &str, cx: &mut App) -> Option<String>;
    /// Files the app has written since this was last asked (paths from the vault's root): every
    /// save, command and undo. Sync commits these and nothing else.
    fn take_written(&self, _cx: &mut App) -> Vec<String> {
        Vec::new()
    }
}

/// A change for [`Host::run`] to make.
pub type Change<'a> = Box<dyn FnOnce(&mut lorewright_core::ops::Ops) -> Result<(), String> + 'a>;

pub type HostRef = Rc<dyn Host>;
/// A view's change handler.
pub type OnEvent = Box<dyn Fn(HostEvent, &mut App)>;
pub type PanelRef = Arc<dyn BasePanelView>;
/// Takes a panel out of the dock. The dock needs the panel's own type for that, so the plugin
/// makes it while it still knows the type.
pub type Remover = Rc<dyn Fn(&mut DockArea, &mut Window, &mut Context<DockArea>)>;

/// Calls back whenever the view redraws, so the app can update what it shows from it.
pub type Observer = Rc<dyn Fn(&mut App, Box<dyn Fn(&mut App)>) -> Subscription>;

/// A button a view keeps in the title bar's status area (Publish (3) · 1 to pull).
#[derive(Clone)]
pub struct StatusButton {
    pub label: SharedString,
    pub icon: Option<IconName>,
    pub tooltip: &'static str,
    /// Draw it outlined, to ask for attention.
    pub loud: bool,
}

/// What a view says about itself in the title bar; `None` hides the button.
pub type Status = Rc<dyn Fn(&App) -> Option<StatusButton>>;

/// A made panel, ready for the dock.
#[derive(Clone)]
pub struct MadeView {
    pub view: PanelRef,
    pub remove: Remover,
    pub observe: Observer,
    /// A status button instead of a plain one in the row of views.
    pub status: Option<Status>,
}

impl MadeView {
    pub fn new<P: Panel>(entity: Entity<P>) -> Self {
        let e = entity.clone();
        let o = entity.clone();
        MadeView {
            view: panel_handle(entity),
            remove: Rc::new(move |area, window, cx| area.remove_panel(e.clone(), window, cx)),
            observe: Rc::new(move |cx, f| cx.observe(&o, move |_, cx| f(cx))),
            status: None,
        }
    }

    /// Give the view a status button, worked out from the panel each time the title bar draws.
    pub fn with_status<P: Panel>(
        mut self,
        entity: &Entity<P>,
        f: impl Fn(&P, &App) -> Option<StatusButton> + 'static,
    ) -> Self {
        let e = entity.clone();
        self.status = Some(Rc::new(move |cx| f(e.read(cx), cx)));
        self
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
