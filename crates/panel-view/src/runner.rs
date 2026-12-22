//! Runs a panel on a thread of its own, so nothing it does can hold up the window.
//!
//! The panel is made there and never leaves, so it needn't be `Send`. What it is asked goes in one
//! channel ([`Ask`]) and what it answers comes back on another ([`Said`]), both in order. After the
//! events that are waiting it is asked for its tree once, however many there were.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use lorewright_core::{Schema, Vault};
use lorewright_panel::{
    Around, Camera, Cx, Event, MOST_NESTED, MOST_WIDGETS, Make, Node, Panel, Request, Saved, Shape, Status,
};

/// What a panel sees of the app for one call.
#[derive(Clone)]
pub struct World {
    pub vault: Arc<Vault>,
    pub schema: Option<Arc<Schema>>,
    pub note: Option<usize>,
    pub around: Around,
}

impl World {
    fn cx(&self) -> Cx<'_> {
        let note = self.note.and_then(|i| self.vault.notes.get(i));
        Cx::new(&self.vault, self.schema.as_deref(), note).with(&self.around)
    }
}

/// How a panel was left: its own part, and the cameras Lorewright keeps for it.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Left {
    #[serde(default)]
    pub shared: lorewright_panel::Props,
    #[serde(default)]
    pub own: String,
    #[serde(default)]
    pub cameras: BTreeMap<String, Camera>,
}

/// Keeps how a panel was left. Called on the panel's thread.
pub type Keep = Arc<dyn Fn(&Left) + Send + Sync>;

pub enum Ask {
    /// Something happened; the world as it is by then, when that changed.
    Event(Event, Option<Arc<World>>),
    /// The world changed in a way no event tells of: draw again.
    Look(Arc<World>),
    /// Rows about to be seen. Asked again by itself whenever the list's rows change.
    Rows {
        list: String,
        range: Range<usize>,
    },
    /// The keys of rows that may never have been drawn; `ticket` says what they are for.
    Keys {
        list: String,
        range: Range<usize>,
        ticket: u64,
    },
    Layer {
        canvas: String,
        layer: String,
        rev: Option<String>,
    },
    Blob(String),
    /// Keep how it is, if that changed.
    Save(BTreeMap<String, Camera>),
}

/// Some rows of a list, starting at `start`. `fresh`: rows had before are no longer right.
#[derive(Debug)]
pub struct Rows {
    pub list: String,
    pub start: usize,
    pub rows: Vec<Node>,
    pub fresh: bool,
}

#[derive(Debug)]
pub struct Tree {
    /// The last event it answers.
    pub seq: u64,
    pub node: Arc<Node>,
    /// The rows on screen of the lists whose rows changed, and the first ones of new lists.
    pub rows: Vec<Rows>,
    pub status: Option<Status>,
    pub unsaved: bool,
}

#[derive(Debug)]
pub enum Said {
    Tree(Tree),
    /// The events up to this one changed nothing on show.
    Same(u64),
    Asked(Vec<Request>),
    Rows(Rows),
    Keys {
        list: String,
        ticket: u64,
        start: usize,
        keys: Vec<String>,
    },
    Layer {
        canvas: String,
        layer: String,
        rev: Option<String>,
        shapes: Vec<Shape>,
    },
    Blob {
        name: String,
        bytes: Vec<u8>,
    },
    /// It crashed, and its thread is over.
    Crashed(String),
}

/// How long one call may take before the panel is given up on.
pub const LIMIT: Duration = Duration::from_secs(15);

/// How many rows of a list that is new come with its tree, unasked, so that it isn't first drawn empty.
/// More than fit on most screens.
const FIRST: usize = 60;

