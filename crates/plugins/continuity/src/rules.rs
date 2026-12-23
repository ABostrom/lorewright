//! The rules. Each is a warning, and reports only what is certain ([`World`]).

use std::collections::{BTreeMap, BTreeSet};

use lorewright_calendar_model::Kind;
use lorewright_calendar_model::limits::Moment;
use lorewright_core::Vault;
use lorewright_core::check::{Cx, Finding, Fix, Level, Rule};
use lorewright_core::note::scalar;
use lorewright_core::query;
use lorewright_ties_graph::kin::Family;

use crate::key;
use crate::own::{self, Must};
use crate::world::{End, Start, Term, World, dated, linked, name, names, setting};

/// The rules, in report order.
pub static RULES: &[&dyn Rule] = &[
    &EndBeforeStart,
    &WrongEra,
    &CauseAfterEffect,
    &OutsideItsEvent,
    &ParticipantDates,
    &TwoPlaces,
    &FamilyDates,
    &NoOverlap,
    &HolderDates,
    &TwoHolders,
    &LivingStatus,
    &Custom,
];

/// A rule of this pack: its kind, and what it finds.
macro_rules! rule {
    ($(#[$about:meta])* $name:ident, $kind:literal, $check:expr) => {
        $(#[$about])*
        pub struct $name;
        impl Rule for $name {
            fn kind(&self) -> &'static str {
                $kind
            }
            fn default_level(&self) -> Level {
                Level::Warning
            }
            fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
                let find: fn(&Cx, &World, &mut Vec<Finding>) = $check;
                find(cx, &World::of(cx), out)
            }
        }
    };
}

fn all(vault: &Vault) -> std::ops::Range<usize> {
    0..vault.notes.len()
}

fn found(vault: &Vault, on: usize, message: String) -> Finding {
    Finding::new(&vault.notes[on].rel, message)
}

/// Whether a note has one of these traits, dated or not.
fn has_trait(vault: &Vault, i: usize, traits: &[String]) -> bool {
    vault.notes[i].traits.iter().any(|t| traits.contains(t))
}

/// Whether two notes come up for the first time, in either order: most ties are written on both.
fn first(seen: &mut BTreeSet<(usize, usize)>, a: usize, b: usize) -> bool {
    seen.insert((a.min(b), a.max(b)))
}

rule!(
    /// A note whose own end comes before its start: dead before they were born.
    EndBeforeStart,
    "end before start",
    |cx, w, out| {
        for i in all(cx.vault) {
            let Some(stay) = w.stay(i) else { continue };
            if let (Some(start), Some(end)) = (&stay.start, &stay.end)
                && w.limits.before(end, start)
            {
                let (from, to) = (&stay.start_field, &stay.end_field);
                let why = match from.is_empty() {
                    true => format!(
                        "this age ends{} before it starts{}",
                        dated(&end.text),
                        dated(&start.text)
                    ),
                    false => format!("{to}: {} is before {from}: {}", end.text, start.text),
                };
                out.push(found(cx.vault, i, why));
            }
        }
    }
);

rule!(
    /// A date outside the age that the note says it is in.
    WrongEra,
    "wrong era",
    |cx, w, out| {
        for i in all(cx.vault) {
            let Some((field, era)) = &w.eras[i] else { continue };
            // An event with no date of its own is dated by its age.
            if w.stay(i).is_none_or(|s| s.start_field == *field) || w.skips(*era) {
                continue;
            }
            let Some(why) = w.apart(cx.vault, i, *era) else {
                continue;
            };
            let mut f = found(cx.vault, i, format!("{field}: {why}")).guess();
            let real = w.at(i, Start).and_then(|m| w.limits.age_note(m));
            if let Some(real) = real.filter(|r| r != era) {
                let link = cx.vault.link_to(real);
                let as_link = cx.vault.notes[i].field(field).is_some_and(|v| v.contains("[["));
                let value = if as_link { format!("[[{link}]]") } else { link };
                f = f.fix(Fix::new("set-era", &cx.vault.notes[i].rel, "set", field, value));
            }
            out.push(f);
        }
    }
);

