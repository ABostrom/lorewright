//! A panel: the trait a plugin's view implements, and what it is given.

use std::collections::BTreeMap;
use std::ops::Range;

use lorewright_core::ops::Ops;
use lorewright_core::{Note, Schema, Vault, views};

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
#[non_exhaustive]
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

impl Slot {
    /// The first tab of the first stack in `dock`, in the workspace of that name (`*`: every other).
    pub fn new(workspace: impl Into<String>, dock: Dock) -> Slot {
        Slot {
            workspace: workspace.into(),
            dock,
            stack: 0,
            order: 0,
            height: None,
        }
    }

    /// Which stack of tabs, from the top.
    pub const fn stack(mut self, nth: usize) -> Self {
        self.stack = nth;
        self
    }

    /// Its place among the stack's tabs, lowest first.
    pub const fn order(mut self, place: i32) -> Self {
        self.order = place;
        self
    }

    /// The stack's height in pixels.
    pub const fn height(mut self, pixels: f32) -> Self {
        self.height = Some(pixels);
        self
    }
}

/// How a panel that can show a query's notes is offered: "Show" and then `place`.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[non_exhaustive]
pub struct Takes {
    pub place: String,
    pub about: String,
    /// Offer it for a few picked notes too, not only a whole query.
    #[serde(default)]
    pub picked: bool,
}

impl Takes {
    /// "Show" and then `place`.
    pub fn new(place: impl Into<String>, about: impl Into<String>) -> Takes {
        Takes {
            place: place.into(),
            about: about.into(),
            picked: false,
        }
    }

    /// Offer it for a few picked notes too.
    pub const fn picked(mut self) -> Self {
        self.picked = true;
        self
    }
}

/// A panel that can be handed a query now ([`PanelSpec::takes`]).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[non_exhaustive]
pub struct Taker {
    pub role: String,
    pub takes: Takes,
}

impl Taker {
    pub fn new(role: impl Into<String>, takes: Takes) -> Taker {
        Taker {
            role: role.into(),
            takes,
        }
    }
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
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Around {
    /// The panels that take queries, in button order, without the one that asks.
    pub takers: Vec<Taker>,
    /// Shared values as JSON, by the plugin that shares each and its own name for it:
    /// `browser/selection`.
    pub shared: BTreeMap<String, String>,
    /// What the checker finds in the open note.
    pub findings: Vec<Found>,
    pub views: views::Saved,
}

static ALONE: Around = Around {
    takers: Vec::new(),
    shared: BTreeMap::new(),
    findings: Vec::new(),
    views: views::Saved {
        list: Vec::new(),
        loaded: None,
        deleted: None,
    },
};

/// Makes a panel, as it was left.
pub type Make = &'static (dyn Fn(&Cx, Saved) -> Box<dyn Panel> + Sync);

/// One panel a plugin adds.
#[derive(Clone)]
#[non_exhaustive]
pub struct PanelSpec {
    /// What it stands in for (`map`, `graph`). Layouts, hand-overs and shared state find a panel by
    /// this, so another plugin's panel with the same role takes its place. Never change it. One of
    /// [`crate::roles::ROLES`], which say what each promises, or `<plugin id>.<name>` for a new kind.
    pub role: &'static str,
    pub title: &'static str,
    pub tip: &'static str,
    pub icon: &'static str,
    pub home: Dock,
    pub slots: Vec<Slot>,
    pub takes: Option<Takes>,
    /// Keys the panel answers while it has the keyboard: (`ctrl-z`, `undo`) sends
    /// [`Event::Command`] with `undo`. The user can change them. Keys typed in an input stay the input's.
    pub keys: &'static [(&'static str, &'static str)],
    /// The language of a code block this panel stands in for inside a note (`table`): the app shows
    /// the panel there, live, in place of the block. It is made with the block's text as `block` and
    /// the path of the note it is in as `note` in [`Saved::shared`], and is as tall as what it shows.
    /// Everywhere else that shows notes asks the plugin for Markdown (the contract
    /// `lorewright.note-view`). Empty for a panel that is only a panel.
    pub block: &'static str,
    /// The names panels had before roles, so saved layouts still find them.
    pub was: &'static [&'static str],
    pub make: Make,
}

