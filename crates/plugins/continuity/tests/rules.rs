//! Each rule on small vaults: what it reports, and what it leaves alone because it isn't certain.

use lorewright_continuity::CONTINUITY;
use lorewright_core::action::Pick;
use lorewright_core::check::{Findings, run, slug};
use lorewright_core::ops::Ops;
use lorewright_core::{Schema, Vault};
use lorewright_plugin::{Plugin, Plugins, Settings};

const CALENDAR: &str = r#"
numbering = "age"
present = "2A 500"
[[age]]
note = "First Age"
tag = "1A"
start = 1
end = 1000
[[age]]
note = "Second Age"
tag = "2A"
start = 1001
[[month]]
name = "Frost"
days = 30
[[month]]
name = "Harvest"
days = 30
"#;

struct World {
    dir: tempfile::TempDir,
}

impl World {
    /// A vault of notes, each `name: trait` and its fields, with the two ages above.
    fn new(notes: &[(&str, &str, &str)]) -> World {
        let w = World {
            dir: tempfile::tempdir().unwrap(),
        };
        w.file(".lorewright/calendar.toml", CALENDAR);
        w.file(".lorewright/vault.toml", "notes = \".\"\n");
        w.file(
            ".types/character.toml",
            "name = \"character\"\n[fields]\nliving_status = { type = \"enum\", values = [\"living\", \"deceased\", \"undead\"] }\n",
        );
        for (name, kind, fields) in notes {
            w.note(name, kind, fields);
        }
        for age in ["First Age", "Second Age"] {
            w.note(age, "era", "status: canon");
        }
        w
    }

