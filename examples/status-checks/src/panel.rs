//! The Stubs panel: every stub, the longest first, each with a button once it has grown.

use std::ops::Range;

use lorewright_plugin_kit::panel::{
    Cx, Dock, Event, Node, Panel, PanelSpec, button, column, item, list, nothing, space, text,
};

use crate::{enough_words, is_stub, words};

const ROW: f32 = 28.;

pub fn spec() -> PanelSpec {
    PanelSpec::new("status-checks.stubs", "Stubs", Dock::Right, &|_, _| {
        Box::new(Stubs::default())
    })
    .tip("Notes still marked as stubs, the longest first")
    .icon("notebook-pen")
}

#[derive(Default)]
struct Stubs {
    stubs: Vec<Stub>,
    enough: usize,
    /// Goes up with every new list, so that Lorewright asks for the rows again.
    rev: i64,
}

struct Stub {
    path: String,
    name: String,
    words: usize,
}

impl Stubs {
    fn look(&mut self, cx: &Cx) {
        let stubs = cx.vault.notes.iter().filter(|n| is_stub(n));
        self.stubs = stubs
            .map(|n| Stub {
                path: n.rel.clone(),
                name: n.stem.clone(),
                words: words(n),
            })
            .collect();
        self.stubs
            .sort_by(|a, b| b.words.cmp(&a.words).then(a.name.cmp(&b.name)));
        self.enough = enough_words();
        self.rev += 1;
    }
}

impl Panel for Stubs {
    fn view(&mut self, _: &Cx) -> Node {
        if self.stubs.is_empty() {
            return nothing("No note is marked as a stub.");
        }
        let grown = self.stubs.iter().filter(|s| s.words >= self.enough).count();
        let (all, enough) = (self.stubs.len(), self.enough);
        let says = format!("{grown} of {all} stubs have {enough} words or more");
        column([
            text(says).small().muted().pad(6.),
            list("stubs", self.stubs.len(), ROW).prop("rev", self.rev),
        ])
    }

    fn rows(&mut self, _: &str, range: Range<usize>, _: &Cx) -> Vec<Node> {
        let rows = self.stubs[range].iter().map(|s| {
            let grown = s.words >= self.enough;
            let count = text(s.words.to_string())
                .style("small")
                .muted()
                .tip("words of text");
            let mut cells = vec![text(&s.name), space().grow(), count];
            if grown {
                let mark = button(format!("draft:{}", s.path), "Mark as a draft");
                cells.push(mark.small());
            }
            item(&s.path, cells).prop("clicks", true).prop("pad-x", 6)
        });
        rows.collect()
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        match event {
            Event::Started | Event::VaultChanged | Event::SettingsChanged => self.look(cx),
            Event::Clicked(c) => match c.key.strip_prefix("draft:") {
                // Lorewright checks and writes it, and Ctrl Z takes it back.
                Some(path) => {
                    if let Err(why) = cx.change("draft", "mark as a draft", |ops| {
                        ops.set(path, "status", ["draft"])
                    }) {
                        cx.say_error(why);
                    }
                }
                None => cx.open_as(&c.key, c.mods.ctrl, false),
            },
            Event::Done { result: Err(why), .. } => cx.say_error(why),
            _ => {}
        }
    }
}
