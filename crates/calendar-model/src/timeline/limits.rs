//! What is certain about when things were: the earliest and the latest each date can mean.
//!
//! A [`Timeline`](super::Timeline) puts every note somewhere, so that it can be drawn. That is no ground for
//! saying two notes contradict each other: `450` is anywhere in that year, `c. 450` is a guess, an age
//! without years has no scale, and a date that can't be read says nothing. [`Limits::before`] is true only
//! when no reading of the two dates puts them the other way round.

use std::collections::{BTreeSet, HashMap};

use super::{Age, Builder, Calendar, Kind, Read, Rel, first_value, names_of};
use lorewright_core::note::{Note, links, scalar};

/// One edge of a stretch of time.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Edge {
    /// Nothing is known on this side.
    Open,
    At {
        /// On the absolute count, where there are years.
        year: Option<f64>,
        /// Which age, and how far through it.
        age: Option<(usize, f64)>,
    },
}

/// When something was, as far as it is certain.
#[derive(Debug, Clone, PartialEq)]
pub struct Moment {
    lo: Edge,
    hi: Edge,
    /// It was before this note, whenever that was (`before [[X]]`).
    before: Option<usize>,
    /// It was after this one.
    after: Option<usize>,
    /// The note whose date it is.
    note: Option<usize>,
    day: bool,
    /// The date as it is written, without link brackets. Empty when nothing is written for it.
    pub text: String,
}

impl Moment {
    fn open(text: String) -> Moment {
        Moment {
            lo: Edge::Open,
            hi: Edge::Open,
            before: None,
            after: None,
            note: None,
            day: false,
            text,
        }
    }

    /// The day it was, as a year with a fraction, for a date written to the day.
    pub fn day(&self) -> Option<f64> {
        match self.lo {
            Edge::At { year, .. } if self.day => year,
            _ => None,
        }
    }

    /// The first and last year it can be, each if it is known.
    fn years(&self) -> (Option<f64>, Option<f64>) {
        let year = |e: Edge| match e {
            Edge::At { year, .. } => year,
            Edge::Open => None,
        };
        (year(self.lo), year(self.hi))
    }
}

/// When a note began and ended.
#[derive(Debug, Clone)]
pub struct Stay {
    pub kind: Kind,
    pub start: Option<Moment>,
    pub end: Option<Moment>,
    /// The fields the dates are in. An event placed only by its age has that field for its start.
    pub start_field: String,
    pub end_field: String,
}

/// The dates of a whole vault.
#[derive(Debug, Clone)]
pub struct Limits {
    stays: Vec<Option<Stay>>,
    ages: Vec<Age>,
    /// The ages known to come after each one, by the calendar file or the ages' own links.
    later: Vec<BTreeSet<usize>>,
    /// The calendar's present day.
    pub present: Option<Moment>,
}

/// Years a rough date is given on either side, when half its own length is less.
const GRACE: f64 = 10.;

impl Limits {
    pub fn build(notes: &[Note], cal: &Calendar) -> Limits {
        Reader::new(notes, cal).all()
    }

    pub fn of(&self, note: usize) -> Option<&Stay> {
        self.stays.get(note)?.as_ref()
    }

    /// Whether `a` was over before `b`, however their dates are read.
    pub fn before(&self, a: &Moment, b: &Moment) -> bool {
        let named = |by: Option<usize>, other: &Moment| by.is_some() && by == other.note;
        named(a.before, b) || named(b.after, a) || self.up_to(a.hi, b.lo)
    }

    /// At least how many years lie between the end of `a` and the start of `b`; None when that isn't known.
    pub fn least_years(&self, a: &Moment, b: &Moment) -> Option<f64> {
        Some(b.years().0? - a.years().1?)
    }

    /// At most how many years lie between `a` and `b`.
    pub fn most_years(&self, a: &Moment, b: &Moment) -> Option<f64> {
        Some(b.years().1? - a.years().0?)
    }

