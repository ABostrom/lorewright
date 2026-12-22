//! Every control of the Calendar panel, driven as a user would.

use std::path::PathBuf;

use lorewright_calendar::panel::make;
use lorewright_core::Vault;
use lorewright_panel::*;

const CALENDAR: &str = r#"
numbering = "age"
present = "2A 310 Harvest 12"
weekdays = ["One", "Two", "Three", "Four"]
[[age]]
note = "The Second Age"
tag = "2A"
start = 1001
end = 2000
[[month]]
name = "Thaw"
days = 30
[[month]]
name = "Harvest"
days = 30
[[festival]]
name = "Harvest Fair"
month = "Harvest"
day = 15
[[moon]]
name = "Pale"
cycle = 29.5
full = "2A 1 Thaw 14"
"#;

/// A vault on disk, taken away when the test ends.
struct World(PathBuf);

impl std::ops::Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl World {
    fn new(tag: &str, calendar: &str) -> World {
        let root = std::env::temp_dir().join(format!("lw-calendar-panel-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::create_dir_all(root.join(".lorewright")).unwrap();
        let w = World(root);
        w.calendar(calendar);
        for (name, date) in [
            ("The Fair Riot", "date: 2A 310 Harvest 15"),
            ("The Thaw Vow", "date: 2A 309 Thaw 3"),
            ("The Long Quiet", "date: 2A 312"),
            ("Undated", "status: draft"),
        ] {
            let text = format!("---\ncomponents: [event]\n{date}\n---\nText.\n");
            std::fs::write(w.0.join(format!("docs/{name}.md")), text).unwrap();
        }
        w
    }

    fn calendar(&self, text: &str) {
        std::fs::write(self.0.join(".lorewright/calendar.toml"), text).unwrap();
    }

    fn vault(&self) -> Vault {
        Vault::open(&self.0).unwrap()
    }
}

fn mode(d: &Driver) -> String {
    d.node("mode").props.text("value").unwrap().to_string()
}

/// The days' squares, with the empty ones round them.
fn weeks(d: &Driver) -> Vec<usize> {
    d.tree()
        .walk()
        .filter(|n| n.kind == "row" && n.children.iter().any(|c| c.kind == "card"))
        .map(|n| n.children.len())
        .collect()
}

#[test]
fn the_month_shows_its_days_and_turns() {
    let w = World::new("month", CALENDAR);
    let mut d = Driver::open(make, w.vault(), None);
    // It opens on the present day's month.
    for words in [
        "Harvest · 2A 310",
        "Harvest Fair",
        "The Fair Riot",
        "Four",
        "Pale: ",
    ] {
        assert!(d.shows(words), "{words} in {:#?}", d.words());
    }
    assert!(weeks(&d).iter().all(|n| *n == 4), "{:?}", weeks(&d));
    let cards: Vec<&Node> = d.tree().walk().filter(|n| n.kind == "card").collect();
    assert_eq!(cards.len(), 30);
    let today: Vec<_> = cards
        .iter()
        .filter(|c| c.props.text("border").is_some())
        .collect();
    assert!(today.len() == 1 && today[0].walk().any(|n| n.props.text("text") == Some("12")));
    // The one moon shows on every day, and says which it is.
    let moons = d
        .tree()
        .walk()
        .filter(|n| n.props.text("tip").is_some_and(|t| t.starts_with("Pale: ")));
    assert_eq!(moons.count(), 30);
    // A day's note is a link to it.
    let riot = d.tree().walk().find(|n| n.kind == "note").unwrap();
    assert_eq!(riot.props.text("note"), Some("The Fair Riot.md"));

    d.click("next");
    assert!(d.shows("Thaw · 2A 311"));
    d.click("prev");
    d.click("prev");
    assert!(d.shows("Thaw · 2A 310") && !d.shows("Harvest Fair"));
    assert_eq!(d.node("today").props.text("tip"), Some("2A 310 Harvest 12"));
    d.click("today");
    assert!(d.shows("Harvest · 2A 310"));
}

#[test]
fn the_year_shows_its_months_and_opens_one() {
    let w = World::new("year", CALENDAR);
    let mut d = Driver::open(make, w.vault(), None);
    d.set("mode", "year");
    for words in ["60 days in a year", "15 Harvest Fair", "1 dated note", "30 days"] {
        assert!(d.shows(words), "{words} in {:#?}", d.words());
    }
    assert!(d.node("month:1").props.text("border").is_some());
    assert!(d.node("month:0").props.text("border").is_none());
    d.click("next");
    d.click("next");
    assert!(d.shows("2A 312") && d.shows("In 2A 312, day unknown") && d.shows("The Long Quiet"));
    assert_eq!(d.node("prev").props.text("tip"), Some("The year before"));
    d.click("month:0");
    assert!(mode(&d) == "month" && d.shows("Thaw · 2A 312") && d.shows("The Long Quiet"));
    d.set("mode", "year");
    d.click("today");
    assert!(mode(&d) == "month" && d.shows("Harvest · 2A 310"));
}

#[test]
fn it_follows_the_open_note() {
    let w = World::new("follow", CALENDAR);
    let mut d = Driver::open(make, w.vault(), None);
    d.open_note("The Thaw Vow");
    assert!(d.shows("Thaw · 2A 309"));
    d.open_note("The Long Quiet");
    assert!(mode(&d) == "year" && d.shows("2A 312"));
    d.open_note("Undated");
    assert!(d.shows("2A 312"));
    d.open_note("The Fair Riot");
    assert!(mode(&d) == "month" && d.shows("Harvest · 2A 310"));

    // Opened again, it is where it was left.
    d.set("mode", "year");
    d.click("prev");
    let saved = d.panel().save();
    let d = Driver::reopen(make, saved, w.vault(), None);
    assert!(mode(&d) == "year" && d.shows("2A 309"));
}

#[test]
fn a_missing_or_broken_calendar_says_so() {
    let w = World::new("none", "");
    let mut d = Driver::open(make, w.vault(), None);
    assert!(d.shows("This vault's calendar has no months yet"));
    w.calendar("months = 3 = 4");
    d.change_vault(w.vault());
    assert!(d.shows("The calendar file has a problem"));
    // Without weekdays: rows of ten. Of several moons, only the new and the full show.
    let two = CALENDAR.replace("weekdays = [\"One\", \"Two\", \"Three\", \"Four\"]", "");
    w.calendar(&format!("{two}[[moon]]\nname = \"Ash\"\ncycle = 10\n"));
    d.change_vault(w.vault());
    assert_eq!(weeks(&d), [10, 10, 10]);
    let tips: Vec<&str> = d.tree().walk().filter_map(|n| n.props.text("tip")).collect();
    let moons: Vec<&&str> = tips.iter().filter(|t| t.contains(": ")).collect();
    assert!(!moons.is_empty() && moons.iter().all(|t| t.ends_with("new") || t.ends_with("full")));
}
