//! How a plugin adds a panel (a view) to the desktop app.
//!
//! A view never sees the app's own state. It gets a [`Host`]: the open vault, the current note, a
//! way to open a note, and a feed of what changed. The app implements the host; a plugin's view
//! is an ordinary gpui panel that only talks to it. So a view can move between crates, or be
//! switched off, without the app knowing anything about it beyond its [`ViewSpec`].

pub mod dialog;
pub mod tasks;

use std::any::{Any, TypeId};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

pub use gpui_kit::component::dock::DockPlacement;
use gpui_kit::component::dock::{BasePanelView, DockArea, Panel, panel_handle};
pub use gpui_kit::component::{Icon, IconName};
use gpui_kit::{App, Context, Entity, Hsla, SharedString, Subscription, Window, actions};

// The app's own actions that a view may also answer, so a key press reaches whichever has focus.
actions!(lorewright, [Save]);
use lorewright_core::{Schema, Vault};
pub use lorewright_plugin::{
    Audience, Callout, Hidden, Info, Kind, Plugin, Plugins, Setting, SettingKind, Settings, callout,
    callouts, config, is_running,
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
    /// Another view handed something over (see [`Host::take`]).
    QueryHandedOver,
    /// The saved views changed (see [`Host::saved_views`]).
    ViewsChanged,
    /// The checker went over the vault: [`Host::findings`] may be different.
    Checked,
    /// Saved view `k` was chosen to be shown (the Outliner's list): the content browser loads it.
    ViewChosen(usize),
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
    /// The open vault and its types as they are now, to keep: for work in the background
    /// (`cx.background_spawn`), so a slow answer never holds up the window.
    fn shared_vault(&self, cx: &App) -> Option<(Arc<Vault>, Option<Arc<Schema>>)>;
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
    /// Hand something to another view, and bring that view forward. It picks it up with
    /// [`Host::take`] when it hears [`HostEvent::QueryHandedOver`].
    fn hand(&self, to: ViewId, what: Handoff, cx: &mut App);
    /// The views that can be handed a query now ([`ViewSpec::takes`]), in button order. Leave
    /// yourself out when offering them.
    fn takers(&self, cx: &App) -> Vec<Taker>;
    /// What another view handed to `me`, if anything is waiting.
    fn take(&self, me: ViewId, cx: &mut App) -> Option<Handoff>;
    /// A value one view shares with the others, by its type (see [`share`] and [`shared`]):
    /// the map's last clicked point is a `lorewright_map_data::MapPoint`. The type is agreed
    /// between the plugins, as with services, so the host knows nothing of maps or points.
    fn shared_value(&self, ty: TypeId, cx: &App) -> Option<Rc<dyn Any>>;
    /// Set or clear (None) the shared value of type `ty`. Views that read it are redrawn.
    fn set_shared_value(&self, ty: TypeId, value: Option<Rc<dyn Any>>, cx: &mut App);
    /// Open note `i` in a new note tab, beside the note panel in use (Ctrl click).
    fn open_in_tab(&self, i: usize, cx: &mut App) {
        self.open_note(i, cx);
    }
    /// Open one of the app's own note dialogs (new note, rename, move, delete), so a view's menu
    /// offers them the same way the app's commands do.
    fn ask(&self, _what: Ask, _window: &mut Window, _cx: &mut App) {}
    /// [`Host::run`] for a change the user has already been warned about (deleting a note that
    /// others link to): it is written even if it adds checker errors.
    fn run_warned(&self, label: &str, f: Change<'_>, cx: &mut App) -> Result<String, String> {
        self.run(label, f, cx)
    }
    /// The checker's findings for one note, by its path: (kind, message, only a warning).
    fn findings<'a>(&self, _rel: &str, _cx: &'a App) -> &'a [(&'static str, String, bool)] {
        &[]
    }
    /// The vault's saved views (`.lorewright/queries.toml`), which one the content browser has
    /// loaded, and the last one deleted.
    fn saved_views<'a>(&self, cx: &'a App) -> Option<&'a lorewright_core::views::Saved>;
    /// Change the saved views; the app writes them to the vault and sends
    /// [`HostEvent::ViewsChanged`].
    fn edit_views(&self, f: Box<dyn FnOnce(&mut lorewright_core::views::Saved) + '_>, cx: &mut App);
    /// Ask for saved view `k` to be shown: sends [`HostEvent::ViewChosen`] and brings the content
    /// browser forward.
    fn choose_view(&self, k: usize, cx: &mut App);
    /// Files the app has written since this was last asked (paths from the vault's root): every
    /// save, command and undo. Sync commits these and nothing else.
    fn take_written(&self, _cx: &mut App) -> Vec<String> {
        Vec::new()
    }
}