rule!(
    /// An event that began before what caused it, or that leads back to itself.
    CauseAfterEffect,
    "cause after effect",
    |cx, w, out| {
        let event = |i: &usize| !w.skips(*i) && has_trait(cx.vault, *i, &w.cal.fields.event_traits);
        let mut causes: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        let mut seen = BTreeSet::new();
        let fields = &w.cal.fields;
        for (list, must) in [
            (&fields.after, Must::StartAfter),
            (&fields.before, Must::StartBefore),
        ] {
            for i in all(cx.vault).filter(event) {
                for (field, j) in linked(cx.vault, i, list).into_iter().filter(|(_, j)| event(j)) {
                    let (effect, cause) = if must == Must::StartAfter { (i, j) } else { (j, i) };
                    causes.entry(effect).or_default().push(cause);
                    if let Some(why) = broken(cx.vault, w, must, i, j)
                        && seen.insert((effect, cause))
                    {
                        out.push(found(cx.vault, i, format!("{field}: {why}")));
                    }
                }
            }
        }
        for ring in rings(&causes) {
            let way = way(cx.vault, &ring);
            out.push(found(
                cx.vault,
                ring[0],
                format!("this event is a cause of itself: {way}"),
            ));
        }
    }
);

rule!(
    /// An event outside the event that it is part of.
    OutsideItsEvent,
    "outside its event",
    |cx, w, out| {
        for i in all(cx.vault).filter(|i| w.is(*i, Kind::Event)) {
            for (field, whole) in linked(cx.vault, i, &w.cal.fields.part_of) {
                if w.is(whole, Kind::Event)
                    && let Some(why) = broken(cx.vault, w, Must::Within, i, whole)
                {
                    out.push(found(cx.vault, i, format!("{field}: {why}")));
                }
            }
        }
    }
);

rule!(
    /// Somebody at an event after their death or before their birth.
    ParticipantDates,
    "participant dates",
    |cx, w, out| {
        let fields = names(key::PARTICIPANTS);
        for i in all(cx.vault).filter(|i| w.is(*i, Kind::Event)) {
            for (field, who) in linked(cx.vault, i, &fields) {
                if let Some(why) = w.apart(cx.vault, i, who) {
                    out.push(found(cx.vault, i, format!("{field}: {why}")));
                }
            }
        }
    }
);

rule!(
    /// Somebody at two events on one day, in places that aren't within one another.
    TwoPlaces,
    "two places at once",
    |cx, w, out| {
        let vault = cx.vault;
        let (fields, places) = (names(key::PARTICIPANTS), &w.cal.fields.place);
        // Where somebody was each day. A day is a fraction of a year: compared to a thousandth of one.
        let mut days: BTreeMap<(usize, i64), Vec<(usize, usize)>> = BTreeMap::new();
        let per_year = w.cal.year_days() as f64 * 1000.;
        for i in all(vault).filter(|i| w.is(*i, Kind::Event)) {
            let day = |side| {
                w.at(i, side)
                    .and_then(|m| m.day())
                    .map(|d| (d * per_year).round() as i64)
            };
            let (Some(day), Some((_, place))) = (
                day(Start).filter(|d| day(End) == Some(*d)),
                linked(vault, i, places).into_iter().next(),
            ) else {
                continue;
            };
            for (_, who) in linked(vault, i, &fields) {
                if has_trait(vault, who, &w.cal.fields.people_traits) {
                    days.entry((who, day)).or_default().push((i, place));
                }
            }
        }
        for ((who, _), at) in days {
            for (k, &(a, here)) in at.iter().enumerate() {
                for &(b, there) in &at[k + 1..] {
                    if !w.skips(who) && separate(vault, places, here, there) {
                        let day = w.at(a, Start).map_or("", |m| m.text.as_str());
                        let at = |event, place| {
                            format!("{} ({})", name(vault, who, event), name(vault, who, place))
                        };
                        let why = format!(
                            "at {} and {} on the same day{}",
                            at(a, here),
                            at(b, there),
                            dated(day)
                        );
                        out.push(found(vault, who, why));
                    }
                }
            }
        }
    }
);

