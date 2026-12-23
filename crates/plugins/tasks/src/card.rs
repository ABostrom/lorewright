//! One card, opened over the board: everything about a task, to read and to change. Each thing that is
//! changed is written at once, and can be undone by itself.

use lorewright_panel::{
    Cx, Node, Value, button, column, dialog, icon_button, input, markdown, note, option, pick_note, row,
    scroll, select, space, text,
};

use crate::board::{Board, Card, PRIORITIES, TASK, prose, ticks};
use crate::panel::{checkbox, labels, shift};
use crate::write::{self, Spot};
use crate::{named, title_case};

pub const KEY: &str = "card";

/// What becomes of the card after a click.
pub enum Then {
    Stay,
    Shut,
}

/// A heading and what is under it.
fn part(name: &str, what: impl IntoIterator<Item = Node>) -> Node {
    column([text(name).small().muted()].into_iter().chain(what)).gap(4.)
}

/// The notes a field links to, each with a way to take it off, and a button to choose another.
fn chips(field: &str, t: &str, notes: &[String], choose: Node) -> Node {
    let chip = |n: &String| {
        row([
            note(n).prop("text", named(n)),
            icon_button(
                format!("unlink:{field}:{t}>{n}"),
                "x",
                format!("Take off {}", named(n)),
            )
            .small()
            .no_tab(),
        ])
        .gap(0.)
    };
    row(notes.iter().map(chip).chain([choose])).prop("wrap", true)
}

pub fn view(cx: &Cx, board: &Board, c: &Card) -> Node {
    let (t, page) = (&c.task, &cx.vault.notes[c.index]);
    let n = t.note.as_str();
    let columns = (board.columns.iter().enumerate()).map(|(i, name)| option(i.to_string(), name));
    let priorities = PRIORITIES.map(|p| option(p, title_case(p)));
    let owners = board.owners().into_iter().map(|o| option(&o, &o));
    let half = |name: &str, what: Node| part(name, [what]).grow();
    let facts = row([
        half(
            "Column",
            select(format!("column:{n}"), c.column.to_string(), columns),
        ),
        half(
            "Priority",
            select(format!("priority:{n}"), &t.priority, priorities),
        ),
        half(
            "Owner",
            input(format!("owner:{n}"), &t.owner)
                .prop("placeholder", "Nobody yet")
                .children(owners),
        ),
        half(
            "Due",
            input(format!("due:{n}"), &t.due).prop("placeholder", "YYYY-MM-DD"),
        ),
    ])
    .prop("stack-under", 420)
    .align("start");
    let about = chips(
        "about",
        n,
        &t.about,
        pick_note(format!("link:about:{n}"), "Add a page", "What is it about?")
            .small()
            .icon("plus"),
    );
    let blocked = chips(
        "blocked_by",
        n,
        &t.blocked_by,
        pick_note(
            format!("link:blocked_by:{n}"),
            "Add a task",
            "What has to be done first?",
        )
        .prop("traits", vec![TASK.to_string()])
        .small()
        .icon("plus"),
    );
    let boxes = ticks(&page.body);
    let boxes = (!boxes.is_empty()).then(|| {
        let name = format!("To tick off: {} of {}", c.ticks.0, c.ticks.1);
        let each = |b: crate::board::Tick| {
            let words = lorewright_core::note::plain_links(&b.text);
            checkbox(format!("tick:{}:{n}", b.line), words, b.done)
        };
        part(&name, boxes.into_iter().map(each))
    });
    let said = prose(page);
    let said = (!said.is_empty()).then(|| markdown(said));
    let labels = labels(c);
    let labels = (!labels.is_empty()).then(|| row(labels).prop("wrap", true).gap(4.));
    let holds: Vec<Node> = (board.held_up_by(n))
        .map(|h| note(&h.task.note).prop("text", h.task.name.as_str()))
        .collect();
    let holds = (!t.done && !holds.is_empty())
        .then(|| part("Waiting for this", [row(holds).prop("wrap", true).gap(10.)]));
    let body = (labels.into_iter())
        .chain([facts, part("About", [about]), part("Waits for", [blocked])])
        .chain(holds)
        .chain(boxes)
        .chain(said);
    let finish = match t.done {
        true => button(format!("reopen:{n}"), "Not done after all").icon("rotate-ccw"),
        false => button(format!("finish:{n}"), "Done")
            .style("primary")
            .icon("check"),
    };
    let foot = row([
        button(format!("write:{n}"), "Open the note").icon("file-text"),
        space().grow(),
        button("shut", "Close"),
        finish,
    ]);
    dialog(
        KEY,
        &t.name,
        [scroll("card-body", body).gap(14.).prop("max-height", 460), foot],
    )
    .width(620.)
}