/// One of the app's own note dialogs, for [`Host::ask`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// The New note dialog, starting like the note at this path if one is given.
    NewNote { like: Option<String> },
    /// The quick new-note box with this typed in (`Name`, or `trait: Name`).
    NewNamed(String),
    /// The quick new-note box, making the note in this folder.
    NewIn(String),
    /// Rename note `i` (every link to it follows).
    Rename(usize),
    /// Move note `i` to another folder.
    Move(usize),
    /// Rename or move a folder, with every note in it.
    MoveFolder(String),
    /// Delete note `i`, after asking.
    Delete(usize),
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
    pub icon: Option<Icon>,
    pub tooltip: SharedString,
    /// Draw it outlined, to ask for attention.
    pub loud: bool,
}

/// What a view says about itself in the title bar; `None` hides the button.
pub type Status = Rc<dyn Fn(&App) -> Option<StatusButton>>;

/// Whether a view holds work that isn't saved.
pub type Unsaved = Rc<dyn Fn(&App) -> bool>;

/// A made panel, ready for the dock.
#[derive(Clone)]
pub struct MadeView {
    pub view: PanelRef,
    pub remove: Remover,
    pub observe: Observer,
    /// A status button instead of a plain one in the row of views.
    pub status: Option<Status>,
    /// Says when the panel holds work that isn't saved.
    pub unsaved: Option<Unsaved>,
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
            unsaved: None,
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

    /// Say when the panel holds work that isn't saved. Switching the plugin off drops its panels;
    /// one with unsaved work is kept, out of sight, until the plugin is back on.
    pub fn with_unsaved<P: Panel>(mut self, entity: &Entity<P>, f: impl Fn(&P) -> bool + 'static) -> Self {
        let e = entity.clone();
        self.unsaved = Some(Rc::new(move |cx| f(e.read(cx))));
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
    /// Where it sits in the built-in workspaces, for each it belongs in. In the others it stays
    /// out until it's opened.
    pub slots: &'static [Slot],
    /// Set when the view takes a query another view hands it: it is then offered wherever notes
    /// are picked ("Show on timeline"), while its plugin is on.
    pub takes: Option<Takes>,
    /// Makes the panel: when the plugin is switched on, or a vault that has it on opens. The panel
    /// is dropped when the plugin is switched off, so it must start from what the [`Host`] has
    /// open, and hold the host's subscription and its own tasks itself.
    pub make: fn(HostRef, &mut Window, &mut App) -> MadeView,
}

/// A view's place in a built-in workspace. Each dock is one or more stacks of tabs, top to bottom.
#[derive(Clone, Copy, Debug)]
pub struct Slot {
    /// The workspace's name ([`workspace::EVERYTHING`], or one a plugin brings), or
    /// [`workspace::ANY`] for every one the view has no slot of its own in.
    pub workspace: &'static str,
    pub dock: DockPlacement,
    /// Which stack of tabs in the dock, from the top: 0, 1...
    pub stack: usize,
    /// Its place among the stack's tabs, lowest first; views with the same one go in button order.
    pub order: i32,
    /// The stack's height in pixels, for a stack below another; the first view to give one sets it.
    pub height: Option<f32>,
}

impl Slot {
    /// In the top stack of `dock`.
    pub const fn new(workspace: &'static str, dock: DockPlacement) -> Self {
        Slot {
            workspace,
            dock,
            stack: 0,
            order: 0,
            height: None,
        }
    }

