//! What stands beside the board: what is chosen on it, and what can be changed about it.

use lorewright_core::Vault;
use lorewright_core::note::{opening, shorten};
use lorewright_panel::{
    Node, button, choice, column, heading, icon_button, input, markdown, option, row, scroll, space, text,
};

use crate::canvas::{Board, COLOURS, Kind, Obj};
use crate::count;
use crate::draw::title;
use crate::files::{Leads, leads};

/// What is being named, in place of what is chosen.
#[derive(Clone, Debug, PartialEq)]
pub enum Form {
    New { name: String },
    Rename { name: String },
}

fn small(t: impl Into<String>) -> Node {
    text(t).small().muted()
}

fn section(t: &str) -> Node {
    text(t).style("strong").muted().prop("pad-y", 5)
}

fn head(title: &str, more: Option<Node>) -> Node {
    let name = heading(3, title).prop("lines", 2).grow();
    row([name]
        .into_iter()
        .chain(more)
        .chain([icon_button("shut", "x", "Close").small()]))
}

fn frame(key: String, children: Vec<Node>) -> Node {
    // The key has what is chosen, so that something else starts at the top.
    scroll(&key, children).pad(12.).gap(6.).width(300.)
}

pub fn form(of: &Form, wrong: Option<&str>) -> Node {
    let (title, name, does) = match of {
        Form::New { name } => ("New board", name, "Start"),
        Form::Rename { name } => ("Rename the board", name, "Rename"),
    };
    let mut col = vec![
        heading(3, title),
        small("What to call it"),
        input("form:name", name)
            .prop("live", true)
            .prop("placeholder", "e.g. The next chapter"),
    ];
    col.extend(wrong.map(|w| text(w).small().colour("danger")));
    col.push(row([
        space().grow(),
        button("cancel", "Cancel").small(),
        button("name", does)
            .small()
            .style("primary")
            .prop("enter", true)
            .disabled(name.trim().is_empty()),
    ]));
    frame("side:form".into(), col)
}

/// The colours as squares to click, the one it has with a line round it.
fn colours(now: Option<&str>) -> Vec<Node> {
    let square = |key: &str, name: &str, fill: &str| {
        let on = now == Some(key);
        row([])
            .key(format!("colour:{key}"))
            .width(22.)
            .height(22.)
            .background(fill)
            .prop("rounded", 4)
            .prop("border", if on { "text" } else { "border" })
            .prop("clicks", true)
            .tip(name)
    };
    let all = [square("", "No colour", "background")]
        .into_iter()
        .chain(COLOURS.iter().map(|(n, name, hex)| square(n, name, hex)));
    vec![section("Colour"), row(all).gap(6.)]
}

fn off(what: &str) -> Vec<Node> {
    let away = button("remove", what)
        .small()
        .icon("trash")
        .tip("Also with the Delete key. Undo brings it back");
    vec![space().height(4.), row([away])]
}

/// A name that goes to another card on the board when it is clicked.
fn go(vault: &Vault, part: &str, n: &Obj) -> Node {
    button(format!("go:{part}:{}", n.id()), title(vault, n))
        .style("link")
        .small()
}

pub fn about(vault: &Vault, board: &Board, chosen: &[String]) -> Option<Node> {
    match chosen {
        [] => None,
        [one] => match (board.node(one), board.edge(one)) {
            (Some(n), _) => Some(card(vault, board, n)),
            (_, Some(e)) => Some(arrow(vault, board, e)),
            _ => None,
        },
        many => Some(several(board, many)),
    }
}

fn several(board: &Board, ids: &[String]) -> Node {
    let cards = ids.iter().filter(|id| board.node(id).is_some()).count();
    let mut colour = ids
        .iter()
        .filter_map(|id| board.node(id).or_else(|| board.edge(id)))
        .map(|o| o.text("color"));
    let first = colour.next();
    let same = first.filter(|f| colour.all(|c| c == *f));
    let mut col = vec![head(&format!("{} chosen", ids.len()), None)];
    col.push(small("Drag one of them to move them all"));
    col.extend(colours(same));
    if cards > 0 {
        col.push(section("Group"));
        col.push(row([button("group", "Put a group round them").small()]));
    }
    col.extend(off("Take them off the board"));
    frame("side:many".into(), col)
}

