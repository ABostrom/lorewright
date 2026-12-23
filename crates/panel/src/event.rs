//! What happens to a panel ([`Event`]), and what it may ask for in answer ([`Request`]).

use lorewright_core::ops::Change;

use crate::canvas::Point;
use crate::value::{Props, Value};

/// The keys held down during a click or a drag.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    pub shift: bool,
    /// Ctrl, or Cmd on a Mac.
    pub ctrl: bool,
    pub alt: bool,
}

/// A click on a widget, a shape, or bare canvas (then `key` is the canvas's and `shape` empty). Sent as
/// the button is let go, or for the right one as it is pressed.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Click {
    pub key: String,
    /// The shape clicked, on a canvas.
    pub shape: String,
    /// Where, in the canvas's units.
    pub at: Point,
    /// 1, or 2 for a double click (its first click is sent too).
    pub count: u8,
    pub right: bool,
    /// The middle button: by custom, open it in a new tab.
    pub middle: bool,
    pub mods: Mods,
}

impl Click {
    /// One click of the left button on a widget.
    pub fn on(key: impl Into<String>) -> Click {
        Click {
            key: key.into(),
            count: 1,
            ..Default::default()
        }
    }

    /// The shape clicked, on a canvas.
    pub fn shape(mut self, key: impl Into<String>) -> Self {
        self.shape = key.into();
        self
    }

    pub fn at(mut self, at: Point) -> Self {
        self.at = at;
        self
    }

    pub fn count(mut self, times: u8) -> Self {
        self.count = times;
        self
    }

    /// With the right button.
    pub fn right(mut self) -> Self {
        self.right = true;
        self
    }

    /// With the middle button.
    pub fn middle(mut self) -> Self {
        self.middle = true;
        self
    }

    pub fn mods(mut self, keys: Mods) -> Self {
        self.mods = keys;
        self
    }
}

/// A shape, or bare canvas with `pick` set to `draw`, being dragged. Lorewright moves the shape on
/// screen by itself; `ended` is the drop. `from` is where the shape's first point was and `to` where it
/// is now, so `to` can be kept as it stands.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Drag {
    pub canvas: String,
    pub shape: String,
    pub from: Point,
    pub to: Point,
    pub ended: bool,
    pub mods: Mods,
}

impl Drag {
    pub fn new(canvas: impl Into<String>, shape: impl Into<String>, from: Point, to: Point) -> Drag {
        Drag {
            canvas: canvas.into(),
            shape: shape.into(),
            from,
            to,
            ..Default::default()
        }
    }

    /// It was let go here.
    pub fn ended(mut self, ended: bool) -> Self {
        self.ended = ended;
        self
    }

    pub fn mods(mut self, keys: Mods) -> Self {
        self.mods = keys;
        self
    }
}

/// Something dropped on a widget or shape that accepts its kind.
///
/// What is carried is `<kind>:<what>`: `note:People/Edda Vey.md`, `folder:People/Dwarves`, or a kind of the
/// panel's own. `accept` lists kinds (`["note", "folder"]`). Notes dragged from other panels, and
/// files from the desktop, come the same way; several come as several items. A file is `file:<name>`,
/// a name Lorewright gives it for a job to use it by, as with [`Request::Pick`].
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Drop {
    pub items: Vec<String>,
    /// The widget, or the canvas, dropped on.
    pub key: String,
    pub shape: String,
    pub at: Point,
}

impl Drop {
    /// Dropped on the widget or canvas `key`.
    pub fn on(key: impl Into<String>, items: Vec<String>) -> Drop {
        Drop {
            key: key.into(),
            items,
            ..Default::default()
        }
    }

    /// The shape dropped on, on a canvas.
    pub fn shape(mut self, key: impl Into<String>) -> Self {
        self.shape = key.into();
        self
    }

    pub fn at(mut self, at: Point) -> Self {
        self.at = at;
        self
    }
}