    fn file(&self, rel: &str, text: &str) {
        let path = self.dir.path().join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn note(&self, name: &str, kind: &str, fields: &str) {
        let text = format!("---\ncomponents: [{kind}]\n{fields}\n---\n# {name}\n");
        self.file(&format!("{name}.md"), &text);
    }

    fn open(&self) -> (Vault, Schema) {
        let schema = Schema::load(&self.dir.path().join(".types")).unwrap();
        (Vault::open(self.dir.path()).unwrap(), schema)
    }

    fn check(&self) -> Findings {
        let (vault, schema) = self.open();
        self.file(".lorewright/plugins.toml", "[plugins]\ncontinuity = true\n");
        let on = Settings::load(self.dir.path()).unwrap();
        Plugins::new(vec![&CONTINUITY as &dyn Plugin])
            .installed(&on, Some(self.dir.path()))
            .with(|| run(&CONTINUITY.check_rules(), &Default::default(), &vault, &schema))
    }

    /// Every finding, as `rule | note | message`.
    fn found(&self) -> Vec<String> {
        let found = self.check();
        let lines = found.iter().flat_map(|(kind, list)| {
            list.iter().map(move |f| {
                format!(
                    "{} | {} | {}",
                    slug(kind),
                    f.rel.trim_end_matches(".md"),
                    f.message
                )
            })
        });
        lines.collect()
    }
}

#[track_caller]
fn finds(notes: &[(&str, &str, &str)], want: &[&str]) {
    assert_eq!(World::new(notes).found(), want);
}

const WREN: (&str, &str, &str) = ("Wren", "character", "born: 2A 400\ndied: 2A 440");

#[test]
fn a_note_that_ends_before_it_starts() {
    finds(
        &[
            ("Wren", "character", "born: 2A 440\ndied: 2A 400"),
            ("Siege", "event", "date: 2A 410 Harvest 2\nend: 2A 410 Frost 30"),
            ("Same year", "event", "date: 2A 410 Harvest 2\nend: 2A 410"),
            ("Rough", "event", "date: c. 2A 410\nend: 2A 405"),
        ],
        &[
            "end-before-start | Siege | end: 2A 410 Frost 30 is before date: 2A 410 Harvest 2",
            "end-before-start | Wren | died: 2A 400 is before born: 2A 440",
        ],
    );
}

#[test]
fn a_date_outside_the_age_a_note_names() {
    let w = World::new(&[
        ("Siege", "event", "date: 2A 410\nera: \"[[First Age]]\""),
        ("Fair", "event", "date: 2A 410\nera: \"[[Second Age]]\""),
        ("Undated", "event", "era: \"[[First Age]]\""),
        // A life may go on into the next age.
        (
            "Wren",
            "character",
            "born: 1A 990\ndied: 2A 20\nera: \"[[Second Age]]\"",
        ),
    ]);
    assert_eq!(
        w.found(),
        ["wrong-era | Siege | era: [[First Age]] ended (1A 1000) before this event happened (2A 410)"]
    );
    let (vault, schema) = w.open();
    let found = &w.check()["wrong era"][0];
    assert!(found.guess, "the date may be what is wrong");
    let mut ops = Ops::new(&vault, Some(&schema), "t");
    Pick::named(found, "set-era").unwrap().run(&mut ops).unwrap();
    let after = ops.so_far();
    let siege = after.notes.iter().find(|n| n.stem == "Siege").unwrap();
    assert_eq!(siege.values("era"), ["[[Second Age]]"]);
}

#[test]
fn an_effect_before_its_cause() {
    finds(
        &[
            ("Flood", "event", "date: 2A 410\ncaused_by:\n  - \"[[Storm]]\""),
            // Both sides of a pair are one finding.
            ("Storm", "event", "date: 2A 411\ncaused:\n  - \"[[Flood]]\""),
            ("Famine", "event", "date: 2A 411\ncaused_by:\n  - \"[[Storm]]\""),
            ("Raid", "event", "caused_by:\n  - \"[[Revenge]]\""),
            ("Revenge", "event", "caused_by:\n  - \"[[Raid]]\""),
        ],
        &[
            "cause-after-effect | Flood | caused_by: [[Storm]] happened (2A 411) after this event happened (2A 410)",
            "cause-after-effect | Raid | this event is a cause of itself: [[Raid]], [[Revenge]], [[Raid]]",
        ],
    );
}

#[test]
fn an_event_outside_the_one_it_is_part_of() {
    finds(
        &[
            ("War", "event", "date: 2A 410\nend: 2A 415"),
            ("Early", "event", "date: 2A 409\npart_of: \"[[War]]\""),
            ("Late", "event", "date: 2A 414\nend: 2A 416\npart_of: \"[[War]]\""),
            ("Inside", "event", "date: 2A 415 Harvest 3\npart_of: \"[[War]]\""),
            // How long this one went on isn't said.
            ("Unrest", "event", "date: 2A 420"),
            ("Riot", "event", "date: 2A 425\npart_of: \"[[Unrest]]\""),
        ],
        &[
            "outside-its-event | Early | part_of: [[War]] began (2A 410) after this event happened (2A 409)",
            "outside-its-event | Late | part_of: [[War]] ended (2A 415) before this event ended (2A 416)",
        ],
    );
}

#[test]
fn somebody_at_an_event_after_their_death_or_before_their_birth() {
    let at = "participants:\n  - \"[[Wren]]\"\n  - \"[[Ghost]]\"\n  - \"[[Nobody]]\"\n  - \"[[Undated]]\"";
    let event = |date: &str| format!("date: {date}\n{at}");
    let (late, early, last, rough, before) = (
        event("2A 450"),
        event("2A 390"),
        event("2A 440"),
        event("c. 2A 445"),
        event("before [[Birth]]"),
    );
    finds(
        &[
            WREN,
            ("Ghost", "character", "died: 2A 380\nliving_status: undead"),
            ("Undated", "character", "born: unknown\ndied: ''"),
            ("Late", "event", &late),
            ("Early", "event", &early),
            ("Last year", "event", &last),
            ("Rough", "event", &rough),
            ("Birth", "event", "date: 2A 400"),
            ("Before", "event", &before),
        ],
        &[
            "participant-dates | Early | participants: [[Wren]] was born (2A 400) after this event happened (2A 390)",
            "participant-dates | Late | participants: [[Wren]] died (2A 440) before this event happened (2A 450)",
        ],
    );
}

#[test]
fn an_event_dated_by_a_death_is_after_it() {
    finds(
        &[
            ("Wren", "character", "born: 2A 400\ndied: before [[Siege]]"),
            ("Siege", "event", "participants: [\"[[Wren]]\"]\ndate: 2A 430"),
        ],
        &[
            "participant-dates | Siege | participants: [[Wren]] died (before Siege) before this event happened (2A 430)",
        ],
    );
}

#[test]
fn a_long_event_without_an_end_can_wait_for_its_people() {
    finds(
        &[
            ("War", "event", "date: 2A 380\nparticipants: [\"[[Wren]]\"]"),
            (
                "Battle",
                "event",
                "date: 2A 420\npart_of: \"[[War]]\"\nparticipants: [\"[[Wren]]\"]",
            ),
            WREN,
        ],
        &[],
    );
}

#[test]
fn two_places_on_one_day() {
    let at = |date: &str, place: &str| {
        format!("date: {date}\nlocation: \"[[{place}]]\"\nparticipants: [\"[[Wren]]\"]")
    };
    let (feast, fire, inn, fair, year) = (
        at("2A 410 Harvest 3", "Millford"),
        at("2A 410 Harvest 3", "Ashford"),
        at("2A 410 Harvest 3", "Crow Inn"),
        at("2A 410 Harvest 4", "Ashford"),
        at("2A 410", "Ashford"),
    );
    finds(
        &[
            WREN,
            ("Vale", "region", "status: canon"),
            ("Millford", "settlement", "province: \"[[Vale]]\""),
            ("Ashford", "settlement", "province: \"[[Vale]]\""),
            ("Crow Inn", "landmark", "inside: \"[[Millford]]\""),
            ("Feast", "event", &feast),
            ("Brawl", "event", &inn),
            ("Fair", "event", &fair),
            ("Census", "event", &year),
        ],
        &[],
    );
    finds(
        &[
            WREN,
            ("Vale", "region", "status: canon"),
            ("Millford", "settlement", "province: \"[[Vale]]\""),
            ("Ashford", "settlement", "province: \"[[Vale]]\""),
            ("Feast", "event", &feast),
            ("Fire", "event", &fire),
        ],
        &[
            "two-places-at-once | Wren | at [[Feast]] ([[Millford]]) and [[Fire]] ([[Ashford]]) on the same day (2A 410 Harvest 3)",
        ],
    );
}

#[test]
fn where_a_place_is_has_to_be_known() {
    // The bridge may be in Millford: nothing says where it is.
    finds(
        &[
            WREN,
            ("Vale", "region", "status: canon"),
            ("Millford", "settlement", "province: \"[[Vale]]\""),
            ("Bridge", "landmark", "status: stub"),
            (
                "Feast",
                "event",
                "date: 2A 410 Harvest 3\nlocation: \"[[Millford]]\"\nparticipants: [\"[[Wren]]\"]",
            ),
            (
                "Duel",
                "event",
                "date: 2A 410 Harvest 3\nlocation: \"[[Bridge]]\"\nparticipants: [\"[[Wren]]\"]",
            ),
        ],
        &[],
    );
}

#[test]
fn a_family_out_of_order() {
    finds(
        &[
            WREN,
            ("Older", "character", "born: 2A 390\nparents: [\"[[Wren]]\"]"),
            ("Twin", "character", "born: 2A 400\nparents: [\"[[Wren]]\"]"),
            ("Late", "character", "born: 2A 450\nparents: [\"[[Wren]]\"]"),
            // A father may die before the birth.
            ("Posthumous", "character", "born: 2A 441\nparents: [\"[[Wren]]\"]"),
            ("Fine", "character", "born: 2A 420\nparents: [\"[[Wren]]\"]"),
            ("Loop", "character", "parents: [\"[[Pool]]\"]"),
            ("Pool", "character", "parents: [\"[[Loop]]\"]"),
        ],
        &[
            "family-dates | Late | parent: [[Wren]] died (2A 440) before this character was born (2A 450)",
            "family-dates | Loop | this character is their own ancestor: [[Loop]], [[Pool]], [[Loop]]",
            "family-dates | Older | parent: [[Wren]] was born (2A 400) after this character was born (2A 390)",
            "family-dates | Twin | parent: [[Wren]] was born (2A 400), less than a year before this character (2A 400)",
        ],
    );
}

#[test]
fn the_age_of_a_parent_is_a_setting() {
    let w = World::new(&[
        WREN,
        ("Child", "character", "born: 2A 409\nparents: [\"[[Wren]]\"]"),
    ]);
    assert!(w.found().is_empty());
    w.file(".lorewright/plugins/continuity.toml", "parent-age = 14\n");
    assert_eq!(
        w.found(),
        [
            "family-dates | Child | parent: [[Wren]] was born (2A 400), less than 14 years before this character (2A 409)"
        ]
    );
}

#[test]
fn notes_that_share_no_time() {
    finds(
        &[
            WREN,
            (
                "Brand",
                "character",
                "born: 2A 445\nfriends: [\"[[Wren]]\"]\naffiliation: [\"[[Guild]]\"]",
            ),
            ("Guild", "faction", "founded: 1A 20\ndissolved: 1A 900"),
            ("Peer", "character", "born: 2A 440\nspouse: \"[[Wren]]\""),
        ],
        &[
            "no-overlap | Brand | affiliation: [[Guild]] ended (1A 900) before this character was born (2A 445)",
            "no-overlap | Brand | friends: [[Wren]] died (2A 440) before this character was born (2A 445)",
        ],
    );
}

#[test]
fn titles_and_their_terms() {
    finds(
        &[
            WREN,
            ("Brand", "character", "born: 2A 380\ndied: 2A 470"),
            ("Edda", "character", "born: 2A 420"),
            (
                "Reeve",
                "title",
                "holders:\n  - \"[[Brand]] (2A 410 to 2A 425)\"\n  - \"[[Wren]] (2A 420 to 2A 450)\"\n  - \"[[Edda]] since 2A 450\"\ncurrent_holder: \"[[Wren]]\"",
            ),
            (
                "Warden",
                "title",
                "holders:\n  - \"[[Brand]] 2A 410 to 2A 425\"\n  - \"[[Wren]] 2A 425 to 2A 440\"\n  - \"[[Edda]]\"\ncurrent_holder: \"[[Edda]]\"",
            ),
            (
                "Bailiff",
                "title",
                "holders:\n  - \"[[Wren]] since 2A 420\"\n  - \"[[Edda]] since 2A 430\"\n  - \"[[Brand]] 2A 440\"",
            ),
        ],
        &[
            "holder-dates | Bailiff | holders: the term of [[Wren]] goes on (since 2A 420), but they are dead (2A 440)",
            "holder-dates | Reeve | current_holder: [[Wren]] is dead (2A 440)",
            "holder-dates | Reeve | holders: the term of [[Wren]] ends (2A 450) after their death (2A 440)",
            "two-holders-at-once | Bailiff | holders: [[Wren]] (since 2A 420) overlaps [[Edda]] (since 2A 430)",
            "two-holders-at-once | Reeve | holders: [[Brand]] (2A 410 to 2A 425) overlaps [[Wren]] (2A 420 to 2A 450)",
        ],
    );
}

#[test]
fn a_title_with_terms_keeps_its_two_way_links() {
    // The dates stand beside the link, so everything that reads links still finds the holder.
    let w = World::new(&[
        WREN,
        ("Reeve", "title", "holders:\n  - \"[[Wren]] (2A 420 to 2A 430)\""),
    ]);
    let (vault, _) = w.open();
    let reeve = vault.notes.iter().find(|n| n.stem == "Reeve").unwrap();
    assert_eq!(
        lorewright_core::note::links(reeve.field("holders").unwrap()),
        ["Wren"]
    );
}

#[test]
fn the_living_who_have_died() {
    let w = World::new(&[
        ("Wren", "character", "died: 2A 440\nliving_status: living"),
        // The present day is 2A 500.
        ("Doomed", "character", "died: 2A 600\nliving_status: living"),
        ("Ghost", "character", "died: 2A 440\nliving_status: undead"),
    ]);
    assert_eq!(
        w.found(),
        ["living-status | Wren | living_status: living, but died: 2A 440"]
    );
    let (vault, schema) = w.open();
    let mut ops = Ops::new(&vault, Some(&schema), "t");
    let found = &w.check()["living status"][0];
    Pick::named(found, "set-deceased").unwrap().run(&mut ops).unwrap();
    let after = ops.so_far();
    let wren = after.notes.iter().find(|n| n.stem == "Wren").unwrap();
    assert_eq!(wren.values("living_status"), ["deceased"]);
}

#[test]
fn rules_of_the_vaults_own() {
    let w = World::new(&[
        WREN,
        (
            "Early Guild",
            "faction",
            "founded: 2A 300\nfounders: [\"[[Wren]]\"]",
        ),
        (
            "Late Guild",
            "faction",
            "founded: 2A 450\nfounders: [\"[[Wren]]\"]",
        ),
        ("Guild", "faction", "founded: 2A 420\nfounders: [\"[[Wren]]\"]"),
    ]);
    assert!(w.found().is_empty());
    w.file(
        ".lorewright/continuity.toml",
        "[[rule]]\nnotes = \"faction\"\nfield = \"founders\"\nmust = \"start during\"\n",
    );
    assert_eq!(
        w.found(),
        [
            "custom-date-rule | Early Guild | founders: [[Wren]] was born (2A 400) after this faction began (2A 300)",
            "custom-date-rule | Late Guild | founders: [[Wren]] died (2A 440) before this faction began (2A 450)",
        ]
    );
}

#[test]
fn a_mistake_in_the_set_up_is_told() {
    let w = World::new(&[]);
    w.file(
        ".lorewright/continuity.toml",
        "[[rule]]\nnotes = \"faction\"\nfield = \"x\"\nmust = \"sing\"\n",
    );
    w.file(".lorewright/plugins/continuity.toml", "skip = \"((\"\n");
    w.file(".lorewright/calendar.toml", "numbering = 4\n");
    let found = w.found();
    assert_eq!(found.len(), 3, "{found:?}");
    for part in ["continuity.toml", "'skip'", "calendar"] {
        assert!(found.iter().any(|f| f.contains(part)), "{part}: {found:?}");
    }
}

#[test]
fn notes_can_be_left_out() {
    let w = World::new(&[
        (
            "Wren",
            "character",
            "born: 2A 400\ndied: 2A 440\ntags: [traveller]",
        ),
        ("Late", "event", "date: 2A 450\nparticipants: [\"[[Wren]]\"]"),
        ("Reeve", "title", "current_holder: \"[[Wren]]\""),
    ]);
    assert_eq!(w.found().len(), 2);
    w.file(
        ".lorewright/plugins/continuity.toml",
        "skip = \"tags == traveller\"\n",
    );
    assert!(w.found().is_empty(), "{:?}", w.found());
}
