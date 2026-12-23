//! `conversations` lists them, and `conversation` reads one, says what everybody learns from it, or
//! starts a new one.

use lorewright_core::fm::{self, as_link};
use lorewright_core::ops::Ops;
use lorewright_plugin::clap::{self, CommandFactory, Parser, Subcommand};
use lorewright_plugin::{Args, Command, CommandCx, Effect, config, find_note};
use serde_json::json;

use crate::hear::{self, Beat, CONVERSATION, Claims, Conversation, Here, Learnt, Line, Person, Told};

type Res = Result<String, String>;

const GROUP: &str = "Conversations";

/// Where new ones go in a vault that has none and doesn't say.
const FOLDER: &str = "Conversations";

pub const RECIPES: &str = "\
lorewright conversation read \"The Memorial Supper\"                  # every line, and who hears it
lorewright conversation read \"The Memorial Supper\" --as \"Wren\"      # only what one of them gets
lorewright conversation learns \"The Memorial Supper\"                # what each knows by the end";

pub fn commands() -> Vec<Command> {
    vec![
        Command::new(
            "conversations",
            "[--with who]: the vault's conversations, and who is in them",
            &list,
        )
        .group(GROUP)
        .args(Args::new(&ListArgs::command)),
        Command::new(
            "conversation",
            "<read|learns|new>: a branching conversation, who hears each line, and what they learn",
            &one,
        )
        .effect(Effect::Writes)
        .group(GROUP)
        .args(Args::new(&OneArgs::command).effects(&[("read", Effect::Reads), ("learns", Effect::Reads)])),
    ]
}

/// The vault's conversations, and who is in them.
#[derive(Parser)]
#[command(
    name = "conversations",
    after_help = "Examples:\n  lorewright conversations\n  lorewright conversations --with \"Tobias Quill\" --json"
)]
struct ListArgs {
    /// Only those this person or group is in.
    #[arg(long, value_name = "who")]
    with: Option<String>,
}

/// Work with one branching conversation.
#[derive(Parser)]
#[command(
    name = "conversation",
    after_help = "Examples:\n  lorewright conversation read \"The Memorial Supper\"\n  lorewright conversation read \"The Memorial Supper\" --as \"Wren Marrin\"\n  lorewright conversation learns \"The Memorial Supper\" --json\n  lorewright conversation new \"The Memorial Supper\" --present \"Tobias Quill\" --listening \"The travellers\""
)]
struct OneArgs {
    #[command(subcommand)]
    action: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Every part: its lines, who hears each, what they give away, and the ways on.
    Read {
        /// The conversation's note.
        note: String,
        /// Only what this one of them sees and hears.
        #[arg(long = "as", value_name = "who")]
        as_: Option<String>,
    },
    /// What everybody has learned by the end, and what they missed.
    Learns {
        /// The conversation's note.
        note: String,
        /// Only this one of them.
        #[arg(long, value_name = "who")]
        who: Option<String>,
    },
    /// Start a conversation: a note with who is there, and an empty first part.
    New {
        /// What to call it.
        title: String,
        /// Somebody who is there; give it again for another.
        #[arg(long, value_name = "who")]
        present: Vec<String>,
        /// Somebody who hears it without the others knowing; give it again for another.
        #[arg(long, value_name = "who")]
        listening: Vec<String>,
        /// Where it takes place.
        #[arg(long, value_name = "place")]
        location: Option<String>,
        /// What the first part is called.
        #[arg(long, value_name = "name", default_value = "Opening")]
        part: String,
    },
}

fn list(cx: &CommandCx, args: &[String]) -> Res {
    let args: ListArgs = cx.parse(args)?;
    let claims = Claims::default();
    let mut found: Vec<Conversation> = hear::all(cx.vault)
        .map(|i| hear::read(&cx.seat(), i, &claims))
        .collect();
    if let Some(who) = &args.with {
        found.retain(|c| person(cx, c, who).is_ok());
    }
    if cx.json {
        let rows: Vec<_> = (found.iter())
            .map(|c| {
                let people: Vec<_> = c.people.iter().map(|p| &p.name).collect();
                json!({"name": c.name, "note": c.note, "location": c.location, "people": people,
                    "parts": c.parts.len(), "lines": lines(c), "endings": endings(c)})
            })
            .collect();
        return Ok(json!({ "conversations": rows }).to_string());
    }
    if found.is_empty() {
        return Ok("No conversations.".into());
    }
    let row = |c: &Conversation| {
        let people: Vec<_> = c.people.iter().map(|p| p.name.as_str()).collect();
        format!("{}  ({}; {})", c.name, size(c), people.join(", "))
    };
    Ok(found.iter().map(row).collect::<Vec<_>>().join("\n"))
}

