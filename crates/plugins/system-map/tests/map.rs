//! The system map on real folders of notes: the panel driven as the app drives it, the command, the rule,
//! and what it asks of the plugins for tasks and code, with those on and off.

use std::path::Path;

use lorewright_code_wiki_api::{CODE_WIKI, STANDING, Standing, Stands};
use lorewright_core::visibility::Trust;
use lorewright_core::{Schema, Vault, check};
use lorewright_dataview::Reader;
use lorewright_drawing::Drawing;
use lorewright_panel::{Answer, Click, Driver, Event, Props, Request, Saved, Shape};
use lorewright_plugin::contract::Contract;
use lorewright_plugin::{CommandCx, Disk, Info, JobCx, Kind, Plugin, Plugins, Settings};
use lorewright_system_map::SYSTEM_MAP;
use lorewright_tasks::TASK_BOARD;

/// Stands in for the Code wiki plugin, which needs a repository: the Weather and its page on fog are behind.
struct FakeWiki;

impl Plugin for FakeWiki {
    fn info(&self) -> Info {
        Info::new("fake-wiki", "Fake wiki", "for tests", Kind::Tool)
    }

    fn contracts(&self) -> Vec<Contract> {
        let page = |name: &str, at: &str, changed: &[&str]| Stands {
            note: format!("Systems/{name}.md"),
            name: name.into(),
            verified_at: at.into(),
            unknown: at == "gone",
            changed: changed.iter().map(|c| c.to_string()).collect(),
        };
        vec![
            Contract::new(CODE_WIKI, "1.1", "for tests").answer(&STANDING, move |_, _| {
                Ok(Standing {
                    commit: "2222222222222222".into(),
                    pages: vec![
                        page("Weather", "1111111111", &["src/Storm.cpp", "src/Storm.h"]),
                        page("Fog banks", "1111111111", &["src/Fog.cpp"]),
                        page("Tides", "2222222222", &[]),
                        page("Save system", "gone", &[]),
                    ],
                })
            }),
        ]
    }
}

static FAKE_WIKI: FakeWiki = FakeWiki;

const GAME: &[(&str, &str)] = &[
    ("Systems/World", "components: [system]"),
    (
        "Systems/Weather",
        "components: [system]\ntitle: The weather\npart_of: \"[[World]]\"\ndepends_on:\n  - \"[[Tides]]\"\n  - \"[[Save system]]\"",
    ),
    ("Systems/Tides", "components: [system]\npart_of: \"[[World]]\""),
    ("Systems/Save system", "components: [system]"),
    (
        "Systems/Ship",
        "components: [system]\npart_of: At sea\ndepends_on: \"[[World]]\"",
    ),
    ("Systems/Crew", "components: [system]\npart_of: at sea"),
    (
        "Systems/Fog banks",
        "components: [page]\npart_of: \"[[Weather]]\"",
    ),
    (
        "Tasks/Calm the storms",
        "components: [task]\nstatus: Doing\npriority: high\nowner: Mira\norder: 3\nabout: \"[[Weather]]\"",
    ),
    (
        "Tasks/Thin the fog",
        "components: [task]\nstatus: To do\nabout: \"[[Fog banks]]\"",
    ),
    (
        "Tasks/Raise the tide",
        "components: [task]\nstatus: Done\nabout: \"[[Tides]]\"",
    ),
];

struct World {
    folder: tempfile::TempDir,
    others: bool,
}

impl World {
    fn of(notes: &[(&str, &str)]) -> World {
        let folder = tempfile::tempdir().unwrap();
        for (path, fields) in notes {
            let file = folder.path().join("docs").join(format!("{path}.md"));
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            // A page of the crew's links to the tides in its text.
            let text = if path.ends_with("Crew") {
                "They watch the [[Tides]]."
            } else {
                ""
            };
            std::fs::write(file, format!("---\n{fields}\n---\n{text}\n")).unwrap();
        }
        std::fs::create_dir(folder.path().join(".types")).unwrap();
        World { folder, others: true }
    }

    fn game() -> World {
        World::of(GAME)
    }

    fn alone(mut self) -> World {
        self.others = false;
        self
    }

    fn root(&self) -> &Path {
        self.folder.path()
    }

    fn set(&self, key: &str, value: &str) {
        lorewright_plugin::config::set(self.root(), "system-map", &SYSTEM_MAP.settings(), key, value)
            .unwrap();
    }

