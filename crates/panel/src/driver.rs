//! Tests a panel without a window: open it on a vault, click what a user would, read what it shows.
//!
//! ```
//! use lorewright_panel::{Cx, Driver, Event, Node, Panel, Saved, button, column, text};
//!
//! struct Counter(u32);
//! impl Panel for Counter {
//!     fn view(&mut self, _: &Cx) -> Node {
//!         column([text(format!("{} so far", self.0)), button("add", "Add one")])
//!     }
//!     fn event(&mut self, e: Event, _: &mut Cx) {
//!         if matches!(&e, Event::Clicked(c) if c.key == "add") {
//!             self.0 += 1;
//!         }
//!     }
//! }
//!
//! let vault = lorewright_core::Vault::empty();
//! let mut d = Driver::open(|_, _| Box::new(Counter(0)), vault, None);
//! d.click("add");
//! assert!(d.shows("1 so far"));
//! ```
//!
//! After every event it asks for the tree, every layer and the rows on show, as the app would, and
//! fails the test on anything the interface doesn't have ([`Node::problems`]).

use lorewright_core::{Schema, Vault};

use crate::canvas::{Point, Shape};
use crate::event::{Answer, Click, Drag, Event, Request};
use crate::node::Node;
use crate::panel::{Cx, Panel, Problem, Saved};
use crate::value::Value;

/// How many rows of a list the driver asks for: a screenful.
const ROWS: usize = 50;

pub struct Driver {
    panel: Box<dyn Panel>,
    vault: Vault,
    schema: Option<Schema>,
    note: Option<usize>,
    problems: Vec<Problem>,
    tree: Node,
    /// Shapes by canvas and layer, kept until the layer's `rev` changes, as the app keeps them.
    shapes: Vec<Layer>,
    /// The rows last asked for, by list.
    rows: Vec<(String, Vec<Node>)>,
    requests: Vec<Request>,
}

struct Layer {
    canvas: String,
    key: String,
    rev: Option<String>,
    shapes: Vec<Shape>,
}

impl Driver {
    pub fn open(make: impl Fn(&Cx, Saved) -> Box<dyn Panel>, vault: Vault, schema: Option<Schema>) -> Self {
        Self::reopen(make, Saved::default(), vault, schema)
    }

    /// Open it as it was left.
    pub fn reopen(
        make: impl Fn(&Cx, Saved) -> Box<dyn Panel>,
        saved: Saved,
        vault: Vault,
        schema: Option<Schema>,
    ) -> Self {
        let panel = make(&Cx::new(&vault, schema.as_ref(), None), saved);
        let mut d = Driver {
            panel,
            vault,
            schema,
            note: None,
            problems: Vec::new(),
            tree: Node::default(),
            shapes: Vec::new(),
            rows: Vec::new(),
            requests: Vec::new(),
        };
        d.draw();
        d
    }

    pub fn send(&mut self, event: Event) {
        let mut cx = Cx::new(&self.vault, self.schema.as_ref(), self.note).with_problems(&self.problems);
        self.panel.event(event, &mut cx);
        let (requests, redraw) = cx.finish();
        self.requests.extend(requests);
        if redraw {
            self.draw();
        }
    }

    fn draw(&mut self) {
        let cx = Cx::new(&self.vault, self.schema.as_ref(), self.note).with_problems(&self.problems);
        self.tree = self.panel.view(&cx);
        let mut problems = self.tree.problems();
        let mut layers = Vec::new();
        for canvas in self.tree.walk().filter(|n| n.kind == "canvas") {
            for layer in canvas.children.iter().filter(|l| l.kind == "layer") {
                let rev = layer.props.text("rev").map(str::to_string);
                let known = self
                    .shapes
                    .iter_mut()
                    .find(|l| l.canvas == canvas.key && l.key == layer.key && l.rev == rev);
                let shapes = match known {
                    Some(l) => std::mem::take(&mut l.shapes),
                    None => {
                        let new = self.panel.layer(&canvas.key, &layer.key, &cx);
                        problems.extend(new.iter().flat_map(Shape::problems));
                        new
                    }
                };
                layers.push(Layer {
                    canvas: canvas.key.clone(),
                    key: layer.key.clone(),
                    rev,
                    shapes,
                });
            }
        }
        self.shapes = layers;
        self.rows.clear();
        for list in self
            .tree
            .walk()
            .filter(|n| matches!(n.kind.as_str(), "list" | "table"))
        {
            let count = list.props.number("count").unwrap_or(0.) as usize;
            let want = 0..count.min(ROWS);
            let rows = self.panel.rows(&list.key, want.clone(), &cx);
            if rows.len() != want.len() {
                problems.push(format!(
                    "list '{}' gave {} rows for {want:?}",
                    list.key,
                    rows.len()
                ));
            }
            problems.extend(rows.iter().flat_map(Node::problems));
            self.rows.push((list.key.clone(), rows));
        }
        assert!(problems.is_empty(), "the panel's tree: {}", problems.join("; "));
    }

    /// Click the widget with this key; it must be there and not disabled.
    pub fn click(&mut self, key: &str) {
        let n = self.node(key);
        assert!(!n.props.flag("disabled"), "'{key}' is disabled");
        self.send(Event::Clicked(Click {
            key: key.into(),
            count: 1,
            ..Default::default()
        }));
    }