    /// Whether `p` is no later than `q`.
    fn up_to(&self, p: Edge, q: Edge) -> bool {
        let (Edge::At { year: py, age: pa }, Edge::At { year: qy, age: qa }) = (p, q) else {
            return false;
        };
        match (py, qy, pa, qa) {
            (Some(p), Some(q), ..) => p <= q + 1e-9,
            (.., Some((a, f)), Some((b, g))) if a == b => f <= g + 1e-9,
            (.., Some((a, _)), Some((b, _))) => self.later[a].contains(&b),
            _ => false,
        }
    }

    /// The note of the age that all of `m` is in, where that is certain.
    pub fn age_note(&self, m: &Moment) -> Option<usize> {
        let (
            Edge::At {
                age: Some((a, _)), ..
            },
            Edge::At {
                age: Some((b, _)), ..
            },
        ) = (m.lo, m.hi)
        else {
            return None;
        };
        self.ages[a].note.filter(|_| a == b)
    }
}

/// Reads dates against one vault's ages and notes.
pub struct Reader<'a> {
    b: Builder<'a>,
    later: Vec<BTreeSet<usize>>,
    /// The ages whose last year is known, rather than taken to be.
    closed: Vec<bool>,
    raw: Vec<Option<Raw>>,
}

struct Raw {
    kind: Kind,
    start: Option<(String, String)>,
    end: Option<(String, String)>,
}