fn card(vault: &Vault, board: &Board, n: &Obj) -> Node {
    let id = n.id();
    let lines = |key: &str, value: &str| {
        input(format!("{key}:{id}"), value)
            .prop("mode", "lines")
            .prop("live", true)
    };
    let mut col = match n.kind() {
        Kind::Text(t) => vec![
            head("Card", None),
            lines("text", t).prop("placeholder", "Write something"),
            row([button("into-note", "Make it a note")
                .small()
                .icon("file-plus")
                .disabled(t.trim().is_empty())
                .tip("A note called what its first line says, with the rest as its text")]),
        ],
        Kind::Group(name) => vec![
            head("Group", None),
            input(format!("label:{id}"), name)
                .prop("live", true)
                .prop("placeholder", "What it is called"),
            small(match board.inside(id).len() {
                0 => "Nothing is in it yet. Drag cards on to it".into(),
                n => format!(
                    "{} in it. Dragged by its name or its edge, it takes them along",
                    count(n, "card")
                ),
            }),
        ],
        Kind::Link(url) => vec![
            head(crate::draw::site(url), Some(button("open", "Open").small())),
            input(format!("url:{id}"), url).prop("placeholder", "https://"),
        ],
        Kind::File(file, _) => match leads(vault, file) {
            Leads::Note(i) => {
                let of = &vault.notes[i];
                let folder = of.rel.rsplit_once('/').map(|(f, _)| f.to_string());
                let what: Vec<String> = (of.traits.first().cloned().into_iter()).chain(folder).collect();
                let opens = opening(&of.body, None);
                let mut col = vec![
                    head(&of.stem, Some(button("open", "Open note").small())),
                    small(what.join(" · ")),
                ];
                if !opens.is_empty() {
                    col.push(markdown(shorten(&opens, 300)));
                }
                col
            }
            Leads::File(path) => vec![
                head(
                    path.rsplit('/').next().unwrap_or(&path),
                    Some(button("open", "Open").small()),
                ),
                small(path.as_str()),
            ],
            Leads::Nowhere => vec![
                head(
                    file.rsplit('/').next().unwrap_or(file).trim_end_matches(".md"),
                    None,
                ),
                small(format!("{file} isn't in the vault")),
            ],
        },
        Kind::Other(kind) => vec![
            head("Card", None),
            small(format!(
                "A card of the kind '{kind}', which Lorewright can't show. It is kept as it is"
            )),
        ],
    };
    col.extend(colours(Some(n.text("color"))));

    let mut arrows = Vec::new();
    for e in &board.edges {
        let (word, other) = match (e.from() == id, e.to() == id) {
            (true, _) => ("To", e.to()),
            (_, true) => ("From", e.from()),
            _ => continue,
        };
        let Some(other) = board.node(other) else { continue };
        arrows.push(
            column([
                row([
                    small(word),
                    go(vault, e.id(), other),
                    space().grow(),
                    icon_button(format!("cut:{}", e.id()), "x", "Take this arrow off").small(),
                ]),
                input(format!("label:{}", e.id()), e.text("label"))
                    .prop("small", true)
                    .prop("live", true)
                    .prop("placeholder", "What it says"),
            ])
            .gap(2.),
        );
    }
    if !arrows.is_empty() {
        col.push(section("Arrows"));
        col.extend(arrows);
    }

    let linked = linked(vault, board, n);
    if !linked.is_empty() {
        col.push(section("Linked, and on this board"));
        col.extend(linked.into_iter().map(|(other, _)| {
            row([
                go(vault, "linked", other),
                space().grow(),
                button(format!("join:{}", other.id()), "Draw the arrow").small(),
            ])
        }));
    }
    col.extend(off("Take it off the board"));
    frame(format!("side:{id}"), col)
}

/// The notes on the board that this card's note links to or that link to it, with no arrow between them yet,
/// and whether the link comes from the other one.
pub fn linked<'a>(vault: &Vault, board: &'a Board, n: &Obj) -> Vec<(&'a Obj, bool)> {
    let note = |o: &Obj| match o.kind() {
        Kind::File(f, _) => match leads(vault, f) {
            Leads::Note(i) => Some(i),
            _ => None,
        },
        _ => None,
    };
    let Some(me) = note(n) else { return Vec::new() };
    let to = |from: usize| {
        let mut out = std::collections::BTreeSet::new();
        vault.each_linked(from, |i| {
            out.insert(i);
        });
        out
    };
    let mine = to(me);
    let joined = |o: &Obj| {
        let ends =
            |e: &Obj| (e.from() == n.id() && e.to() == o.id()) || (e.to() == n.id() && e.from() == o.id());
        board.edges.iter().any(ends)
    };
    board
        .cards()
        .filter(|o| o.id() != n.id() && !joined(o))
        .filter_map(|o| {
            let other = note(o).filter(|&other| other != me)?;
            match mine.contains(&other) {
                true => Some((o, false)),
                false => to(other).contains(&me).then_some((o, true)),
            }
        })
        .collect()
}

fn arrow(vault: &Vault, board: &Board, e: &Obj) -> Node {
    let id = e.id();
    let mut col = vec![
        head("Arrow", None),
        input(format!("label:{id}"), e.text("label"))
            .prop("live", true)
            .prop("placeholder", "What it says"),
    ];
    for (word, end) in [("From", e.from()), ("To", e.to())] {
        if let Some(n) = board.node(end) {
            col.push(row([small(word), go(vault, word, n)]));
        }
    }
    let heads = match e.heads() {
        (false, false) => "none",
        (true, true) => "both",
        _ => "one",
    };
    col.push(section("Heads"));
    col.push(row([
        choice(
            "heads",
            heads,
            [
                option("none", "None"),
                option("one", "One"),
                option("both", "Both"),
            ],
        )
        .prop("small", true),
        button("turn", "Turn it round").small(),
    ]));
    col.extend(colours(Some(e.text("color"))));
    col.extend(off("Take it off the board"));
    frame(format!("side:{id}"), col)
}