    /// In a stack of its own (or shared) under the first, `height` pixels tall.
    pub const fn under(self, height: f32) -> Self {
        Slot {
            stack: 1,
            height: Some(height),
            ..self
        }
    }

    pub const fn order(self, order: i32) -> Self {
        Slot { order, ..self }
    }
}

/// A view's identity when views hand things to each other: its gpui panel name
/// ([`ViewSpec::panel`]). A sender gets it from [`Host::takers`], never by knowing the plugin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ViewId(pub &'static str);

/// How a view that takes queries is offered to the user ([`ViewSpec::takes`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Takes {
    /// What follows "Show": `on timeline`, `in graph`.
    pub place: &'static str,
    /// What it does with the notes, for the button's tooltip.
    pub about: &'static str,
    /// Offer it for a few picked notes too (a right click), not only for a whole query.
    pub picked: bool,
}

/// A view on in this vault that takes queries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Taker {
    pub view: ViewId,
    pub takes: Takes,
}

impl Taker {
    /// "Show on timeline", or "Show 3 on timeline" for that many picked notes.
    pub fn label(&self, picked: usize) -> String {
        match picked {
            0 | 1 => format!("Show {}", self.takes.place),
            n => format!("Show {n} {}", self.takes.place),
        }
    }
}

/// The views among `plugins` that take queries, in button order, for the plugins `on` says run.
pub fn takers(plugins: &[&dyn UiPlugin], on: impl Fn(&str) -> bool) -> Vec<Taker> {
    plugins
        .iter()
        .filter(|p| on(p.info().id))
        .flat_map(|p| p.views())
        .filter_map(|v| {
            Some(Taker {
                view: ViewId(v.panel),
                takes: v.takes?,
            })
        })
        .collect()
}

/// What one view hands another.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Handoff {
    /// Show the notes this query finds.
    Query(String),
}

/// Share `value` with the other views (None clears it). The type is the key.
pub fn share<T: Any>(host: &dyn Host, value: Option<T>, cx: &mut App) {
    host.set_shared_value(TypeId::of::<T>(), value.map(|v| Rc::new(v) as Rc<dyn Any>), cx);
}

/// The value of type `T` another view shared, if any.
pub fn shared<T: Any + Clone>(host: &dyn Host, cx: &App) -> Option<T> {
    host.shared_value(TypeId::of::<T>(), cx)?
        .downcast_ref::<T>()
        .cloned()
}

/// The names of the app's own workspaces.
pub mod workspace {
    pub const WRITING: &str = "Writing";
    pub const EVERYTHING: &str = "Everything";
    pub const FOCUS: &str = "Focus";
    /// Every workspace (see [`super::Slot::workspace`]).
    pub const ANY: &str = "*";
}

/// A built-in workspace: where the note goes and which side docks are open. What else is in it is
/// the views' to say, with their [`Slot`]s.
#[derive(Clone, Copy, Debug)]
pub struct WorkspaceSpec {
    /// Its name in the Workspaces menu. Unique, and never one a user can save over.
    pub name: &'static str,
    pub about: &'static str,
    /// The dock the note sits in, at the head of its top stack.
    pub note: DockPlacement,
    /// Whether the left, right and bottom docks start open.
    pub open: [bool; 3],
    /// The left and right docks' width and the bottom one's height, in pixels.
    pub sizes: [f32; 3],
}

/// A plugin with views. Plugins without views only implement [`Plugin`].
pub trait UiPlugin: Plugin {
    fn views(&self) -> Vec<ViewSpec>;

    /// Workspaces the plugin brings, offered while one of its views is on.
    fn workspaces(&self) -> Vec<WorkspaceSpec> {
        Vec::new()
    }
}