impl PanelSpec {
    pub const fn new(role: &'static str, title: &'static str, home: Dock, make: Make) -> PanelSpec {
        PanelSpec {
            role,
            title,
            tip: "",
            icon: "",
            home,
            slots: Vec::new(),
            takes: None,
            keys: &[],
            block: "",
            was: &[],
            make,
        }
    }

    /// What its button says it is for.
    pub const fn tip(mut self, line: &'static str) -> Self {
        self.tip = line;
        self
    }

    /// A Lucide icon name.
    pub const fn icon(mut self, name: &'static str) -> Self {
        self.icon = name;
        self
    }

    /// Its places in the built-in workspaces.
    pub fn slots(mut self, slots: Vec<Slot>) -> Self {
        self.slots = slots;
        self
    }

    /// It can show the notes of a query.
    pub fn takes(mut self, takes: Takes) -> Self {
        self.takes = Some(takes);
        self
    }

    /// Its keyboard commands: the keys, and the name each is sent by.
    pub const fn keys(mut self, keys: &'static [(&'static str, &'static str)]) -> Self {
        self.keys = keys;
        self
    }

    /// It also stands in for code blocks of this language in notes ([`PanelSpec::block`]).
    pub const fn block(mut self, lang: &'static str) -> Self {
        self.block = lang;
        self
    }

    /// The names it had before roles.
    pub const fn was(mut self, names: &'static [&'static str]) -> Self {
        self.was = names;
        self
    }
}

/// What a panel keeps while it is shut.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Saved {
    /// What any panel in this role understands (`query`, `mode`): a replacement starts from it.
    /// Cameras are kept by Lorewright and aren't the panel's concern.
    pub shared: Props,
    /// The rest, in the plugin's own form; empty when there is none, or another plugin wrote it.
    pub own: String,
}

impl Saved {
    /// Keep `own`, in the plugin's own form.
    pub fn own(own: impl Into<String>) -> Saved {
        Saved {
            own: own.into(),
            ..Default::default()
        }
    }

    /// And this, which any panel in the role understands.
    pub fn with(mut self, shared: Props) -> Saved {
        self.shared = shared;
        self
    }
}

/// A panel's button in the bottom bar.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[non_exhaustive]
pub struct Status {
    pub text: String,
    pub icon: String,
    pub tip: String,
    /// Draw it so that it asks for attention.
    pub loud: bool,
}

impl Status {
    pub fn new(text: impl Into<String>) -> Status {
        Status {
            text: text.into(),
            ..Default::default()
        }
    }

    pub fn icon(mut self, name: impl Into<String>) -> Self {
        self.icon = name.into();
        self
    }

    pub fn tip(mut self, line: impl Into<String>) -> Self {
        self.tip = line.into();
        self
    }

    /// Draw it so that it asks for attention.
    pub fn loud(mut self, on: bool) -> Self {
        self.loud = on;
        self
    }
}

/// Something the checker found in the open note.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[non_exhaustive]
pub struct Found {
    /// The rule's name: `unknown-link`.
    pub kind: String,
    pub message: String,
    /// Only a warning.
    pub warning: bool,
    /// What its button to mend it says; empty when nothing Lorewright knows can. [`Cx::mend`] shows what
    /// there is to pick from.
    pub fix: String,
    /// Its id, which stays the same for as long as the problem does.
    pub id: String,
}

impl Found {
    pub fn new(kind: impl Into<String>, message: impl Into<String>, warning: bool) -> Found {
        Found {
            kind: kind.into(),
            message: message.into(),
            warning,
            ..Default::default()
        }
    }

    /// The same, with a way to mend it: the finding's id, and what the button says.
    pub fn fix(mut self, id: impl Into<String>, label: impl Into<String>) -> Found {
        self.id = id.into();
        self.fix = label.into();
        self
    }
}

