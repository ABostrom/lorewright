//! Who is there, who hears each line, and what each of them has learned by the end.
//!
//! Who is in the room depends on the way the conversation went, so nothing here is one answer: each
//! person's state is followed along every way at once, as the set of states they may be in. Whether
//! somebody always learns a thing, or only on some ways, is then exact, loops included.

use std::collections::{HashMap, VecDeque};

use lorewright_core::vault::Vault;
use lorewright_knowledge_api::{CLAIMS, Claim, HOLDS, Held, Of, Whom};
use lorewright_plugin::contract::Seat;
use lorewright_plugin::find_note;
use serde::Serialize;

use crate::read::{self, Move, Script, Step, Tells, To};

pub const CONVERSATION: &str = "conversation";

/// A conversation with everything worked out, as `--json` prints it.
#[derive(Clone, Debug, Serialize)]
pub struct Conversation {
    pub name: String,
    /// Its note's path.
    pub note: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub location: String,
    pub parts: Vec<Part>,
    pub people: Vec<Person>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Part {
    pub name: String,
    /// The line of the note's file its heading is on.
    pub line: usize,
    /// Whether any way leads here from the start.
    pub reached: bool,
    /// Who is there when it starts.
    pub here: Vec<Here>,
    pub steps: Vec<Beat>,
    pub ways: Vec<Way>,
}

/// Somebody within hearing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Here {
    pub name: String,
    /// The others don't know.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// Only on some of the ways that lead here.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sometimes: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Beat {
    Text { text: String },
    Line(Line),
    Enters { who: Vec<String> },
    Listens { who: Vec<String> },
    Leaves { who: Vec<String> },
}

#[derive(Clone, Debug, Serialize)]
pub struct Line {
    pub line: usize,
    pub speaker: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub how: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub to: Vec<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub quiet: bool,
    pub text: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tells: Vec<Told>,
    pub heard_by: Vec<Here>,
    /// Who is there and doesn't hear it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub missed_by: Vec<String>,
}