    fn on<T>(&self, f: impl FnOnce() -> T) -> T {
        let plugins = Plugins::new(vec![&SYSTEM_MAP, &TASK_BOARD, &FAKE_WIKI]);
        let mut settings = Settings::default();
        settings.set(&SYSTEM_MAP.info(), true);
        settings.set(&TASK_BOARD.info(), self.others);
        settings.set(&FAKE_WIKI.info(), self.others);
        plugins.installed(&settings, Some(self.root())).with(f)
    }

    fn vault(&self) -> Vault {
        Vault::open(self.root()).unwrap()
    }

    fn schema(&self) -> Option<Schema> {
        Schema::load(&self.root().join(".types")).ok()
    }

    /// The panel with the repository read, as the app has it a moment after opening.
    fn panel(&self) -> Driver {
        let spec = SYSTEM_MAP.panels().remove(0);
        let mut d = Driver::open(spec.make, self.vault(), self.schema());
        self.look(&mut d);
        d
    }

    /// Run the job the panel asked for, and answer it.
    fn look(&self, d: &mut Driver) {
        let asked = d.asked();
        let started = |r: &Request| matches!(r, Request::Start { job, quiet: true, .. } if job == "look");
        assert!(asked.iter().any(started), "{asked:?}");
        let (vault, schema) = (self.vault(), self.schema());
        let cx = JobCx::new(&vault, schema.as_ref(), "look", &Disk, &[], &|_, _| true);
        let answer: Answer = SYSTEM_MAP.jobs()[0].call(&cx, "null").unwrap();
        d.send(Event::done("look", Ok(answer)));
        d.asked();
    }

    fn try_run(&self, words: &[&str], json: bool) -> Result<String, String> {
        let (vault, schema) = (self.vault(), self.schema());
        let cx = CommandCx::new(self.root(), &vault, schema.as_ref(), "systems").json(json);
        let args: Vec<String> = words.iter().map(|w| w.to_string()).collect();
        lorewright_plugin::command("systems").unwrap().call(&cx, &args)
    }

    fn run(&self, words: &[&str]) -> String {
        self.try_run(words, false).unwrap()
    }
}

fn key(name: &str) -> String {
    format!("system:Systems/{name}.md")
}

fn click(name: &str) -> Event {
    Event::Clicked(Click::on("map").shape(if name.is_empty() { String::new() } else { key(name) }))
}

/// What the map says of a system: the words of its shapes.
fn said(d: &Driver, name: &str) -> Vec<String> {
    let all = d.shapes("map").into_iter();
    all.filter(|s| s.key == key(name) && s.kind == "label")
        .map(|s| s.text.clone())
        .collect()
}

/// The lines drawn, as the two they join and whether they are dashed.
fn lines(d: &Driver) -> Vec<(String, String, bool)> {
    let name = |k: &str| {
        k.trim_start_matches("system:Systems/")
            .trim_end_matches(".md")
            .to_string()
    };
    let mut all: Vec<_> = (d.shapes("map").into_iter().filter(|s| s.kind == "line"))
        .map(|s| {
            let ends = s.props.texts("near");
            (name(&ends[0]), name(&ends[1]), s.props.get("dash").is_some())
        })
        .collect();
    all.sort();
    all
}

fn face<'a>(d: &'a Driver, name: &str) -> &'a Shape {
    let all = d.shapes("map").into_iter();
    all.filter(|s| s.key == key(name))
        .find(|s| s.kind == "rect")
        .unwrap()
}

fn line(from: &str, to: &str, dash: bool) -> (String, String, bool) {
    (from.into(), to.into(), dash)
}