/// Whether two places are known to be apart: neither is within the other, and it is known where both are, or
/// they are of one kind, such as two towns.
fn separate(vault: &Vault, fields: &[String], a: usize, b: usize) -> bool {
    let around = |place: usize| {
        let (mut seen, mut todo) = (BTreeSet::new(), vec![place]);
        while let Some(p) = todo.pop() {
            todo.extend(
                linked(vault, p, fields)
                    .into_iter()
                    .map(|l| l.1)
                    .filter(|q| seen.insert(*q)),
            );
        }
        seen
    };
    let (of_a, of_b) = (around(a), around(b));
    let kind = |i: usize| vault.notes[i].traits.first();
    let known = (!of_a.is_empty() && !of_b.is_empty()) || (kind(a).is_some() && kind(a) == kind(b));
    a != b && known && !of_a.contains(&b) && !of_b.contains(&a)
}

rule!(
    /// A child older than their parent, or born long after a parent's death, or their own ancestor.
    FamilyDates,
    "family dates",
    |cx, w, out| {
        let vault = cx.vault;
        let family = Family::of(vault);
        let least = setting(key::PARENT_AGE).parse::<f64>().unwrap_or(0.);
        for child in all(vault).filter(|i| !w.skips(*i)) {
            for &parent in family.parents(child).iter().filter(|p| !w.skips(**p)) {
                let told = |side| w.say(vault, child, (child, Start), (parent, side));
                let Some(born) = w.at(child, Start) else { continue };
                let older = w.at(parent, Start).and_then(|p| w.limits.most_years(p, born));
                if w.before((child, Start), (parent, Start)) {
                    let why = w.say(vault, child, (parent, Start), (child, Start));
                    out.push(found(vault, child, format!("parent: {why}")));
                } else if older.is_some_and(|years| years <= least) {
                    let why = format!(
                        "parent: [[{}]] was born{}, less than {} before this {}{}",
                        vault.notes[parent].stem,
                        dated(w.at(parent, Start).map_or("", |m| m.text.as_str())),
                        count(least),
                        vault.notes[child].traits.first().map_or("note", String::as_str),
                        dated(&born.text),
                    );
                    out.push(found(vault, child, why));
                } else if let Some(died) = w.at(parent, End)
                    && w.limits.before(died, born)
                    // A father may die before the birth, so where there are years, one has to have gone by.
                    && w.limits.least_years(died, born).is_none_or(|years| years >= 1.)
                {
                    out.push(found(vault, child, format!("parent: {}", told(End))));
                }
            }
        }
        let parents = all(vault)
            .map(|i| (i, family.parents(i).iter().copied().collect()))
            .collect();
        for ring in rings(&parents)
            .into_iter()
            .filter(|r| !r.iter().any(|i| w.skips(*i)))
        {
            let why = format!(
                "{} is their own ancestor: {}",
                name(vault, ring[0], ring[0]),
                way(vault, &ring)
            );
            out.push(found(vault, ring[0], why));
        }
    }
);

fn count(years: f64) -> String {
    if years == 1. {
        "a year".into()
    } else {
        format!("{years} years")
    }
}

rule!(
    /// Two notes tied to each other that share no time: friends who never lived at once, a member of a
    /// house that had ended.
    NoOverlap,
    "no overlap",
    |cx, w, out| {
        let fields = names(key::OVERLAP);
        let mut seen = BTreeSet::new();
        for i in all(cx.vault) {
            for (field, j) in linked(cx.vault, i, &fields) {
                if let Some(why) = w.apart(cx.vault, i, j)
                    && first(&mut seen, i, j)
                {
                    out.push(found(cx.vault, i, format!("{field}: {why}")));
                }
            }
        }
    }
);