/// A running panel. Dropping it lets the panel finish what it was asked, keep how it is, and go.
pub struct Runner {
    ask: mpsc::Sender<(u64, Ask)>,
    seq: u64,
    /// When the call now running began.
    busy: Arc<Mutex<Option<Instant>>>,
    /// How many of its asks it hasn't answered yet.
    waiting: Arc<AtomicUsize>,
    /// Set when it is given up on: a call that comes back after all must not save over its successor.
    given_up: Arc<AtomicBool>,
}

impl Runner {
    /// Make the panel on a new thread and ask for its first tree.
    pub fn start(
        name: &str,
        make: Make,
        left: Left,
        world: Arc<World>,
        keep: Keep,
    ) -> (Self, async_channel::Receiver<Said>) {
        let (ask, asked) = mpsc::channel();
        let (say, said) = async_channel::unbounded();
        let busy = Arc::new(Mutex::new(Some(Instant::now())));
        // Its first tree.
        let waiting = Arc::new(AtomicUsize::new(1));
        let given_up = Arc::new(AtomicBool::new(false));
        let work = Work {
            world,
            tree: Arc::default(),
            lists: BTreeMap::new(),
            say: say.clone(),
            busy: busy.clone(),
            waiting: waiting.clone(),
            given_up: given_up.clone(),
            keep,
            left: left.clone(),
        };
        let started = std::thread::Builder::new()
            .name(format!("panel {name}"))
            // Panels ported from the window's thread may recurse as deep as they did there.
            .stack_size(8 << 20)
            .spawn(move || {
                let say = work.say.clone();
                if let Err(why) = lorewright_core::crash::catch(|| work.run(make, asked)) {
                    let _ = say.try_send(Said::Crashed(why));
                }
            });
        if let Err(e) = started {
            let _ = say.try_send(Said::Crashed(format!("no thread for it: {e}")));
        }
        let runner = Runner {
            ask,
            seq: 0,
            busy,
            waiting,
            given_up,
        };
        (runner, said)
    }

    /// Ask it something. The number is the one [`Tree::seq`] and [`Said::Same`] answer with.
    pub fn ask(&mut self, ask: Ask) -> u64 {
        self.seq += 1;
        self.waiting.fetch_add(1, Ordering::Relaxed);
        // A panel that is gone has said why.
        let _ = self.ask.send((self.seq, ask));
        self.seq
    }

    /// Whether it has answered everything.
    pub fn idle(&self) -> bool {
        self.waiting.load(Ordering::Relaxed) == 0
    }

    /// [`Runner::idle`] for one who can't hold on to the runner.
    pub fn when_idle(&self) -> impl Fn() -> bool + use<> {
        let waiting = self.waiting.clone();
        move || waiting.load(Ordering::Relaxed) == 0
    }

    /// How long the call now running has taken; None while it waits to be asked something.
    pub fn busy_for(&self) -> Option<Duration> {
        self.busy.lock().ok()?.map(|t| t.elapsed())
    }

    /// Stop listening to it, for good. Its thread ends when the call it is in does.
    pub fn give_up(self) {
        self.given_up.store(true, Ordering::Relaxed);
    }
}

/// Why a tree is refused: drawing it would hold up the window.
fn too_large(tree: &Node) -> Option<String> {
    fn nested(n: &Node, left: usize) -> bool {
        left == 0 || n.children.iter().any(|c| nested(c, left - 1))
    }
    if nested(tree, MOST_NESTED) {
        return Some(format!("its widgets are nested more than {MOST_NESTED} deep"));
    }
    let n = tree.walk().take(MOST_WIDGETS + 1).count();
    (n > MOST_WIDGETS).then(|| format!("it shows more than {MOST_WIDGETS} widgets at once; use a list"))
}

/// The panel's side.
struct Work {
    world: Arc<World>,
    tree: Arc<Node>,
    /// The lists that have been on screen: their `rev` then, and the rows last asked for.
    lists: BTreeMap<String, (Option<String>, Range<usize>)>,
    say: async_channel::Sender<Said>,
    busy: Arc<Mutex<Option<Instant>>>,
    waiting: Arc<AtomicUsize>,
    given_up: Arc<AtomicBool>,
    keep: Keep,
    left: Left,
}