/// What a panel sees and asks through, for the length of one call.
pub struct Cx<'a> {
    /// The open vault. With no vault open there are no panels.
    pub vault: &'a Vault,
    pub schema: Option<&'a Schema>,
    /// The open note. Everywhere else a note is named by its path under the notes folder
    /// (`People/Edda Vey.md`), which is unique; a name is only for people to read.
    pub note: Option<&'a Note>,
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
    /// The whole tree, asked for after every event unless it said [`Cx::same`], with
    /// [`Panel::status`] and [`Panel::unsaved`]. Don't read files here: what is slow or on disk is for
    /// `event`, or a job.
    fn view(&mut self, cx: &Cx) -> Node;

    /// The shapes of one layer of a canvas, asked for when its `rev` changes.
    fn layer(&mut self, _canvas: &str, _layer: &str, _cx: &Cx) -> Vec<Shape> {
        Vec::new()
    }

    /// Rows of a list or table, as `item` widgets: the ones about to be seen. Fewer than asked for
    /// means the rest aren't ready: Lorewright shows empty rows, and asks again when `rev` changes.
    fn rows(&mut self, _list: &str, _range: Range<usize>, _cx: &Cx) -> Vec<Node> {
        Vec::new()
    }

    /// The keys of rows, on screen or not: a Shift click and Ctrl A choose rows that were never
    /// drawn. Answer it without building the rows where a list can be long.
    fn keys(&mut self, list: &str, range: Range<usize>, cx: &Cx) -> Vec<String> {
        self.rows(list, range, cx).into_iter().map(|r| r.key).collect()
    }

    /// The bytes of a picture named by an `image`'s `blob`: PNG, JPEG or SVG. Asked for once per name,
    /// so give a changed picture a new one. At most [`crate::MOST_BYTES`].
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
    pub fn new(vault: &'a Vault, schema: Option<&'a Schema>, note: Option<&'a Note>) -> Self {
        Cx {
            vault,
            schema,
            note,
            around: &ALONE,
            requests: Vec::new(),
            same: false,
        }
    }

    /// What it knows of the rest of the window, for a host passing it on.
    pub fn around(&self) -> &'a Around {
        self.around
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

    /// The value a plugin shares, as `<plugin>/<topic>`; None when there is none, or it isn't a `T`.
    pub fn shared<T: serde::de::DeserializeOwned>(&self, topic: &str) -> Option<T> {
        serde_json::from_str(self.around.shared.get(topic)?).ok()
    }

    /// Share a value with every panel, or clear it. Topics are the plugin's own: `selection` shared by
    /// `browser` is `browser/selection` to everyone. A plugin that provides a contract can share one
    /// under that instead (`lorewright.places/point`), so that another provider can take its place.
    /// They hear [`Event::Shared`], and so does this
    /// panel: until then [`Cx::shared`] still gives the old value.
    pub fn share(&mut self, topic: &str, value: Option<&impl serde::Serialize>) {
        match value.map(serde_json::to_string).transpose() {
            Ok(json) => self.request(Request::Share {
                topic: topic.into(),
                json,
            }),
            Err(e) => self.say_error(e.to_string()),
        }
    }

    /// What the checker last found in the open note, by every rule that is on.
    pub fn findings(&self) -> &'a [Found] {
        &self.around.findings
    }

    /// Show the ways to mend something the checker found, for the user to see and pick from.
    pub fn mend(&mut self, found: &Found) {
        self.ask("fix", Props::new().with("finding", found.id.clone()));
    }

    /// The vault's saved views, which one is loaded, and the last one removed.
    pub fn saved_views(&self) -> &'a views::Saved {
        &self.around.views
    }

    /// Change the saved views. It is made to the list as it is by then, and shows once
    /// [`Event::ViewsChanged`] comes.
    pub fn edit_views(&mut self, edit: views::Edit) {
        self.request(Request::EditViews(edit));
    }

    /// A link to a note, by its path, so it is the right one of two with the same name.
    pub fn link(&self, note: &Note) -> Node {
        crate::node::note(note.rel.clone()).prop("text", note.stem.clone())
    }

    /// Nothing on show changed, so don't ask for the tree again. A control the user has just changed
    /// goes back to what the last tree said, so never call it for a value you took.
    pub fn same(&mut self) {
        self.same = true;
    }

    /// Ask for something the methods below don't cover.
    pub fn request(&mut self, r: Request) {
        self.requests.push(r);
    }

    /// Change notes, as one checked step the user can undo: `f` works it out on [`Ops`]. How it went
    /// comes as [`Event::Done`] with `key`; an error of `f`'s own comes straight back. When the
    /// checker would find new errors, Lorewright shows them and asks the user first.
    pub fn change(
        &mut self,
        key: &str,
        label: &str,
        f: impl FnOnce(&mut Ops) -> Result<(), String>,
    ) -> Result<(), String> {
        self.change_as(key, label, false, f)
    }

    /// [`Cx::change`], staying on the note that is open: one the change makes isn't opened.
    pub fn change_here(
        &mut self,
        key: &str,
        label: &str,
        f: impl FnOnce(&mut Ops) -> Result<(), String>,
    ) -> Result<(), String> {
        self.change_as(key, label, false, f)?;
        if let Some(Request::Change { change, .. }) = self.requests.last_mut() {
            // The app goes to the first note a change says it made.
            change.created.clear();
        }
        Ok(())
    }

    /// [`Cx::change`] when a dialog of the panel's own has said what it breaks and the user agreed:
    /// they aren't asked again.
    pub fn change_warned(
        &mut self,
        key: &str,
        label: &str,
        f: impl FnOnce(&mut Ops) -> Result<(), String>,
    ) -> Result<(), String> {
        self.change_as(key, label, true, f)
    }

    fn change_as(
        &mut self,
        key: &str,
        label: &str,
        warned: bool,
        f: impl FnOnce(&mut Ops) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut ops = Ops::new(self.vault, self.schema, label);
        f(&mut ops)?;
        self.request(Request::Change {
            key: key.into(),
            change: ops.into_change(),
            warned,
        });
        Ok(())
    }

    /// Make a note the open one, by its path.
    pub fn open(&mut self, note: &str) {
        self.open_as(note, false, false);
    }

    /// [`Cx::open`]: in a new tab, or bringing the note panel forward.
    pub fn open_as(&mut self, note: &str, tab: bool, front: bool) {
        self.request(Request::OpenNote {
            note: note.into(),
            tab,
            front,
        });
    }

    /// Start one of the plugin's jobs with `args`; it reports as `Progress` and `Done` with `key`.
    pub fn start(&mut self, key: &str, job: &str, args: &impl serde::Serialize) {
        self.start_as(key, job, args, Vec::new(), false);
    }

    /// [`Cx::start`] for a job that only reads something the panel shows, with no line among the
    /// window's background tasks.
    pub fn start_quietly(&mut self, key: &str, job: &str, args: &impl serde::Serialize) {
        self.start_as(key, job, args, Vec::new(), true);
    }

    /// [`Cx::start`] with files the user picked or dropped, by the names the panel was given for
    /// them. The job finds them in `JobCx::picked`.
    pub fn start_with(&mut self, key: &str, job: &str, args: &impl serde::Serialize, picked: Vec<String>) {
        self.start_as(key, job, args, picked, false);
    }

    fn start_as(
        &mut self,
        key: &str,
        job: &str,
        args: &impl serde::Serialize,
        picked: Vec<String>,
        quiet: bool,
    ) {
        match serde_json::to_string(args) {
            Ok(json) => self.request(Request::Start {
                key: key.into(),
                job: job.into(),
                json,
                picked,
                quiet,
            }),
            Err(e) => self.say_error(e.to_string()),
        }
    }

    /// Hear [`Event::Tick`] with `key` once, after this long. Asking again with the same key starts
    /// the wait over.
    pub fn after(&mut self, key: &str, wait: std::time::Duration) {
        self.request(Request::After {
            key: key.into(),
            ms: wait.as_millis() as u64,
        });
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

    /// Open one of Lorewright's own dialogs: see [`Request::Ask`].
    pub fn ask(&mut self, what: &str, props: Props) {
        self.request(Request::Ask {
            what: what.into(),
            props,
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