impl<'a> Reader<'a> {
    pub fn new(notes: &'a [Note], cal: &'a Calendar) -> Reader<'a> {
        let mut b = Builder {
            notes,
            cal,
            names: names_of(notes),
            ages: Vec::new(),
            axis: Vec::new(),
        };
        b.build_ages();
        let later = later(&b);
        let closed = (0..b.ages.len())
            .map(|k| {
                let own = match cal.ages.get(k) {
                    Some(d) if d.end.is_some() => true,
                    _ => b.ages[k].note.is_some_and(|i| {
                        let mut ends = cal.fields.end.iter().filter_map(|f| notes[i].field(f));
                        ends.any(|v| super::number(scalar(v)).is_some())
                    }),
                };
                own || b.ages.get(k + 1).is_some_and(Age::dated)
            })
            .collect();
        let raw = notes.iter().map(|n| raw(n, &b)).collect();
        Reader {
            b,
            later,
            closed,
            raw,
        }
    }

    /// A date as notes write it. One that can't be read is certain of nothing.
    pub fn read(&self, text: &str) -> Moment {
        self.moment(text, &mut BTreeSet::new())
    }

    /// The note of the age that a date names (`[[The Second Age]]`, `2A late`), when it names no year.
    pub fn age_note(&self, text: &str) -> Option<usize> {
        match self.b.read(text) {
            Ok(Read::InAge { age, .. }) => self.b.ages[age].note,
            _ => None,
        }
    }

    /// The date of every note.
    pub fn all(&self) -> Limits {
        let stays = (0..self.raw.len())
            .map(|i| self.stay(i, &mut BTreeSet::new()))
            .collect();
        let present = Some(self.b.cal.present.trim())
            .filter(|p| !p.is_empty())
            .map(|p| self.read(p));
        Limits {
            stays,
            present,
            ages: self.b.ages.clone(),
            later: self.later.clone(),
        }
    }

    fn stay(&self, i: usize, asked: &mut BTreeSet<usize>) -> Option<Stay> {
        if let Some(k) = self.b.age_of_note(i) {
            let (start, end) = self.age(k);
            let of = |edge, year: Option<f64>| Moment {
                lo: edge,
                hi: edge,
                note: Some(i),
                ..Moment::open(year.map(|y| self.b.world(y)).unwrap_or_default())
            };
            let a = &self.b.ages[k];
            let last = a.end.filter(|_| self.closed[k]);
            return Some(Stay {
                kind: Kind::Span,
                start: Some(of(start, a.start)),
                end: Some(of(end, last)),
                start_field: String::new(),
                end_field: String::new(),
            });
        }
        let raw = self.raw[i].as_ref()?;
        // A date that leads back to itself is certain of nothing.
        if !asked.insert(i) {
            return None;
        }
        let mut read = |side: &Option<(String, String)>| {
            let (field, text) = side.as_ref()?;
            let moment = Moment {
                note: Some(i),
                ..self.moment(text, asked)
            };
            Some((field.clone(), moment))
        };
        let (start, end) = (read(&raw.start), read(&raw.end));
        asked.remove(&i);
        let field = |side: &Option<(String, Moment)>| side.as_ref().map(|s| s.0.clone()).unwrap_or_default();
        Some(Stay {
            kind: raw.kind,
            start_field: field(&start),
            end_field: field(&end),
            start: start.map(|s| s.1),
            end: end.map(|s| s.1),
        })
    }

    /// The first and last edge of an age.
    fn age(&self, k: usize) -> (Edge, Edge) {
        let a = &self.b.ages[k];
        let at = |year, f| Edge::At {
            year,
            age: Some((k, f)),
        };
        if !a.dated() {
            return (at(None, 0.), at(None, 1.));
        }
        let end = match self.closed[k] {
            true => at(a.end.map(|e| e + 1.), 1.),
            false => Edge::Open,
        };
        (at(a.start, 0.), end)
    }

    /// The age a year is in for certain, for setting it against an age without years.
    fn age_with(&self, year: f64, first: bool) -> Option<(usize, f64)> {
        let holds = |k: &usize| {
            let a = &self.b.ages[*k];
            // The last age goes on for as long as there are years.
            let ends = match (self.closed[*k], k + 1 == self.b.ages.len()) {
                (true, _) => a.end.map(|e| e + 1.),
                (false, true) => Some(f64::INFINITY),
                (false, false) => None,
            };
            a.dated() && a.start.is_some_and(|s| s <= year) && ends.is_some_and(|e| year <= e)
        };
        let mut all = 0..self.b.ages.len();
        let k = if first { all.find(holds) } else { all.rfind(holds) }?;
        Some((k, 0.5))
    }

    fn moment(&self, text: &str, asked: &mut BTreeSet<usize>) -> Moment {
        let shown = scalar(text).trim().replace("[[", "").replace("]]", "");
        let open = Moment::open(shown);
        match self.b.read(text) {
            Err(_) => open,
            Ok(Read::Years {
                lo,
                hi,
                around,
                grain,
                ..
            }) => {
                let grace = if around { GRACE.max((hi - lo) / 2.) } else { 0. };
                let (lo, hi) = (lo - grace, hi + grain + grace);
                // The last edge belongs to the age that ends there, not the one that begins.
                let (first, last) = (self.age_with(lo, false), self.age_with(hi, true));
                let at = |year, age| Edge::At {
                    year: Some(year),
                    age,
                };
                Moment {
                    lo: at(lo, first),
                    hi: at(hi, last),
                    day: !around
                        && self.b.cal.year_days() > 1
                        && grain * self.b.cal.year_days() as f64 <= 1.01,
                    ..open
                }
            }
            Ok(Read::InAge { age, f0, f1, .. }) => {
                let (lo, hi) = self.age(age);
                // `late` is no exact third.
                let grace = (f1 - f0) / 2.;
                let within = |f: f64, edge: Edge| {
                    if f <= 0. || f >= 1. {
                        return edge;
                    }
                    let a = &self.b.ages[age];
                    let year = a.dated().then(|| {
                        let (s, e) = (a.start.unwrap(), a.end.unwrap() + 1.);
                        s + (e - s) * f
                    });
                    match a.dated() && !self.closed[age] {
                        true => Edge::Open,
                        false => Edge::At {
                            year,
                            age: Some((age, f)),
                        },
                    }
                };
                Moment {
                    lo: within(f0 - grace, lo),
                    hi: within(f1 + grace, hi),
                    ..open
                }
            }
            Ok(Read::From { anchor, rel }) => {
                let stay = self.stay(anchor, asked);
                let (start, end) = stay.map_or((None, None), |s| {
                    // An event with one date was then; anything else goes on until it is said to end.
                    let end = s
                        .end
                        .or_else(|| s.start.clone().filter(|_| s.kind == Kind::Event));
                    (s.start, end)
                });
                let edge = |m: &Option<Moment>, last: bool| match m {
                    Some(m) if last => m.hi,
                    Some(m) => m.lo,
                    None => Edge::Open,
                };
                match rel {
                    Rel::Before => Moment {
                        hi: edge(&start.or(end), true),
                        before: Some(anchor),
                        ..open
                    },
                    Rel::After => Moment {
                        lo: edge(&end.or(start), false),
                        after: Some(anchor),
                        ..open
                    },
                    Rel::During => Moment {
                        lo: edge(&start, false),
                        hi: edge(&end, true),
                        ..open
                    },
                }
            }
        }
    }
}