rule!(
    /// A title held outside its holder's life, or now by somebody dead.
    HolderDates,
    "holder dates",
    |cx, w, out| {
        let (vault, field) = (cx.vault, setting(key::HOLDERS));
        for t in w.terms.iter().filter(|t| !w.skips(t.title) && !w.skips(t.holder)) {
            let who = name(vault, t.title, t.holder);
            let (start, end) = (t.start.as_ref(), t.end.as_ref());
            let (born, died) = (w.at(t.holder, Start), w.at(t.holder, End));
            let over = |a, b| matches!((a, b), (Some(a), Some(b)) if w.limits.before(a, b));
            let text = |m: Option<&Moment>| dated(m.map_or("", |m| &m.text));
            let why = if over(end, start) {
                format!(
                    "the term of {who} ends{} before it starts{}",
                    text(end),
                    text(start)
                )
            } else if over(start, born) {
                format!(
                    "the term of {who} starts{} before their birth{}",
                    text(start),
                    text(born)
                )
            } else if over(died, start) {
                format!(
                    "the term of {who} starts{} after their death{}",
                    text(start),
                    text(died)
                )
            } else if over(died, end) {
                format!(
                    "the term of {who} ends{} after their death{}",
                    text(end),
                    text(died)
                )
            } else if t.ongoing && died.is_some_and(|died| past(w, died)) {
                format!(
                    "the term of {who} goes on ({}), but they are dead{}",
                    t.text(),
                    text(died)
                )
            } else {
                continue;
            };
            out.push(found(vault, t.title, format!("{field}: {why}")));
        }
        let (current, status) = (vec![setting(key::CURRENT)], setting(key::STATUS));
        for i in all(vault).filter(|i| !w.skips(*i)) {
            for (field, who) in linked(vault, i, &current)
                .into_iter()
                .filter(|(_, j)| !w.skips(*j))
            {
                let died = w.at(who, End).filter(|_| w.is(who, Kind::Life));
                let dead = died.is_some_and(|died| past(w, died)) || says(vault, who, &status, DEAD);
                if dead {
                    let date = dated(died.map_or("", |m| m.text.as_str()));
                    out.push(found(
                        vault,
                        i,
                        format!("{field}: {} is dead{date}", name(vault, i, who)),
                    ));
                }
            }
        }
    }
);

rule!(
    /// Two people with one title at the same time.
    TwoHolders,
    "two holders at once",
    |cx, w, out| {
        // Whether `a` had certainly begun by the time `b` ended.
        let under_way = |a: &Term, b: &Term| match (&a.start, &b.end) {
            (Some(start), Some(end)) => w.limits.before(start, end),
            _ => b.ongoing,
        };
        for (k, a) in w.terms.iter().enumerate() {
            let rest = w.terms[k + 1..].iter().take_while(|b| b.title == a.title);
            for b in rest.filter(|b| b.holder != a.holder && !w.skips(a.title)) {
                if under_way(a, b) && under_way(b, a) {
                    let term = |t: &Term| format!("{} ({})", name(cx.vault, a.title, t.holder), t.text());
                    let why = format!("{}: {} overlaps {}", setting(key::HOLDERS), term(a), term(b));
                    out.push(found(cx.vault, a.title, why));
                }
            }
        }
    }
);

/// Whether something was over by the present day, where the calendar has one.
fn past(w: &World, m: &Moment) -> bool {
    w.limits
        .present
        .as_ref()
        .is_none_or(|now| w.limits.before(m, now))
}

const LIVING: &[&str] = &["living", "alive"];
const DEAD: &[&str] = &["deceased", "dead"];

/// Whether a note's field holds one of these words.
fn says(vault: &Vault, i: usize, field: &str, words: &[&str]) -> bool {
    let own = vault.notes[i].field(field).map(scalar).unwrap_or_default();
    words.iter().any(|w| w.eq_ignore_ascii_case(own.trim()))
}