fn one(cx: &CommandCx, args: &[String]) -> Res {
    let OneArgs { action } = cx.parse(args)?;
    match action {
        Action::Read { note, as_ } => {
            let mut c = talk(cx, &note)?;
            if let Some(who) = &as_ {
                let name = person(cx, &c, who)?.name.clone();
                c = hear::heard_by(&c, &name);
            }
            if cx.json {
                return serde_json::to_string(&c).map_err(|e| e.to_string());
            }
            Ok(script(&c, as_.is_some()))
        }
        Action::Learns { note, who } => {
            let mut c = talk(cx, &note)?;
            if let Some(who) = &who {
                let name = person(cx, &c, who)?.name.clone();
                c.people.retain(|p| p.name == name);
            }
            if cx.json {
                return Ok(json!({"conversation": c.name, "people": c.people}).to_string());
            }
            if c.people.is_empty() {
                return Ok(format!("Nobody is in {} yet.", c.name));
            }
            Ok(c.people.iter().map(learned).collect::<Vec<_>>().join("\n"))
        }
        Action::New {
            title,
            present,
            listening,
            location,
            part,
        } => cx.report_change(&format!("new conversation: {title}"), |ops| {
            start(ops, &title, &present, &listening, location.as_deref(), &part)
        }),
    }
}

/// The conversation in the note called this.
fn talk(cx: &CommandCx, name: &str) -> Result<Conversation, String> {
    let i = cx.find(name)?;
    if !cx.vault.notes[i].is_a(CONVERSATION) {
        return Err(format!("'{name}' is a note, but not a conversation"));
    }
    Ok(hear::read(&cx.seat(), i, &Claims::of(&cx.seat())))
}

/// One of a conversation's people, by their name, their note's other names, or part of the name.
fn person<'a>(cx: &CommandCx, c: &'a Conversation, who: &str) -> Result<&'a Person, String> {
    let note = cx.find(who).ok().map(|i| &cx.vault.notes[i].rel);
    if let Some(p) = (c.people.iter())
        .find(|p| p.name.eq_ignore_ascii_case(who.trim()) || (note.is_some() && p.note.as_ref() == note))
    {
        return Ok(p);
    }
    let like = |p: &&Person| {
        p.name
            .split_whitespace()
            .any(|w| w.eq_ignore_ascii_case(who.trim()))
    };
    let mut found = c.people.iter().filter(like);
    match (found.next(), found.next()) {
        (Some(p), None) => Ok(p),
        _ => {
            let all: Vec<_> = c.people.iter().map(|p| p.name.as_str()).collect();
            Err(format!(
                "'{who}' is nobody in {}: it has {}",
                c.name,
                all.join(", ")
            ))
        }
    }
}

/// Somebody or somewhere, as a link when the vault has a note for them.
fn named(ops: &Ops, name: &str) -> String {
    match find_note(ops.vault(), name) {
        Ok(i) => as_link(&ops.vault().notes[i].stem),
        Err(_) => name.trim().to_string(),
    }
}

/// Put somebody in a list of links. A cook with no note is only a name there: a link would be a broken one.
fn put(ops: &mut Ops, note: &str, field: &str, name: &str) -> Result<(), String> {
    let name = named(ops, name);
    if name.starts_with("[[") {
        return ops.add(note, field, &[name]);
    }
    if let Some(text) = fm::add_item(&ops.text(note)?, field, &name) {
        ops.tx_mut().write(note, text);
    }
    Ok(())
}

fn start(
    ops: &mut Ops,
    title: &str,
    present: &[String],
    listening: &[String],
    location: Option<&str>,
    part: &str,
) -> Result<(), String> {
    let set = config::of(crate::ID).text("folder").unwrap_or_default();
    let usual = ops.usual_folder(CONVERSATION);
    let folder = [set.as_str(), &usual, FOLDER]
        .into_iter()
        .find(|f| !f.trim().is_empty())
        .unwrap_or(FOLDER);
    let typed = ops.schema().is_some_and(|s| s.traits.contains_key(CONVERSATION));
    let traits = if typed {
        vec![CONVERSATION.to_string()]
    } else {
        Vec::new()
    };
    let note = ops.create(&traits, title, folder, &[])?;
    if !typed {
        ops.add(&note, "components", &[CONVERSATION.into()])?;
    }
    for (field, who) in [("present", present), ("listening", listening)] {
        for name in who {
            put(ops, &note, field, name)?;
        }
    }
    if let Some(place) = location {
        let place = named(ops, place);
        ops.set(&note, "location", [place])?;
    }
    if config::of(crate::ID).flag("private") {
        ops.set(&note, "publish", ["false"])?;
    }
    let title = &ops.note(&note)?.stem;
    ops.set_body(&note, &format!("# {title}\n\n## {}\n\n", part.trim()))
}

fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

