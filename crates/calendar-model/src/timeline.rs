//! Time in a vault: its ages, dates written in the world's own form, and every dated note laid out
//! on one axis. The app's Timeline view, the web build and the CLI all read history through here.
//!
//! Nothing here names a world. The ages come from the vault's calendar file
//! ([`CALENDAR`]) or, without one, from its age notes (trait `era`), in the order their
//! `preceded_by` / `followed_by` links give.
//!
//! Every place on the strip is a number `u` on one layout axis. An age with years takes as much
//! room as it has years; an age with no years (vague, or not set yet) takes a fixed share and holds
//! its events in order only, so nothing in it ever needs a year.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use serde::{Deserialize, Serialize};

use lorewright_core::fm::list_items;
use lorewright_core::note::{Note, links, scalar};

pub mod limits;

/// Where a vault keeps its calendar, from the repo root.
pub const CALENDAR: &str = ".lorewright/calendar.toml";

/// How an age numbers its years: one count across all ages (`absolute`), or from 1 at the
/// start of each age (`age`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Numbering {
    #[default]
    Absolute,
    Age,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct AgeDef {
    /// The age's note.
    pub note: String,
    /// What to call it (defaults to the note's name).
    pub name: String,
    /// Short form for writing dates (`2A 450`).
    pub tag: String,
    /// First and last year on the absolute count. Read from the note when left out.
    pub start: Option<f64>,
    pub end: Option<f64>,
    /// Order only, never years, and never ask for one.
    pub vague: bool,
    pub numbering: Option<Numbering>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Month {
    pub name: String,
    pub days: u32,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Festival {
    pub name: String,
    pub month: String,
    pub day: u32,
}

/// A moon: how long it takes to wax and wane, and a day it was full to count from.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Moon {
    pub name: String,
    /// Days from one full moon to the next.
    pub cycle: f64,
    /// A date it was full, written like any date (`1A 12 Thaw 3`). Without one, it is full on the
    /// first day of year 0.
    pub full: String,
}

/// Which fields hold what. Every list has a sensible default; a vault can override any of them.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Fields {
    pub start: Vec<String>,
    pub end: Vec<String>,
    /// The age an undated event belongs to.
    pub era: Vec<String>,
    /// An event inside another (a battle inside a war).
    pub part_of: Vec<String>,
    /// Order hints for undated events: this one came after what it lists...
    pub after: Vec<String>,
    /// ...or before.
    pub before: Vec<String>,
    /// Where it happened, for lanes by place.
    pub place: Vec<String>,
    /// Who it belongs to, for lanes by group.
    pub group: Vec<String>,
    /// The trait of age notes, of events, and of people (drawn as lifespans).
    pub age_trait: String,
    pub event_traits: Vec<String>,
    pub people_traits: Vec<String>,
}

fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

impl Default for Fields {
    fn default() -> Self {
        Fields {
            start: strings(&[
                "date",
                "start",
                "year",
                "born",
                "founded",
                "aat-event-start-date",
                "era_of_birth",
                "era_founded",
                "founded_era",
            ]),
            end: strings(&[
                "end",
                "died",
                "dissolved",
                "fell",
                "aat-event-end-date",
                "era_of_death",
                "era_dissolved",
            ]),
            era: strings(&["era"]),
            part_of: strings(&["part_of"]),
            after: strings(&["caused_by", "after"]),
            before: strings(&["caused", "before"]),
            place: strings(&["location", "inside", "province", "continent", "region"]),
            group: strings(&[
                "affiliation",
                "controlled_by",
                "society",
                "held_within",
                "participants",
            ]),
            age_trait: "era".into(),
            event_traits: strings(&["event"]),
            people_traits: strings(&["character"]),
        }
    }
}

/// The vault's calendar file. Every part is optional: without one, ages come from age notes and
/// dates are plain year numbers.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Calendar {
    #[serde(rename = "age")]
    pub ages: Vec<AgeDef>,
    /// How ages number their years unless an age says otherwise.
    pub numbering: Numbering,
    #[serde(rename = "month")]
    pub months: Vec<Month>,
    pub weekdays: Vec<String>,
    /// The weekday of the first day of year 0 on the absolute count (the first weekday if unset).
    pub first_weekday: String,
    #[serde(rename = "festival")]
    pub festivals: Vec<Festival>,
    #[serde(rename = "moon")]
    pub moons: Vec<Moon>,
    /// The present day, as a date. Campaign notes can set their own with a `present` field.
    pub present: String,
    pub fields: Fields,
}

impl Calendar {
    pub fn from_text(text: &str) -> Result<Calendar, String> {
        toml::from_str(text).map_err(|e| format!("calendar: {e}"))
    }

    /// The calendar at `root/.lorewright/calendar.toml`, or the default when there is none.
    pub fn load(root: &Path) -> Result<Calendar, String> {
        match std::fs::read_to_string(root.join(CALENDAR)) {
            Ok(t) => Calendar::from_text(&t),
            Err(_) => Ok(Calendar::default()),
        }
    }

    /// Days in a year: the months' days added up (1 without months).
    pub fn year_days(&self) -> u32 {
        self.months.iter().map(|m| m.days).sum::<u32>().max(1)
    }

    /// Fraction of the year at the start of `day` (1-based) of month `m`.
    fn day_frac(&self, m: usize, day: u32) -> f64 {
        let before: u32 = self.months[..m].iter().map(|x| x.days).sum();
        (before + day.saturating_sub(1)) as f64 / self.year_days() as f64
    }

