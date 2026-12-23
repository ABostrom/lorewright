//! `whiteboards` lists them, and `whiteboard` reads one, starts one, and puts cards and arrows on it.

use lorewright_plugin::clap::{self, CommandFactory, Parser, Subcommand};
use lorewright_plugin::{Args, Command, CommandCx, Effect};
use serde_json::json;

use crate::canvas::{Board, Kind, Obj, Rect, colour};
use crate::draw::title;
use crate::files::{self, Leads, leads};
use lorewright_parts::count;

use crate::{CARD, GROUP, NOTE};

type Res = Result<String, String>;

const HEADING: &str = "Whiteboard";

pub const RECIPES: &str = "\
lorewright whiteboard read \"The next chapter\"                         # its cards, groups and arrows, as text
lorewright whiteboard add \"The next chapter\" --note \"Tobias Quill\"        # put a note on it, where there is room
lorewright whiteboard join \"The next chapter\" \"Tobias Quill\" \"Mill\" --label \"owns\"   # draw an arrow";

pub fn commands() -> Vec<Command> {
    vec![
        Command::new(
            "whiteboards",
            "[--with note]: the vault's whiteboards (.canvas files), and what is on them",
            &list,
        )
        .group(HEADING)
        .args(Args::new(&ListArgs::command)),
        Command::new(
            "whiteboard",
            "<read|new|add|join|remove>: a whiteboard's cards, groups and arrows",
            &one,
        )
        .effect(Effect::Writes)
        .group(HEADING)
        .args(Args::new(&OneArgs::command).effects(&[("read", Effect::Reads)])),
    ]
}

/// The vault's whiteboards, and what is on them.
#[derive(Parser)]
#[command(
    name = "whiteboards",
    after_help = "Examples:\n  lorewright whiteboards\n  lorewright whiteboards --with \"Tobias Quill\" --json"
)]
struct ListArgs {
    /// Only those this note is on.
    #[arg(long, value_name = "note")]
    with: Option<String>,
}

/// Work with one whiteboard. A card is named by its id, its note, or how its text begins.
#[derive(Parser)]
#[command(
    name = "whiteboard",
    after_help = "Examples:\n  lorewright whiteboard read \"The next chapter\"\n  lorewright whiteboard new \"The next chapter\"\n  lorewright whiteboard add \"The next chapter\" --note \"Tobias Quill\"\n  lorewright whiteboard add \"The next chapter\" --text \"Who has the key?\" --colour yellow --group \"To settle\"\n  lorewright whiteboard join \"The next chapter\" \"Tobias Quill\" \"Who has the key?\" --label \"asks\"\n  lorewright whiteboard remove \"The next chapter\" \"Who has the key?\""
)]
struct OneArgs {
    #[command(subcommand)]
    action: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Its groups with the cards in them, and its arrows.
    Read {
        /// The board's name.
        board: String,
    },
    /// Start an empty board.
    New {
        /// What to call it.
        name: String,
    },
    /// Put a card on it: a note, words, a web page, or an empty group.
    Add {
        /// The board's name.
        board: String,
        /// A card that shows this note.
        #[arg(long, value_name = "note")]
        note: Option<String>,
        /// A card with these words, as Markdown.
        #[arg(long, value_name = "words")]
        text: Option<String>,
        /// A card for a web page.
        #[arg(long, value_name = "address")]
        url: Option<String>,
        /// A new group, called this.
        #[arg(long, value_name = "name")]
        area: Option<String>,
        /// Put it in this group, which grows to hold it.
        #[arg(long, value_name = "name")]
        group: Option<String>,
        /// red, orange, yellow, green, cyan, purple or one like #6fb36f.
        #[arg(long, value_name = "colour")]
        colour: Option<String>,
        /// Where its top left corner goes, as x,y; without it, where there is room.
        #[arg(long, value_name = "x,y", allow_hyphen_values = true)]
        at: Option<String>,
    },
    /// Draw an arrow from one card to another, or say something else on the one there is.
    Join {
        /// The board's name.
        board: String,
        /// The card it starts from.
        from: String,
        /// The card it points to.
        to: String,
        /// What it says.
        #[arg(long, value_name = "words")]
        label: Option<String>,
        /// red, orange, yellow, green, cyan, purple or one like #6fb36f.
        #[arg(long, value_name = "colour")]
        colour: Option<String>,
    },
    /// Take a card off, with its arrows. A note it shows stays in the vault, and so do the cards in a group.
    Remove {
        /// The board's name.
        board: String,
        /// The card, the group or the arrow's id.
        card: String,
    },
}