#[test]
fn draws_each_system_what_it_uses_and_how_it_stands() {
    let w = World::game();
    w.on(|| {
        let mut d = w.panel();
        assert_eq!(said(&d, "Weather"), ["The weather", "2 files changed", "2"]);
        assert_eq!(said(&d, "Tides"), ["Tides", "Up to date"]);
        assert_eq!(said(&d, "Save system"), ["Save system", "Unknown commit"]);
        assert_eq!(said(&d, "World"), ["World"], "its parts are inside it");
        assert_eq!(face(&d, "Weather").colour, "warning");
        assert_eq!(face(&d, "Tides").colour, "border");
        // The frame of a system lies round its parts.
        let (world, tides) = (face(&d, "World").points.clone(), face(&d, "Tides").points.clone());
        assert!(world[0].x < tides[0].x && world[0].y < tides[0].y && world[1].y > tides[1].y);
        // A plain word is one frame, however it is written, that can't be clicked.
        let word: Vec<_> = d
            .shapes("map")
            .into_iter()
            .filter(|s| s.text == "at sea")
            .collect();
        assert!(word.len() == 1 && word[0].key.is_empty(), "{word:?}");
        let uses = [
            line("Ship", "World", false),
            line("Weather", "Save system", false),
            line("Weather", "Tides", false),
        ];
        assert_eq!(lines(&d), uses);
        assert!(d.shows("6 systems · 2 behind · 2 open tasks"), "{:?}", d.words());

        d.click("mentions");
        assert!(lines(&d).contains(&line("Crew", "Tides", true)));
        assert_eq!(lines(&d).len(), 4);
    });
}

#[test]
fn a_click_shows_what_is_known_of_a_system() {
    let w = World::game();
    w.on(|| {
        let mut d = w.panel();
        d.send(click("Weather"));
        assert_eq!(face(&d, "Weather").colour, "accent");
        for shown in [
            "Part of World",
            "Behind its code",
            "2 files changed since 111111111",
            "src/Storm.h",
            "Doing · High · Mira",
            "Thin the fog",
            "Save system",
            "1 file changed",
        ] {
            assert!(d.shows(shown) || d.words().iter().any(|t| t.contains(shown)), "{shown}: {:?}", d.words());
        }
        // From one to the next, and back to the map alone.
        d.click("go:uses:Systems/Tides.md");
        assert!(d.find("open:Systems/Tides.md").is_some());
        assert!(matches!(&d.asked()[..], [Request::Show { .. }]));
        d.send(click(""));
        assert!(d.find("open:Systems/Tides.md").is_none());
        // A double click opens the page.
        d.send(Event::Clicked(Click::on("map").shape(key("Tides")).count(2)));
        assert!(matches!(&d.asked()[..], [Request::OpenNote { note, front: true, .. }] if note == "Systems/Tides.md"));
        // The open note's system is chosen, a page's too.
        d.open_note("Fog banks");
        assert!(d.find("open:Systems/Weather.md").is_some());
    });
}

#[test]
fn marks_a_page_as_checked_and_finishes_a_task() {
    let w = World::game();
    w.on(|| {
        let mut d = w.panel();
        d.send(click("Weather"));
        d.click("checked:Systems/Weather.md");
        d.make_changes();
        let value = |d: &Driver, name: &str, field: &str| {
            let n = d.vault().notes.iter().find(|n| n.stem == name).unwrap();
            n.value(field).unwrap_or_default().to_string()
        };
        assert_eq!(value(&d, "Weather", "verified_at"), "222222222");
        d.set("tick:Tasks/Calm the storms.md", true);
        d.make_changes();
        assert_eq!(value(&d, "Calm the storms", "status"), "Done");
        assert_eq!(
            value(&d, "Calm the storms", "finished"),
            lorewright_core::ops::today()
        );
        assert_eq!(value(&d, "Calm the storms", "order"), "");
        assert_eq!(said(&d, "Weather").last().unwrap(), "1", "one task fewer");
    });
}

#[test]
fn shows_only_what_needs_work_or_matches() {
    let w = World::game();
    w.on(|| {
        let mut d = w.panel();
        d.set("shown", "work");
        assert!(!said(&d, "Weather").is_empty() && !said(&d, "Save system").is_empty());
        assert!(said(&d, "Tides").is_empty() && said(&d, "Ship").is_empty());
        assert!(
            d.asked().iter().any(|r| matches!(r, Request::Show { .. })),
            "all of it in view"
        );
        d.set("shown", "all");
        d.set("query", "name == Ship || name == World");
        // With none of its parts there, a system is a box like any other, and lines go to it.
        assert_eq!(lines(&d), [line("Ship", "World", false)]);
        d.set("query", "name ==");
        assert!(
            !said(&d, "Tides").is_empty(),
            "half a query leaves the map as it is"
        );
        d.set("query", "name == Nothing");
        assert!(d.shows("No system matches."));
        let spec = SYSTEM_MAP.panels().remove(0);
        let saved: Saved = d.panel().save();
        assert_eq!(saved.shared.text("query"), Some("name == Nothing"));
        let again = Driver::reopen(spec.make, saved, w.vault(), w.schema());
        assert!(again.shows("No system matches."));
    });
}