    /// A month by name, any case.
    pub fn month_named(&self, s: &str) -> Option<usize> {
        self.months.iter().position(|m| m.name.eq_ignore_ascii_case(s))
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Age {
    pub name: String,
    pub note: Option<usize>,
    pub tag: String,
    pub start: Option<f64>,
    pub end: Option<f64>,
    /// Drawn without years: marked vague, or its years aren't set.
    pub vague: bool,
    /// Marked vague in the calendar (not just missing years): never ask for a year here.
    pub marked_vague: bool,
    pub numbering: Numbering,
    pub u0: f64,
    pub u1: f64,
}

impl Age {
    fn dated(&self) -> bool {
        !self.vague && self.start.is_some() && self.end.is_some()
    }
}

/// A stretch of the axis where years map straight onto `u`.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Seg {
    pub y0: f64,
    pub y1: f64,
    pub u0: f64,
    pub u1: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Something that happened.
    Event,
    /// A person's life.
    Life,
    /// Anything else with a start and end: a faction's rise and fall, a city's founding.
    Span,
}

/// How sure a date is.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "how", rename_all = "lowercase")]
pub enum How {
    /// A year (or day).
    Exact,
    /// Roughly: a stretch of years, a part of an age, `c. 450`.
    Around,
    /// Somewhere in an age.
    Age,
    /// In an age with no years: its place in the order only.
    Order,
    /// Placed from another note (`before [[X]]`).
    Relative { anchor: usize, before: bool },
}

/// One place in time, already laid out.
#[derive(Debug, Clone, Serialize)]
pub struct Pos {
    pub u0: f64,
    pub u1: f64,
    /// Years, where the age has them.
    pub years: Option<(f64, f64)>,
    pub age: Option<usize>,
    #[serde(flatten)]
    pub how: How,
    /// The date in the world's own words.
    pub text: String,
}

impl Pos {
    pub fn soft(&self) -> bool {
        !matches!(self.how, How::Exact | How::Order) && (self.u1 - self.u0).abs() > 1e-9
    }
}

/// A teller's version of when something happened.
#[derive(Debug, Clone, Serialize)]
pub struct Account {
    pub teller: String,
    pub start: Pos,
    pub end: Option<Pos>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Mark {
    pub note: usize,
    pub name: String,
    pub kind: Kind,
    /// The note's first trait, for colour.
    #[serde(rename = "trait")]
    pub trait_: String,
    pub start: Pos,
    pub end: Option<Pos>,
    /// The note's whole extent on the axis.
    pub u0: f64,
    pub u1: f64,
    /// Which fields the dates came from, so an edit writes back to the same place.
    pub start_field: Option<String>,
    pub end_field: Option<String>,
    /// The event this one sits inside.
    pub parent: Option<usize>,
    pub tags: Vec<String>,
    pub place: Option<String>,
    pub group: Option<String>,
    pub accounts: Vec<Account>,
    /// A life with a start, no end and nothing saying they died: drawn on to the present day.
    pub ongoing: bool,
}

/// A note that belongs on the timeline but can't be placed yet.
#[derive(Debug, Clone, Serialize)]
pub struct Loose {
    pub note: usize,
    pub name: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Present {
    pub label: String,
    pub pos: Pos,
}

#[derive(Debug, Clone, Serialize)]
pub struct Timeline {
    pub ages: Vec<Age>,
    pub axis: Vec<Seg>,
    pub marks: Vec<Mark>,
    pub loose: Vec<Loose>,
    pub present: Vec<Present>,
    pub months: Vec<Month>,
    pub festivals: Vec<Festival>,
    /// The whole axis, edge to edge.
    pub u0: f64,
    pub u1: f64,
}

/// What a date says before it is laid out.
#[derive(Debug, Clone)]
enum Read {
    /// Years on the absolute count.
    Years {
        lo: f64,
        hi: f64,
        around: bool,
        /// How much of a year each names: 1 for a whole year, less for a month or a day.
        grain: f64,
        text: String,
    },
    /// A part of an age (fractions of it).
    InAge {
        age: usize,
        f0: f64,
        f1: f64,
        text: String,
    },
    /// Before or after a note, or during it.
    From { anchor: usize, rel: Rel },
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Rel {
    Before,
    After,
    During,
}

fn names_of(notes: &[Note]) -> HashMap<String, usize> {
    let mut m = HashMap::new();
    for (i, n) in notes.iter().enumerate() {
        m.entry(n.stem.to_lowercase()).or_insert(i);
    }
    for (i, n) in notes.iter().enumerate() {
        for a in n.field("aliases").map(list_items).unwrap_or_default() {
            m.entry(a.to_lowercase()).or_insert(i);
        }
    }
    m
}

fn first_value<'a>(n: &'a Note, keys: &'a [String]) -> Option<(&'a str, String)> {
    keys.iter().find_map(|k| {
        let v = n.field(k)?;
        let items = list_items(v);
        let s = items.first()?.trim().to_string();
        (!s.is_empty()).then_some((k.as_str(), s))
    })
}

fn number(s: &str) -> Option<f64> {
    let s = s.trim().replace(['_', ','], "");
    s.parse::<f64>().ok().filter(|x| x.is_finite())
}

/// `11500` -> "11500"; `11500.25` -> "11500.25".
fn fmt_num(y: f64) -> String {
    if (y - y.round()).abs() < 1e-9 {
        format!("{}", y.round() as i64)
    } else {
        format!("{y:.2}")
    }
}

fn plain_link(s: &str) -> String {
    let t = s.trim();
    match links(t).first() {
        Some(l) if t.starts_with("[[") => {
            // Keep the display text if there is one.
            t.trim_start_matches("[[")
                .trim_end_matches("]]")
                .split_once('|')
                .map(|(_, d)| d.to_string())
                .unwrap_or_else(|| l.clone())
        }
        _ => t.to_string(),
    }
}

struct Builder<'a> {
    notes: &'a [Note],
    cal: &'a Calendar,
    names: HashMap<String, usize>,
    ages: Vec<Age>,
    axis: Vec<Seg>,
}

impl<'a> Builder<'a> {
    fn resolve(&self, target: &str) -> Option<usize> {
        let t = target.trim();
        let base = t.rsplit('/').next().unwrap_or(t);
        self.names.get(&base.to_lowercase()).copied()
    }

    fn link_in(&self, s: &str) -> Option<usize> {
        links(s).first().and_then(|l| self.resolve(l))
    }

    fn age_of_note(&self, i: usize) -> Option<usize> {
        self.ages.iter().position(|a| a.note == Some(i))
    }

    fn age_named(&self, s: &str) -> Option<usize> {
        let s = s.trim().to_lowercase();
        if s.is_empty() {
            return None;
        }
        if let Some(k) = self.ages.iter().position(|a| a.tag.to_lowercase() == s) {
            return Some(k);
        }
        let bare = |x: &str| x.strip_prefix("the ").unwrap_or(x).to_string();
        if let Some(k) = self
            .ages
            .iter()
            .position(|a| a.name.to_lowercase() == s || bare(&a.name.to_lowercase()) == bare(&s))
        {
            return Some(k);
        }
        self.resolve(&s).and_then(|i| self.age_of_note(i))
    }

    // ----- ages and the axis -----

    fn build_ages(&mut self) {
        let f = &self.cal.fields;
        let year_of = |i: usize, keys: &[String]| -> Option<f64> {
            keys.iter()
                .filter_map(|k| self.notes[i].field(k))
                .find_map(|v| number(scalar(v)))
        };
        let mut ages: Vec<Age> = Vec::new();
        if !self.cal.ages.is_empty() {
            for d in &self.cal.ages {
                let note = self.resolve(if d.note.is_empty() { &d.name } else { &d.note });
                let name = if !d.name.is_empty() {
                    d.name.clone()
                } else if let Some(i) = note {
                    self.notes[i].stem.clone()
                } else {
                    d.note.clone()
                };
                let start = d.start.or_else(|| note.and_then(|i| year_of(i, &f.start)));
                let end = d.end.or_else(|| note.and_then(|i| year_of(i, &f.end)));
                ages.push(Age {
                    name,
                    note,
                    tag: d.tag.clone(),
                    start,
                    end,
                    vague: d.vague || start.is_none(),
                    marked_vague: d.vague,
                    numbering: d.numbering.unwrap_or(self.cal.numbering),
                    u0: 0.,
                    u1: 0.,
                });
            }
        } else {
            let eras: Vec<usize> = (0..self.notes.len())
                .filter(|&i| self.notes[i].traits.contains(&f.age_trait))
                .collect();
            for i in self.order_ages(&eras) {
                let start = year_of(i, &f.start);
                ages.push(Age {
                    name: self.notes[i].stem.clone(),
                    note: Some(i),
                    tag: String::new(),
                    start,
                    end: year_of(i, &f.end),
                    vague: start.is_none(),
                    marked_vague: false,
                    numbering: self.cal.numbering,
                    u0: 0.,
                    u1: 0.,
                });
            }
        }
        let last_open = ages.last().is_some_and(|a| a.end.is_none());
        // An age with a start but no end runs to the next dated age.
        for k in 0..ages.len() {
            if ages[k].start.is_some() && ages[k].end.is_none() {
                let next = ages[k + 1..].iter().find_map(|a| a.start);
                ages[k].end = Some(match next {
                    Some(n) => (n - 1.).max(ages[k].start.unwrap()),
                    None => ages[k].start.unwrap() + 1.,
                });
            }
        }
        // The last age is still going on: it runs to the present day.
        let going_on = ages.last().is_some_and(|a| a.start.is_some())
            && last_open
            && !self.cal.present.trim().is_empty();
        if going_on {
            self.ages = ages.clone();
            if let (Ok(Read::Years { hi, .. }), Some(last)) = (self.read(&self.cal.present), ages.last_mut())
            {
                last.end = last.end.map(|e| e.max(hi.floor()));
            }
        }
        // Lay them out.
        let dated: f64 = ages
            .iter()
            .filter(|a| a.dated())
            .map(|a| (a.end.unwrap() - a.start.unwrap()).max(1.))
            .sum();
        let vague_w = if dated > 0. { (dated * 0.1).max(1.) } else { 100. };
        let mut u = 0.;
        let mut prev_end: Option<f64> = None;
        for a in &mut ages {
            if a.dated() {
                let (s, e) = (a.start.unwrap(), a.end.unwrap());
                if let Some(p) = prev_end {
                    let gap = s - p;
                    if gap > 0. {
                        u += gap;
                    }
                }
                a.u0 = u;
                u += (e - s).max(1.);
                a.u1 = u;
                prev_end = Some(e);
            } else {
                a.u0 = u;
                u += vague_w;
                a.u1 = u;
                prev_end = None;
            }
        }
        self.axis = ages
            .iter()
            .filter(|a| a.dated())
            .map(|a| Seg {
                y0: a.start.unwrap(),
                y1: a.end.unwrap(),
                u0: a.u0,
                u1: a.u1,
            })
            .collect();
        self.ages = ages;
    }