/// Link the task to another note.
pub fn link(cx: &mut Cx, task: &str, field: &str, to: &str) -> Result<(), String> {
    if task == to {
        return Err("A task can't wait for itself.".into());
    }
    let links = write::links(cx.vault, &[to.to_string()]);
    cx.change("change", &format!("{}: {}", named(task), named(to)), |ops| {
        ops.add(task, field, &links)
    })
}

fn unlink(cx: &mut Cx, task: &str, field: &str, from: &str) -> Result<(), String> {
    let vault = cx.vault;
    // As the note has it: by name, by path or with other words shown.
    let same = |item: &String| {
        let to = lorewright_core::note::links(item);
        to.first().is_some_and(|l| {
            matches!(vault.resolve(l), Some(lorewright_core::vault::Target::Note(i)) if vault.notes[i].rel == from)
        })
    };
    let label = format!("{}: not {}", named(task), named(from));
    cx.change("change", &label, |ops| {
        let mut items = ops.note(task)?.values(field);
        items.retain(same);
        ops.remove(task, field, &items)
    })
}

pub fn clicked(key: &str, cx: &mut Cx) -> Then {
    let mut then = Then::Stay;
    let done = match key.split_once(':').unwrap_or((key, "")) {
        ("shut", _) => return Then::Shut,
        ("write", n) => {
            cx.open_as(n, false, true);
            return Then::Shut;
        }
        (what @ ("finish" | "reopen"), n) => {
            let board = Board::read(cx.vault, cx.schema);
            let to = if what == "finish" { board.last() } else { 0 };
            then = Then::Shut;
            (board.card(n)).map_or(Ok(()), |c| shift(cx, &board, c, to, Spot::Usual))
        }
        ("unlink", rest) => match rest
            .split_once(':')
            .and_then(|(f, r)| Some((f, r.split_once('>')?)))
        {
            Some((field, (n, from))) => unlink(cx, n, field, from),
            None => Ok(()),
        },
        _ => {
            cx.same();
            Ok(())
        }
    };
    if let Err(why) = done {
        cx.say_error(why);
    }
    then
}

pub fn changed(key: &str, value: &Value, cx: &mut Cx) {
    let words = match value {
        Value::Text(t) => t.as_str(),
        _ => "",
    };
    let Some((what, n)) = key.split_once(':') else {
        return cx.same();
    };
    let done = match what {
        "column" => {
            let board = Board::read(cx.vault, cx.schema);
            match (board.card(n), words.parse::<usize>()) {
                (Some(c), Ok(to)) if to < board.columns.len() => shift(cx, &board, c, to, Spot::Usual),
                _ => Ok(()),
            }
        }
        "priority" => cx.change("change", &format!("{}: {words}", named(n)), |ops| {
            write::prioritise(ops, n, words)
        }),
        // Leaving a box sends what is in it, changed or not.
        "owner" | "due" => {
            let label = format!("{}: {what} {words}", named(n));
            match Board::read(cx.vault, cx.schema).card(n) {
                Some(c) if words.trim() == if what == "due" { &c.task.due } else { &c.task.owner } => Ok(()),
                Some(_) => cx.change("change", &label, |ops| write::set(ops, n, what, words)),
                None => Ok(()),
            }
        }
        "link" => match n.split_once(':') {
            Some((field, n)) => link(cx, n, field, words),
            None => Ok(()),
        },
        "tick" => match n.split_once(':').and_then(|(l, n)| Some((l.parse().ok()?, n))) {
            Some((line, n)) => {
                let on = matches!(value, Value::Flag(true));
                cx.change("change", &format!("{}: ticked", named(n)), |ops| {
                    write::tick(ops, n, line, on)
                })
            }
            None => Ok(()),
        },
        _ => return cx.same(),
    };
    if let Err(why) = done {
        cx.say_error(why);
    }
}