impl Work {
    fn run(mut self, make: Make, asked: mpsc::Receiver<(u64, Ask)>) {
        let saved = Saved::own(self.left.own.clone()).with(self.left.shared.clone());
        let world = self.world.clone();
        let mut panel = self.timed(|_| make(&world.cx(), saved));
        let (requests, _) = self.event(&mut *panel, Event::Started);
        self.draw(&mut *panel, 0);
        if !requests.is_empty() {
            self.say(Said::Asked(requests));
        }
        self.waiting.fetch_sub(1, Ordering::Relaxed);
        while let Ok(first) = asked.recv() {
            let mut batch = vec![first];
            batch.extend(asked.try_iter());
            let asks = batch.len();
            self.answer(&mut *panel, passing(batch));
            self.waiting.fetch_sub(asks, Ordering::Relaxed);
        }
        // The window let go of it.
        self.save(&*panel, None);
    }

    /// Run one call of the panel's with the clock on.
    fn timed<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        fn set(clock: &Mutex<Option<Instant>>, to: Option<Instant>) {
            if let Ok(mut b) = clock.lock() {
                *b = to;
            }
        }
        set(&self.busy, Some(Instant::now()));
        let r = f(self);
        set(&self.busy, None);
        r
    }

    /// Tell the panel something: what it asks for, and whether to draw it again.
    fn event(&mut self, panel: &mut dyn Panel, event: Event) -> (Vec<Request>, bool) {
        let world = self.world.clone();
        self.timed(|_| {
            let mut cx = world.cx();
            panel.event(event, &mut cx);
            cx.finish()
        })
    }

    fn say(&self, said: Said) {
        let _ = self.say.try_send(said);
    }

    fn answer(&mut self, panel: &mut dyn Panel, batch: Vec<(u64, Ask)>) {
        // Events since the last answer: the last one's number, whether to draw, what they asked for.
        let mut events: Option<(u64, bool, Vec<Request>)> = None;
        for (seq, ask) in batch {
            let (event, world) = match ask {
                Ask::Event(e, w) => (Some(e), w),
                Ask::Look(w) => (None, Some(w)),
                other => {
                    // Whatever it is about, the tree it is about must be the latest.
                    self.settle(panel, events.take());
                    self.other(panel, other);
                    continue;
                }
            };
            if let Some(w) = world {
                self.world = w;
            }
            let (_, draw, requests) = events.get_or_insert((seq, false, Vec::new()));
            if let Some(event) = event {
                // Counts from before the change could reach past the end of what is there now.
                let must = matches!(event, Event::VaultChanged);
                let (asked, redraw) = self.event(panel, event);
                requests.extend(asked);
                *draw |= redraw || must;
            } else {
                *draw = true;
            }
            if let Some(e) = &mut events {
                e.0 = seq;
            }
        }
        self.settle(panel, events);
    }

    fn settle(&mut self, panel: &mut dyn Panel, events: Option<(u64, bool, Vec<Request>)>) {
        let Some((seq, draw, requests)) = events else {
            return;
        };
        if draw {
            self.draw(panel, seq);
        } else {
            self.say(Said::Same(seq));
        }
        // After the tree, so that "scroll to this row" finds the row.
        if !requests.is_empty() {
            self.say(Said::Asked(requests));
        }
    }

    fn draw(&mut self, panel: &mut dyn Panel, seq: u64) {
        let world = self.world.clone();
        let (node, status, unsaved) =
            self.timed(|_| (panel.view(&world.cx()), panel.status(), panel.unsaved()));
        if let Some(why) = too_large(&node) {
            panic!("{why}");
        }
        self.tree = Arc::new(node);
        for p in self.tree.problems() {
            log::warn!("a panel's tree: {p}");
        }
        let mut rows = Vec::new();
        let new: Vec<(String, Option<String>)> = (self.tree.walk())
            .filter(|n| is_list(n) && !self.lists.contains_key(&n.key))
            .map(|n| (n.key.clone(), rev_of(n)))
            .collect();
        for (list, (rev, range)) in std::mem::take(&mut self.lists) {
            let Some(node) = self.tree.find(&list).filter(|n| is_list(n)) else {
                continue;
            };
            let now = rev_of(node);
            let changed = now.is_none() || now != rev;
            self.lists.insert(list.clone(), (now, range.clone()));
            if changed {
                rows.push(self.rows(panel, list, range, true));
            }
        }
        for (list, rev) in new {
            self.lists.insert(list.clone(), (rev, 0..FIRST));
            rows.push(self.rows(panel, list, 0..FIRST, true));
        }
        self.say(Said::Tree(Tree {
            seq,
            node: self.tree.clone(),
            rows,
            status,
            unsaved,
        }));
    }

    /// `range`, cut to the rows the list has.
    fn within(&self, list: &str, range: Range<usize>) -> Range<usize> {
        let count = self.tree.find(list).map_or(0, count_of);
        range.start.min(count)..range.end.min(count)
    }

    fn rows(&mut self, panel: &mut dyn Panel, list: String, range: Range<usize>, fresh: bool) -> Rows {
        let range = self.within(&list, range);
        let world = self.world.clone();
        let start = range.start;
        let rows = match range.is_empty() {
            true => Vec::new(),
            false => self.timed(|_| panel.rows(&list, range, &world.cx())),
        };
        Rows {
            list,
            start,
            rows,
            fresh,
        }
    }

    fn other(&mut self, panel: &mut dyn Panel, ask: Ask) {
        let world = self.world.clone();
        match ask {
            Ask::Event(..) | Ask::Look(_) => {}
            Ask::Rows { list, range } => {
                let Some(node) = self.tree.find(&list) else { return };
                self.lists.insert(list.clone(), (rev_of(node), range.clone()));
                let rows = self.rows(panel, list, range, false);
                self.say(Said::Rows(rows));
            }
            Ask::Keys { list, range, ticket } => {
                let range = self.within(&list, range);
                let start = range.start;
                let keys = self.timed(|_| panel.keys(&list, range, &world.cx()));
                self.say(Said::Keys {
                    list,
                    ticket,
                    start,
                    keys,
                });
            }
            Ask::Layer { canvas, layer, rev } => {
                let shapes = self.timed(|_| panel.layer(&canvas, &layer, &world.cx()));
                for p in shapes.iter().flat_map(Shape::problems) {
                    log::warn!("a panel's canvas '{canvas}': {p}");
                }
                self.say(Said::Layer {
                    canvas,
                    layer,
                    rev,
                    shapes,
                });
            }
            Ask::Blob(name) => {
                let bytes = self.timed(|_| panel.blob(&name, &world.cx()));
                self.say(Said::Blob { name, bytes });
            }
            Ask::Save(cameras) => self.save(panel, Some(cameras)),
        }
    }

    fn save(&mut self, panel: &dyn Panel, cameras: Option<BTreeMap<String, Camera>>) {
        let saved = self.timed(|_| panel.save());
        let left = Left {
            shared: saved.shared,
            own: saved.own,
            cameras: cameras.unwrap_or_else(|| self.left.cameras.clone()),
        };
        if left != self.left && !self.given_up.load(Ordering::Relaxed) {
            (self.keep)(&left);
            self.left = left;
        }
    }
}