    /// Age notes in order: along their `followed_by` / `preceded_by` chain, else by start year,
    /// else by name.
    fn order_ages(&self, eras: &[usize]) -> Vec<usize> {
        let mut next: HashMap<usize, usize> = HashMap::new();
        let mut has_prev: BTreeSet<usize> = BTreeSet::new();
        for &i in eras {
            let n = &self.notes[i];
            if let Some(j) = n.field("followed_by").and_then(|v| self.link_in(v))
                && eras.contains(&j)
                && j != i
            {
                next.insert(i, j);
                has_prev.insert(j);
            }
            if let Some(j) = n.field("preceded_by").and_then(|v| self.link_in(v))
                && eras.contains(&j)
                && j != i
            {
                next.entry(j).or_insert(i);
                has_prev.insert(i);
            }
        }
        let key = |i: &usize| {
            let start = self
                .cal
                .fields
                .start
                .iter()
                .filter_map(|k| self.notes[*i].field(k))
                .find_map(|v| number(scalar(v)));
            (
                start.is_none(),
                start.map(|s| (s * 1000.) as i64),
                self.notes[*i].stem.to_lowercase(),
            )
        };
        let mut heads: Vec<usize> = eras.iter().copied().filter(|i| !has_prev.contains(i)).collect();
        heads.sort_by_key(key);
        let mut out = Vec::new();
        let mut seen = BTreeSet::new();
        for h in heads {
            let mut cur = Some(h);
            while let Some(c) = cur {
                if !seen.insert(c) {
                    break;
                }
                out.push(c);
                cur = next.get(&c).copied();
            }
        }
        let mut rest: Vec<usize> = eras.iter().copied().filter(|i| !seen.contains(i)).collect();
        rest.sort_by_key(key);
        out.extend(rest);
        out
    }

    fn year_to_u(&self, y: f64) -> f64 {
        year_to_u(&self.axis, y)
    }

    // ----- reading dates -----

    fn read(&self, raw: &str) -> Result<Read, String> {
        let text = scalar(raw).trim();
        if text.is_empty() {
            return Err("empty".into());
        }
        let lower = text.to_lowercase();
        for (word, rel) in [
            ("before ", Rel::Before),
            ("after ", Rel::After),
            ("during ", Rel::During),
        ] {
            if let Some(rest) = lower.strip_prefix(word) {
                let target = links(&text[text.len() - rest.len()..]);
                let anchor = target
                    .first()
                    .and_then(|t| self.resolve(t))
                    .ok_or_else(|| format!("'{}' isn't a note", rest.trim()))?;
                return Ok(Read::From { anchor, rel });
            }
        }
        let mut around = false;
        let mut body = text.to_string();
        for p in ["c. ", "c.", "circa ", "about ", "around ", "~"] {
            if lower.starts_with(p) {
                around = true;
                body = text[p.len()..].trim().to_string();
                break;
            }
        }
        // A leading link names an age (or another note).
        let mut age: Option<usize> = None;
        let mut rest = body.clone();
        if body.starts_with("[[")
            && let Some(close) = body.find("]]")
        {
            let inner = &body[2..close];
            let target = inner.split(['|', '#']).next().unwrap_or(inner);
            let after = body[close + 2..].trim().to_string();
            match self.resolve(target) {
                Some(i) => match self.age_of_note(i) {
                    Some(k) => {
                        age = Some(k);
                        rest = after;
                    }
                    None if after.is_empty() => {
                        return Ok(Read::From {
                            anchor: i,
                            rel: Rel::During,
                        });
                    }
                    None => return Err(format!("'{target}' isn't an age")),
                },
                None => return Err(format!("'{target}' isn't a note")),
            }
        }
        let mut toks: Vec<String> = rest.split_whitespace().map(|s| s.to_string()).collect();
        if age.is_none() && !toks.is_empty() {
            // A tag or age name first (`2A 450`, `Second Age late`), or a tag last (`100 AS`).
            for take in (1..=toks.len().min(4)).rev() {
                let head = toks[..take].join(" ");
                if let Some(k) = self.age_named(&head) {
                    age = Some(k);
                    toks.drain(..take);
                    break;
                }
            }
            if age.is_none()
                && toks.len() >= 2
                && let Some(k) = self.age_named(toks.last().unwrap())
            {
                age = Some(k);
                toks.pop();
            }
        }
        let toks: Vec<&str> = toks.iter().map(|s| s.as_str()).collect();
        let part = |w: &str| match w.to_lowercase().as_str() {
            "early" => Some((0., 1. / 3., "early")),
            "mid" | "middle" => Some((1. / 3., 2. / 3., "mid")),
            "late" => Some((2. / 3., 1., "late")),
            _ => None,
        };
        match (age, toks.as_slice()) {
            (Some(k), []) => Ok(Read::InAge {
                age: k,
                f0: 0.,
                f1: 1.,
                text: self.ages[k].name.clone(),
            }),
            (Some(k), [w]) if part(w).is_some() => {
                let (f0, f1, word) = part(w).unwrap();
                Ok(Read::InAge {
                    age: k,
                    f0,
                    f1,
                    text: format!("{word} {}", self.ages[k].name),
                })
            }
            (_, [first, more @ ..]) => {
                let (lo, hi, grain) = self.years(age, first, more)?;
                let text = if (hi - lo).abs() < 1e-9 && !around {
                    self.world(lo)
                } else if (hi - lo).abs() < 1e-9 {
                    format!("c. {}", self.world(lo))
                } else {
                    format!("{} – {}", self.world(lo), self.world(hi))
                };
                let (lo, hi) = if around && (hi - lo).abs() < 1e-9 {
                    let width = age
                        .and_then(|k| Some(self.ages[k].end? - self.ages[k].start?))
                        .unwrap_or(500.);
                    let d = (width * 0.02).clamp(1., 50.);
                    (lo - d, hi + d)
                } else {
                    (lo, hi)
                };
                Ok(Read::Years {
                    lo,
                    hi,
                    around: around || hi > lo,
                    grain,
                    text,
                })
            }
            _ => Err(format!("can't read '{text}' as a date")),
        }
    }

