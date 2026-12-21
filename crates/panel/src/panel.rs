//! A panel: the trait a plugin's view implements, and what it is given.

use std::collections::BTreeMap;
use std::ops::Range;

use lorewright_core::ops::{Change, Ops};
use lorewright_core::{Schema, Vault, views};

use crate::canvas::{Point, Shape};
use crate::event::{Camera, Event, Request};
use crate::node::Node;
use crate::value::{Props, Value};

/// Where a panel goes while the user hasn't put it anywhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dock {
    Left,
    Right,
    Bottom,
    Centre,
}

/// A panel's place in a built-in workspace.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Slot {
    /// The workspace's name, or `*` for every one the panel has no slot of its own in.
    pub workspace: String,
    pub dock: Dock,
    /// Which stack of tabs in the dock, from the top.
    #[serde(default)]
    pub stack: usize,
    /// Its place among the stack's tabs, lowest first.
    #[serde(default)]
    pub order: i32,
    /// The stack's height in pixels, for one below another.
    #[serde(default)]
    pub height: Option<f32>,
}

/// How a panel that can show a query's notes is offered: "Show" and then `place`.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Takes {
    pub place: String,
    pub about: String,
    /// Offer it for a few picked notes too, not only a whole query.
    #[serde(default)]
    pub picked: bool,
}

/// A panel that can be handed a query now ([`PanelSpec::takes`]).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Taker {
    pub role: String,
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

/// What a panel can know of the others, which the app keeps.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Around {
    /// The panels that take queries, in button order, without the one that asks.
    pub takers: Vec<Taker>,
    /// Shared values as JSON, by topic.
    pub shared: BTreeMap<String, String>,
}

static ALONE: Around = Around {
    takers: Vec::new(),
    shared: BTreeMap::new(),
};

/// The shared value that holds the vault's saved views ([`Cx::saved_views`]). Lorewright writes the
/// list to the vault when it changes.
pub const SAVED_VIEWS: &str = "saved-views";

/// Makes a panel, as it was left.
pub type Make = &'static (dyn Fn(&Cx, Saved) -> Box<dyn Panel> + Sync);

/// One panel a plugin adds.
#[derive(Clone)]
pub struct PanelSpec {
    /// What it stands in for (`map`, `graph`). Layouts, hand-overs and shared state find a panel by
    /// this, so another plugin's panel with the same role takes its place. Never change it.
    pub role: &'static str,
    pub title: &'static str,
    pub tip: &'static str,
    pub icon: &'static str,
    pub home: Dock,
    pub slots: Vec<Slot>,
    pub takes: Option<Takes>,
    /// Keys the panel answers while it has the keyboard: (`ctrl-z`, `undo`) sends
    /// `Event::Command("undo")`. The user can change them. Keys typed in an input stay the input's.
    pub keys: &'static [(&'static str, &'static str)],
    /// The names panels had before roles, so saved layouts still find them.
    pub was: &'static [&'static str],
    pub make: Make,
}

/// What a panel keeps while it is shut.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saved {
    /// What any panel in this role understands (`query`, `mode`): a replacement starts from it.
    /// Cameras are kept by Lorewright and aren't the panel's concern.
    pub shared: Props,
    /// The rest, in the plugin's own form; empty when there is none, or another plugin wrote it.
    pub own: String,
}

/// A panel's button in the bottom bar.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Status {
    pub text: String,
    pub icon: String,
    pub tip: String,
    /// Draw it so that it asks for attention.
    pub loud: bool,
}

/// What a panel sees and asks through, for the length of one call.
pub struct Cx<'a> {
    /// The open vault. With no vault open there are no panels.
    pub vault: &'a Vault,
    pub schema: Option<&'a Schema>,
    /// The open note, as an index into `vault.notes`.
    pub note: Option<usize>,
    around: &'a Around,
    requests: Vec<Request>,
    same: bool,
}

/// What a panel shows and does. Every method may read the vault through `cx`; only [`Panel::event`]
/// may ask for things.
///
/// It runs away from the window, so it may take its time: until it answers, its last tree stands.
/// A call that takes too long is stopped, and the panel shown as failed with a Restart button, so
/// give long work to a job ([`Cx::start`]).
pub trait Panel {
    /// The whole tree, asked for after every event unless it said [`Cx::same`].
    fn view(&mut self, cx: &Cx) -> Node;