#[test]
fn does_without_the_plugins_for_tasks_and_code() {
    let w = World::game().alone();
    w.on(|| {
        let mut d = w.panel();
        assert_eq!(said(&d, "Weather"), ["The weather"]);
        assert!(d.shows("6 systems"), "{:?}", d.words());
        d.send(click("Weather"));
        assert!(
            !d.words()
                .iter()
                .any(|t| t.contains("tasks") || t.contains("Behind"))
        );
        assert_eq!(
            w.run(&["Weather"]),
            "The weather  (in World)  -> Save system, Tides\nPages: Fog banks"
        );
    });
}

#[test]
fn a_code_wiki_has_a_map_before_anything_is_done_for_it() {
    let w = World::of(&[
        ("Ball", "covers: src/ball/**"),
        ("Crew", "covers: src/crew/**"),
        ("Tides", "covers: src/tides/**"),
        ("Welcome", "title: Hello"),
    ]);
    w.on(|| {
        let mut d = w.panel();
        assert!(d.shows("3 systems · 0 behind · 0 open tasks"), "{:?}", d.words());
        // Nobody says what they use, so links in the text stand in, and the map says so.
        let dashes = d
            .shapes("map")
            .into_iter()
            .filter(|s| s.props.get("dash").is_some());
        assert_eq!(dashes.count(), 1);
        assert!(d.words().iter().any(|t| t.contains("depends_on")));
        // Which notes and fields it goes by can be set.
        w.set("systems", "title == Hello");
        d.send(Event::SettingsChanged);
        assert!(
            d.words().iter().any(|t| t.starts_with("1 system ")),
            "{:?}",
            d.words()
        );
        w.set("systems", "title ==");
        d.send(Event::SettingsChanged);
        assert!(d.words().iter().any(|t| t.contains("Which notes are systems")));
    });
}