    /// `450`, `400s`, `450 Elderfall 14`, `450 14 Elderfall` in an age (or on the absolute count): the
    /// first and last it may be, and how much of a year each names.
    fn years(&self, age: Option<usize>, first: &str, more: &[&str]) -> Result<(f64, f64, f64), String> {
        let (n0, n1) = if let Some(d) = first.strip_suffix('s')
            && let Some(n) = number(d)
        {
            let span = if d.ends_with("00") {
                100.
            } else if d.ends_with('0') {
                10.
            } else {
                1.
            };
            (n, n + span - 1.)
        } else {
            let n = number(first).ok_or_else(|| format!("'{first}' isn't a year"))?;
            (n, n)
        };
        let to_abs = |n: f64| -> Result<f64, String> {
            match age {
                Some(k) => {
                    let a = &self.ages[k];
                    if a.vague {
                        return Err(format!("{} has no years", a.name));
                    }
                    Ok(match a.numbering {
                        Numbering::Age => a.start.unwrap_or(0.) + n - 1.,
                        Numbering::Absolute => n,
                    })
                }
                None => Ok(n),
            }
        };
        let (lo, hi) = (to_abs(n0)?, to_abs(n1)?);
        let total = self.cal.year_days() as f64;
        let (day, grain) = match more {
            [] => (0., 1.),
            [m, d] | [d, m] if self.cal.month_named(m).is_some() && d.parse::<u32>().is_ok() => {
                let day = self
                    .cal
                    .day_frac(self.cal.month_named(m).unwrap(), d.parse().unwrap());
                (day, 1. / total)
            }
            [m] if self.cal.month_named(m).is_some() => {
                let k = self.cal.month_named(m).unwrap();
                (self.cal.day_frac(k, 1), self.cal.months[k].days as f64 / total)
            }
            _ => return Err(format!("can't read '{first} {}' as a date", more.join(" "))),
        };
        Ok((lo + day, hi + day, grain))
    }

