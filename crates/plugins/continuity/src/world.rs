//! What the rules share in one check: when every note was, and which linked notes are set against it.

use std::collections::BTreeSet;
use std::sync::Arc;

use lorewright_calendar_model::limits::{Limits, Moment, Reader, Stay};
use lorewright_calendar_model::{Calendar, Kind};
use lorewright_core::Vault;
use lorewright_core::check::Cx;
use lorewright_core::note::{links, scalar};
use lorewright_core::query;
use lorewright_core::vault::Target;
use lorewright_plugin::config;

use crate::{ID, key};

/// One end of a note's time.
#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Start,
    End,
}
pub use Side::{End, Start};

/// Somebody's time as the holder of a title.
pub struct Term {
    pub title: usize,
    pub holder: usize,
    pub start: Option<Moment>,
    pub end: Option<Moment>,
    /// It is written as still going on: `since 2A 420`.
    pub ongoing: bool,
}

impl Term {
    /// Its dates as a finding shows them.
    pub fn text(&self) -> String {
        let text = |m: &Option<Moment>| m.as_ref().map_or(String::new(), |m| m.text.clone());
        match self.ongoing {
            true => format!("since {}", text(&self.start)),
            false => format!("{} to {}", text(&self.start), text(&self.end)),
        }
    }
}

pub struct World {
    pub cal: Calendar,
    pub limits: Limits,
    /// The terms written beside the holders of titles, title by title.
    pub terms: Vec<Term>,
    /// The age each note names in its `era` field, with that field.
    pub eras: Vec<Option<(String, usize)>>,
    /// Events that other events are part of.
    wholes: BTreeSet<usize>,
    /// People whose death isn't the end of them.
    undead: BTreeSet<usize>,
    skipped: BTreeSet<usize>,
    /// What was wrong with the set-up, in words.
    pub trouble: Vec<String>,
}

impl World {
    pub fn of(cx: &Cx) -> Arc<World> {
        cx.shared(World::build)
    }

    fn build(vault: &Vault) -> World {
        let notes = &vault.notes;
        let mut trouble = Vec::new();
        let cal = Calendar::load(&vault.root).unwrap_or_else(|why| {
            trouble.push(format!("{why} (dates are read without it)"));
            Calendar::default()
        });
        let skip = setting(key::SKIP);
        let skip = match skip.trim() {
            "" => None,
            q => query::parse(q)
                .map_err(|why| trouble.push(format!("the setting '{}' of Continuity: {why}", key::SKIP)))
                .ok(),
        };
        let matching = |i: &usize| skip.as_ref().is_some_and(|q| query::matches(q, &notes[*i], None));
        let (status, undead) = (setting(key::STATUS), names(key::UNDEAD));
        let is_undead = |i: &usize| {
            let own = notes[*i].field(&status).map(scalar).unwrap_or_default();
            undead.iter().any(|u| u.eq_ignore_ascii_case(own.trim()))
        };
        let reader = Reader::new(notes, &cal);
        let limits = reader.all();
        let events = (0..notes.len()).filter(|&i| limits.of(i).is_some_and(|s| s.kind == Kind::Event));
        let wholes = events.flat_map(|i| linked(vault, i, &cal.fields.part_of));
        let eras = (0..notes.len()).map(|i| {
            let mut fields = cal.fields.era.iter();
            fields.find_map(|f| Some((f.clone(), reader.age_note(notes[i].field(f)?)?)))
        });
        World {
            wholes: wholes.map(|(_, whole)| whole).collect(),
            eras: eras.collect(),
            undead: (0..notes.len()).filter(is_undead).collect(),
            skipped: (0..notes.len()).filter(matching).collect(),
            terms: terms(vault, &reader),
            limits,
            cal,
            trouble,
        }
    }

    pub fn stay(&self, i: usize) -> Option<&Stay> {
        self.limits.of(i).filter(|_| !self.skipped.contains(&i))
    }

    pub fn skips(&self, i: usize) -> bool {
        self.skipped.contains(&i)
    }

    pub fn is(&self, i: usize, kind: Kind) -> bool {
        self.stay(i).is_some_and(|s| s.kind == kind)
    }

    /// When a note began or ended, where that bounds what it can take part in.
    pub fn at(&self, i: usize, side: Side) -> Option<&Moment> {
        let stay = self.stay(i)?;
        match side {
            Start => stay.start.as_ref(),
            End if self.undead.contains(&i) => None,
            // An event with one date was then, unless it is made of other events.
            End if stay.kind == Kind::Event && !self.wholes.contains(&i) => {
                stay.end.as_ref().or(stay.start.as_ref())
            }
            End => stay.end.as_ref(),
        }
    }

    /// Whether one side of a note was certainly over before a side of another.
    pub fn before(&self, a: (usize, Side), b: (usize, Side)) -> bool {
        match (self.at(a.0, a.1), self.at(b.0, b.1)) {
            (Some(a), Some(b)) => self.limits.before(a, b),
            _ => false,
        }
    }

    /// Why two notes share no time, as a sentence on the note `on`.
    pub fn apart(&self, vault: &Vault, on: usize, other: usize) -> Option<String> {
        [(on, other), (other, on)]
            .into_iter()
            .find(|&(late, early)| self.before((early, End), (late, Start)))
            .map(|(late, early)| self.say(vault, on, (late, Start), (early, End)))
    }