    /// The shapes of one layer of a canvas, asked for when its `rev` changes.
    fn layer(&mut self, _canvas: &str, _layer: &str, _cx: &Cx) -> Vec<Shape> {
        Vec::new()
    }

    /// Rows of a list or table, as `item` widgets: the ones about to be seen.
    fn rows(&mut self, _list: &str, _range: Range<usize>, _cx: &Cx) -> Vec<Node> {
        Vec::new()
    }

    /// The keys of rows, on screen or not: a Shift click and Ctrl A choose rows that were never
    /// drawn. Answer it without building the rows where a list can be long.
    fn keys(&mut self, list: &str, range: Range<usize>, cx: &Cx) -> Vec<String> {
        self.rows(list, range, cx).into_iter().map(|r| r.key).collect()
    }

    /// The bytes of a picture named by an `image`'s `blob`: PNG, JPEG or SVG. Asked for once per name,
    /// so give a changed picture a new one.
    fn blob(&mut self, _name: &str, _cx: &Cx) -> Vec<u8> {
        Vec::new()
    }

    fn event(&mut self, _event: Event, _cx: &mut Cx) {}

    /// What to keep for next time. Asked for when the panel shuts and now and then before.
    fn save(&self) -> Saved {
        Saved::default()
    }

    /// Its button in the bottom bar, for a panel that keeps one. None hides it.
    fn status(&self) -> Option<Status> {
        None
    }

    /// Whether it holds work that isn't in the vault yet, so closing it should wait or ask.
    fn unsaved(&self) -> bool {
        false
    }
}

impl<'a> Cx<'a> {
    pub fn new(vault: &'a Vault, schema: Option<&'a Schema>, note: Option<usize>) -> Self {
        Cx {
            vault,
            schema,
            note,
            around: &ALONE,
            requests: Vec::new(),
            same: false,
        }
    }

    /// Tell it about the other panels.
    pub fn with(mut self, around: &'a Around) -> Self {
        self.around = around;
        self
    }