    /// A year (absolute) in the world's own words.
    fn world(&self, y: f64) -> String {
        world(&self.ages, &self.cal.months, y)
    }
}

/// Where year `y` falls on the axis.
pub fn year_to_u(axis: &[Seg], y: f64) -> f64 {
    if axis.is_empty() {
        return y;
    }
    // The latest that holds it: the first year of an age is its own, not the end of the one before.
    for s in axis.iter().rev() {
        if y >= s.y0 && y <= s.y1 + 1. {
            return s.u0 + (y - s.y0);
        }
    }
    let prev = axis.iter().rfind(|s| s.y1 + 1. < y);
    let next = axis.iter().find(|s| s.y0 > y);
    match (prev, next) {
        (Some(p), Some(n)) => {
            let f = (y - p.y1) / (n.y0 - p.y1).max(1e-9);
            p.u1 + f * (n.u0 - p.u1)
        }
        (None, Some(n)) => n.u0 - (n.y0 - y),
        (Some(p), None) => p.u1 + (y - p.y1 - 1.),
        (None, None) => y,
    }
}

/// The year at `u`, where the axis has years there (not inside an age without them).
pub fn u_to_year(axis: &[Seg], u: f64) -> Option<f64> {
    if axis.is_empty() {
        return Some(u);
    }
    for s in axis {
        if u >= s.u0 && u <= s.u1 {
            return Some(s.y0 + (u - s.u0));
        }
    }
    let first = axis.first()?;
    let last = axis.last()?;
    if u < first.u0 {
        return Some(first.y0 - (first.u0 - u));
    }
    if u > last.u1 {
        return Some(last.y1 + (u - last.u1));
    }
    // Between two dated ages with nothing in between: years run straight on.
    let prev = axis.iter().rfind(|s| s.u1 <= u)?;
    let next = axis.iter().find(|s| s.u0 >= u)?;
    if (next.y0 - prev.y1 - (next.u0 - prev.u1)).abs() < 1e-6 {
        Some(prev.y1 + (u - prev.u1))
    } else {
        None
    }
}

/// A year (absolute) in the world's own words: `2A 450` with tags and per-age numbering,
/// `11500` otherwise; a day too, when the calendar has months and the date isn't the year's start.
pub fn world(ages: &[Age], months: &[Month], y: f64) -> String {
    let whole = y.floor();
    let frac = y - whole;
    let mut out = match ages
        .iter()
        .rfind(|a| a.dated() && whole >= a.start.unwrap() && whole <= a.end.unwrap())
    {
        Some(a) => {
            let n = match a.numbering {
                Numbering::Age => whole - a.start.unwrap() + 1.,
                Numbering::Absolute => whole,
            };
            if a.tag.is_empty() {
                fmt_num(n)
            } else {
                format!("{} {}", a.tag, fmt_num(n))
            }
        }
        None => fmt_num(whole),
    };
    if frac > 1e-6 && !months.is_empty() {
        let total: u32 = months.iter().map(|m| m.days).sum::<u32>().max(1);
        let mut day = (frac * total as f64).round() as u32;
        for m in months {
            if day < m.days {
                out.push_str(&format!(" {} {}", m.name, day + 1));
                break;
            }
            day -= m.days;
        }
    }
    out
}

impl Timeline {
    /// Lay out every dated note in `notes`.
    pub fn build(notes: &[Note], cal: &Calendar) -> Timeline {
        let mut b = Builder {
            notes,
            cal,
            names: names_of(notes),
            ages: Vec::new(),
            axis: Vec::new(),
        };
        b.build_ages();
        let f = &cal.fields;
        let age_notes: BTreeSet<usize> = b.ages.iter().filter_map(|a| a.note).collect();

        // Which notes belong on the strip, and what their dates say.
        struct Raw {
            note: usize,
            kind: Kind,
            start: Option<(String, Result<Read, String>)>,
            end: Option<(String, Result<Read, String>)>,
        }
        let mut raws: Vec<Raw> = Vec::new();
        let mut loose: Vec<Loose> = Vec::new();
        for (i, n) in notes.iter().enumerate() {
            if age_notes.contains(&i) || n.traits.contains(&f.age_trait) {
                continue;
            }
            let is_event = n.traits.iter().any(|c| f.event_traits.contains(c));
            let kind = if is_event {
                Kind::Event
            } else if n.traits.iter().any(|c| f.people_traits.contains(c)) {
                Kind::Life
            } else {
                Kind::Span
            };
            let start = first_value(n, &f.start)
                .or_else(|| if is_event { first_value(n, &f.era) } else { None })
                .map(|(k, v)| (k.to_string(), b.read(&v)));
            let end = first_value(n, &f.end).map(|(k, v)| (k.to_string(), b.read(&v)));
            if start.is_none() && end.is_none() {
                if is_event {
                    loose.push(Loose {
                        note: i,
                        name: n.stem.clone(),
                        reason: "no date or age".into(),
                    });
                }
                continue;
            }
            raws.push(Raw {
                note: i,
                kind,
                start,
                end,
            });
        }

        // Undated events in an age with no years take their place in its order: along their
        // cause links where they have them, else by name.
        let mut slots: HashMap<usize, f64> = HashMap::new();
        {
            let mut by_age: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
            for r in &raws {
                if let Some((_, Ok(Read::InAge { age, f0, f1, .. }))) = &r.start
                    && b.ages[*age].vague
                    && *f0 == 0.
                    && *f1 == 1.
                {
                    by_age.entry(*age).or_default().push(r.note);
                }
            }
            for (k, mut list) in by_age {
                list.sort_by_key(|&i| notes[i].stem.to_lowercase());
                let order = causal_order(&b, &list);
                let a = &b.ages[k];
                let n = order.len() as f64;
                for (pos, i) in order.into_iter().enumerate() {
                    slots.insert(i, a.u0 + (a.u1 - a.u0) * (pos as f64 + 1.) / (n + 1.));
                }
            }
        }

        // Lay out, following relative dates to their anchors.
        let mut placed: HashMap<usize, (Option<Pos>, Option<Pos>)> = HashMap::new();
        let index: HashMap<usize, usize> = raws.iter().enumerate().map(|(k, r)| (r.note, k)).collect();
        fn place(
            b: &Builder,
            raws: &[Raw],
            index: &HashMap<usize, usize>,
            slots: &HashMap<usize, f64>,
            placed: &mut HashMap<usize, (Option<Pos>, Option<Pos>)>,
            visiting: &mut BTreeSet<usize>,
            note: usize,
        ) -> Result<(Option<Pos>, Option<Pos>), String> {
            if let Some(p) = placed.get(&note) {
                return Ok(p.clone());
            }
            let Some(&k) = index.get(&note) else {
                return Err("not on the timeline".into());
            };
            if !visiting.insert(note) {
                return Err("dated from itself in a loop".into());
            }
            let r = &raws[k];
            let mut one = |side: &Option<(String, Result<Read, String>)>,
                           is_end: bool|
             -> Result<Option<Pos>, String> {
                let Some((_, read)) = side else { return Ok(None) };
                let read = read.clone()?;
                Ok(Some(match read {
                    Read::Years {
                        lo, hi, around, text, ..
                    } => {
                        let age = b
                            .ages
                            .iter()
                            .rposition(|a| a.dated() && lo >= a.start.unwrap() && lo <= a.end.unwrap() + 1.);
                        Pos {
                            u0: b.year_to_u(lo),
                            u1: b.year_to_u(hi),
                            years: Some((lo, hi)),
                            age,
                            how: if around { How::Around } else { How::Exact },
                            text,
                        }
                    }
                    Read::InAge { age, f0, f1, text } => {
                        let a = &b.ages[age];
                        if let (false, Some(&u)) = (is_end, slots.get(&note).filter(|_| f0 == 0. && f1 == 1.))
                        {
                            Pos {
                                u0: u,
                                u1: u,
                                years: None,
                                age: Some(age),
                                how: How::Order,
                                text,
                            }
                        } else {
                            let w = a.u1 - a.u0;
                            let years = (!a.vague).then(|| {
                                let (s, e) = (a.start.unwrap(), a.end.unwrap());
                                (s + (e - s) * f0, s + (e - s) * f1)
                            });
                            Pos {
                                u0: a.u0 + w * f0,
                                u1: a.u0 + w * f1,
                                years,
                                age: Some(age),
                                how: if f0 == 0. && f1 == 1. {
                                    How::Age
                                } else {
                                    How::Around
                                },
                                text,
                            }
                        }
                    }
                    Read::From { anchor, rel } => {
                        let (u0, u1, years, age, name) = if let Some(a) = b.age_of_note(anchor) {
                            let ag = &b.ages[a];
                            (ag.u0, ag.u1, ag.start.zip(ag.end), Some(a), ag.name.clone())
                        } else {
                            let (s, e) = place(b, raws, index, slots, placed, visiting, anchor)?;
                            let s = s.or(e.clone()).ok_or("its anchor has no date")?;
                            let e = e.unwrap_or_else(|| s.clone());
                            let years = s.years.zip(e.years).map(|(a, c)| (a.0, c.1));
                            (s.u0, e.u1, years, s.age, b.notes[anchor].stem.clone())
                        };
                        let width = age.map(|a| b.ages[a].u1 - b.ages[a].u0).unwrap_or(100.);
                        let d = (width * 0.01).max(1.);
                        match rel {
                            Rel::Before => Pos {
                                u0: u0 - d,
                                u1: u0 - d,
                                years: years
                                    .map(|y| (y.0 - d, y.0 - d))
                                    .filter(|_| b.ages.is_empty() || age.is_some_and(|a| !b.ages[a].vague)),
                                age,
                                how: How::Relative { anchor, before: true },
                                text: format!("before {name}"),
                            },
                            Rel::After => Pos {
                                u0: u1 + d,
                                u1: u1 + d,
                                years: years
                                    .map(|y| (y.1 + d, y.1 + d))
                                    .filter(|_| b.ages.is_empty() || age.is_some_and(|a| !b.ages[a].vague)),
                                age,
                                how: How::Relative {
                                    anchor,
                                    before: false,
                                },
                                text: format!("after {name}"),
                            },
                            Rel::During => Pos {
                                u0,
                                u1,
                                years,
                                age,
                                how: How::Around,
                                text: format!("during {name}"),
                            },
                        }
                    }
                }))
            };
            let s = one(&r.start, false);
            let e = one(&r.end, true);
            visiting.remove(&note);
            let out = (s?, e?);
            placed.insert(note, out.clone());
            Ok(out)
        }

        let mut marks = Vec::new();
        for r in &raws {
            let mut visiting = BTreeSet::new();
            match place(&b, &raws, &index, &slots, &mut placed, &mut visiting, r.note) {
                Ok((s, e)) => {
                    let Some(start) = s.clone().or_else(|| {
                        e.clone().map(|mut p| {
                            p.text = format!("ended {}", p.text);
                            p
                        })
                    }) else {
                        continue;
                    };
                    let end = if s.is_some() { e } else { None };
                    let n = &notes[r.note];
                    let u0 = start.u0;
                    let u1 = end.as_ref().map(|e| e.u1).unwrap_or(start.u1).max(u0);
                    marks.push(Mark {
                        note: r.note,
                        name: n.stem.clone(),
                        kind: r.kind,
                        trait_: n.traits.first().cloned().unwrap_or_default(),
                        start,
                        end,
                        u0,
                        u1,
                        start_field: r.start.as_ref().map(|(k, _)| k.clone()),
                        end_field: r.end.as_ref().map(|(k, _)| k.clone()),
                        parent: None,
                        tags: n
                            .field("timelines")
                            .map(list_items)
                            .unwrap_or_default()
                            .into_iter()
                            .filter(|t| !t.trim().is_empty())
                            .collect(),
                        place: first_value(n, &f.place).map(|(_, v)| plain_link(&v)),
                        group: first_value(n, &f.group).map(|(_, v)| plain_link(&v)),
                        accounts: Vec::new(),
                        ongoing: false,
                    });
                }
                Err(e) => {
                    let raw = r
                        .start
                        .as_ref()
                        .map(|(k, _)| format!("{k}: {}", notes[r.note].field(k).map(scalar).unwrap_or("")))
                        .unwrap_or_default();
                    loose.push(Loose {
                        note: r.note,
                        name: notes[r.note].stem.clone(),
                        reason: format!("{e} ({raw})"),
                    })
                }
            }
        }
        // Nesting: an event inside another one on the strip.
        let on: BTreeSet<usize> = marks.iter().map(|m| m.note).collect();
        for m in &mut marks {
            m.parent = first_value(&notes[m.note], &f.part_of)
                .and_then(|(_, v)| b.link_in(&v))
                .filter(|p| on.contains(p) && *p != m.note);
        }
        // Accounts: `> [!account] Teller` callouts with their own `date:` / `end:`, and account
        // notes (`about:` the note they retell).
        let mut accounts: BTreeMap<usize, Vec<Account>> = BTreeMap::new();
        for m in &marks {
            for (teller, start, end) in callout_accounts(&notes[m.note].body) {
                if let Some(acc) = b.account(teller, start.as_deref(), end.as_deref()) {
                    accounts.entry(m.note).or_default().push(acc);
                }
            }
        }
        for n in notes {
            if !n.traits.iter().any(|c| c == "account") {
                continue;
            }
            let Some(about) = n.field("about").and_then(|v| b.link_in(v)) else {
                continue;
            };
            let teller = n
                .field("told_by")
                .map(list_items)
                .unwrap_or_default()
                .iter()
                .map(|t| plain_link(t))
                .collect::<Vec<_>>()
                .join(", ");
            let teller = if teller.is_empty() { n.stem.clone() } else { teller };
            let start = first_value(n, &f.start).map(|(_, v)| v);
            let end = first_value(n, &f.end).map(|(_, v)| v);
            if let Some(acc) = b.account(teller, start.as_deref(), end.as_deref()) {
                accounts.entry(about).or_default().push(acc);
            }
        }
        for m in &mut marks {
            if let Some(a) = accounts.remove(&m.note) {
                m.accounts = a;
            }
        }
        marks.sort_by(|a, c| {
            a.u0.partial_cmp(&c.u0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.name.to_lowercase().cmp(&c.name.to_lowercase()))
        });
        loose.sort_by_key(|l| l.name.to_lowercase());

        // The present day: the calendar's, and each campaign's own.
        let mut present = Vec::new();
        let mut add_present = |label: String, raw: &str| {
            if let Ok(r) = b.read(raw)
                && let Some(pos) = b.simple(r)
            {
                present.push(Present { label, pos });
            }
        };
        if !cal.present.trim().is_empty() {
            add_present("Present day".into(), &cal.present);
        }
        for n in notes {
            if n.traits.iter().any(|c| c == "campaign")
                && let Some(v) = n.field("present").map(scalar).filter(|v| !v.trim().is_empty())
            {
                add_present(n.stem.clone(), v);
            }
        }

        // The living run on to the present day (the calendar's own, else the first campaign's).
        if let Some(now) = present.first().map(|p| p.pos.u0) {
            for m in &mut marks {
                let dead = notes[m.note]
                    .field("living_status")
                    .is_some_and(|s| matches!(scalar(s).trim(), "deceased" | "dead"));
                if m.kind == Kind::Life && m.end.is_none() && !dead && m.u0 < now {
                    m.u1 = m.u1.max(now);
                    m.ongoing = true;
                }
            }
        }
        let lo = b.ages.first().map(|a| a.u0).unwrap_or(0.);
        let hi = b.ages.last().map(|a| a.u1).unwrap_or(0.);
        let lo = marks.iter().map(|m| m.u0).fold(lo, f64::min);
        let hi = marks.iter().map(|m| m.u1).fold(hi, f64::max);
        Timeline {
            ages: b.ages,
            axis: b.axis,
            marks,
            loose,
            present,
            months: cal.months.clone(),
            festivals: cal.festivals.clone(),
            u0: lo,
            u1: hi.max(lo + 1.),
        }
    }