    /// `[[Wren]] was born (460) after this event happened (450)`, on the note `on`: the other note first.
    pub fn say(&self, vault: &Vault, on: usize, late: (usize, Side), early: (usize, Side)) -> String {
        let part = |(i, side)| {
            let date = self.at(i, side).map_or("", |m| m.text.as_str());
            format!("{} {}{}", name(vault, on, i), self.verb(i, side), dated(date))
        };
        match late.0 == on {
            true => format!("{} before {}", part(early), part(late)),
            false => format!("{} after {}", part(late), part(early)),
        }
    }

    fn verb(&self, i: usize, side: Side) -> &'static str {
        let stay = self.stay(i);
        match (stay.map(|s| s.kind), side) {
            (Some(Kind::Life), Start) => "was born",
            (Some(Kind::Life), End) => "died",
            (Some(Kind::Event), _) if stay.is_some_and(|s| s.end.is_none()) => "happened",
            (_, Start) => "began",
            (_, End) => "ended",
        }
    }
}

/// ` (450)`, or nothing for an age with no years to show.
pub fn dated(text: &str) -> String {
    match text {
        "" => String::new(),
        t => format!(" ({t})"),
    }
}

/// A note as a finding on `on` names it: its link, or `this event` for the note itself.
pub fn name(vault: &Vault, on: usize, i: usize) -> String {
    let note = &vault.notes[i];
    if i != on {
        return format!("[[{}]]", note.stem);
    }
    format!("this {}", note.traits.first().map_or("note", String::as_str))
}

/// The notes that `i` links in these fields, each with the field, itself left out.
pub fn linked(vault: &Vault, i: usize, fields: &[String]) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for field in fields {
        for t in vault.notes[i].field(field).map(links).unwrap_or_default() {
            if let Some(Target::Note(j)) = vault.resolve_from(i, &t)
                && j != i
                && !out.iter().any(|(f, k)| f == field && *k == j)
            {
                out.push((field.clone(), j));
            }
        }
    }
    out
}

pub fn setting(key: &str) -> String {
    let declared = || crate::SETTINGS.iter().find(|s| s.key == key);
    config::of(ID)
        .text(key)
        .unwrap_or_else(|| declared().map_or(String::new(), |s| s.default.to_string()))
}

/// A setting that lists names with commas between.
pub fn names(key: &str) -> Vec<String> {
    let all = setting(key);
    let all = all.split(',').map(str::trim).filter(|n| !n.is_empty());
    all.map(String::from).collect()
}

/// The terms of every title: `"[[Edda Marrin]] (2A 400 to 2A 420)"` in its list of holders.
fn terms(vault: &Vault, reader: &Reader) -> Vec<Term> {
    let field = setting(key::HOLDERS);
    let mut out = Vec::new();
    for (title, note) in vault.notes.iter().enumerate() {
        for entry in note.values(&field) {
            let Some((link, dates)) = entry.trim().split_once("]]") else {
                continue;
            };
            let holder = links(&format!("{link}]]"))
                .first()
                .map(|t| vault.resolve_from(title, t));
            let Some(Some(Target::Note(holder))) = holder else {
                continue;
            };
            let (start, end, ongoing) = span(dates);
            let read = |text: &str| (!text.is_empty()).then(|| reader.read(text));
            let (start, end) = (read(start), read(end));
            if start.is_some() || end.is_some() {
                out.push(Term {
                    title,
                    holder,
                    start,
                    end,
                    ongoing,
                });
            }
        }
    }
    out
}

/// `(2A 400 to 2A 420)` as its two dates, and whether it is written as still going on (`since 2A 420`,
/// `2A 420 –`). One date alone is when the term began, and says nothing about its end.
fn span(text: &str) -> (&str, &str, bool) {
    let edge = |c: char| c.is_whitespace() || matches!(c, '(' | ')' | ',' | ':' | ';');
    let text = text.trim_matches(edge);
    for word in [" to ", " until ", "–", "—", " - "] {
        if let Some((a, b)) = text.split_once(word) {
            let (start, end) = (a.trim(), b.trim());
            let start = start.strip_prefix("from ").unwrap_or(start);
            return (start, end, end.is_empty());
        }
    }
    if let Some(end) = text.strip_prefix("until ") {
        return ("", end.trim(), false);
    }
    match text.strip_prefix("since ") {
        Some(start) => (start.trim(), "", true),
        None => (text.strip_prefix("from ").unwrap_or(text), "", false),
    }
}

#[cfg(test)]
mod tests {
    use super::span;

    #[test]
    fn a_term_is_read_as_people_write_it() {
        for (text, want) in [
            (" (2A 400 to 2A 420)", ("2A 400", "2A 420", false)),
            (", 400–420", ("400", "420", false)),
            (" 400 - 420", ("400", "420", false)),
            (" from 400 until 420", ("400", "420", false)),
            (" since 2A 420", ("2A 420", "", true)),
            (" (420 –)", ("420", "", true)),
            (" 420", ("420", "", false)),
            (" until 420", ("", "420", false)),
            ("", ("", "", false)),
        ] {
            assert_eq!(span(text), want, "{text}");
        }
    }
}
