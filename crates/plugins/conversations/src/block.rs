//! A conversation inside a note: a ` ```conversation ` block. It is written as a table's block is
//! (`lorewright-note-block`):
//!
//! ````markdown
//! ```conversation
//! note: The Memorial Supper
//! as: Wren
//! ```
//! ````

use std::collections::BTreeSet;

use lorewright_core::note::links;
use lorewright_core::vault::Target;
use lorewright_core::{Note, Vault};
use lorewright_drawing::{NOTE, still};
use lorewright_fields::name_in_link;
use lorewright_note_block::Spec;
use lorewright_plugin::contract::Seat;

use crate::board::{Board, Look, Spot, Unseen, heard, short_names, told};
use crate::cli::size;
use crate::hear::{self, Beat, Claims, Conversation};
use crate::read::names;

/// The language of a conversation's block.
pub const LANG: &str = "conversation";
/// Which conversation, whose ears it is heard with, and `show: script` for the words one after another.
const KEYS: &[&str] = &["note", "as", "show"];

#[derive(Default)]
pub struct InNote {
    /// The note it is in, by path.
    pub this: Option<String>,
    pub spec: Spec,
    pub script: bool,
    /// Why it can't be shown.
    problem: Option<String>,
}

impl InNote {
    pub fn new(text: &str, this: Option<String>) -> InNote {
        let read = Spec::read_some(text, &["title"], KEYS).and_then(|spec| {
            let script = match spec.own("show").to_lowercase().as_str() {
                "" | "board" => false,
                "script" => true,
                other => return Err(format!("“show” is board or script, and not “{other}”")),
            };
            Ok((spec, script))
        });
        match read {
            Ok((spec, script)) => InNote {
                this,
                spec,
                script,
                problem: None,
            },
            Err(why) => InNote {
                this,
                problem: Some(why),
                ..Default::default()
            },
        }
    }

    /// The conversation it shows, by its place in the vault: the one it names, or else the note it is in.
    pub fn find(&self, vault: &Vault) -> Result<usize, String> {
        if let Some(why) = &self.problem {
            return Err(why.clone());
        }
        let is = |i: &usize| vault.notes[*i].is_a(hear::CONVERSATION);
        let said = self.spec.own("note");
        if said.is_empty() {
            let this = self.this.as_ref().and_then(|t| vault.index_of(t));
            return (this.filter(is))
                .ok_or_else(|| "say which conversation, like “note: The Memorial Supper”".into());
        }
        let name = links(said).into_iter().next().unwrap_or_else(|| said.into());
        match vault.resolve(&name) {
            Some(Target::Note(i)) if is(&i) => Ok(i),
            Some(_) => Err(format!("“{name}” isn't a conversation")),
            None => Err(format!("there is no conversation called “{name}”")),
        }
    }

    /// The name of whose ears it is heard with, when it says: all of it, or a part only one of them has.
    pub fn who(&self, c: &Conversation) -> Result<Option<String>, String> {
        let said = self.spec.own("as");
        if said.is_empty() {
            return Ok(None);
        }
        let name = names(said).into_iter().next().unwrap_or_default();
        let all = || c.people.iter().map(|p| p.name.as_str());
        if let Some(same) = all().find(|p| p.eq_ignore_ascii_case(&name)) {
            return Ok(Some(same.into()));
        }
        let part = |p: &&str| p.split_whitespace().any(|w| w.eq_ignore_ascii_case(&name));
        let mut like = all().filter(part);
        match (like.next(), like.next()) {
            (Some(one), None) => Ok(Some(one.into())),
            _ => Err(format!("“{name}” is nobody in {}", c.name)),
        }
    }
}

/// The block for the website, exports and handouts: the board as a picture, or the script as text. For
/// anybody but the vault's keeper (`whole`) it has nothing that the conversation's own page keeps from them,
/// and where that would leave nothing it says nothing, not even that there was something.
pub fn draw(text: &str, seat: &Seat, this: Option<String>, whole: bool) -> Result<String, String> {
    let here = InNote::new(text, this);
    let known = |r: Result<usize, String>| match r {
        Err(_) if !whole && here.problem.is_none() => Ok(None),
        r => r.map(Some),
    };
    let Some(i) = known(here.find(seat.vault))? else {
        return Ok(String::new());
    };
    let c = match whole {
        true => hear::read(seat, i, &Claims::of(seat)),
        false => told_to_all(seat, i),
    };
    let who = match here.who(&c) {
        // Somebody who listens in secret is not to be found out by asking.
        Err(_) if !whole => return Ok(String::new()),
        who => who?,
    };
    if c.parts.is_empty() {
        return Ok(String::new());
    }
    let (shown, unseen) = match &who {
        Some(who) => heard(&c, who),
        None => (c.clone(), Unseen::default()),
    };
    let title = match here.spec.title.as_str() {
        "" => String::new(),
        title => format!("**{title}**\n\n"),
    };
    if here.script {
        return Ok(title + &script(&shown, &unseen));
    }
    let short = short_names(&c);
    let look = Look {
        names: &short,
        unseen: &unseen,
        who: who.as_deref(),
    };
    let board = Board::new(&shown, &look);
    let elsewhere = here.this.as_ref() != Some(&c.note);
    let own = name_in_link(seat.vault, &c.note);
    let to = |key: &str| {
        match Spot::of(key)? {
            Spot::Way(line) => {
                let ways = c.parts.iter().flat_map(|p| &p.ways);
                let on = ways.into_iter().find(|w| w.line == line)?.note.as_ref();
                on.map(|n| format!("{NOTE}{n}"))
            }
            _ => None,
        }
        .or_else(|| elsewhere.then(|| format!("{NOTE}{own}")))
    };
    let drawing = still(board.shapes(None, None), board.whole(), to).about(in_words(&c));
    Ok(format!("{title}{}\n", drawing.markdown()))
}

