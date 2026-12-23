//! Worlds in which everything is true, with each date written as exactly or as roughly as people write them:
//! no rule may report any of them. Then the same worlds with one thing made impossible, which has to be found.

use std::fmt::Write as _;

use lorewright_continuity::CONTINUITY;
use lorewright_core::check::{Findings, run};
use lorewright_core::{Schema, Vault};
use lorewright_plugin::Plugin;

/// Three ages: years 1 to 300, a hundred years nobody counted, and 401 on.
const CALENDAR: &str = r#"
numbering = "age"
[[age]]
note = "First Age"
tag = "1A"
start = 1
end = 300
[[age]]
note = "Lost Age"
tag = "LA"
vague = true
[[age]]
note = "Second Age"
tag = "2A"
start = 401
[[month]]
name = "Frost"
days = 30
[[month]]
name = "Harvest"
days = 30
"#;

const YEAR: i64 = 60;

/// Numbers in a fixed order, so that a failure comes back.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, below: i64) -> i64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % below.max(1) as u64) as i64
    }

    /// From `a` to `b`, both in.
    fn within(&mut self, a: i64, b: i64) -> i64 {
        a + self.roll(b - a + 1)
    }
}

struct Event {
    name: String,
    start: i64,
    end: i64,
}

/// A day as somebody might write it.
fn written(dice: &mut Dice, day: i64, events: &[Event]) -> String {
    let (year, of_year) = (day.div_euclid(YEAR), day.rem_euclid(YEAR));
    if !events.is_empty() && dice.roll(5) == 0 {
        let e = &events[dice.roll(events.len() as i64) as usize];
        return match day {
            d if d < e.start => format!("before [[{}]]", e.name),
            d if d > e.end => format!("after [[{}]]", e.name),
            _ => format!("during [[{}]]", e.name),
        };
    }
    let (tag, name, first, last) = match year {
        ..=300 => ("1A", "First Age", 1, 300),
        301..=400 => ("LA", "Lost Age", 301, 400),
        _ => ("2A", "Second Age", 401, 700),
    };
    let through = (day - first * YEAR) as f64 / ((last + 1 - first) * YEAR) as f64;
    let part = ["early", "mid", "late"][((through * 3.) as usize).min(2)];
    let y = year - first + 1;
    // An age still going on has no third to be in.
    let (parts, years) = (tag != "2A", tag != "LA");
    let month = if of_year < 30 { "Frost" } else { "Harvest" };
    match dice.roll(9) {
        0 => format!("\"[[{name}]]\""),
        1 if parts => format!("{tag} {part}"),
        _ if !years => tag.to_string(),
        2 => format!("c. {tag} {}", (y + dice.within(-8, 8)).max(1)),
        3 if y >= 100 => format!("{tag} {}00s", y / 100),
        4 if y >= 10 => format!("{tag} {}0s", y / 10),
        5 => format!("{tag} {y} {month}"),
        6 | 7 => format!("{tag} {y} {month} {}", of_year % 30 + 1),
        _ => format!("{tag} {y}"),
    }
}

struct Person {
    name: String,
    born: i64,
    died: i64,
    child_of: Option<usize>,
}