#[test]
fn the_command_says_the_same_in_words() {
    let w = World::game();
    w.on(|| {
        assert_eq!(
            w.run(&[]),
            "Crew  (in at sea)
Save system  (unknown commit)
Ship  (in at sea)  -> World
The weather  (in World; 2 files changed; 2 open tasks)  -> Save system, Tides
Tides  (in World)
World"
        );
        assert_eq!(w.run(&["--needs-work", "--where", "part_of"]).lines().count(), 1);
        let whole = w.run(&["Weather"]);
        for said in [
            "Pages: Fog banks (1 file changed)",
            "Open tasks: Thin the fog, Calm the storms",
            "Changed since 111111111: src/Storm.cpp, src/Storm.h",
        ] {
            assert!(whole.contains(said), "{whole}");
        }
        let json: serde_json::Value = serde_json::from_str(&w.try_run(&["Weather"], true).unwrap()).unwrap();
        assert_eq!(json["uses"], serde_json::json!(["Save system", "Tides"]));
        assert_eq!(json["changed"][0], "src/Storm.cpp");
        assert_eq!(json["pages"][0]["note"], "Systems/Fog banks.md");
        assert!(
            w.try_run(&["Thin the fog"], false)
                .unwrap_err()
                .contains("not a system")
        );
        assert_eq!(
            w.run(&["--mermaid", "--where", "!title"]),
            "```mermaid
flowchart TD
    s1[\"Save system\"]
    subgraph g0[\"at sea\"]
        s0[\"Crew\"]
        s2[\"Ship\"]
    end
    subgraph g1[\"World\"]
        s4[\"Tides\"]
    end
    s2 --> g1
```"
        );
    });
}

#[test]
fn systems_inside_each_other_are_found_and_still_drawn() {
    let w = World::of(&[
        ("Systems/Hen", "components: [system]\npart_of: \"[[Egg]]\""),
        ("Systems/Egg", "components: [system]\npart_of: \"[[Hen]]\""),
        ("Systems/Yolk", "components: [system]\npart_of: \"[[Egg]]\""),
    ]);
    w.on(|| {
        let d = w.panel();
        for name in ["Hen", "Egg", "Yolk"] {
            assert!(!said(&d, name).is_empty(), "{name}");
        }
        let found = check::check(&w.vault(), &w.schema().unwrap());
        let (_, mine) = found
            .iter()
            .find(|(kind, _)| kind.contains("inside each other"))
            .unwrap();
        let notes: Vec<_> = mine.iter().map(|f| f.rel.as_str()).collect();
        assert_eq!(notes, ["Systems/Egg.md", "Systems/Hen.md"]);
    });
}

#[test]
fn many_systems_with_no_links_stand_in_rows() {
    let names: Vec<(String, String)> = (0..40)
        .map(|i| {
            let part = if i < 20 { "\npart_of: Crowd" } else { "" };
            (
                format!("Systems/System {i}"),
                format!("components: [system]{part}"),
            )
        })
        .collect();
    let notes: Vec<(&str, &str)> = names.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    let w = World::of(&notes);
    w.on(|| {
        let d = w.panel();
        let map = d.node("map");
        let size = |p: &str| map.props.number(p).unwrap();
        let shape = size("x1") / size("y1");
        assert!((0.5..3.).contains(&shape), "{shape}");
    });
}

/// Five parts of a game that all use one another, too many systems to follow every line.
#[test]
fn a_big_map_has_one_line_between_two_parts_and_the_rest_when_pointed_at() {
    let parts = ["Core", "Ship", "World", "Ashore", "Screens"];
    let mut notes: Vec<(String, String)> = Vec::new();
    for (p, part) in parts.iter().enumerate() {
        for i in 0..6 {
            let uses: String = (1..parts.len())
                .map(|by| format!("\n  - \"[[{} {i}]]\"", parts[(p + by) % parts.len()]))
                .collect();
            notes.push((
                format!("Systems/{part} {i}"),
                format!("components: [system]\npart_of: {part}\ndepends_on:{uses}"),
            ));
        }
    }
    let notes: Vec<(&str, &str)> = notes.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    let w = World::of(&notes);
    let page = w.root().join("docs/Systems/Core 0.md");
    let text = std::fs::read_to_string(&page).unwrap() + "\n## Talks to\n\n- [[Ship 0]]: steers it\n";
    std::fs::write(page, text).unwrap();
    w.on(|| {
        let mut d = w.panel();
        assert_eq!(words(&d), [("steers it".to_string(), true)]);
        let count = |d: &Driver| {
            let (quiet, drawn): (Vec<_>, Vec<_>) = (d.shapes("map").into_iter())
                .filter(|s| s.kind == "line")
                .partition(|s| s.props.flag("only-near"));
            (drawn.len(), quiet.len())
        };
        // Ten pairs of parts; four lines from each of the thirty systems.
        assert_eq!(count(&d), (10, 120));
        assert!(d.shows("Point at one to see its own"));
        // They stand together, not in one long line.
        let map = d.node("map");
        let size = |p: &str| map.props.number(p).unwrap();
        let shape = size("x1") / size("y1");
        assert!((0.6..2.6).contains(&shape), "{shape}");
        // The chosen one's own lines stay: four it uses, four that use it.
        d.send(click("Core 0"));
        assert_eq!(words(&d), [("steers it".to_string(), false)]);
        assert_eq!(count(&d), (18, 112));
    });
}

/// Two groups that use each other, said in lists in the pages' text, and one system left out.
fn talking() -> World {
    let w = World::of(&[
        (
            "Systems/Weather",
            "components: [system]\npart_of: World\ndepends_on: \"[[Tides]]\"",
        ),
        ("Systems/Tides", "components: [system]\npart_of: World"),
        ("Systems/Harbour", "components: [system]\npart_of: Ashore"),
        ("Systems/Quests", "components: [system]\npart_of: Ashore"),
        ("Systems/Audio", "components: [system]"),
    ]);
    let write = |name: &str, body: &str| {
        let file = w.root().join(format!("docs/Systems/{name}.md"));
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::write(file, text + body).unwrap();
    };
    write(
        "Weather",
        "
Unlike [[Audio]], it has a list.

## Talks to

- **[[Harbour|The harbour]]**: tells **it** of `storms`,
  and when [[Tides|the tide]] turns
- [[Tides]] - asks how high the water is
- never calls [[Audio]]
- [[Nobody]]: isn't a page

```
- [[Audio]]: only an example
```

## Later

- [[Quests]]: may ask one day
",
    );
    write(
        "Harbour",
        "\n## talks to\n\n* [[Tides]], [[Weather]] and [[Quests]]: opens and shuts\n",
    );
    w
}

/// The words on the arrows, and whether they wait until one end is pointed at.
fn words(d: &Driver) -> Vec<(String, bool)> {
    let all = d.shapes("map").into_iter().filter(|s| s.kind == "label");
    all.filter(|s| !s.props.texts("near").is_empty() && s.key.is_empty())
        .map(|s| (s.text.clone(), s.props.flag("only-near")))
        .collect()
}

#[test]
fn a_list_on_a_page_says_what_it_uses_and_why() {
    let w = talking();
    w.on(|| {
        let json: serde_json::Value = serde_json::from_str(&w.try_run(&["Weather"], true).unwrap()).unwrap();
        assert_eq!(json["uses"], serde_json::json!(["Harbour", "Tides"]));
        assert_eq!(
            json["why"],
            serde_json::json!({
                "Harbour": "tells it of storms, and when the tide turns",
                "Tides": "asks how high the water is",
            })
        );
        assert_eq!(json["mentions"], serde_json::json!(["Audio", "Quests"]));
        let whole = w.run(&["Tides"]);
        let used_by = "Used by: Harbour (opens and shuts), Weather (asks how high the water is)";
        assert!(whole.contains(used_by), "{whole}");
        let chart = w.run(&["--mermaid"]);
        assert!(chart.contains("-->|\"asks how high the water is\"| "), "{chart}");

        // Every arrow has its words, cut where they are long and whole beside the map.
        let mut d = w.panel();
        let on_arrows: Vec<(String, bool)> = words(&d);
        assert!(on_arrows.iter().all(|(_, quiet)| !quiet), "{on_arrows:?}");
        assert_eq!(
            on_arrows.iter().filter(|(t, _)| t == "opens and shuts").count(),
            3
        );
        assert!(on_arrows.iter().any(|(t, _)| t.ends_with('…')));
        d.send(click("Weather"));
        assert!(d.shows("tells it of storms, and when the tide turns"));
        assert!(d.shows("opens and shuts"));

        w.set("talks-to", "Later");
        let json: serde_json::Value = serde_json::from_str(&w.try_run(&["Weather"], true).unwrap()).unwrap();
        assert_eq!(json["uses"], serde_json::json!(["Quests", "Tides"]));
    });
}

#[test]
fn a_system_with_no_links_and_groups_that_use_each_other_are_found() {
    let w = talking();
    w.on(|| {
        let found = |kind: &str| -> Vec<(String, String)> {
            let all = check::check(&w.vault(), &w.schema().unwrap());
            let mine = all.iter().filter(|(k, _)| k.contains(kind));
            mine.flat_map(|(_, f)| f.iter().map(|f| (f.rel.clone(), f.message.clone())))
                .collect()
        };
        let alone = found("system with no links");
        assert_eq!(alone.len(), 1, "{alone:?}");
        assert_eq!(alone[0].0, "Systems/Audio.md");
        // Off until it is asked for.
        assert!(found("groups that use each other").is_empty());
        std::fs::create_dir_all(w.root().join(".lorewright")).unwrap();
        let rules = "[rules]\ngroups-that-use-each-other = \"warning\"\n";
        std::fs::write(w.root().join(".lorewright/rules.toml"), rules).unwrap();
        let groups = found("groups that use each other");
        assert_eq!(groups.len(), 1, "{groups:?}");
        assert_eq!(
            groups[0].1,
            "Ashore, World use each other: Harbour uses Tides, Weather uses Harbour"
        );
    });
}

/// The panel in a note, as a block that says this.
fn block(w: &World, note: &str, says: &str) -> Driver {
    let spec = SYSTEM_MAP.panels().remove(0);
    let shared = Props::new()
        .with("block", says)
        .with("note", format!("Systems/{note}.md"));
    let mut d = Driver::reopen(spec.make, Saved::default().with(shared), w.vault(), w.schema());
    w.look(&mut d);
    d
}

/// The names on a map in a note.
fn names(d: &Driver) -> Vec<&str> {
    let known = [
        "The weather",
        "Tides",
        "Save system",
        "World",
        "Ship",
        "Crew",
        "At sea",
        "at sea",
    ];
    let all = d.shapes("map").into_iter().map(|s| s.text.as_str());
    let mut all: Vec<&str> = all.filter(|t| known.contains(t)).collect();
    all.sort_unstable();
    all
}

#[test]
fn a_block_shows_the_map_in_a_note() {
    let w = World::game();
    w.on(|| {
        let mut d = block(&w, "Weather", "title: What it touches\nnear: 1");
        assert_eq!(names(&d), ["Save system", "The weather", "Tides", "World"]);
        assert!(
            d.shows("What it touches") && d.shows("3 systems"),
            "{:?}",
            d.words()
        );
        // The note's own system stands out, and nothing is said of any until one is clicked.
        assert_eq!(face(&d, "Weather").colour, "accent");
        assert!(d.find("open:Systems/Weather.md").is_none());
        d.send(click("Tides"));
        assert!(d.find("open:Systems/Tides.md").is_some());
        d.click("shut");
        assert!(d.find("open:Systems/Tides.md").is_none());
        // Its tab has the same ones.
        d.asked();
        d.click("tab");
        let asked = d.asked();
        let [Request::Hand { to, query }] = &asked[..] else {
            panic!("{asked:?}")
        };
        assert_eq!(to, "system-map.map");
        let mut whole = w.panel();
        whole.send(Event::Query(query.clone()));
        assert_eq!(names(&whole), names(&d));

        assert_eq!(names(&block(&w, "Weather", "")).len(), 7, "all of it");
        assert_eq!(
            names(&block(&w, "World", "via: part_of")),
            ["The weather", "Tides", "World"]
        );
        assert_eq!(
            names(&block(&w, "Fog banks", "where: name == Ship")),
            ["Ship", "at sea"]
        );
        for (says, why) in [
            ("near: far", "how many steps"),
            ("mentions: maybe", "yes or no"),
            ("sort: name", "no key “sort”"),
        ] {
            let d = block(&w, "Weather", says);
            assert!(
                d.words().iter().any(|t| t.contains(why)),
                "{says}: {:?}",
                d.words()
            );
        }
        let d = block(&w, "Fog banks", "near: 1");
        assert!(
            d.words().iter().any(|t| t.contains("this isn't one")),
            "{:?}",
            d.words()
        );
    });
}

/// What readers trusted this far get for a block in a note: the words on the picture, and where it leads.
fn printed(w: &World, reader: Trust, note: &str, says: &str) -> (Vec<String>, Vec<String>) {
    let vault = w.vault();
    let at = vault.index_of(&format!("Systems/{note}.md")).unwrap();
    let md = Reader::new(&vault, reader).draw(&format!("```system-map\n{says}\n```\n"), Some(at));
    let code = md.lines().find(|l| l.starts_with("{\"w\""));
    let Some(d) = code.and_then(Drawing::read) else {
        return (vec![md], Vec::new());
    };
    let mut to: Vec<String> = d
        .shapes
        .iter()
        .map(|s| s.key.clone())
        .filter(|k| !k.is_empty())
        .collect();
    to.dedup();
    let words = d.shapes.into_iter().map(|s| s.text).filter(|t| !t.is_empty());
    (words.chain([d.about]).collect(), to)
}

#[test]
fn a_page_has_the_map_as_a_picture_without_what_is_kept_from_its_reader() {
    let mut notes = GAME.to_vec();
    notes.push((
        "Systems/Secret war",
        "components: [system]\npublish: false\ndepends_on: \"[[Tides]]\"",
    ));
    notes.push(("Systems/Hidden isles", "publish: false"));
    notes.push((
        "Systems/Caves",
        "components: [system]\npart_of: \"[[Hidden isles]]\"\ndepends_on: \"[[Secret war]]\"",
    ));
    let w = World::of(&notes);
    w.on(|| {
        let (all, to) = printed(&w, Trust::Full, "Weather", "");
        for shown in ["The weather", "Secret war", "Hidden isles"] {
            assert!(all.iter().any(|t| t == shown), "{shown}: {all:?}");
        }
        assert!(to.contains(&"note:Weather".to_string()), "{to:?}");
        // How a system stands today isn't for a page that is written once.
        assert!(!all.iter().any(|t| t.contains("changed")), "{all:?}");

        let (seen, to) = printed(&w, Trust::Public, "Weather", "");
        assert!(
            seen.iter().any(|t| t == "Caves") && seen.iter().any(|t| t == "at sea"),
            "{seen:?}"
        );
        let said = format!("{seen:?} {to:?}");
        assert!(!said.contains("Secret") && !said.contains("Hidden"), "{said}");
        assert!(
            seen.last()
                .unwrap()
                .contains("The weather uses Save system, Tides."),
            "{seen:?}"
        );
    });
}
