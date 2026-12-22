//! A stand-in for the app round one panel: a vault in memory, and what the panel asked for. Used by
//! the window tests and by the gallery example.
#![allow(dead_code)]

use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::{ActiveTheme as _, Theme, ThemeMode};
use gpui_kit::*;
use lorewright_core::views::Saved as Views;
use lorewright_core::{Note, Schema, Vault};
use lorewright_panel::PanelSpec;
use lorewright_panel_view::{Env, PanelView, Seats};
use lorewright_plugin::{Job, Plugin};
use lorewright_plugin_ui::{Change, Handoff, Host, HostEvent, OnEvent, Taker, ViewId};

pub struct Desk {
    vault: Arc<Vault>,
    current: Cell<Option<usize>>,
    listeners: Rc<RefCell<Vec<Rc<OnEvent>>>>,
    views: Views,
    pub schema: Option<Arc<Schema>>,
    /// The changes made after the user was asked, by label.
    pub made: RefCell<Vec<String>>,
    /// Notes it was asked to open, by path.
    pub opened: RefCell<Vec<String>>,
}

impl Desk {
    pub fn new() -> Rc<Desk> {
        let notes = [
            (
                "Edda Vey",
                "---\ncomponents: [character]\n---\nA smith in [[Port Ardere]].",
            ),
            (
                "Orm Stonehand",
                "---\ncomponents: [character]\n---\nOwes [[Edda Vey]] a hammer.",
            ),
            ("Port Ardere", "---\ncomponents: [settlement]\n---\nIt burns."),
        ];
        let notes = notes.map(|(name, text)| Note::parse(format!("{name}.md"), text));
        Rc::new(Desk {
            vault: Arc::new(Vault::assemble(
                PathBuf::new(),
                "docs".into(),
                notes.into(),
                Vec::new(),
            )),
            current: Cell::new(Some(0)),
            listeners: Rc::default(),
            views: Views::default(),
            opened: RefCell::default(),
            made: RefCell::default(),
            schema: Some(Arc::default()),
        })
    }

    /// Tell the panel that something happened in the app.
    pub fn tell(&self, event: HostEvent, cx: &mut App) {
        let all = self.listeners.borrow().clone();
        for f in all {
            f(event, cx);
        }
    }
}

impl Host for Desk {
    fn vault<'a>(&self, cx: &'a App) -> Option<&'a Vault> {
        Some(&cx.global::<Open>().0)
    }
    fn shared_vault(&self, _: &App) -> Option<(Arc<Vault>, Option<Arc<Schema>>)> {
        Some((self.vault.clone(), self.schema.clone()))
    }
    fn root(&self, _: &App) -> Option<PathBuf> {
        Some(self.vault.root.clone())
    }
    fn schema<'a>(&self, _: &'a App) -> Option<&'a Schema> {
        None
    }
    fn current(&self, _: &App) -> Option<usize> {
        self.current.get()
    }
    fn open_note(&self, i: usize, cx: &mut App) {
        self.current.set(Some(i));
        self.opened.borrow_mut().push(self.vault.notes[i].rel.clone());
        self.tell(HostEvent::NoteOpened, cx);
    }
    fn subscribe(&self, _: &mut App, f: OnEvent) -> Subscription {
        let (f, all) = (Rc::new(f), self.listeners.clone());
        all.borrow_mut().push(f.clone());
        Subscription::new(move || all.borrow_mut().retain(|g| !Rc::ptr_eq(&f, g)))
    }
    fn reload_from_disk(&self, _: &mut App) {}
    fn trait_colour(&self, _: &str) -> Hsla {
        rgb(0x4f9d8f).into()
    }
    fn heading_font(&self, _: &App) -> SharedString {
        "Cinzel".into()
    }
    fn run(&self, _: &str, _: Change<'_>, _: &mut App) -> Result<String, String> {
        Err("nothing is written here".into())
    }
    fn run_warned(&self, label: &str, _: Change<'_>, _: &mut App) -> Result<String, String> {
        self.made.borrow_mut().push(label.into());
        Ok(label.into())
    }
    fn undo(&self, _: &mut App) -> Result<String, String> {
        Err("nothing to undo".into())
    }
    fn hand(&self, _: ViewId, _: Handoff, _: &mut App) {}
    fn takers(&self, _: &App) -> Vec<Taker> {
        Vec::new()
    }
    fn take(&self, _: ViewId, _: &mut App) -> Option<Handoff> {
        None
    }
    fn shared_value(&self, _: TypeId, _: &App) -> Option<Rc<dyn Any>> {
        None
    }
    fn set_shared_value(&self, _: TypeId, _: Option<Rc<dyn Any>>, _: &mut App) {}
    fn saved_views<'a>(&self, _: &'a App) -> Option<&'a Views> {
        None
    }
    fn edit_views(&self, _: Box<dyn FnOnce(&mut Views) + '_>, _: &mut App) {}
    fn choose_view(&self, _: usize, _: &mut App) {}
}

/// The vault, where the app can lend it out.
struct Open(Arc<Vault>);
impl Global for Open {}

struct Alone;

impl Seats for Alone {
    fn seat(&self, _: &str) -> Option<ViewId> {
        None
    }
    fn role(&self, seat: ViewId) -> String {
        seat.0.into()
    }
    fn job(&self, _: &str, name: &str) -> Option<Job> {
        let jobs = lorewright_widget_gallery::WIDGET_GALLERY.jobs().into_iter();
        jobs.into_iter().find(|j| j.name == name)
    }
}

/// Fonts, colours and widgets, as the app starts them.
pub fn init(mode: ThemeMode, cx: &mut App) {
    gpui_kit::init(cx);
    let fonts = ["Inter", "Cinzel"].map(|f| {
        let path = format!("{}/../../assets/fonts/{f}.ttf", env!("CARGO_MANIFEST_DIR"));
        std::fs::read(path).unwrap().into()
    });
    cx.text_system().add_fonts(fonts.into()).unwrap();
    Theme::change(mode, None, cx);
    Theme::global_mut(cx).font_family = "Inter".into();
}

/// The whole window: only the panel.
pub struct Bare(Entity<PanelView>);

impl Render for Bare {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.0.clone())
    }
}

/// `spec` on its own, to put in a window's `Root`.
pub fn panel(
    spec: PanelSpec,
    desk: Rc<Desk>,
    keeps: Option<PathBuf>,
    window: &mut Window,
    cx: &mut App,
) -> (Entity<Bare>, Entity<PanelView>) {
    cx.set_global(Open(desk.vault.clone()));
    let env = Env {
        host: desk,
        seats: Rc::new(Alone),
        plugin: "widget-gallery",
        plugin_name: "Widget gallery",
        seat: "Gallery",
        shows_views: false,
        keeps,
    };
    let view = cx.new(|cx| PanelView::new(spec, env, window, cx));
    (cx.new(|_| Bare(view.clone())), view)
}
