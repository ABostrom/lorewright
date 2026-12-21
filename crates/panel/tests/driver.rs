//! A small but whole panel, driven as the app would drive it.

use lorewright_core::Vault;
use lorewright_panel::*;

/// Dots on a line, one per note, with a list beside them.
struct Dots {
    at: Vec<f32>,
    rev: u64,
    layers_drawn: usize,
    said: String,
}

fn make(cx: &Cx, saved: Saved) -> Box<dyn Panel> {
    Box::new(Dots {
        at: (0..cx.vault.notes.len()).map(|i| i as f32).collect(),
        rev: 0,
        layers_drawn: 0,
        said: saved.own,
    })
}

impl Panel for Dots {
    fn view(&mut self, cx: &Cx) -> Node {
        column([
            row([
                button("rename", "Rename").disabled(cx.note.is_none()),
                text(self.said.clone()).muted(),
                text(format!("layers drawn: {}", self.layers_drawn)),
            ]),
            canvas(
                "line",
                at(0., -1.),
                at(10., 1.),
                [layer("dots", self.rev), pin(at(0., 0.), [text("start")])],
            )
            .grow(),
            list("notes", cx.vault.notes.len(), 24.),
        ])
    }

    fn layer(&mut self, _: &str, _: &str, cx: &Cx) -> Vec<Shape> {
        self.layers_drawn += 1;
        self.at
            .iter()
            .zip(&cx.vault.notes)
            .map(|(x, n)| circle(at(*x, 0.), 4.).key(n.stem.clone()).prop("drag", "x"))
            .collect()
    }

    fn rows(&mut self, _: &str, range: std::ops::Range<usize>, cx: &Cx) -> Vec<Node> {
        cx.vault.notes[range]
            .iter()
            .map(|n| item(n.stem.clone(), [note(n.stem.clone())]))
            .collect()
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        match event {
            Event::Dragged(d) if d.ended => {
                let i = cx.vault.notes.iter().position(|n| n.stem == d.shape).unwrap();
                self.at[i] = d.to.x;
                self.rev += 1;
            }
            Event::Clicked(c) if c.key == "rename" => {
                let name = cx.vault.notes[cx.note.unwrap()].stem.clone();
                if let Err(e) = cx.change("renamed", "rename", |ops| ops.rename(&name, "Ash", false)) {
                    self.said = e;
                }
            }
            Event::Done { result, .. } => {
                self.said = match result {
                    Ok(a) => a.line,
                    Err(e) => e,
                }
            }
            Event::NoteOpened => {}
            _ => cx.same(),
        }
    }

    fn save(&self) -> Saved {
        Saved {
            own: self.said.clone(),
            ..Default::default()
        }
    }
}

fn vault(dir: &std::path::Path) -> Vault {
    std::fs::create_dir_all(dir.join("docs")).unwrap();
    for n in ["Edda", "Mira"] {
        std::fs::write(dir.join(format!("docs/{n}.md")), "text\n").unwrap();
    }
    Vault::open(dir).unwrap()
}

#[test]
fn a_panel_can_be_driven_without_a_window() {
    let dir = std::env::temp_dir().join(format!("lw-panel-{}", std::process::id()));
    let mut d = Driver::open(make, vault(&dir), None);
    assert!(d.shows("Mira") && d.shows("start"));
    assert!(d.node("rename").props.flag("disabled"));

    // A layer whose rev stays the same isn't asked for again.
    d.open_note("Edda");
    assert_eq!(d.shapes("line").len(), 2);
    assert!(d.shows("layers drawn: 1"));
    d.drag_shape("line", "Edda", at(7.5, 0.));
    assert_eq!(d.shape("line", "Edda").points[0], at(7.5, 0.));

    // A change is asked for, not made: the notes are as they were.
    d.click("rename");
    let asked = d.asked();
    let [Request::Change { key, change, warned }] = asked.as_slice() else {
        panic!("{asked:?}")
    };
    assert!(key == "renamed" && !warned && change.moved.len() == 1);
    assert!(dir.join("docs/Edda.md").is_file());
    d.done("renamed", Ok("renamed Edda"));
    assert!(d.shows("renamed Edda"));

    // Opened again, it is as it was left.
    let saved = d.panel().save();
    let d = Driver::reopen(make, saved, vault(&dir), None);
    assert!(d.shows("renamed Edda"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn mistakes_in_a_tree_are_named() {
    let tree = column([
        button("", "No key"),
        button("twice", "a"),
        button("twice", "b"),
        text("x").prop("txet", "y"),
        Node::new("marquee"),
        row([]).prop("clicks", true),
        text("x").colour("mutted"),
        text("x").colour("trait:Character").background("#12ab3F"),
    ]);
    assert_eq!(
        tree.problems(),
        [
            "button needs a key",
            "two widgets have the key 'twice'",
            "text has no prop 'txet'",
            "there is no widget 'marquee'",
            "row needs a key",
            "text: 'colour' isn't a colour the interface has",
        ]
    );
    let shape = area([at(0., 0.), at(f32::NAN, 1.)]).prop("dahs", true);
    assert_eq!(shape.problems().len(), 3, "{:?}", shape.problems());
    let shape = circle(at(0., 0.), 3.).colour("#fff").fill("surfaces");
    assert_eq!(shape.problems().len(), 2, "{:?}", shape.problems());
}

/// The open note's links and problems, with a box that adds a line to it.
struct Lines;

impl Panel for Lines {
    fn view(&mut self, cx: &Cx) -> Node {
        let Some(n) = cx.note else {
            return nothing("No note open.");
        };
        let rel = &cx.vault.notes[n].rel;
        column([
            cx.link(n),
            text(cx.vault.notes[n].body.clone()),
            input(format!("add:{rel}"), "").prop("enter", true),
            pick_note("pick", "Link", "Choose a note"),
        ])
        .children(cx.problems.iter().map(|p| text(p.message.clone())))
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        if let Event::Changed {
            key,
            value: Value::Text(line),
            ..
        } = event
        {
            let name = key.strip_prefix("add:").unwrap_or(&key).to_string();
            let _ = cx.change("added", "add a line", |ops| ops.set_body(&name, &line));
        }
    }
}

#[test]
fn changes_can_be_made_and_problems_found() {
    let dir = std::env::temp_dir().join(format!("lw-panel-lines-{}", std::process::id()));
    let mut d = Driver::open(|_, _| Box::new(Lines), vault(&dir), None);
    d.open_note("Edda");
    d.set("add:Edda.md", "She left.");
    d.make_changes();
    assert!(d.asked().is_empty() && d.shows("She left."));
    d.set_problems(vec![Problem {
        kind: "no-traits".into(),
        message: "Edda has no traits".into(),
        warning: true,
    }]);
    assert!(d.shows("Edda has no traits"));
    std::fs::remove_dir_all(dir).unwrap();
}