fn list(cx: &CommandCx, args: &[String]) -> Res {
    let args: ListArgs = cx.parse(args)?;
    let with = args.with.as_deref().map(|n| cx.find(n)).transpose()?;
    let mut found = Vec::new();
    for path in files::boards(cx.vault) {
        match files::read(cx.vault, &path) {
            Ok((_, b)) if with.is_none_or(|i| b.cards().any(|n| shows(cx, n) == Some(i))) => {
                found.push((path, b));
            }
            Ok(_) => {}
            Err(why) => cx.warn(why),
        }
    }
    if cx.json {
        let rows: Vec<_> = (found.iter())
            .map(|(path, b)| {
                json!({"name": files::name(path), "file": path, "cards": b.cards().count(),
                    "groups": b.groups().count(), "arrows": b.edges.len()})
            })
            .collect();
        return Ok(json!({ "whiteboards": rows }).to_string());
    }
    if found.is_empty() {
        return Ok("No whiteboards.".into());
    }
    let row = |(path, b): &(String, Board)| {
        let (cards, arrows) = (b.cards().count(), b.edges.len());
        format!(
            "{}  ({}, {}; {path})",
            files::name(path),
            count(cards, "card"),
            count(arrows, "arrow")
        )
    };
    Ok(found.iter().map(row).collect::<Vec<_>>().join("\n"))
}

/// The note a card shows.
fn shows(cx: &CommandCx, n: &Obj) -> Option<usize> {
    match n.kind() {
        Kind::File(f, _) => match leads(cx.vault, f) {
            Leads::Note(i) => Some(i),
            _ => None,
        },
        _ => None,
    }
}

/// The board of this name, by its path.
fn board(cx: &CommandCx, said: &str) -> Result<(String, Board), String> {
    let all = files::boards(cx.vault);
    let bare = said.trim().trim_end_matches(files::EXTENSION);
    let mut named = all.iter().filter(|p| {
        let path = p.trim_end_matches(files::EXTENSION);
        path.eq_ignore_ascii_case(bare) || files::name(p).eq_ignore_ascii_case(bare)
    });
    match (named.next(), named.next()) {
        (Some(path), None) => {
            let (_, b) = files::read(cx.vault, path)?;
            Ok((path.clone(), b))
        }
        (Some(a), Some(b)) => Err(format!("two boards are called '{bare}': say {a} or {b}")),
        _ => {
            let names: Vec<&str> = all.iter().map(|p| files::name(p)).collect();
            let near = lorewright_core::vault::closest(bare, names.iter().copied());
            Err(match near {
                Some(n) => format!("no board called '{bare}': did you mean {n}?"),
                None => format!("no board called '{bare}'"),
            })
        }
    }
}

/// The card or group somebody means.
fn find(cx: &CommandCx, b: &Board, said: &str) -> Result<String, String> {
    let want = said.trim().to_lowercase();
    if let Some(n) = b.node(said.trim()) {
        return Ok(n.id().into());
    }
    let note = cx.find(said).ok();
    let called = |n: &Obj| {
        let text = match n.kind() {
            Kind::Text(t) => t.to_lowercase(),
            _ => title(cx.vault, n).to_lowercase(),
        };
        (
            text.trim() == want,
            !want.is_empty() && text.trim().starts_with(&want),
        )
    };
    // The best way of being meant that anything is: its note, all its words, how they begin.
    let ways: [&dyn Fn(&Obj) -> bool; 3] = [
        &|n| note.is_some() && shows(cx, n) == note,
        &|n| called(n).0,
        &|n| called(n).1,
    ];
    for way in ways {
        let found: Vec<&Obj> = b.nodes.iter().filter(|n| way(n)).collect();
        match found.as_slice() {
            [] => {}
            [one] => return Ok(one.id().into()),
            many => {
                let ids: Vec<&str> = many.iter().map(|n| n.id()).collect();
                return Err(format!(
                    "{} cards are '{said}': say which by id, {}",
                    many.len(),
                    ids.join(" or ")
                ));
            }
        }
    }
    Err(format!("no card is '{said}' on this board"))
}