    /// The panels a query can be handed to ([`Cx::hand`]), for "Show on timeline" buttons.
    pub fn takers(&self) -> &'a [Taker] {
        &self.around.takers
    }

    /// The value shared as `topic`; None when there is none, or it isn't a `T`.
    pub fn shared<T: serde::de::DeserializeOwned>(&self, topic: &str) -> Option<T> {
        serde_json::from_str(self.around.shared.get(topic)?).ok()
    }

    /// Share a value with every panel, or clear it. They hear [`Event::Shared`], and so does this
    /// one: until then [`Cx::shared`] still gives the old value.
    pub fn share(&mut self, topic: &str, value: Option<&impl serde::Serialize>) {
        match value.map(serde_json::to_string).transpose() {
            Ok(json) => self.request(Request::Share {
                topic: topic.into(),
                json,
            }),
            Err(e) => self.say_error(e.to_string()),
        }
    }

    /// The vault's saved views, which one is loaded, and the last one deleted.
    pub fn saved_views(&self) -> views::Saved {
        self.shared(SAVED_VIEWS).unwrap_or_default()
    }

    /// Change the saved views. As with [`Cx::share`], the change shows once it comes back as
    /// [`Event::Shared`].
    pub fn edit_views(&mut self, f: impl FnOnce(&mut views::Saved)) {
        let mut saved = self.saved_views();
        f(&mut saved);
        self.share(SAVED_VIEWS, Some(&saved));
    }

    /// Nothing on show changed, so don't ask for the tree again.
    pub fn same(&mut self) {
        self.same = true;
    }

    /// Ask for something the methods below don't cover.
    pub fn request(&mut self, r: Request) {
        self.requests.push(r);
    }

    /// Change notes, as one checked step the user can undo: `f` works it out on [`Ops`]. How it went
    /// comes as [`Event::Done`] with `key`; an error of `f`'s own comes straight back.
    pub fn change(
        &mut self,
        key: &str,
        label: &str,
        f: impl FnOnce(&mut Ops) -> Result<(), String>,
    ) -> Result<(), String> {
        let change = self.work_out(label, f)?;
        self.request(Request::Change {
            key: key.into(),
            change,
            warned: false,
        });
        Ok(())
    }

    /// [`Cx::change`] for one the user has already been warned about (deleting a note that others
    /// link to): it is made even if the checker finds new errors.
    pub fn change_warned(
        &mut self,
        key: &str,
        label: &str,
        f: impl FnOnce(&mut Ops) -> Result<(), String>,
    ) -> Result<(), String> {
        let change = self.work_out(label, f)?;
        self.request(Request::Change {
            key: key.into(),
            change,
            warned: true,
        });
        Ok(())
    }

    fn work_out(
        &self,
        label: &str,
        f: impl FnOnce(&mut Ops) -> Result<(), String>,
    ) -> Result<Change, String> {
        let mut ops = Ops::new(self.vault, self.schema, label);
        f(&mut ops)?;
        Ok(ops.into_change())
    }

    /// Make a note the open one.
    pub fn open(&mut self, note: usize) {
        self.open_as(note, false, false);
    }

    /// [`Cx::open`]: in a new tab, or bringing the note panel forward.
    pub fn open_as(&mut self, note: usize, tab: bool, front: bool) {
        if let Some(n) = self.vault.notes.get(note) {
            self.request(Request::OpenNote {
                note: n.rel.clone(),
                tab,
                front,
            });
        }
    }

    /// Start one of the plugin's jobs with `args`; it reports as `Progress` and `Done` with `key`.
    pub fn start(&mut self, key: &str, job: &str, args: &impl serde::Serialize) {
        match serde_json::to_string(args) {
            Ok(json) => self.request(Request::Start {
                key: key.into(),
                job: job.into(),
                json,
            }),
            Err(e) => self.say_error(e.to_string()),
        }
    }

    /// Give a query to the panel in `role`, and bring it forward.
    pub fn hand(&mut self, role: &str, query: impl Into<String>) {
        self.request(Request::Hand {
            to: role.into(),
            query: query.into(),
        });
    }

    /// Have the panel in `role` show a saved view, and bring it forward.
    pub fn hand_view(&mut self, role: &str, view: &views::View) {
        self.request(Request::HandView {
            to: role.into(),
            name: view.name.clone(),
            query: view.query.clone(),
        });
    }

    /// Open one of Lorewright's own dialogs ([`Request::Ask`]): `cx.ask("rename", "note", rel)`.
    pub fn ask(&mut self, what: &str, prop: &str, value: impl Into<Value>) {
        self.request(Request::Ask {
            what: what.into(),
            props: Props::new().with(prop, value),
        });
    }

    /// Scroll a list just far enough to show a row.
    pub fn reveal(&mut self, list: &str, row: usize) {
        self.request(Request::Reveal {
            key: list.into(),
            row,
        });
    }

    /// Bring these points of a canvas into view.
    pub fn show(&mut self, canvas: &str, points: Vec<Point>) {
        self.request(Request::Show {
            canvas: canvas.into(),
            points,
            camera: None,
        });
    }

    pub fn camera(&mut self, canvas: &str, camera: Camera) {
        self.request(Request::Show {
            canvas: canvas.into(),
            points: Vec::new(),
            camera: Some(camera),
        });
    }

    pub fn focus(&mut self, key: &str) {
        self.request(Request::Focus { key: key.into() });
    }

    pub fn copy(&mut self, text: impl Into<String>) {
        self.request(Request::Copy(text.into()));
    }

    /// Say something for a moment.
    pub fn say(&mut self, line: impl Into<String>) {
        self.request(Request::Say {
            line: line.into(),
            error: false,
        });
    }

    pub fn say_error(&mut self, line: impl Into<String>) {
        self.request(Request::Say {
            line: line.into(),
            error: true,
        });
    }

    /// What was asked for, and whether the tree should be drawn again.
    pub fn finish(self) -> (Vec<Request>, bool) {
        (self.requests, !self.same)
    }
}