/// Which part of a canvas is on screen: its middle, in the canvas's units, and how many pixels one
/// unit takes along each axis. With `inset-left` and the like, it is the middle of the part that no
/// ruler covers.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Camera {
    pub x: f64,
    pub y: f64,
    pub zoom_x: f64,
    pub zoom_y: f64,
}

/// More kinds may come, so a `match` needs a last arm that ignores the rest, and a kind may come to
/// say more, so a pattern ends with `..`.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Event {
    /// The panel has just been made: once, before its first `view` and any other event. The place to
    /// start a job that reads what it shows.
    Started,
    /// Buttons, menu options, `clicks` widgets, shapes, table headings.
    /// A menu option comes as `Changed` on the menu, with the option's value.
    Clicked(Click),
    /// A control has a new value: an input, a switch, a choice, tabs, a chosen menu option.
    /// `done` is false for typing still going on in a `live` input.
    #[non_exhaustive]
    Changed {
        key: String,
        value: Value,
        done: bool,
    },
    /// The rows now chosen in a list, or the shapes in a box drawn on a canvas. The row clicked or
    /// moved to last comes last, where it is still chosen. A right click on a row that isn't chosen
    /// chooses it alone first.
    #[non_exhaustive]
    Selected {
        key: String,
        keys: Vec<String>,
    },
    /// A row was opened: double click, Enter or Space. A row with `clicks` gets its double click as
    /// `Clicked`, with a count of 2, and only the keys as this.
    #[non_exhaustive]
    Opened {
        key: String,
        row: String,
    },
    /// A tree's row was folded (`open` false) or unfolded, by its arrow or the arrow keys. It is
    /// the panel that folds it, in its next rows.
    #[non_exhaustive]
    Folded {
        key: String,
        row: String,
        open: bool,
    },
    Dragged(Drag),
    Dropped(Drop),
    /// The pointer came to a shape, left it (`shape` empty) or moved, on a canvas with `hover`.
    #[non_exhaustive]
    Hovered {
        canvas: String,
        shape: String,
        at: Point,
    },
    /// A canvas with `watch-camera` came to rest somewhere else, or has another size: `width` and
    /// `height` are the pixels of all of it, rulers included. Comes once when it is first drawn, too.
    #[non_exhaustive]
    Camera {
        canvas: String,
        camera: Camera,
        width: f32,
        height: f32,
    },
    /// A dialog or popover was closed without a button.
    #[non_exhaustive]
    Dismissed {
        key: String,
    },
    /// One of the panel's own keyboard commands ([`crate::PanelSpec::keys`]), and what had the
    /// keyboard: the widget's key, and on a canvas the shape's.
    #[non_exhaustive]
    Command {
        name: String,
        key: String,
        shape: String,
    },
    /// The wait asked for with [`crate::Cx::after`] is over.
    #[non_exhaustive]
    Tick {
        key: String,
    },
    /// Another note became the open one ([`crate::Cx::note`] already says which).
    NoteOpened,
    /// Notes changed: `cx.vault` is the new vault. Keep notes by path; an index into the vault is
    /// only good for the call it was found in.
    VaultChanged,
    /// The checker finished: [`crate::Cx::findings`] may be different.
    Checked,
    /// Another panel handed over a query to show ([`crate::PanelSpec::takes`]).
    Query(String),
    /// A saved view was chosen for this panel to show. `name` finds it, with its order and layout, in
    /// [`crate::Cx::saved_views`]; a panel that only takes queries can go by `query`.
    #[non_exhaustive]
    View {
        name: String,
        query: String,
    },
    /// The vault's saved views changed ([`crate::Cx::saved_views`]).
    ViewsChanged,
    /// The user changed a plugin's settings, this one's or another's: read them again.
    SettingsChanged,
    /// A shared value ([`crate::Cx::shared`]) changed, whoever changed it, this panel included: its
    /// topic (`<plugin>/<topic>`), and it as JSON (None: cleared).
    #[non_exhaustive]
    Shared {
        topic: String,
        json: Option<String>,
    },
    /// A [`Request`] with a key is done: a line to show, or why not.
    #[non_exhaustive]
    Done {
        key: String,
        result: Result<Answer, String>,
    },
    /// How far a job has got: a line, and 0 to 1 when it knows.
    #[non_exhaustive]
    Progress {
        key: String,
        line: String,
        part: Option<f32>,
    },
    /// Something this version of the kit doesn't know. Ignore it.
    #[non_exhaustive]
    Other {
        name: String,
        props: Props,
    },
}