fn one(cx: &CommandCx, args: &[String]) -> Res {
    let OneArgs { action } = cx.parse(args)?;
    match action {
        Action::Read { board: name } => {
            let (path, b) = board(cx, &name)?;
            Ok(if cx.json {
                as_json(cx, &path, &b)
            } else {
                as_text(cx, &path, &b)
            })
        }
        Action::New { name } => {
            let path = files::new_path(cx.vault, &name)?;
            write(
                cx,
                &format!("new board: {name}"),
                &path,
                &Board::default(),
                format!("made {path}"),
            )
        }
        Action::Add {
            board: name,
            note,
            text,
            url,
            area,
            group,
            colour: hue,
            at,
        } => {
            let (path, mut b) = board(cx, &name)?;
            // Checked here, since a package's manifest has no way to say that one of them is needed.
            let (type_, what, size) = match (note, text, url, area) {
                (Some(n), None, None, None) => {
                    let rel = &cx.vault.notes[cx.find(&n)?].rel;
                    ("file", files::path_for(cx.vault, &b, rel), NOTE)
                }
                (None, Some(t), None, None) => {
                    let tall = tall(&t);
                    ("text", t, (CARD.0, tall))
                }
                (None, None, Some(u), None) => ("link", u, CARD),
                (None, None, None, Some(a)) => ("group", a, GROUP),
                _ => {
                    return Err(
                        "say what goes on the card with one of --note, --text, --url and --area".into(),
                    );
                }
            };
            let hue = hue.as_deref().map(colour).transpose()?;
            let at = at.as_deref().map(point).transpose()?;
            let group = group.map(|g| find(cx, &b, &g)).transpose()?;
            let id = place(&mut b, type_, &what, size, at, group.as_deref())?;
            if let (Some(hue), Some(n)) = (&hue, b.node_mut(&id)) {
                n.say("color", hue);
            }
            let made = b.node(&id).map(|n| title(cx.vault, n)).unwrap_or_default();
            write(
                cx,
                "new card",
                &path,
                &b,
                format!("{made} is on {} as {id}", files::name(&path)),
            )
        }
        Action::Join {
            board: name,
            from,
            to,
            label,
            colour: hue,
        } => {
            let (path, mut b) = board(cx, &name)?;
            let (from, to) = (find(cx, &b, &from)?, find(cx, &b, &to)?);
            let id = b
                .join(&from, &to, None)
                .ok_or("a card can't be joined to itself")?;
            let hue = hue.as_deref().map(colour).transpose()?;
            if let Some(e) = b.edge_mut(&id) {
                if let Some(label) = &label {
                    e.say("label", label.trim());
                }
                if let Some(hue) = &hue {
                    e.say("color", hue);
                }
            }
            let said = b.edge(&id).map(|e| arrow(cx, &b, e)).unwrap_or_default();
            write(cx, "arrow", &path, &b, said)
        }
        Action::Remove { board: name, card } => {
            let (path, mut b) = board(cx, &name)?;
            let id = match b.edge(card.trim()) {
                Some(e) => e.id().to_string(),
                None => find(cx, &b, &card)?,
            };
            let gone = b.node(&id).map_or("an arrow".into(), |n| title(cx.vault, n));
            b.remove(&[id]);
            let said = format!("took {gone} off {}", files::name(&path));
            write(cx, "taken off", &path, &b, said)
        }
    }
}

fn write(cx: &CommandCx, label: &str, path: &str, b: &Board, said: String) -> Res {
    cx.report_change(&format!("{}: {label}", files::name(path)), |ops| {
        ops.tx_mut().write(path, b.write());
        ops.log.push(said);
        Ok(())
    })
}

/// How tall a card is to show all of its words, within reason.
fn tall(words: &str) -> f64 {
    let lines = lorewright_drawing::text::wrap(words, 13.5, CARD.0 - 24.).len();
    let need = lines as f64 * 13.5 * lorewright_drawing::text::LINE + 26.;
    ((need / 10.).ceil() * 10.).clamp(60., 400.)
}

fn point(said: &str) -> Result<(f64, f64), String> {
    let parts: Vec<f64> = said.split(',').filter_map(|n| n.trim().parse().ok()).collect();
    match parts.as_slice() {
        [x, y] if x.is_finite() && y.is_finite() => Ok((*x, *y)),
        _ => Err(format!("'{said}' is no place: say it as x,y, such as 100,-40")),
    }
}

/// Add a card where it was asked for, in a group, or under what is there.
fn place(
    b: &mut Board,
    type_: &str,
    what: &str,
    (w, h): (f64, f64),
    at: Option<(f64, f64)>,
    group: Option<&str>,
) -> Result<String, String> {
    if let Some((x, y)) = at {
        return Ok(b.add(type_, what, Rect::new(x, y, w, h)));
    }
    let Some(group) = group else {
        // A group has nothing round it, so it goes under everything, and a card beside the first ones.
        let all = b.bounds();
        let r = match (type_, all) {
            (_, None) => Rect::new(0., 0., w, h),
            ("group", Some(all)) => Rect::new(all.x, all.bottom() + 40., w, h),
            (_, Some(all)) => {
                let last = b.cards().last().map_or(all, Obj::rect);
                let next = b.room(Rect::new(last.x, last.y, w, h));
                let in_a_group = b.groups().any(|g| g.rect().touches(&next));
                match in_a_group {
                    true => Rect::new(all.x, all.bottom() + 40., w, h),
                    false => next,
                }
            }
        };
        return Ok(b.add(type_, what, r));
    };
    let of = b
        .node(group)
        .filter(|n| n.is_group())
        .ok_or("that is a card, not a group")?;
    let r = of.rect();
    // Across the group in rows, and down past its edge when it is full.
    let (left, top) = (r.x + 20., r.y + 40.);
    let taken: Vec<Rect> = b.cards().map(|n| n.rect().grown(19.)).collect();
    let across = (((r.w - 20.) / (w + 20.)).floor() as usize).max(1);
    let mut y = top;
    let spot = loop {
        let row = (0..across).map(|i| Rect::new(left + i as f64 * (w + 20.), y, w, h));
        if let Some(free) = row.into_iter().find(|c| !taken.iter().any(|t| t.touches(c))) {
            break free;
        }
        y += 20.;
    };
    let grown = Rect::new(
        r.x,
        r.y,
        r.w.max(spot.right() + 20. - r.x),
        r.h.max(spot.bottom() + 20. - r.y),
    );
    if let Some(g) = b.node_mut(group) {
        g.put(grown);
    }
    Ok(b.add(type_, what, spot))
}

