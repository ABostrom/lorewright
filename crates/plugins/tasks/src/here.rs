//! What is still to be done on the open page: the tasks about it, beside it.

use lorewright_panel::{
    Cx, Dock, Event, Node, Panel, PanelSpec, Slot, Value, button, column, group, input, note, nothing, row,
    scroll, text,
};

use crate::board::{Board, Card, day};
use crate::panel::{checkbox, shift, waits};
use crate::write::{self, New, Spot};
use crate::{count, title_case};

pub fn spec() -> PanelSpec {
    PanelSpec::new("tasks.here", "Page tasks", Dock::Right, &|_, _| {
        Box::new(HerePanel::default())
    })
    .tip("What is still to be done on the open page")
    .icon("list-todo")
    .slots(vec![Slot::new("Everything", Dock::Right).order(9)])
}

#[derive(Default)]
struct HerePanel {
    /// A name that couldn't be used, and why.
    refused: Option<(String, String)>,
}

/// A task as a line, with a box to tick.
fn line(c: &Card) -> Node {
    let t = &c.task;
    let mut about = vec![match t.done {
        true => format!("Done {}", day(&t.finished)).trim_end().to_string(),
        false => t.status.clone(),
    }];
    if !t.done && t.priority != "normal" {
        about.push(title_case(&t.priority));
    }
    if !t.owner.is_empty() {
        about.push(t.owner.clone());
    }
    if !t.done && !t.due.is_empty() {
        about.push(format!("due {}", day(&t.due)));
    }
    let tip = if t.done { "Not done after all" } else { "Done" };
    let hue = if c.late() { "danger" } else { "muted" };
    let words = [
        note(&t.note)
            .prop("text", t.name.as_str())
            .colour(if t.done { "muted" } else { "text" })
            .prop("strike", t.done),
        text(about.join(" · ")).small().colour(hue),
    ];
    row([
        checkbox(format!("tick:{}", t.note), String::new(), t.done)
            .tip(tip)
            .prop("pad-y", 3),
        column(words.into_iter().chain(waits(c))).gap(2.).grow(),
    ])
    .align("start")
}

impl Panel for HerePanel {
    fn view(&mut self, cx: &Cx) -> Node {
        let Some(page) = cx.note else {
            return nothing("Open a note to see what is still to be done on it.");
        };
        let board = Board::read(cx.vault, cx.schema);
        let (done, open): (Vec<&Card>, Vec<&Card>) = board.about(&page.rel).partition(|c| c.task.done);
        let head = row([
            text(page.stem.as_str()).style("heading3").prop("lines", 2).grow(),
            button("board", "Board")
                .small()
                .style("ghost")
                .icon("square-kanban")
                .tip("Show this page's tasks on the board"),
        ]);
        let add = input(
            format!("name:{}", page.rel),
            self.refused.as_ref().map_or("", |(typed, _)| typed),
        )
        .prop("placeholder", "Add a task about this page")
        .prop("enter", true)
        .maybe("error", self.refused.as_ref().map(|(_, why)| why.clone()));
        let done = (!done.is_empty()).then(|| {
            group(
                format!("done:{}", page.rel),
                format!("{} done", done.len()),
                done.iter().map(|c| line(c)),
            )
            .prop("folded", true)
        });
        // The open page may be a task itself.
        let me = board.card(&page.rel).filter(|c| !c.task.done);
        let first: Vec<&Card> = (me.iter())
            .flat_map(|c| &c.task.waiting_for)
            .filter_map(|n| board.card(n))
            .collect();
        let after: Vec<&Card> = me.iter().flat_map(|_| board.held_up_by(&page.rel)).collect();
        let named = |key: &str, title: &str, cards: Vec<&Card>| {
            (!cards.is_empty()).then(|| group(key, title, cards.into_iter().map(line)))
        };
        let rows = named("first", "This waits for", first)
            .into_iter()
            .chain(named("after", "Waiting for this", after))
            .chain(open.iter().map(|c| line(c)))
            .chain([add])
            .chain(done);
        let how_many = text(count(open.len(), "open task")).small().muted();
        column([head, how_many, scroll("tasks", rows).gap(10.).grow()])
            .pad(10.)
            .grow()
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        match event {
            Event::Changed { key, value, .. } => match (key.split_once(':'), value) {
                (Some(("name", page)), Value::Text(name)) if !name.trim().is_empty() => {
                    let new = New {
                        title: &name,
                        about: vec![page.into()],
                        ..Default::default()
                    };
                    let board = Board::read(cx.vault, cx.schema);
                    let made = cx.change_here("change", &format!("new task: {}", name.trim()), |ops| {
                        write::add(ops, &board, &new).map(|_| ())
                    });
                    self.refused = made.err().map(|why| (name.clone(), why));
                }
                (Some(("tick", note)), Value::Flag(done)) => {
                    let board = Board::read(cx.vault, cx.schema);
                    let to = if done { board.last() } else { 0 };
                    let moved = board.card(note).map(|c| shift(cx, &board, c, to, Spot::Usual));
                    if let Some(Err(why)) = moved {
                        cx.say_error(why);
                    }
                }
                _ => {}
            },
            Event::Clicked(c) if c.key == "board" => {
                if let Some(page) = cx.note {
                    let link = format!("[[{}]]", page.stem);
                    cx.hand("tasks.board", format!("about == {link}"));
                }
            }
            Event::NoteOpened => self.refused = None,
            Event::Started | Event::VaultChanged | Event::SettingsChanged => {}
            Event::Done { result: Err(why), .. } => cx.say_error(why),
            _ => cx.same(),
        }
    }
}