    pub fn mark_of(&self, note: usize) -> Option<&Mark> {
        self.marks.iter().find(|m| m.note == note)
    }

    pub fn year_to_u(&self, y: f64) -> f64 {
        year_to_u(&self.axis, y)
    }

    /// The year at `u`; none inside an age without years.
    pub fn u_to_year(&self, u: f64) -> Option<f64> {
        if self.age_at(u).is_some_and(|k| self.ages[k].vague) {
            return None;
        }
        u_to_year(&self.axis, u)
    }

    pub fn world(&self, y: f64) -> String {
        world(&self.ages, &self.months, y)
    }

    /// The age at `u`.
    pub fn age_at(&self, u: f64) -> Option<usize> {
        self.ages.iter().rposition(|a| u >= a.u0 && u <= a.u1)
    }

    /// Marks overlapping `u0..u1`.
    pub fn between(&self, u0: f64, u1: f64) -> Vec<&Mark> {
        let (a, b) = if u0 <= u1 { (u0, u1) } else { (u1, u0) };
        self.marks.iter().filter(|m| m.u1 >= a && m.u0 <= b).collect()
    }

    /// People whose lives cover `u0..u1`. A life with a start and no end runs on to the present.
    pub fn alive(&self, u0: f64, u1: f64) -> Vec<&Mark> {
        self.marks
            .iter()
            .filter(|m| m.kind == Kind::Life)
            .filter(|m| {
                let end = match &m.end {
                    Some(e) => e.u1,
                    None => f64::INFINITY,
                };
                m.start.u0 <= u1 && end >= u0
            })
            .collect()
    }

    /// A date or a note's name as a stretch of the axis.
    pub fn span_of(&self, notes: &[Note], cal: &Calendar, what: &str) -> Result<(f64, f64), String> {
        let names = names_of(notes);
        let bare = what.trim().trim_start_matches("[[").trim_end_matches("]]");
        if let Some(&i) = names.get(&bare.to_lowercase()) {
            if let Some(a) = self.ages.iter().find(|a| a.note == Some(i)) {
                return Ok((a.u0, a.u1));
            }
            if let Some(m) = self.mark_of(i) {
                return Ok((m.u0, m.u1));
            }
            return Err(format!("{bare} isn't on the timeline"));
        }
        let p = self.read(notes, cal, what)?;
        Ok((p.u0, p.u1))
    }

