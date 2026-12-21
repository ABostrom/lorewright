//! A panel: the trait a plugin's view implements, and what it is given.

use std::ops::Range;

use lorewright_core::ops::{Change, Ops};
use lorewright_core::{Schema, Vault};

use crate::canvas::{Point, Shape};
use crate::event::{Camera, Event, Request};
use crate::node::Node;
use crate::value::Props;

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
    /// `Event::Command("undo")`. The user can change them.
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

/// Something the checker found in the open note.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Problem {
    /// The rule's name: `unknown-link`.
    pub kind: String,
    pub message: String,
    /// Only a warning.
    pub warning: bool,
}

/// What a panel sees and asks through, for the length of one call.
pub struct Cx<'a> {
    /// The open vault. With no vault open there are no panels.
    pub vault: &'a Vault,
    pub schema: Option<&'a Schema>,
    /// The open note, as an index into `vault.notes`.
    pub note: Option<usize>,
    /// What the checker last found in the open note, by every rule that is on.
    pub problems: &'a [Problem],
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
            problems: &[],
            requests: Vec::new(),
            same: false,
        }
    }

    pub fn with_problems(mut self, problems: &'a [Problem]) -> Self {
        self.problems = problems;
        self
    }

    /// A link to a note by its index. It goes by path, so it is the right one of two with the same name.
    pub fn link(&self, note: usize) -> Node {
        let n = &self.vault.notes[note];
        crate::node::note(n.rel.trim_end_matches(".md")).prop("text", n.stem.clone())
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

    /// Open one of Lorewright's own dialogs: see [`Request::Ask`].
    pub fn ask(&mut self, what: &str, props: Props) {
        self.request(Request::Ask {
            what: what.into(),
            props,
        });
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