rule!(
    /// Somebody marked as living who has died.
    LivingStatus,
    "living status",
    |cx, w, out| {
        let (vault, status) = (cx.vault, setting(key::STATUS));
        for i in all(vault).filter(|i| w.is(*i, Kind::Life)) {
            let Some(stay) = w.stay(i) else { continue };
            let Some(died) = &stay.end else { continue };
            let past = w
                .limits
                .present
                .as_ref()
                .is_none_or(|now| w.limits.before(died, now));
            if !past || !says(vault, i, &status, LIVING) {
                continue;
            }
            let own = vault.notes[i].field(&status).map(scalar).unwrap_or_default();
            let why = format!("{status}: {}, but {}: {}", own.trim(), stay.end_field, died.text);
            let mut f = found(vault, i, why).guess();
            let known = cx
                .schema
                .field(&vault.notes[i].traits, &status)
                .map(|f| &f.values);
            if let Some(dead) = DEAD
                .iter()
                .find(|d| known.is_some_and(|k| k.iter().any(|v| v == *d)))
            {
                f = f.fix(Fix::new(
                    "set-deceased",
                    &vault.notes[i].rel,
                    "set",
                    &status,
                    *dead,
                ));
            }
            out.push(f);
        }
    }
);

rule!(
    /// The vault's own rules, and what is wrong with the set-up.
    Custom,
    "custom date rule",
    |cx, w, out| {
        let (rules, trouble) = own::load(&cx.vault.root);
        out.extend(w.trouble.iter().chain(&trouble).map(|why| Finding::new("", why)));
        for r in rules {
            let fields = [r.field];
            let of = |i: &usize| query::matches(&r.notes, &cx.vault.notes[*i], Some(cx.schema));
            for i in all(cx.vault).filter(of) {
                for (field, j) in linked(cx.vault, i, &fields) {
                    if let Some(why) = broken(cx.vault, w, r.must, i, j) {
                        out.push(found(cx.vault, i, format!("{field}: {why}")));
                    }
                }
            }
        }
    }
);

/// How `i` breaks what it must be to `j`, as a sentence on `i`.
fn broken(vault: &Vault, w: &World, must: Must, i: usize, j: usize) -> Option<String> {
    let after = |late, early| w.before(early, late).then(|| w.say(vault, i, late, early));
    let began = || after((j, Start), (i, Start)).or_else(|| after((i, Start), (j, End)));
    match must {
        Must::Overlap => w.apart(vault, i, j),
        Must::StartDuring => began(),
        Must::Within => began().or_else(|| after((i, End), (j, End))),
        Must::StartAfter => after((j, Start), (i, Start)),
        Must::StartBefore => after((i, Start), (j, Start)),
    }
}

/// `[[A]], [[B]], [[A]]`: the way round a ring.
fn way(vault: &Vault, ring: &[usize]) -> String {
    let round = ring.iter().chain(&ring[..1]);
    round
        .map(|&i| format!("[[{}]]", vault.notes[i].stem))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The ways that lead back to where they began, each once, from its first note.
fn rings(next: &BTreeMap<usize, Vec<usize>>) -> Vec<Vec<usize>> {
    let mut out = Vec::new();
    let mut done = BTreeSet::new();
    for &from in next.keys() {
        // The way to where the walk is, and how many of each one's links it has taken.
        let mut path: Vec<(usize, usize)> = Vec::new();
        if done.insert(from) {
            path.push((from, 0));
        }
        while let Some((at, taken)) = path.last_mut() {
            let Some(&to) = next.get(at).and_then(|n| n.get(*taken)) else {
                path.pop();
                continue;
            };
            *taken += 1;
            if let Some(k) = path.iter().position(|(i, _)| *i == to) {
                let mut ring: Vec<usize> = path[k..].iter().map(|p| p.0).collect();
                let low = (0..ring.len()).min_by_key(|&k| ring[k]).unwrap_or(0);
                ring.rotate_left(low);
                if !out.contains(&ring) {
                    out.push(ring);
                }
            } else if done.insert(to) {
                path.push((to, 0));
            }
        }
    }
    out
}