pub fn is_list(n: &Node) -> bool {
    matches!(n.kind.as_str(), "list" | "table")
}

pub fn count_of(list: &Node) -> usize {
    list.props.number("count").unwrap_or(0.).max(0.) as usize
}

/// A list's `rev` as text, whatever kind of value it was given as.
fn rev_of(list: &Node) -> Option<String> {
    list.props.get("rev").map(|v| format!("{v:?}"))
}

/// The batch without what a later part of it makes pointless: where the pointer passed on its way
/// (hovering, dragging, a camera or a slider still moving) and rows that were scrolled past.
fn passing(batch: Vec<(u64, Ask)>) -> Vec<(u64, Ask)> {
    let mut out: Vec<(u64, Ask)> = Vec::with_capacity(batch.len());
    for (seq, ask) in batch {
        if let Some((_, last)) = out.last()
            && overtakes(&ask, last)
        {
            out.pop();
        }
        out.push((seq, ask));
    }
    out
}

fn overtakes(new: &Ask, old: &Ask) -> bool {
    match (new, old) {
        (Ask::Rows { list: a, .. }, Ask::Rows { list: b, .. }) => a == b,
        (Ask::Event(new, None), Ask::Event(old, None)) => match (new, old) {
            (Event::Changed { key: a, .. }, Event::Changed { key: b, done, .. }) => a == b && !done,
            (
                Event::Hovered {
                    canvas: a, shape: s, ..
                },
                Event::Hovered {
                    canvas: b, shape: t, ..
                },
            ) => (a, s) == (b, t),
            (Event::Camera { canvas: a, .. }, Event::Camera { canvas: b, .. }) => a == b,
            (Event::Dragged(a), Event::Dragged(b)) => {
                (&a.canvas, &a.shape, a.from) == (&b.canvas, &b.shape, b.from) && !b.ended
            }
            _ => false,
        },
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    // Rust's own, not the one `gpui_kit::*` brings in, which would expand itself forever.
    use core::prelude::v1::test;

    use lorewright_panel::{Value, button, column, item, list, text};

    use super::*;

    /// Counts its calls, and does as its buttons say.
    #[derive(Default)]
    struct Probe {
        views: usize,
        typed: Vec<String>,
        count: usize,
        rev: u32,
    }

    impl Panel for Probe {
        fn view(&mut self, _: &Cx) -> Node {
            self.views += 1;
            column([
                text(format!("views {} typed {}", self.views, self.typed.join(","))),
                button("crash", "Crash"),
                list("rows", self.count, 20.).prop("rev", self.rev),
            ])
        }
        fn rows(&mut self, _: &str, range: Range<usize>, _: &Cx) -> Vec<Node> {
            assert!(range.end <= self.count, "asked past the end");
            range
                .map(|i| item(format!("r{i}"), [text(format!("{} {i}", self.rev))]))
                .collect()
        }
        fn event(&mut self, event: Event, cx: &mut Cx) {
            match event {
                Event::Clicked(c) if c.key == "crash" => panic!("as asked"),
                Event::Clicked(c) if c.key == "slow" => std::thread::sleep(Duration::from_millis(80)),
                Event::Clicked(c) if c.key == "fewer" => {
                    self.count = 3;
                    self.rev += 1;
                    cx.say("fewer");
                }
                Event::Changed {
                    value: Value::Text(t),
                    ..
                } => self.typed.push(t),
                _ => cx.same(),
            }
        }
        fn save(&self) -> Saved {
            Saved::own(self.typed.join(","))
        }
    }

    fn make(_: &Cx, _: Saved) -> Box<dyn Panel> {
        Box::new(Probe {
            count: 100,
            ..Default::default()
        })
    }

    fn start(keep: Keep) -> (Runner, async_channel::Receiver<Said>) {
        let world = World {
            vault: Arc::new(Vault::empty()),
            schema: None,
            note: None,
            around: Around::default(),
        };
        Runner::start("probe", &make, Left::default(), Arc::new(world), keep)
    }

    fn click(key: &str) -> Ask {
        let c = lorewright_panel::Click::on(key);
        Ask::Event(Event::Clicked(c), None)
    }

    fn typing(t: &str, done: bool) -> Ask {
        let e = Event::changed("box", t.into(), done);
        Ask::Event(e, None)
    }

    fn words(t: &Tree) -> String {
        t.node.children[0].props.text("text").unwrap().to_string()
    }

    #[test]
    fn events_waiting_are_answered_with_one_tree() {
        let kept = Arc::new(Mutex::new(Vec::new()));
        let k = kept.clone();
        let (mut r, said) = start(Arc::new(move |l: &Left| k.lock().unwrap().push(l.own.clone())));
        let Ok(Said::Tree(first)) = said.recv_blocking() else {
            panic!()
        };
        assert_eq!((first.seq, words(&first)), (0, "views 1 typed ".into()));

        r.ask(click("slow"));
        // While it is busy: typing that goes on is only sent as it stands in the end.
        std::thread::sleep(Duration::from_millis(20));
        assert!(r.busy_for().is_some());
        for t in ["a", "ab", "abc"] {
            r.ask(typing(t, false));
        }
        r.ask(typing("abcd", true));
        let last = r.ask(typing("x", false));
        let Ok(Said::Tree(slow)) = said.recv_blocking() else {
            panic!()
        };
        assert_eq!(slow.seq, 1);
        let Ok(Said::Tree(t)) = said.recv_blocking() else {
            panic!()
        };
        assert_eq!((t.seq, words(&t)), (last, "views 3 typed abcd,x".into()));

        // Nothing changed: said so, and no tree.
        let same = r.ask(click("nothing"));
        assert!(matches!(said.recv_blocking(), Ok(Said::Same(s)) if s == same));

        // Let go of, it keeps how it was left.
        drop(r);
        assert!(said.recv_blocking().is_err());
        assert_eq!(*kept.lock().unwrap(), ["abcd,x"]);
    }

    #[test]
    fn rows_come_with_the_tree_that_changed_them_and_never_past_the_end() {
        let (mut r, said) = start(Arc::new(|_| {}));
        // A new list's first ones come unasked.
        let Ok(Said::Tree(t)) = said.recv_blocking() else {
            panic!()
        };
        assert_eq!(
            (t.rows.len(), t.rows[0].start, t.rows[0].rows.len()),
            (1, 0, FIRST)
        );
        r.ask(Ask::Rows {
            list: "rows".into(),
            range: 90..120,
        });
        let Ok(Said::Rows(rows)) = said.recv_blocking() else {
            panic!()
        };
        assert_eq!((rows.start, rows.rows.len(), rows.fresh), (90, 10, false));

        r.ask(click("fewer"));
        r.ask(Ask::Rows {
            list: "rows".into(),
            range: 1..40,
        });
        let Ok(Said::Tree(t)) = said.recv_blocking() else {
            panic!()
        };
        assert!(t.rows[0].fresh && t.rows[0].rows.is_empty());
        // What the event asked for is done once its tree is up.
        assert!(matches!(said.recv_blocking(), Ok(Said::Asked(a)) if a.len() == 1));
        let Ok(Said::Rows(rows)) = said.recv_blocking() else {
            panic!()
        };
        assert_eq!((rows.start, rows.rows.len()), (1, 2));
    }

    #[test]
    fn a_crash_is_said_and_ends_it() {
        let kept = Arc::new(AtomicBool::new(false));
        let k = kept.clone();
        let (mut r, said) = start(Arc::new(move |_| k.store(true, Ordering::Relaxed)));
        assert!(matches!(said.recv_blocking(), Ok(Said::Tree(_))));
        r.ask(typing("x", true));
        assert!(matches!(said.recv_blocking(), Ok(Said::Tree(_))));
        r.ask(click("crash"));
        let Ok(Said::Crashed(why)) = said.recv_blocking() else {
            panic!()
        };
        assert_eq!(why, "as asked");
        assert!(said.recv_blocking().is_err());
        // How it was when it crashed isn't something to go back to.
        assert!(!kept.load(Ordering::Relaxed));
    }
}