fn raw(n: &Note, b: &Builder) -> Option<Raw> {
    let f = &b.cal.fields;
    if n.traits.contains(&f.age_trait) {
        return None;
    }
    let has = |list: &[String]| n.traits.iter().any(|t| list.contains(t));
    let kind = if has(&f.event_traits) {
        Kind::Event
    } else if has(&f.people_traits) {
        Kind::Life
    } else {
        Kind::Span
    };
    let own = |(k, v): (&str, String)| (k.to_string(), v);
    let era = || first_value(n, &f.era).filter(|_| kind == Kind::Event);
    let start = first_value(n, &f.start).or_else(era).map(own);
    let end = first_value(n, &f.end).map(own);
    (start.is_some() || end.is_some()).then_some(Raw { kind, start, end })
}

/// The ages known to come after each age. The timeline has to draw ages in some order, by name if nothing
/// else says; only what the vault says counts here.
fn later(b: &Builder) -> Vec<BTreeSet<usize>> {
    let n = b.ages.len();
    if !b.cal.ages.is_empty() {
        return (0..n).map(|k| (k + 1..n).collect()).collect();
    }
    let mut next: HashMap<usize, Vec<usize>> = HashMap::new();
    for (k, a) in b.ages.iter().enumerate() {
        let Some(note) = a.note.map(|i| &b.notes[i]) else {
            continue;
        };
        let linked = |field: &str| {
            let to = note.field(field).map(links).unwrap_or_default();
            let ages = to.iter().filter_map(|t| b.age_of_note(b.resolve(t)?));
            ages.filter(|j| *j != k).collect::<Vec<_>>()
        };
        for j in linked("followed_by") {
            next.entry(k).or_default().push(j);
        }
        for j in linked("preceded_by") {
            next.entry(j).or_default().push(k);
        }
    }
    let reach = |k: usize| {
        let mut seen = BTreeSet::new();
        let mut todo = vec![k];
        while let Some(j) = todo.pop() {
            todo.extend(next.get(&j).into_iter().flatten().filter(|x| seen.insert(**x)));
        }
        seen
    };
    let mut all: Vec<BTreeSet<usize>> = (0..n).map(reach).collect();
    // Two ages that each come after the other say nothing.
    for k in 0..n {
        let both: Vec<usize> = all[k].iter().copied().filter(|&j| all[j].contains(&k)).collect();
        for j in both {
            all[k].remove(&j);
            all[j].remove(&k);
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    const AGES: &str = r#"
numbering = "age"
[[age]]
note = "First"
tag = "1A"
start = 1
end = 1000
[[age]]
note = "Lost"
tag = "LA"
vague = true
[[age]]
note = "Second"
tag = "2A"
start = 1001
[[month]]
name = "Frost"
days = 30
[[month]]
name = "Harvest"
days = 30
"#;

    fn note(name: &str, head: &str) -> Note {
        Note::parse(format!("{name}.md"), &format!("---\n{head}\n---\n"))
    }

    fn check(cal: &str, notes: &[Note], pairs: &[(&str, &str, bool)]) {
        let cal = Calendar::from_text(cal).unwrap();
        let limits = Limits::build(notes, &cal);
        let r = Reader::new(notes, &cal);
        for (a, b, want) in pairs {
            let (x, y) = (r.read(a), r.read(b));
            assert_eq!(limits.before(&x, &y), *want, "{a} before {b}: {x:?} {y:?}");
            assert!(!(*want && limits.before(&y, &x)), "{b} before {a} as well");
        }
    }

    #[test]
    fn a_date_is_as_long_as_it_is_written() {
        check(
            AGES,
            &[],
            &[
                ("1A 450", "1A 451", true),
                ("1A 450", "1A 450", false),
                // The month may be before the day, or the year's end after it.
                ("1A 450", "1A 450 Harvest 3", false),
                ("1A 450 Frost", "1A 450 Frost 20", false),
                ("1A 450 Frost", "1A 450 Harvest 1", true),
                ("1A 450 Frost 1", "1A 450 Frost 2", true),
                ("1A 450 Frost 1", "1A 450 Frost 1", false),
                ("1A 1000", "2A 1", true),
            ],
        );
    }

    #[test]
    fn a_rough_date_is_given_room() {
        check(
            AGES,
            &[],
            &[
                ("c. 1A 450", "1A 460", false),
                ("c. 1A 450", "1A 600", true),
                ("1A 400s", "1A 520", false),
                ("1A 400s", "1A 700", true),
                ("1A early", "1A late", true),
                ("1A early", "1A mid", false),
                ("1A early", "1A 400", false),
                ("1A early", "1A 600", true),
            ],
        );
    }

    #[test]
    fn an_age_without_years_is_only_before_or_after() {
        check(
            AGES,
            &[],
            &[
                ("LA", "LA", false),
                ("LA early", "LA late", true),
                ("1A 990", "LA", true),
                ("1A", "LA", true),
                ("LA", "2A 5", true),
                ("LA", "2A", true),
                ("1A", "2A", true),
                ("nonsense", "2A 5", false),
                ("1A 5", "", false),
            ],
        );
    }

    #[test]
    fn ages_nothing_puts_in_order_have_none() {
        let loose = [
            note("Alder", "components: [era]"),
            note("Birch", "components: [era]"),
        ];
        check("", &loose, &[("[[Alder]]", "[[Birch]]", false)]);
        let chained = [
            note("Alder", "components: [era]"),
            note("Birch", "components: [era]\nfollowed_by: \"[[Alder]]\""),
        ];
        check(
            "",
            &chained,
            &[
                ("[[Alder]]", "[[Birch]]", false),
                ("[[Birch]]", "[[Alder]]", true),
            ],
        );
    }

    #[test]
    fn a_date_from_another_note_is_only_a_side_of_it() {
        let notes = [
            note("Siege", "components: [event]\ndate: 450\nend: 455"),
            note("Loop", "components: [event]\ndate: after [[Pool]]"),
            note("Pool", "components: [event]\ndate: after [[Loop]]"),
        ];
        check(
            "",
            &notes,
            &[
                ("before [[Siege]]", "460", true),
                ("before [[Siege]]", "450", false),
                ("440", "after [[Siege]]", true),
                ("before [[Siege]]", "300", false),
                ("during [[Siege]]", "456", true),
                ("during [[Siege]]", "452", false),
                ("after [[Loop]]", "3", false),
            ],
        );
        let limits = Limits::build(&notes, &Calendar::default());
        let siege = limits.of(0).unwrap();
        let cal = Calendar::default();
        let r = Reader::new(&notes, &cal);
        let start = siege.start.as_ref().unwrap();
        assert!(limits.before(&r.read("before [[Siege]]"), start));
        assert!(limits.before(siege.end.as_ref().unwrap(), &r.read("after [[Siege]]")));
    }
}
