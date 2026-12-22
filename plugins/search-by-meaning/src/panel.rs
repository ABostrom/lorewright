//! The Recall panel: a box to say what you remember in, and the notes that fit. With nothing in the box,
//! the notes most like the open one.

use std::ops::Range;
use std::time::Duration;

use lorewright_plugin_kit::panel::{
    Cx, Dock, Event, Node, Panel, PanelSpec, Saved, Value, column, input, item, list, nothing, row, text,
};

use crate::index::{Hit, Index};
use crate::model;

const MOST: usize = 30;
const ROW: f32 = 76.;
/// It reads the notes a little at a time, so that the box answers meanwhile.
const TURN: Duration = Duration::from_millis(150);

pub fn spec() -> PanelSpec {
    PanelSpec::new("search-by-meaning.recall", "Recall", Dock::Right, &|_, saved| {
        Box::new(Recall::new(saved))
    })
    .tip("Find a note by what you remember of it, in your own words")
    .icon("lightbulb")
}

struct Recall {
    words: String,
    index: Index,
    /// Every note is read.
    ready: bool,
    hits: Vec<Hit>,
    /// Goes up with every new list, so that Lorewright asks for the rows again.
    rev: i64,
}

impl Recall {
    fn new(saved: Saved) -> Recall {
        Recall {
            words: saved.own,
            index: Index::default(),
            ready: false,
            hits: Vec::new(),
            rev: 0,
        }
    }

    fn read(&mut self, cx: &mut Cx) {
        self.ready = self.index.update(model(), cx.vault, TURN);
        if !self.ready {
            cx.after("read", Duration::from_millis(1));
        }
        self.look(cx);
    }

    fn look(&mut self, cx: &Cx) {
        let hits = match (self.words.trim(), cx.note) {
            ("", None) => Vec::new(),
            ("", Some(note)) => self.index.like(model(), cx.vault, &note.rel, MOST),
            (words, _) => self.index.search(model(), cx.vault, words, MOST),
        };
        if hits != self.hits {
            self.hits = hits;
            self.rev += 1;
        }
    }
}

impl Panel for Recall {
    fn view(&mut self, cx: &Cx) -> Node {
        let mut parts = vec![
            input("words", &self.words)
                .prop("mode", "search")
                .prop("live", true)
                .prop("clear", true)
                .prop("placeholder", "What do you remember of it?"),
        ];
        if !self.ready {
            let part = self.index.notes_read() as f64 / cx.vault.notes.len().max(1) as f64;
            let says = text("Reading the notes").small().muted();
            parts.push(row([says, Node::new("progress").prop("part", part).grow()]));
        }
        let asked = !self.words.trim().is_empty();
        if let (false, false, Some(note)) = (asked, self.hits.is_empty(), cx.note) {
            parts.push(text(format!("Most like {}", note.stem)).small().muted().pad(6.));
        }
        parts.push(if !self.hits.is_empty() {
            list("hits", self.hits.len(), ROW).prop("rev", self.rev)
        } else if asked && self.ready {
            nothing("No note comes close.")
        } else {
            nothing("Say what a note is about, in your own words: \"the guard who sold out the king\".")
        });
        column(parts)
    }

    fn rows(&mut self, _: &str, range: Range<usize>, _: &Cx) -> Vec<Node> {
        let rows = self.hits[range].iter().map(|h| {
            let mut head = vec![text(&h.name).style("strong")];
            if !h.heading.is_empty() && h.heading != h.name {
                head.push(text(&h.heading).small().muted().prop("lines", 1));
            }
            let says = text(&h.text).small().prop("lines", 2);
            item(&h.path, [column([row(head), says]).grow()])
                .prop("clicks", true)
                .prop("pad-x", 6)
        });
        rows.collect()
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        match event {
            Event::Started | Event::VaultChanged | Event::Tick { .. } => self.read(cx),
            Event::NoteOpened if self.words.trim().is_empty() => self.look(cx),
            Event::Changed {
                value: Value::Text(words),
                ..
            } => {
                self.words = words;
                self.look(cx);
            }
            Event::Clicked(c) => cx.open_as(&c.key, c.mods.ctrl, false),
            Event::Opened { row, .. } => cx.open(&row),
            _ => cx.same(),
        }
    }

    fn save(&self) -> Saved {
        Saved::own(self.words.clone())
    }
}