/// What happened, for a test to tell a panel ([`crate::Driver::send`]).
impl Event {
    pub fn changed(key: impl Into<String>, value: Value, done: bool) -> Event {
        let key = key.into();
        Event::Changed { key, value, done }
    }

    pub fn selected(key: impl Into<String>, keys: Vec<String>) -> Event {
        let key = key.into();
        Event::Selected { key, keys }
    }

    pub fn opened(key: impl Into<String>, row: impl Into<String>) -> Event {
        let (key, row) = (key.into(), row.into());
        Event::Opened { key, row }
    }

    pub fn folded(key: impl Into<String>, row: impl Into<String>, open: bool) -> Event {
        let (key, row) = (key.into(), row.into());
        Event::Folded { key, row, open }
    }

    pub fn hovered(canvas: impl Into<String>, shape: impl Into<String>, at: Point) -> Event {
        let (canvas, shape) = (canvas.into(), shape.into());
        Event::Hovered { canvas, shape, at }
    }

    pub fn camera(canvas: impl Into<String>, camera: Camera, width: f32, height: f32) -> Event {
        Event::Camera {
            canvas: canvas.into(),
            camera,
            width,
            height,
        }
    }

    pub fn dismissed(key: impl Into<String>) -> Event {
        Event::Dismissed { key: key.into() }
    }

    pub fn command(name: impl Into<String>, key: impl Into<String>, shape: impl Into<String>) -> Event {
        let (name, key, shape) = (name.into(), key.into(), shape.into());
        Event::Command { name, key, shape }
    }

    pub fn tick(key: impl Into<String>) -> Event {
        Event::Tick { key: key.into() }
    }

    pub fn view(name: impl Into<String>, query: impl Into<String>) -> Event {
        let (name, query) = (name.into(), query.into());
        Event::View { name, query }
    }

    pub fn shared(topic: impl Into<String>, json: Option<String>) -> Event {
        let topic = topic.into();
        Event::Shared { topic, json }
    }

    pub fn done(key: impl Into<String>, result: Result<Answer, String>) -> Event {
        let key = key.into();
        Event::Done { key, result }
    }

    pub fn progress(key: impl Into<String>, line: impl Into<String>, part: Option<f32>) -> Event {
        let (key, line) = (key.into(), line.into());
        Event::Progress { key, line, part }
    }

    pub fn other(name: impl Into<String>, props: Props) -> Event {
        let name = name.into();
        Event::Other { name, props }
    }
}

/// What a finished request gives back.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Answer {
    /// The change's summary, the job's message, the path picked.
    pub line: String,
    /// A job's result.
    pub json: Option<String>,
}

impl Answer {
    pub fn new(line: impl Into<String>) -> Answer {
        Answer {
            line: line.into(),
            json: None,
        }
    }

    /// A job's result.
    pub fn json(mut self, json: impl Into<String>) -> Self {
        self.json = Some(json.into());
        self
    }
}