    /// Read a date the way notes write them, laid out on this timeline.
    pub fn read(&self, notes: &[Note], cal: &Calendar, what: &str) -> Result<Pos, String> {
        let b = Builder {
            notes,
            cal,
            names: names_of(notes),
            ages: self.ages.clone(),
            axis: self.axis.clone(),
        };
        let r = b.read(what)?;
        if let Read::From { anchor, rel } = r {
            let (u0, u1) = match self.mark_of(anchor) {
                Some(m) => (m.u0, m.u1),
                None => match b.age_of_note(anchor) {
                    Some(k) => (self.ages[k].u0, self.ages[k].u1),
                    None => return Err(format!("{} isn't on the timeline", notes[anchor].stem)),
                },
            };
            let name = notes[anchor].stem.clone();
            let (u0, u1, text) = match rel {
                Rel::Before => (u0 - 1., u0 - 1., format!("before {name}")),
                Rel::After => (u1 + 1., u1 + 1., format!("after {name}")),
                Rel::During => (u0, u1, format!("during {name}")),
            };
            return Ok(Pos {
                u0,
                u1,
                years: self.u_to_year(u0).zip(self.u_to_year(u1)),
                age: self.age_at(u0),
                how: How::Relative {
                    anchor,
                    before: rel == Rel::Before,
                },
                text,
            });
        }
        b.simple(r).ok_or_else(|| format!("can't place '{what}'"))
    }
}

impl Builder<'_> {
    /// Lay out a date that doesn't depend on other notes.
    fn simple(&self, r: Read) -> Option<Pos> {
        match r {
            Read::Years {
                lo, hi, around, text, ..
            } => Some(Pos {
                u0: self.year_to_u(lo),
                u1: self.year_to_u(hi),
                years: Some((lo, hi)),
                age: self
                    .ages
                    .iter()
                    .rposition(|a| a.dated() && lo >= a.start.unwrap() && lo <= a.end.unwrap() + 1.),
                how: if around { How::Around } else { How::Exact },
                text,
            }),
            Read::InAge { age, f0, f1, text } => {
                let a = &self.ages[age];
                let w = a.u1 - a.u0;
                Some(Pos {
                    u0: a.u0 + w * f0,
                    u1: a.u0 + w * f1,
                    years: (!a.vague).then(|| {
                        let (s, e) = (a.start.unwrap(), a.end.unwrap());
                        (s + (e - s) * f0, s + (e - s) * f1)
                    }),
                    age: Some(age),
                    how: if f0 == 0. && f1 == 1. {
                        How::Age
                    } else {
                        How::Around
                    },
                    text,
                })
            }
            Read::From { .. } => None,
        }
    }