    /// Give the control with this key a value, as typing and Enter, a switch or a menu would.
    pub fn set(&mut self, key: &str, value: impl Into<Value>) {
        let n = self.node(key);
        assert!(!n.props.flag("disabled"), "'{key}' is disabled");
        self.send(Event::Changed {
            key: key.into(),
            value: value.into(),
            done: true,
        });
    }

    /// Click a shape.
    pub fn click_shape(&mut self, canvas: &str, shape: &str) {
        let at = self.shape(canvas, shape).points[0];
        self.send(Event::Clicked(Click {
            key: canvas.into(),
            shape: shape.into(),
            at,
            count: 1,
            ..Default::default()
        }));
    }

    /// Drag a shape and let go of it at `to`.
    pub fn drag_shape(&mut self, canvas: &str, shape: &str, to: Point) {
        let s = self.shape(canvas, shape);
        assert!(s.props.get("drag").is_some(), "'{shape}' can't be dragged");
        let from = s.points[0];
        for ended in [false, true] {
            self.send(Event::Dragged(Drag {
                canvas: canvas.into(),
                shape: shape.into(),
                from,
                to,
                ended,
                ..Default::default()
            }));
        }
    }

    /// Make the note called `name` the open one.
    pub fn open_note(&mut self, name: &str) {
        self.note = self.vault.notes.iter().position(|n| n.stem == name);
        assert!(self.note.is_some(), "no note called '{name}'");
        self.send(Event::NoteOpened);
    }

    /// Make the changes asked for, in memory, and tell the panel as the app would: the vault changed,
    /// and each one is done. The other requests stay for [`Driver::asked`].
    pub fn make_changes(&mut self) {
        let (changes, rest) = std::mem::take(&mut self.requests)
            .into_iter()
            .partition(|r| matches!(r, Request::Change { .. }));
        self.requests = rest;
        for r in changes {
            let Request::Change { key, change, .. } = r else {
                continue;
            };
            let mut vault = self.vault.clone();
            vault.put_many(change.edits.iter().map(|e| (e.rel.as_str(), e.after.as_deref())));
            self.change_vault(vault);
            self.done(&key, Ok(&change.log.join("; ")));
        }
    }

    /// What the checker now finds in the open note.
    pub fn set_problems(&mut self, problems: Vec<Problem>) {
        self.problems = problems;
        self.send(Event::Checked);
    }

    /// The vault as it now is, after something changed it.
    pub fn change_vault(&mut self, vault: Vault) {
        let open = self.note.map(|i| self.vault.notes[i].rel.clone());
        self.vault = vault;
        self.note = open.and_then(|r| self.vault.index_of(&r));
        self.send(Event::VaultChanged);
    }

    /// Answer a request the panel is waiting on.
    pub fn done(&mut self, key: &str, result: Result<&str, &str>) {
        self.send(Event::Done {
            key: key.into(),
            result: result
                .map(|line| Answer {
                    line: line.into(),
                    json: None,
                })
                .map_err(str::to_string),
        });
    }

    /// What the panel asked for since this was last called.
    pub fn asked(&mut self) -> Vec<Request> {
        std::mem::take(&mut self.requests)
    }

    pub fn tree(&self) -> &Node {
        &self.tree
    }

    pub fn panel(&self) -> &dyn Panel {
        &*self.panel
    }

    /// The widget with this key, in the tree or the rows on show.
    pub fn node(&self, key: &str) -> &Node {
        self.find(key)
            .unwrap_or_else(|| panic!("no widget '{key}' in:\n{}", self.words().join("\n")))
    }

    pub fn find(&self, key: &str) -> Option<&Node> {
        self.tree
            .find(key)
            .or_else(|| self.rows.iter().flat_map(|(_, r)| r).find_map(|r| r.find(key)))
    }

    /// Every shape of a canvas, back to front.
    pub fn shapes(&self, canvas: &str) -> Vec<&Shape> {
        self.shapes
            .iter()
            .filter(|l| l.canvas == canvas)
            .flat_map(|l| &l.shapes)
            .collect()
    }

    pub fn shape(&self, canvas: &str, key: &str) -> &Shape {
        self.shapes(canvas)
            .into_iter()
            .find(|s| s.key == key)
            .unwrap_or_else(|| panic!("no shape '{key}' on '{canvas}'"))
    }

    /// Every piece of text on show, top to bottom, then the rows' and the shapes'.
    pub fn words(&self) -> Vec<String> {
        fn of(n: &Node) -> impl Iterator<Item = String> + '_ {
            n.walk().flat_map(|n| {
                ["title", "text", "note", "value", "placeholder"]
                    .iter()
                    .filter_map(|p| n.props.text(p))
                    .map(str::to_string)
            })
        }
        of(&self.tree)
            .chain(self.rows.iter().flat_map(|(_, r)| r).flat_map(of))
            .chain(self.shapes.iter().flat_map(|l| &l.shapes).map(|s| s.text.clone()))
            .filter(|t| !t.is_empty())
            .collect()
    }

    /// Whether some text on show has `words` in it.
    pub fn shows(&self, words: &str) -> bool {
        self.words().iter().any(|t| t.contains(words))
    }
}