/// Something a panel asks of Lorewright, done after the event is answered. The [`crate::Cx`]
/// methods make them. End a pattern with `..`: a kind may come to say more.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Request {
    /// Check a change and write it, as one step the user can undo. `Done` with `key` says how it
    /// went. If the checker would find new errors, Lorewright asks the user first, unless the panel has
    /// `warned` them in a dialog of its own ("Delete Edda? 2 notes link to it").
    Change {
        key: String,
        change: Change,
        warned: bool,
    },
    /// Take back the last change.
    Undo { key: String },
    /// Make a note the open one. `tab`: in a new tab; `front`: bring the note panel forward.
    OpenNote { note: String, tab: bool, front: bool },
    /// Open one of Lorewright's own dialogs, with these props:
    ///
    /// - `new-note`: `like` (the path of a note to start like), or `name` (typed in already), with
    ///   `trait` and `folder` if they are known;
    /// - `rename`, `move`, `delete`: `note`, by path;
    /// - `move-folder`: `folder`;
    /// - `fix`: `finding`, the id of something the checker found ([`crate::Cx::mend`]).
    Ask { what: String, props: Props },
    /// Give a query to another panel that takes them, and bring it forward.
    Hand { to: String, query: String },
    /// Have another panel show a saved view, and bring it forward.
    HandView { to: String, name: String, query: String },
    /// Change the vault's saved views.
    EditViews(lorewright_core::views::Edit),
    /// Share a value with the other panels, or clear it. The topic is the plugin's own name for it.
    Share { topic: String, json: Option<String> },
    /// Start one of the plugin's jobs in the background; `Progress` and `Done` come with `key`.
    /// `picked`: files from [`Request::Pick`] or a drop that it may use. `quiet`: not shown among the
    /// window's background tasks.
    Start {
        key: String,
        job: String,
        json: String,
        picked: Vec<String>,
        quiet: bool,
    },
    /// Send [`Event::Tick`] once, after this many milliseconds.
    After { key: String, ms: u64 },
    /// Stop the job started with `key`.
    Stop { key: String },
    /// Move a canvas: show the points given, or go to `camera`.
    Show {
        canvas: String,
        points: Vec<Point>,
        camera: Option<Camera>,
    },
    /// Put the keyboard in a widget.
    Focus { key: String },
    /// Scroll a list just far enough to show a row, once the tree that follows this event is up.
    Reveal { key: String, row: usize },
    /// Put text on the clipboard.
    Copy(String),
    /// Open a web page in the browser: `https:`, `http:` and `mailto:` only.
    OpenUrl(String),
    /// Open a file of the vault in its own program, by its path from the vault's folder. Documents
    /// and pictures only ([`crate::may_open`]); anything else is shown in its folder.
    OpenFile(String),
    /// Let the user pick a file or folder outside the vault. `Done` gives a name for it that a job
    /// may read or write through, and nothing else about their disk.
    Pick {
        key: String,
        save: bool,
        folder: bool,
        name: String,
    },
    /// Say something for a moment. `error` shows it as one.
    Say { line: String, error: bool },
    /// Something a later version adds.
    Other { name: String, props: Props },
}

/// Whether a panel may have a web address opened.
pub fn may_visit(url: &str) -> bool {
    ["https://", "http://", "mailto:"]
        .iter()
        .any(|p| url.get(..p.len()).is_some_and(|s| s.eq_ignore_ascii_case(p)))
}

/// Whether a panel may have a file of the vault opened in its own program: a plain path inside it,
/// to a kind of file that is only read. A page of HTML is one: it opens in the browser.
pub fn may_open(path: &str) -> bool {
    const KINDS: &[&str] = &[
        "md", "txt", "csv", "json", "toml", "yaml", "yml", "pdf", "png", "jpg", "jpeg", "gif", "webp", "bmp",
        "html", "htm", "mp3", "ogg", "wav", "mp4", "webm",
    ];
    let inside = !path.contains(['\\', ':'])
        && path
            .split('/')
            .all(|p| !p.is_empty() && !p.starts_with('.') && !p.ends_with(['.', ' ']));
    inside
        && path
            .rsplit_once('.')
            .is_some_and(|(_, k)| KINDS.contains(&k.to_ascii_lowercase().as_str()))
}