/// A true world. `wrong` puts somebody at an event a hundred years after their death, both dated to the day.
fn world(seed: u64, wrong: bool) -> Vec<(String, String)> {
    let mut dice = Dice(seed * 0x9e37_79b9 + 1);
    let mut notes: Vec<(String, String)> = Vec::new();
    let mut add = |name: &str, kind: &str, fields: String| {
        notes.push((
            name.to_string(),
            format!("---\ncomponents: [{kind}]\n{fields}---\n"),
        ));
    };
    for age in ["First Age", "Lost Age", "Second Age"] {
        add(age, "era", String::new());
    }
    let mut people: Vec<Person> = Vec::new();
    for i in 0..12 {
        let parent = (i > 3).then(|| dice.roll(i) as usize);
        let born = match parent {
            Some(p) => people[p].born + dice.within(16 * YEAR, 40 * YEAR),
            None => dice.within(2 * YEAR, 500 * YEAR),
        };
        // Whoever has children lives to see them.
        let died = born + dice.within(41 * YEAR, 80 * YEAR);
        people.push(Person {
            name: format!("Person {i}"),
            born,
            died,
            child_of: parent,
        });
    }
    let mut events: Vec<Event> = Vec::new();
    for i in 0..14 {
        let start = dice.within(2 * YEAR, 560 * YEAR);
        let end = start + if dice.roll(2) == 0 { 0 } else { dice.roll(5 * YEAR) };
        let mut fields = String::new();
        let _ = writeln!(fields, "date: {}", written(&mut dice, start, &events));
        if end > start {
            let _ = writeln!(fields, "end: {}", written(&mut dice, end, &events));
        }
        let there = |p: &&Person| p.born <= end && p.died >= start;
        let _ = writeln!(fields, "participants:");
        for p in people.iter().filter(there) {
            let _ = writeln!(fields, "  - \"[[{}]]\"", p.name);
        }
        let _ = writeln!(fields, "caused_by:");
        for e in events.iter().filter(|e| e.start <= start) {
            let _ = writeln!(fields, "  - \"[[{}]]\"", e.name);
        }
        if let Some(e) = events.iter().find(|e| e.start <= start && e.end >= end) {
            let _ = writeln!(fields, "part_of: \"[[{}]]\"", e.name);
        }
        let name = format!("Event {i}");
        add(&name, "event", fields);
        events.push(Event { name, start, end });
    }
    for p in &people {
        let (born, died) = (
            written(&mut dice, p.born, &events),
            written(&mut dice, p.died, &events),
        );
        let mut fields = format!("born: {born}\ndied: {died}\nliving_status: deceased\nfriends:\n");
        for f in people
            .iter()
            .filter(|f| f.name != p.name && f.born <= p.died && f.died >= p.born)
        {
            let _ = writeln!(fields, "  - \"[[{}]]\"", f.name);
        }
        if let Some(parent) = p.child_of {
            let _ = writeln!(fields, "parents: [\"[[{}]]\"]", people[parent].name);
        }
        add(&p.name, "character", fields);
    }
    // One title, handed on from one to the next at death or before.
    let mut fields = "holders:\n".to_string();
    let mut from = 0;
    let mut in_turn: Vec<&Person> = people.iter().collect();
    in_turn.sort_by_key(|p| p.died);
    for p in in_turn {
        let start = from.max(p.born);
        if start < p.died {
            let end = dice.within(start, p.died);
            let (a, b) = (written(&mut dice, start, &[]), written(&mut dice, end, &[]));
            let _ = writeln!(
                fields,
                "  - \"[[{}]] ({} to {})\"",
                p.name,
                a.replace('"', ""),
                b.replace('"', "")
            );
            from = end;
        }
    }
    add("Reeve", "title", fields);
    if wrong {
        add(
            "Ghost",
            "character",
            "born: 2A 1 Frost 1\ndied: 2A 60 Frost 1\n".into(),
        );
        add(
            "Late",
            "event",
            "date: 2A 160 Frost 1\nparticipants: [\"[[Ghost]]\"]\n".into(),
        );
    }
    notes
}

fn check(notes: &[(String, String)]) -> Findings {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join(".lorewright")).unwrap();
    std::fs::write(dir.path().join(".lorewright/calendar.toml"), CALENDAR).unwrap();
    for (name, text) in notes {
        std::fs::write(dir.path().join(format!("{name}.md")), text).unwrap();
    }
    let vault = Vault::open(dir.path()).unwrap();
    assert_eq!(vault.notes.len(), notes.len());
    run(
        &CONTINUITY.check_rules(),
        &Default::default(),
        &vault,
        &Schema::default(),
    )
}

#[test]
fn a_true_world_has_no_contradictions() {
    for seed in 1..=200 {
        let notes = world(seed, false);
        let found = check(&notes);
        if let Some((kind, list)) = found.iter().next() {
            let f = &list[0];
            let about = notes.iter().filter(|(name, _)| {
                f.rel == format!("{name}.md") || f.message.contains(&format!("[[{name}]]"))
            });
            let about: String = about.map(|(name, text)| format!("{name}\n{text}")).collect();
            panic!("world {seed}: {kind}: {}: {}\n{about}", f.rel, f.message);
        }
        let found = check(&world(seed, true));
        assert_eq!(found.values().flatten().count(), 1, "world {seed}: {found:?}");
    }
}