    fn account(&self, teller: String, start: Option<&str>, end: Option<&str>) -> Option<Account> {
        let s = self.simple(self.read(start?).ok()?)?;
        let e = end.and_then(|e| self.simple(self.read(e).ok()?));
        Some(Account {
            teller,
            start: s,
            end: e,
        })
    }
}

/// `(teller, date, end)` for each `> [!account] Teller` callout that gives a date.
fn callout_accounts(body: &str) -> Vec<(String, Option<String>, Option<String>)> {
    let mut out = Vec::new();
    let mut cur: Option<(String, Option<String>, Option<String>)> = None;
    for line in body.lines() {
        let t = line.trim_start();
        if let Some(rest) = t.strip_prefix('>') {
            let rest = rest.trim();
            let lower = rest.to_lowercase();
            if let Some(after) = lower.strip_prefix("[!account]") {
                if let Some(c) = cur.take() {
                    out.push(c);
                }
                let teller = rest[rest.len() - after.len()..]
                    .trim()
                    .trim_start_matches(['-', '+'])
                    .trim();
                cur = Some((plain_link(teller), None, None));
                continue;
            }
            if let Some(c) = cur.as_mut() {
                if let Some(v) = lower.strip_prefix("date:") {
                    c.1 = Some(rest[rest.len() - v.len()..].trim().to_string());
                } else if let Some(v) = lower.strip_prefix("end:") {
                    c.2 = Some(rest[rest.len() - v.len()..].trim().to_string());
                }
            }
        } else if let Some(c) = cur.take() {
            out.push(c);
        }
    }
    out.extend(cur);
    out.into_iter().filter(|c| c.1.is_some()).collect()
}

/// `list` in an order that keeps causes before what they caused, where the notes say so.
fn causal_order(b: &Builder, list: &[usize]) -> Vec<usize> {
    let f = &b.cal.fields;
    let set: BTreeSet<usize> = list.iter().copied().collect();
    // edges: a -> c means a comes first.
    let mut after: HashMap<usize, BTreeSet<usize>> = HashMap::new();
    for &i in list {
        let n = &b.notes[i];
        for k in &f.after {
            for t in n.field(k).map(links).unwrap_or_default() {
                if let Some(j) = b.resolve(&t).filter(|j| set.contains(j) && *j != i) {
                    after.entry(i).or_default().insert(j);
                }
            }
        }
        for k in &f.before {
            for t in n.field(k).map(links).unwrap_or_default() {
                if let Some(j) = b.resolve(&t).filter(|j| set.contains(j) && *j != i) {
                    after.entry(j).or_default().insert(i);
                }
            }
        }
    }
    let mut out = Vec::new();
    let mut done = BTreeSet::new();
    while out.len() < list.len() {
        let next = list
            .iter()
            .copied()
            .find(|i| !done.contains(i) && after.get(i).is_none_or(|d| d.iter().all(|j| done.contains(j))))
            .or_else(|| list.iter().copied().find(|i| !done.contains(i)));
        let Some(i) = next else { break };
        done.insert(i);
        out.push(i);
    }
    out
}

/// Where a new date for note `note` goes, and what to write there: back into the field the date
/// came from where that makes sense (an `aat-*` year stays a plain number, so a
/// Timelines plugin that reads it keeps working), else `date` (or `end`). Refuses a date that can't be read, and a
/// year inside an age marked vague.
pub fn write_target(
    tl: &Timeline,
    notes: &[Note],
    cal: &Calendar,
    note: usize,
    end: bool,
    value: &str,
) -> Result<(String, String), String> {
    let value = value.trim();
    let pos = tl.read(notes, cal, value)?;
    if let Some(a) = pos.age.map(|k| &tl.ages[k])
        && a.marked_vague
        && pos.years.is_some()
    {
        return Err(format!("{} keeps no years", a.name));
    }
    let mark = tl.mark_of(note);
    let from = mark.and_then(|m| {
        if end {
            m.end_field.clone()
        } else {
            m.start_field.clone()
        }
    });
    let plain = match (&pos.how, pos.years) {
        (How::Exact, Some((y, _))) => Some(fmt_num(y)),
        _ => None,
    };
    let default = if end { "end" } else { "date" }.to_string();
    Ok(match from {
        Some(f) if f.starts_with("aat-") => match plain {
            Some(y) => (f, y),
            None => (default, value.to_string()),
        },
        Some(f) if cal.fields.era.contains(&f) => (default, value.to_string()),
        Some(f) => (f, value.to_string()),
        None => (default, value.to_string()),
    })
}

/// What `dates migrate` would write: `(note path, field, value)` for each note whose start or end
/// is only in an older key, copied into `date` / `end` in the world's own form.
pub fn migrate(notes: &[Note], cal: &Calendar) -> Vec<(String, String, String)> {
    let tl = Timeline::build(notes, cal);
    let mut out = Vec::new();
    for m in &tl.marks {
        let n = &notes[m.note];
        for (field, from, pos) in [
            ("date", &m.start_field, Some(&m.start)),
            ("end", &m.end_field, m.end.as_ref()),
        ] {
            let (Some(from), Some(pos)) = (from, pos) else {
                continue;
            };
            if from == field
                || !from.starts_with("aat-")
                || n.field(field).is_some_and(|v| !scalar(v).trim().is_empty())
            {
                continue;
            }
            if let (How::Exact, Some((y, _))) = (&pos.how, pos.years) {
                out.push((n.rel.clone(), field.to_string(), tl.world(y)));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(rel: &str, fm: &str) -> Note {
        Note::parse(rel.into(), &format!("---\n{fm}\n---\n"))
    }

    fn vault() -> Vec<Note> {
        vec![
            note(
                "A1.md",
                "components: [era]\naat-event-start-date: 1\naat-event-end-date: 1000\nfollowed_by: \"[[A2]]\"",
            ),
            note(
                "A2.md",
                "components: [era]\naat-event-start-date: 1001\naat-event-end-date: 2000\npreceded_by: \"[[A1]]\"\nfollowed_by: \"[[A3]]\"",
            ),
            note("A3.md", "components: [era]\npreceded_by: \"[[A2]]\""),
            note("Founding.md", "components: [event]\naat-event-start-date: 500"),
            note("War.md", "components: [event]\ndate: 1500\nend: 1600"),
            note(
                "Battle.md",
                "components: [event]\ndate: 1550\npart_of: \"[[War]]\"",
            ),
            note("Omen.md", "components: [event]\ndate: before [[Battle]]"),
            note("Later.md", "components: [event]\nera: \"[[A2]]\""),
            note(
                "Fall.md",
                "components: [event]\nera: \"[[A3]]\"\ncaused_by:\n  - \"[[Rise]]\"",
            ),
            note("Rise.md", "components: [event]\nera: \"[[A3]]\""),
            note("Lost.md", "components: [event]"),
            note("Hero.md", "components: [character]\nborn: 1520\ndied: 1580"),
            note("Odd.md", "components: [event]\ndate: sometime"),
            note("Told.md", "components: [event]\ndate: 900"),
        ]
    }

    #[test]
    fn ages_in_order_with_vague_last() {
        let n = vault();
        let tl = Timeline::build(&n, &Calendar::default());
        let names: Vec<&str> = tl.ages.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["A1", "A2", "A3"]);
        assert!(tl.ages[2].vague);
        assert!(!tl.ages[0].vague);
        assert!(tl.ages[1].u0 >= tl.ages[0].u1);
    }

    #[test]
    fn places_events() {
        let n = vault();
        let tl = Timeline::build(&n, &Calendar::default());
        let m = |s: &str| tl.marks.iter().find(|m| m.name == s).unwrap();
        assert_eq!(m("Founding").start.how, How::Exact);
        assert!(m("War").u1 > m("War").u0);
        assert_eq!(m("Battle").parent, Some(4));
        assert!(m("Omen").u0 < m("Battle").u0);
        assert_eq!(m("Later").start.how, How::Age);
        // Vague age: order only, causes first.
        assert_eq!(m("Fall").start.how, How::Order);
        assert!(m("Rise").u0 < m("Fall").u0);
        assert!(m("Rise").start.years.is_none());
        assert!(tl.loose.iter().any(|l| l.name == "Lost"));
        assert!(tl.loose.iter().any(|l| l.name == "Odd"));
        assert_eq!(tl.alive(tl.year_to_u(1530.), tl.year_to_u(1530.)).len(), 1);
        assert_eq!(tl.alive(tl.year_to_u(1590.), tl.year_to_u(1595.)).len(), 0);
    }

    #[test]
    fn calendar_tags_and_numbering() {
        let n = vault();
        let cal = Calendar::from_text(
            r#"
numbering = "age"
[[age]]
note = "A1"
tag = "1A"
[[age]]
note = "A2"
tag = "2A"
[[age]]
note = "A3"
vague = true
[[month]]
name = "Thaw"
days = 30
[[month]]
name = "Frost"
days = 30
"#,
        )
        .unwrap();
        let tl = Timeline::build(&n, &cal);
        assert_eq!(tl.world(1500.), "2A 500");
        assert_eq!(tl.world(500.), "1A 500");
        let p = tl.read(&n, &cal, "2A 500").unwrap();
        assert_eq!(p.years, Some((1500., 1500.)));
        let p = tl.read(&n, &cal, "2A late").unwrap();
        assert_eq!(p.how, How::Around);
        let p = tl.read(&n, &cal, "2A 400s").unwrap();
        assert_eq!(p.years, Some((1400., 1499.)));
        let p = tl.read(&n, &cal, "2A 500 Frost 1").unwrap();
        assert_eq!(p.years.unwrap().0, 1500.5);
        assert_eq!(tl.world(1500.5), "2A 500 Frost 1");
        assert!(tl.read(&n, &cal, "A3 12").is_err());
        assert!(tl.ages[2].marked_vague);
        let p = tl.read(&n, &cal, "500 2A").unwrap();
        assert_eq!(p.years, Some((1500., 1500.)));
    }

    #[test]
    fn the_last_age_runs_to_the_present() {
        let n = [
            note("Old.md", "components: [era]\nstart: 1\nend: 1000"),
            note("Lost.md", "components: [era]"),
            note("New.md", "components: [era]\nstart: 1001"),
            note("Fire.md", "components: [event]\ndate: NA 120"),
            note("Dawn.md", "components: [event]\ndate: NA 1"),
        ];
        let with = |present: &str| {
            let text = format!(
                "numbering = \"age\"\npresent = \"{present}\"\n[[age]]\nnote = \"Old\"\n[[age]]\nnote = \"Lost\"\nvague = true\n[[age]]\nnote = \"New\"\ntag = \"NA\"\n"
            );
            Timeline::build(&n, &Calendar::from_text(&text).unwrap())
        };
        let tl = with("NA 256");
        assert_eq!(tl.ages[2].end, Some(1256.));
        assert_eq!(tl.world(1120.), "NA 120");
        let fire = tl.marks.iter().find(|m| m.name == "Fire").unwrap();
        assert!(fire.u0 > tl.ages[2].u0 && fire.u0 < tl.ages[2].u1);
        let dawn = tl.marks.iter().find(|m| m.name == "Dawn").unwrap();
        assert_eq!(dawn.u0, tl.ages[2].u0);
        // Its first year comes after the age nobody can date, not at the end of the one before that.
        assert_eq!(tl.year_to_u(1001.), tl.ages[2].u0);
        assert!(tl.ages[2].u0 >= tl.ages[1].u1);
        assert_eq!(tl.world(1001.), "NA 1");
        assert_eq!(tl.age_at(tl.ages[2].u0), Some(2));
        // Without a present day nobody can say how long it has been.
        assert_eq!(with("").ages[2].end, Some(1002.));
        assert_eq!(with("one day").ages[2].end, Some(1002.));
    }

    #[test]
    fn accounts_from_callouts() {
        let mut n = vault();
        n.push(Note::parse(
            "Siege.md".into(),
            "---\ncomponents: [event]\ndate: 1200\n---\nText.\n\n> [!account] [[The Empire]]\n> date: 1250\n> They say it held longer.\n",
        ));
        let tl = Timeline::build(&n, &Calendar::default());
        let m = tl.marks.iter().find(|m| m.name == "Siege").unwrap();
        assert_eq!(m.accounts.len(), 1);
        assert_eq!(m.accounts[0].teller, "The Empire");
        assert_eq!(m.accounts[0].start.years, Some((1250., 1250.)));
    }

    #[test]
    fn migrate_copies_old_keys() {
        let n = vault();
        let out = migrate(&n, &Calendar::default());
        assert!(
            out.iter()
                .any(|(rel, f, v)| rel == "Founding.md" && f == "date" && v == "500")
        );
        assert!(!out.iter().any(|(rel, ..)| rel == "War.md"));
    }
}