/// The conversation without what its page keeps from most readers, given a vault that has already been cut
/// for them: that somebody listens in secret, the names of notes they don't know of, and parts and choices
/// that only what was cut would explain.
fn told_to_all(seat: &Seat, i: usize) -> Conversation {
    let n = &seat.vault.notes[i];
    let known = |item: &String| {
        let link = links(item).into_iter().next();
        link.is_none_or(|l| matches!(seat.vault.resolve(&l), Some(Target::Note(_))))
    };
    let of = |field: &str| n.values(field).into_iter().filter(known).flat_map(|v| names(&v));
    let present: Vec<String> = of("present").collect();
    let secret: BTreeSet<String> = (n.values("listening").iter())
        .flat_map(|v| names(v))
        .filter(|w| !present.contains(w))
        .collect();
    let mut open: Note = n.clone();
    open.meta.retain(|(f, _)| f != "present" && f != "listening");
    let quoted: Vec<String> = present.iter().map(|p| format!("{p:?}")).collect();
    open.meta
        .push(("present".into(), format!("[{}]", quoted.join(", "))));
    // A way on to a conversation they don't know of.
    let nowhere = |line: &str| {
        let link = line
            .trim()
            .strip_prefix("- [[")
            .and_then(|l| l.strip_suffix("]]"));
        link.is_some_and(|l| !l.starts_with('#') && !known(&format!("[[{l}]]")))
    };
    let lines = n.body.split('\n').map(|l| if nowhere(l) { "" } else { l });
    open.body = lines.collect::<Vec<_>>().join("\n");
    let mut vault = seat.vault.clone();
    vault.sync(vec![open], &[]);
    let at = vault.index_of(&n.rel).unwrap_or(i);
    let mut c = hear::read(
        &Seat::new(&vault, seat.schema).reader(seat.reader),
        at,
        &Claims::default(),
    );
    c.parts.retain(|p| p.reached);
    // Until they speak up or come in, nobody knows of them.
    let shows_up = |name: &String| {
        let mut beats = c.parts.iter().flat_map(|p| &p.steps);
        beats.any(|b| match b {
            Beat::Line(l) => l.speaker == *name,
            Beat::Enters { who } => who.contains(name),
            _ => false,
        })
    };
    let secret: BTreeSet<String> = secret.into_iter().filter(|w| !shows_up(w)).collect();
    c.people.retain(|p| !secret.contains(&p.name));
    let left: Vec<String> = c.parts.iter().map(|p| p.name.clone()).collect();
    for part in &mut c.parts {
        part.ways.retain(|w| match &w.to {
            Some(to) => left.contains(to),
            None => w.note.is_some(),
        });
        for beat in &mut part.steps {
            if let Beat::Leaves { who } = beat {
                who.retain(|w| !secret.contains(w));
            }
        }
        part.steps
            .retain(|b| !matches!(b, Beat::Leaves { who } if who.is_empty()));
    }
    c
}

fn in_words(c: &Conversation) -> String {
    let parts = c.parts.iter().map(|p| {
        let to: Vec<&str> = (p.ways.iter())
            .filter_map(|w| w.to.as_deref().or(w.note.as_deref()))
            .collect();
        match to.is_empty() {
            true => format!("{} ends it.", p.name),
            false => format!("{} leads to {}.", p.name, to.join(" or ")),
        }
    });
    let first = format!("The conversation {}: {}.", c.name, size(c));
    std::iter::once(first).chain(parts).collect::<Vec<_>>().join(" ")
}

/// The words one after another.
fn script(c: &Conversation, unseen: &Unseen) -> String {
    let mut out = String::new();
    let moved = |who: &[String], one: &str, more: &str| {
        format!(
            "*{} {}*\n\n",
            who.join(", "),
            if who.len() == 1 { one } else { more }
        )
    };
    for p in &c.parts {
        out.push_str(&format!("**{}**\n\n", p.name));
        if unseen.parts.contains(&p.line) {
            out.push_str("*Not present*\n\n");
        }
        for beat in &p.steps {
            out.push_str(&match beat {
                Beat::Text { text } => format!("{text}\n\n"),
                Beat::Enters { who } => moved(who, "comes in", "come in"),
                Beat::Leaves { who } => moved(who, "leaves", "leave"),
                Beat::Listens { who } => moved(who, "starts listening, hidden", "start listening, hidden"),
                Beat::Line(l) => {
                    let how = match l.how.as_str() {
                        "" => String::new(),
                        how => format!(" ({how})"),
                    };
                    let words = match unseen.lines.contains(&l.line) {
                        true => "*can't be heard*",
                        false => l.text.as_str(),
                    };
                    let tells: Vec<String> = l.tells.iter().map(told).collect();
                    let tells = match tells.is_empty() || unseen.lines.contains(&l.line) {
                        true => String::new(),
                        false => format!("*Reveals: {}*\n\n", tells.join("; ")),
                    };
                    format!(
                        "> **{}**{how}: {}\n\n{tells}",
                        l.speaker,
                        words.replace('\n', "\n> ")
                    )
                }
            });
        }
        for w in &p.ways {
            out.push_str(&match (&w.to, &w.note) {
                (_, Some(note)) => format!("- [[{note}|{}]]\n", w.label),
                (Some(to), _) if *to != w.label => format!("- {}: {to}\n", w.label),
                _ => format!("- {}\n", w.label),
            });
        }
        out.push('\n');
    }
    out
}