/// Something a line gives away.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Told {
    pub says: String,
    /// The link to the claim or note, when it is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// The claim's truth: `true`, `false`, `partly` or `open`. Empty when nobody has said.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub truth: String,
    /// What that makes of it coming from this speaker: `lie`, `false belief`, `truth`...
    #[serde(skip_serializing_if = "String::is_empty")]
    pub case: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Way {
    pub line: usize,
    pub label: String,
    /// The part it leads to, or none when the note has no such part.
    pub to: Option<String>,
    /// The conversation it carries on in instead.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Somebody in the conversation, and what they take from it.
#[derive(Clone, Debug, Serialize)]
pub struct Person {
    pub name: String,
    /// The path of their note, when they have one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub learns: Vec<Learnt>,
    /// What they give away themselves.
    pub tells: Vec<Told>,
    /// What is said and never reaches them.
    pub misses: Vec<Told>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Learnt {
    #[serde(flatten)]
    pub told: Told,
    /// They may reach the end without it.
    pub sometimes: bool,
    pub from: Vec<Source>,
    /// What their note already says of it: `believes`, `doubts` or `knows false`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub already: Option<String>,
    /// The group they have that from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Source {
    pub speaker: String,
    pub part: String,
}

/// Something wrong with how a conversation is written.
pub enum Fault {
    /// A way that leads to no part.
    Nowhere(String),
    /// A part no way leads to.
    Unreached(String),
    /// A line said by, or to, somebody who isn't there.
    Absent(String),
    /// A line the reader can't place.
    Lost(String),
}

/// Every note that is a conversation.
pub fn all(v: &Vault) -> impl Iterator<Item = usize> {
    (0..v.notes.len()).filter(|&i| v.notes[i].is_a(CONVERSATION))
}

/// Take a conversation's text apart: `stem` is its note's name.
pub fn script(v: &Vault, stem: &str, body: &str) -> Script {
    let talks = |name: &str| find(v, name).is_some_and(|i| v.notes[i].is_a(CONVERSATION));
    read::read(stem, body, talks)
}

/// The vault's claims, for as many conversations as are looked at.
#[derive(Default)]
pub struct Claims(HashMap<String, Claim>);

impl Claims {
    /// None at all while no plugin that is on knows about claims.
    pub fn of(seat: &Seat) -> Claims {
        let all = CLAIMS.ask(seat, &Of::default()).unwrap_or_default();
        Claims(all.into_iter().map(|c| (c.claim.to_lowercase(), c)).collect())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

// Where somebody stands, and with a thing they may learn, whether they have heard it: one bit for
// each of the six, so that a set of them is a byte.
const AWAY: u8 = 1;
const THERE: u8 = 2;
const HIDDEN: u8 = 4;
const PLACES: u8 = AWAY | THERE | HIDDEN;
/// How far up the bits of those who have heard it are.
const HEARD: u32 = 3;

struct Cast {
    name: String,
    note: Option<usize>,
}

/// A line said, with its names found.
struct Said {
    who: usize,
    to: Vec<usize>,
    over: Vec<usize>,
    quiet: bool,
    tells: Vec<usize>,
}

enum Act {
    Nothing,
    Move(Move, Vec<usize>),
    Say(Said),
}

/// A thing told, whoever tells it.
struct Topic {
    key: String,
    told: Told,
}

/// A conversation being worked out.
struct Room<'a> {
    vault: &'a Vault,
    script: Script,
    cast: Vec<Cast>,
    /// Where each of the cast is to begin with.
    begin: Vec<u8>,
    acts: Vec<Vec<Act>>,
    /// Each part's ways, as the parts they lead to.
    next: Vec<Vec<usize>>,
    topics: Vec<Topic>,
}

impl<'a> Room<'a> {
    fn new(vault: &'a Vault, note: usize, claims: &Claims) -> Room<'a> {
        let n = &vault.notes[note];
        let mut room = Room {
            vault,
            script: script(vault, &n.stem, &n.body),
            cast: Vec::new(),
            begin: Vec::new(),
            acts: Vec::new(),
            next: Vec::new(),
            topics: Vec::new(),
        };
        for (field, place) in [("present", THERE), ("listening", HIDDEN)] {
            for item in n.values(field) {
                for name in read::names(&item) {
                    let i = room.somebody(&name);
                    room.begin[i] = place;
                }
            }
        }
        let parts = std::mem::take(&mut room.script.parts);
        // Those who come and go first: a line may call them by less than their name.
        for step in parts.iter().flat_map(|p| &p.steps) {
            if let Step::Move(_, who) = step {
                who.iter().for_each(|w| _ = room.somebody(w));
            }
        }
        for part in &parts {
            let acts = part.steps.iter().map(|s| room.act(s, claims)).collect();
            room.acts.push(acts);
            let to = |name: &str| parts.iter().position(|p| read::same(&p.name) == read::same(name));
            let ways = part.ways.iter().filter_map(|w| match &w.to {
                To::Part(name) => to(name),
                To::Note(_) => None,
            });
            room.next.push(ways.collect());
        }
        room.script.parts = parts;
        room
    }

    fn act(&mut self, step: &Step, claims: &Claims) -> Act {
        match step {
            Step::Text(_) => Act::Nothing,
            Step::Move(how, who) => Act::Move(*how, self.people(who)),
            Step::Say(s) => {
                let who = self.somebody(&s.who);
                Act::Say(Said {
                    who,
                    to: self.people(&s.to),
                    over: self.people(&s.overheard),
                    quiet: s.quiet,
                    tells: s.tells.iter().map(|t| self.topic(t, claims)).collect(),
                })
            }
        }
    }

    fn people(&mut self, names: &[String]) -> Vec<usize> {
        names.iter().map(|n| self.somebody(n)).collect()
    }

    /// Who a name means: somebody already in the conversation by that name, by part of it when only one
    /// of them has it (`Tobias`), or by the note it leads to; or else somebody new.
    fn somebody(&mut self, name: &str) -> usize {
        let is = |c: &Cast| c.name.eq_ignore_ascii_case(name);
        if let Some(i) = self.cast.iter().position(is) {
            return i;
        }
        let words: Vec<String> = name.split_whitespace().map(str::to_lowercase).collect();
        let note = find(self.vault, name);
        if let Some(i) = (self.cast.iter()).position(|c| note.is_some() && c.note == note) {
            return i;
        }
        let part_of = |c: &Cast| {
            let whole: Vec<String> = c.name.split_whitespace().map(str::to_lowercase).collect();
            words.iter().all(|w| whole.contains(w))
        };
        let mut like = (0..self.cast.len()).filter(|&i| note.is_none() && part_of(&self.cast[i]));
        if let (Some(i), None) = (like.next(), like.next()) {
            return i;
        }
        self.cast.push(Cast {
            name: note.map_or(name, |n| &self.vault.notes[n].stem).to_string(),
            note,
        });
        self.begin.push(AWAY);
        self.cast.len() - 1
    }

    fn topic(&mut self, tells: &Tells, claims: &Claims) -> usize {
        let told = match tells {
            Tells::Words(says) => Told {
                says: says.clone(),
                link: None,
                truth: String::new(),
                case: String::new(),
            },
            Tells::Link(target, _) => {
                let (note, at) = target.split_once('#').unwrap_or((target, ""));
                let stem = find(self.vault, note).map_or(note, |i| &self.vault.notes[i].stem);
                let link = match at {
                    "" => stem.to_string(),
                    at => format!("{stem}#{at}"),
                };
                let claim = claims.0.get(&link.to_lowercase());
                let title = claim.map(|c| c.title.as_str()).filter(|t| !t.is_empty());
                Told {
                    says: title.unwrap_or(&link).to_string(),
                    truth: claim.map(|c| c.truth.clone()).unwrap_or_default(),
                    link: Some(link),
                    case: String::new(),
                }
            }
        };
        let key = told.link.as_ref().unwrap_or(&told.says).to_lowercase();
        if let Some(i) = self.topics.iter().position(|t| t.key == key) {
            return i;
        }
        self.topics.push(Topic { key, told });
        self.topics.len() - 1
    }

    /// Whether somebody standing here hears a line. Its own speaker isn't asked.
    fn hears(said: &Said, who: usize, place: u8) -> bool {
        place != AWAY && (!said.quiet || said.to.contains(&who) || said.over.contains(&who))
    }

    /// Where one step leaves somebody, from every state they may be in.
    fn after(act: &Act, who: usize, topic: Option<usize>, states: u8) -> u8 {
        let mut out = 0;
        for bit in 0..6 {
            if states & (1 << bit) == 0 {
                continue;
            }
            let (mut place, mut heard) = (1u8 << (bit % HEARD), bit >= HEARD);
            match act {
                Act::Move(how, people) if people.contains(&who) => {
                    place = match how {
                        Move::Enters => THERE,
                        Move::Listens => HIDDEN,
                        Move::Leaves => AWAY,
                    }
                }
                // Speaking up gives away somebody who was listening.
                Act::Say(s) if s.who == who => {
                    if place == HIDDEN && !s.quiet {
                        place = THERE;
                    }
                }
                Act::Say(s) => {
                    heard |= topic.is_some_and(|t| s.tells.contains(&t)) && Self::hears(s, who, place);
                }
                _ => {}
            }
            out |= if heard { place << HEARD } else { place };
        }
        out
    }

    /// The states somebody may be in as each part starts. A part no way leads to has none.
    fn follow(&self, who: usize, topic: Option<usize>) -> Vec<u8> {
        let mut at = vec![0u8; self.acts.len()];
        let mut todo = VecDeque::new();
        if let Some(first) = at.first_mut() {
            *first = self.begin[who];
            todo.push_back(0);
        }
        while let Some(p) = todo.pop_front() {
            let out = self.through(p, who, topic, at[p]);
            for &n in &self.next[p] {
                if at[n] | out != at[n] {
                    at[n] |= out;
                    todo.push_back(n);
                }
            }
        }
        at
    }

    fn through(&self, part: usize, who: usize, topic: Option<usize>, states: u8) -> u8 {
        (self.acts[part].iter()).fold(states, |s, act| Self::after(act, who, topic, s))
    }

    /// Whether the conversation can stop here: nothing in this note follows, or another note does.
    fn ends(&self, part: usize) -> bool {
        self.next[part].is_empty()
            || (self.script.parts[part].ways.iter()).any(|w| matches!(w.to, To::Note(_)))
    }

    /// The states somebody may leave the conversation in.
    fn at_the_end(&self, who: usize, topic: usize, starts: &[u8]) -> u8 {
        let out = |p: usize| self.through(p, who, Some(topic), starts[p]);
        let ends = (0..starts.len()).filter(|&p| self.ends(p));
        match ends.map(out).fold(0, |a, b| a | b) {
            // It goes round for ever: they may leave it anywhere.
            0 => (0..starts.len()).map(out).fold(0, |a, b| a | b),
            states => states,
        }
    }
}

fn find(v: &Vault, name: &str) -> Option<usize> {
    find_note(v, &format!("[[{name}]]")).ok()
}

fn here(name: &str, places: u8) -> Option<Here> {
    (places & (THERE | HIDDEN) != 0).then(|| Here {
        name: name.into(),
        hidden: places & THERE == 0,
        sometimes: places & AWAY != 0,
    })
}

/// What a claim's truth makes of somebody telling it, in Knowledge's words.
fn case(truth: &str, word: Option<&str>, belief: Option<&str>) -> &'static str {
    let lying = matches!(word, Some("lie" | "lies" | "lying")) || belief == Some("knows false");
    let misleads = matches!(word, Some("deceives" | "misleads" | "to deceive" | "deceive"));
    match truth {
        "false" if lying => "lie",
        "false" => "false belief",
        "true" if lying => "accidental truth",
        "true" if misleads => "deceptive truth",
        "true" => "truth",
        "partly" => "partly true",
        "open" => "unsettled",
        _ if lying => "lie",
        _ => "",
    }
}

/// Read one conversation and work out who hears and learns what.
pub fn read(seat: &Seat, note: usize, claims: &Claims) -> Conversation {
    let v = seat.vault;
    let n = &v.notes[note];
    let room = Room::new(v, note, claims);
    let held: Vec<Vec<Held>> = (room.cast.iter())
        .map(|c| match c.note {
            Some(i) if !claims.is_empty() && !room.topics.is_empty() => {
                let name = v.notes[i].rel.clone();
                HOLDS.ask(seat, &Whom { name }).unwrap_or_default()
            }
            _ => Vec::new(),
        })
        .collect();
    let holds = |who: usize, key: &str| (held[who].iter()).find(|h| h.claim.eq_ignore_ascii_case(key));
    let belief = |who, topic: &Topic| holds(who, &topic.key).map(|h| h.belief.as_str());
    let name = |i: usize| room.cast[i].name.clone();
    let names = |who: &[usize]| who.iter().map(|&i| name(i)).collect::<Vec<_>>();
    let file_line = |line: usize| n.body_line + line.max(1) - 1;
    let everyone = 0..room.cast.len();
    let reached = room.reached();

    let mut now: Vec<Vec<u8>> = everyone.clone().map(|who| room.follow(who, None)).collect();
    let mut parts = Vec::new();
    // Each telling: the topic, how it came out, its speaker, its part, and who may hear it.
    let mut tellings: Vec<(usize, Told, usize, usize, Vec<usize>)> = Vec::new();
    for (p, part) in room.script.parts.iter().enumerate() {
        let start = (everyone.clone()).filter_map(|who| here(&room.cast[who].name, now[who][p] & PLACES));
        let start = start.collect();
        let mut steps = Vec::new();
        for (step, act) in part.steps.iter().zip(&room.acts[p]) {
            match (step, act) {
                (Step::Text(text), _) => steps.push(Beat::Text { text: text.clone() }),
                (_, Act::Move(how, who)) => {
                    let who = names(who);
                    steps.push(match how {
                        Move::Enters => Beat::Enters { who },
                        Move::Listens => Beat::Listens { who },
                        Move::Leaves => Beat::Leaves { who },
                    })
                }
                (Step::Say(say), Act::Say(said)) => {
                    let (mut heard_by, mut missed_by, mut hearers) = (Vec::new(), Vec::new(), Vec::new());
                    for who in everyone.clone().filter(|&w| w != said.who) {
                        let Some(h) = here(&room.cast[who].name, now[who][p]) else {
                            continue;
                        };
                        if Room::hears(said, who, THERE) {
                            heard_by.push(h);
                            hearers.push(who);
                        } else {
                            missed_by.push(h.name);
                        }
                    }
                    let mut tells = Vec::new();
                    for (&t, written) in said.tells.iter().zip(&say.tells) {
                        let word = match written {
                            Tells::Link(_, word) => word.as_deref(),
                            Tells::Words(_) => None,
                        };
                        let topic = &room.topics[t];
                        let case = case(&topic.told.truth, word, belief(said.who, topic)).to_string();
                        let told = Told {
                            case,
                            ..topic.told.clone()
                        };
                        tells.push(told.clone());
                        if reached[p] {
                            tellings.push((t, told, said.who, p, hearers.clone()));
                        }
                    }
                    steps.push(Beat::Line(Line {
                        line: file_line(say.line),
                        speaker: name(said.who),
                        how: say.how.clone(),
                        to: names(&said.to),
                        quiet: said.quiet,
                        text: say.text.clone(),
                        tells,
                        heard_by,
                        missed_by,
                    }));
                }
                _ => unreachable!("a step and what it does are made together"),
            }
            for who in everyone.clone() {
                now[who][p] = Room::after(act, who, None, now[who][p]);
            }
        }
        parts.push(Part {
            name: part.name.clone(),
            line: file_line(part.line),
            reached: reached[p],
            here: start,
            steps,
            ways: (part.ways.iter())
                .map(|w| Way {
                    line: file_line(w.line),
                    label: w.label.clone(),
                    to: match &w.to {
                        To::Part(to) => (room.script.parts.iter())
                            .find(|p| read::same(&p.name) == read::same(to))
                            .map(|p| p.name.clone()),
                        To::Note(_) => None,
                    },
                    note: match &w.to {
                        To::Note(note) => find(v, note).map(|i| v.notes[i].stem.clone()),
                        To::Part(_) => None,
                    },
                })
                .collect(),
        });
    }

    let people = everyone.map(|who| {
        let mut person = Person {
            name: name(who),
            note: room.cast[who].note.map(|i| v.notes[i].rel.clone()),
            learns: Vec::new(),
            tells: Vec::new(),
            misses: Vec::new(),
        };
        for (t, topic) in room.topics.iter().enumerate() {
            let told = tellings.iter().filter(|(topic, ..)| *topic == t);
            let Some((_, first, ..)) = told.clone().next() else {
                continue;
            };
            if let Some((_, mine, ..)) = told.clone().find(|(_, _, speaker, ..)| *speaker == who) {
                person.tells.push(mine.clone());
                continue;
            }
            let mut from: Vec<Source> = Vec::new();
            let mut heard = None;
            for (_, told, speaker, part, _) in told.filter(|(.., hearers)| hearers.contains(&who)) {
                heard = heard.or(Some(told));
                let source = Source {
                    speaker: name(*speaker),
                    part: parts[*part].name.clone(),
                };
                if !from.contains(&source) {
                    from.push(source);
                }
            }
            let Some(heard) = heard else {
                person.misses.push(first.clone());
                continue;
            };
            let end = room.at_the_end(who, t, &room.follow(who, Some(t)));
            let known = holds(who, &topic.key).filter(|h| h.belief != "unaware");
            person.learns.push(Learnt {
                told: heard.clone(),
                sometimes: end & PLACES != 0,
                from,
                already: known.map(|h| h.belief.clone()),
                via: known.and_then(|h| h.via.clone()),
            });
        }
        person
    });
    Conversation {
        name: n.stem.clone(),
        note: n.rel.clone(),
        location: n
            .value("location")
            .map(lorewright_core::note::plain_links)
            .unwrap_or_default(),
        people: people.collect(),
        parts,
    }
}

impl Room<'_> {
    /// Whether any way leads to each part from the first.
    fn reached(&self) -> Vec<bool> {
        let mut seen = vec![false; self.next.len()];
        let mut todo: Vec<usize> = (0..seen.len().min(1)).collect();
        while let Some(p) = todo.pop() {
            if !std::mem::replace(&mut seen[p], true) {
                todo.extend(&self.next[p]);
            }
        }
        seen
    }
}

/// What is wrong with how one is written, with the line of its file.
pub fn faults(v: &Vault, note: usize) -> Vec<(usize, Fault)> {
    let room = Room::new(v, note, &Claims::default());
    let at = |line: usize| v.notes[note].body_line + line.max(1) - 1;
    let reached = room.reached();
    let mut out: Vec<(usize, Fault)> = (room.script.lost.iter())
        .map(|(line, why)| (at(*line), Fault::Lost(why.clone())))
        .collect();
    let mut now: Vec<Vec<u8>> = (0..room.cast.len()).map(|who| room.follow(who, None)).collect();
    for (p, part) in room.script.parts.iter().enumerate() {
        for w in &part.ways {
            if let To::Part(to) = &w.to
                && !(room.script.parts.iter()).any(|p| read::same(&p.name) == read::same(to))
            {
                let why = format!("'{}' leads to '{to}', and there is no such part", w.label);
                out.push((at(w.line), Fault::Nowhere(why)));
            }
        }
        if !reached[p] {
            let why = format!("no way leads to '{}' from the start", part.name);
            out.push((at(part.line), Fault::Unreached(why)));
            continue;
        }
        for (step, act) in part.steps.iter().zip(&room.acts[p]) {
            if let (Step::Say(say), Act::Say(said)) = (step, act) {
                let mut check = |who: usize, does: &str| {
                    let name = &room.cast[who].name;
                    let why = match now[who][p] {
                        AWAY => format!("{name} {does} in '{}' without being there", part.name),
                        s if s & AWAY != 0 => {
                            format!("{name} {does} in '{}', and on some ways isn't there", part.name)
                        }
                        _ => return,
                    };
                    out.push((at(say.line), Fault::Absent(why)));
                };
                check(said.who, "speaks");
                said.to.iter().for_each(|&w| check(w, "is spoken to"));
                said.over.iter().for_each(|&w| check(w, "overhears"));
            }
            for (who, states) in now.iter_mut().enumerate() {
                states[p] = Room::after(act, who, None, states[p]);
            }
        }
    }
    out
}

/// The claims a conversation tells that aren't there, with the line of its file.
pub fn missing_claims(v: &Vault, note: usize, claims: &Claims) -> Vec<(usize, String)> {
    let n = &v.notes[note];
    let script = read::read(&n.stem, &n.body, |_| false);
    let mut out = Vec::new();
    for step in script.parts.iter().flat_map(|p| &p.steps) {
        let Step::Say(say) = step else { continue };
        for tells in &say.tells {
            if let Tells::Link(target, _) = tells
                && let Some((name, id)) = target.split_once('#')
                && id.starts_with('^')
                && let Some(i) = find(v, name)
                && !(claims.0).contains_key(&format!("{}#{id}", v.notes[i].stem).to_lowercase())
            {
                out.push((n.body_line + say.line - 1, target.clone()));
            }
        }
    }
    out
}

fn without_overhearing(how: &str) -> String {
    let at = how.to_ascii_lowercase().find("overheard by").unwrap_or(how.len());
    how[..at].trim_end_matches([',', ' ']).to_string()
}

/// The conversation as one of its people gets it: only the parts they are there for, with the words
/// they don't hear left out, and nobody they don't know is listening. `false` and `lie` are left out
/// too, as they are only told the words.
pub fn heard_by(c: &Conversation, who: &str) -> Conversation {
    let mut c = c.clone();
    let hidden = |h: &Here| h.hidden && h.name != who;
    let plain = |t: &mut Told| {
        t.truth.clear();
        t.case.clear();
    };
    for part in &mut c.parts {
        let mut there = part.here.iter().any(|h| h.name == who);
        let mut met = there;
        part.steps.retain_mut(|beat| {
            let moved = |w: &Vec<String>| w.iter().any(|n| n == who);
            match beat {
                Beat::Text { .. } => there,
                Beat::Enters { who: w } | Beat::Leaves { who: w } if !moved(w) => there,
                // Somebody else hiding is not for them to know.
                Beat::Listens { who: w } if !moved(w) => false,
                Beat::Enters { who: w } | Beat::Listens { who: w } => {
                    (there, met) = (true, true);
                    w.retain(|n| n == who);
                    true
                }
                Beat::Leaves { .. } => {
                    there = false;
                    true
                }
                Beat::Line(l) => {
                    let mine = l.speaker == who;
                    if !mine && !l.heard_by.iter().any(|h| h.name == who) {
                        if !l.missed_by.iter().any(|n| n == who) {
                            return false;
                        }
                        l.text.clear();
                        l.tells.clear();
                    }
                    met = true;
                    if !mine {
                        l.tells.iter_mut().for_each(plain);
                    }
                    l.how = without_overhearing(&l.how);
                    l.heard_by.retain(|h| !hidden(h));
                    l.missed_by.clear();
                    true
                }
            }
        });
        part.here.retain(|h| !hidden(h));
        part.reached &= met;
    }
    c.parts.retain(|p| p.reached);
    let shown: Vec<String> = c.parts.iter().map(|p| p.name.clone()).collect();
    for part in &mut c.parts {
        part.ways
            .retain(|w| w.to.as_ref().is_none_or(|to| shown.contains(to)));
    }
    c.people.retain(|p| p.name == who);
    for p in &mut c.people {
        p.misses.clear();
        p.learns.iter_mut().for_each(|l| plain(&mut l.told));
    }
    c
}