fn lines(c: &Conversation) -> usize {
    let steps = c.parts.iter().flat_map(|p| &p.steps);
    steps.filter(|s| matches!(s, Beat::Line(_))).count()
}

fn endings(c: &Conversation) -> usize {
    let ends = |p: &&hear::Part| p.reached && !p.ways.iter().any(|w| w.to.is_some());
    c.parts.iter().filter(ends).count()
}

fn size(c: &Conversation) -> String {
    let (parts, lines) = (count(c.parts.len(), "part"), count(lines(c), "line"));
    format!("{parts}, {lines}, {}", count(endings(c), "ending"))
}

fn who(h: &Here) -> String {
    let marks: Vec<&str> = [(h.hidden, "hidden"), (h.sometimes, "if there")]
        .into_iter()
        .filter_map(|(on, word)| on.then_some(word))
        .collect();
    match marks.is_empty() {
        true => h.name.clone(),
        false => format!("{} ({})", h.name, marks.join(", ")),
    }
}

fn everyone(list: &[Here]) -> String {
    match list.is_empty() {
        true => "nobody".into(),
        false => list.iter().map(who).collect::<Vec<_>>().join(", "),
    }
}

fn told(t: &Told) -> String {
    match t.case.is_empty() {
        true => t.says.clone(),
        false => format!("{} ({})", t.says, t.case),
    }
}

/// The whole conversation as text. `heard`: as one of its people gets it, who isn't told who else hears.
fn script(c: &Conversation, heard: bool) -> String {
    let mut out = format!("{}: {}\n", c.name, size(c));
    if !c.location.is_empty() {
        out.push_str(&format!("at {}\n", c.location));
    }
    for part in &c.parts {
        out.push_str(&format!("\n## {}\n", part.name));
        out.push_str(&match part.reached {
            true => format!("there: {}\n", everyone(&part.here)),
            false => "nothing leads here\n".into(),
        });
        for step in &part.steps {
            match step {
                Beat::Text { text } => out.push_str(&format!("{text}\n")),
                Beat::Enters { who } => out.push_str(&format!("+ {} enters\n", who.join(", "))),
                Beat::Listens { who } => out.push_str(&format!("+ {} listens in secret\n", who.join(", "))),
                Beat::Leaves { who } => out.push_str(&format!("- {} leaves\n", who.join(", "))),
                Beat::Line(l) => out.push_str(&line(l, heard)),
            }
        }
        for w in &part.ways {
            let to = match (&w.to, &w.note) {
                (Some(to), _) | (None, Some(to)) => to,
                (None, None) => "nowhere",
            };
            out.push_str(&match w.label == to {
                true => format!("-> {to}\n"),
                false => format!("-> {}: {to}\n", w.label),
            });
        }
    }
    out.trim_end().to_string()
}

fn line(l: &Line, heard: bool) -> String {
    let how = match l.how.is_empty() {
        true => String::new(),
        false => format!(" ({})", l.how),
    };
    if l.text.is_empty() && heard {
        return format!("{}{how}: [too quiet to hear]\n", l.speaker);
    }
    let mut out = format!("{}{how}: {}\n", l.speaker, l.text.replace('\n', "\n  "));
    if !l.tells.is_empty() {
        let tells: Vec<String> = l.tells.iter().map(told).collect();
        out.push_str(&format!("  tells: {}\n", tells.join("; ")));
    }
    // Who hears it is worth a line only when it isn't simply everybody there.
    if !heard && !l.missed_by.is_empty() {
        out.push_str(&format!(
            "  heard by {}; not by {}\n",
            everyone(&l.heard_by),
            l.missed_by.join(", ")
        ));
    }
    out
}

fn learnt(l: &Learnt) -> String {
    let from: Vec<String> = (l.from.iter())
        .map(|s| format!("{} in '{}'", s.speaker, s.part))
        .collect();
    let mut notes = vec![format!("from {}", from.join(", "))];
    if l.sometimes {
        notes.push("not on every way".into());
    }
    if let Some(already) = &l.already {
        let already = match already.as_str() {
            "believes" => "already believes it",
            "doubts" => "already doubts it",
            _ => "already knows it's false",
        };
        notes.push(match &l.via {
            Some(group) => format!("{already}, as {group} does"),
            None => already.into(),
        });
    }
    format!("{}: {}", told(&l.told), notes.join("; "))
}

fn learned(p: &Person) -> String {
    let mut out = format!("{}\n", p.name);
    for l in &p.learns {
        out.push_str(&format!("  learns {}\n", learnt(l)));
    }
    for t in &p.tells {
        out.push_str(&format!("  tells {}\n", told(t)));
    }
    for t in &p.misses {
        out.push_str(&format!("  misses {}\n", told(t)));
    }
    if p.learns.is_empty() && p.tells.is_empty() && p.misses.is_empty() {
        out.push_str("  learns nothing\n");
    }
    out
}