/// The group a card is in: the smallest that holds it.
fn home<'a>(b: &'a Board, n: &Obj) -> Option<&'a Obj> {
    let size = |g: &Obj| g.rect().w * g.rect().h;
    b.groups()
        .filter(|g| g.id() != n.id() && g.rect().holds(&n.rect()))
        .min_by(|a, b| size(a).total_cmp(&size(b)))
}

fn arrow(cx: &CommandCx, b: &Board, e: &Obj) -> String {
    let name = |id| b.node(id).map_or("nothing".into(), |n| title(cx.vault, n));
    let mark = match e.heads() {
        (false, true) => "->",
        (true, false) => "<-",
        (true, true) => "<->",
        _ => "--",
    };
    let said = match e.text("label") {
        "" => String::new(),
        l => format!(": {}", l.replace('\n', " ")),
    };
    format!("{} {mark} {}{said}", name(e.from()), name(e.to()))
}

fn as_text(cx: &CommandCx, path: &str, b: &Board) -> String {
    let mut out = vec![format!(
        "{} ({}, {}; {path})",
        files::name(path),
        count(b.cards().count(), "card"),
        count(b.edges.len(), "arrow")
    )];
    let line = |n: &Obj| {
        let what = match n.kind() {
            Kind::Text(t) => t.trim().replace('\n', "\n    "),
            Kind::File(..) => match shows(cx, n) {
                Some(i) => format!("[[{}]]", cx.vault.notes[i].stem),
                None => title(cx.vault, n),
            },
            Kind::Link(url) => url.to_string(),
            _ => title(cx.vault, n),
        };
        format!("- {what}  ({})", n.id())
    };
    let homes: Vec<(Option<&str>, &Obj)> = b.cards().map(|n| (home(b, n).map(Obj::id), n)).collect();
    let mut under = |title: String, id: Option<&str>| {
        let cards: Vec<String> = homes
            .iter()
            .filter(|(h, _)| *h == id)
            .map(|(_, n)| line(n))
            .collect();
        if id.is_some() || !cards.is_empty() {
            out.push(format!("\n{title}"));
            out.extend(cards);
        }
    };
    let grouped = b.groups().next().is_some();
    for g in b.groups() {
        let inside = home(b, g)
            .map(|o| format!(", in {}", title(cx.vault, o)))
            .unwrap_or_default();
        under(
            format!("{}{inside}  ({})", title(cx.vault, g), g.id()),
            Some(g.id()),
        );
    }
    under(if grouped { "In no group" } else { "Cards" }.into(), None);
    if !b.edges.is_empty() {
        out.push("\nArrows".into());
        out.extend(
            b.edges
                .iter()
                .map(|e| format!("- {}  ({})", arrow(cx, b, e), e.id())),
        );
    }
    out.join("\n")
}

fn as_json(cx: &CommandCx, path: &str, b: &Board) -> String {
    let card = |n: &Obj| {
        let r = n.rect();
        let mut o = json!({"id": n.id(), "kind": n.text("type"), "title": title(cx.vault, n),
            "at": [r.x, r.y, r.w, r.h]});
        if let Some(i) = shows(cx, n) {
            o["note"] = cx.vault.notes[i].rel.as_str().into();
        }
        if let Some(g) = home(b, n) {
            o["group"] = g.id().into();
        }
        for (key, value) in [
            ("text", n.text("text")),
            ("url", n.text("url")),
            ("colour", n.text("color")),
        ] {
            if !value.is_empty() {
                o[key] = value.into();
            }
        }
        o
    };
    let cards: Vec<_> = b.cards().map(card).collect();
    let groups: Vec<_> = b.groups().map(card).collect();
    let arrows: Vec<_> = (b.edges.iter())
        .map(|e| json!({"id": e.id(), "from": e.from(), "to": e.to(), "label": e.text("label")}))
        .collect();
    json!({"name": files::name(path), "file": path, "cards": cards, "groups": groups, "arrows": arrows})
        .to_string()
}
