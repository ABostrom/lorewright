//! Conversations in a real folder of notes: who hears what, what they learn, the rules, what is kept from
//! the players, and the commands.

use std::path::Path;

use lorewright_conversations::CONVERSATIONS;
use lorewright_core::visibility::{Trust, cut};
use lorewright_core::{Schema, Vault, check};
use lorewright_dataview::Reader;
use lorewright_drawing::Drawing;
use lorewright_knowledge::KNOWLEDGE;
use lorewright_panel::{Click, Driver, Event, Props, Request, Saved};
use lorewright_plugin::{CommandCx, Plugin, Plugins, Settings};
use serde_json::Value as Json;

const SUPPER: &str = include_str!("The Memorial Supper.md");

const DROWNING: &str = "---
components: [event]
---
> [!claim] The gate was rotten ^gate-rotten
> truth:: false
> told_by:: [[Tobias Quill]] (lie)
> believed_by:: [[Salt Company]]

> [!truth] The gate was opened from inside ^gate-opened
> Somebody was paid.
";

const PEOPLE: &[(&str, &str)] = &[
    ("Tobias Quill", "affiliation: \"[[Salt Company]]\"\n"),
    (
        "Linnet Quill",
        "knows_false: [\"[[The Drowning#^gate-rotten]]\"]\n",
    ),
    (
        "Wren Marrin",
        "aliases: [The clerk]\naffiliation: \"[[Salt Company]]\"\n",
    ),
    ("Salt Company", ""),
    ("Carrow Top", ""),
];

struct World(tempfile::TempDir);

impl World {
    /// The people and claims, and these notes.
    fn with(notes: &[(&str, &str)]) -> World {
        let folder = tempfile::tempdir().unwrap();
        std::fs::create_dir(folder.path().join("docs")).unwrap();
        std::fs::create_dir(folder.path().join(".types")).unwrap();
        std::fs::write(folder.path().join(".types/place.toml"), "name = \"place\"\n").unwrap();
        let world = World(folder);
        for (name, fields) in PEOPLE {
            world.write(name, &format!("---\ncomponents: [person]\n{fields}---\n"));
        }
        world.write("The Drowning", DROWNING);
        for (name, text) in notes {
            world.write(name, text);
        }
        world
    }

    /// One conversation, called `Talk`, between A and B.
    fn talk(body: &str) -> World {
        let text = format!("---\ncomponents: [conversation]\npresent: [A, B]\n---\n{body}");
        World::with(&[("Talk", &text)])
    }

    fn root(&self) -> &Path {
        self.0.path()
    }

    fn write(&self, name: &str, text: &str) {
        std::fs::write(self.root().join("docs").join(format!("{name}.md")), text).unwrap();
    }

    fn on<T>(&self, plugins: Vec<&'static dyn Plugin>, f: impl FnOnce(&Vault, &Schema) -> T) -> T {
        let mut settings = Settings::default();
        settings.set(&CONVERSATIONS.info(), true);
        let all = Plugins::new(plugins);
        all.installed(&settings, Some(self.root())).with(|| {
            let schema = Schema::load(&self.root().join(".types")).unwrap();
            f(&Vault::open(self.root()).unwrap(), &schema)
        })
    }

    fn try_run(&self, words: &[&str], json: bool) -> Result<String, String> {
        self.on(vec![&KNOWLEDGE, &CONVERSATIONS], |v, s| {
            run(self.root(), v, s, words, json)
        })
    }

    fn run(&self, words: &[&str]) -> String {
        self.try_run(words, false).unwrap()
    }

    fn json(&self, words: &[&str]) -> Json {
        serde_json::from_str(&self.try_run(words, true).unwrap()).unwrap()
    }

    /// What one of the people learns, as (what, whether only sometimes).
    fn learns(&self, note: &str, who: &str) -> Vec<(String, bool)> {
        let found = self.json(&["conversation", "learns", note, "--who", who]);
        (found["people"][0]["learns"].as_array().unwrap().iter())
            .map(|l| (l["says"].as_str().unwrap().to_string(), l["sometimes"] == true))
            .collect()
    }

    fn findings(&self) -> Vec<String> {
        self.on(vec![&KNOWLEDGE, &CONVERSATIONS], |v, s| {
            (check::check(v, s).into_iter())
                .flat_map(|(kind, all)| all.into_iter().map(move |f| format!("{kind}: {}", f.message)))
                .collect()
        })
    }
}

fn run(root: &Path, v: &Vault, s: &Schema, words: &[&str], json: bool) -> Result<String, String> {
    let command = (CONVERSATIONS.commands().into_iter())
        .find(|c| c.name == words[0])
        .unwrap();
    let args: Vec<String> = words[1..].iter().map(|w| w.to_string()).collect();
    let cx = CommandCx::new(root, v, Some(s), words[0]).json(json);
    let out = command.call(&cx, &args)?;
    match cx.exit.get() {
        0 => Ok(out),
        _ => Err(format!("{out} {:?}", cx.warnings.borrow())),
    }
}

fn supper() -> World {
    World::with(&[("The Memorial Supper", SUPPER)])
}

fn just(says: &[(&str, bool)]) -> Vec<(String, bool)> {
    says.iter().map(|(s, b)| (s.to_string(), *b)).collect()
}

#[test]
fn everybody_learns_what_they_hear() {
    let w = supper();
    let supper = "The Memorial Supper";
    let (rotten, sound, gone, opened) = (
        "The gate was rotten",
        "The oak was sound",
        "Tobias wants the gate books gone",
        "The gate was opened from inside",
    );
    assert_eq!(
        w.learns(supper, "The travellers"),
        just(&[(rotten, false), (sound, false), (gone, true), (opened, false)])
    );
    // By her other name. The books are spoken of quietly.
    assert_eq!(
        w.learns(supper, "The clerk"),
        just(&[(rotten, false), (opened, false)])
    );
    assert_eq!(
        w.learns(supper, "Linnet"),
        just(&[(rotten, false), (sound, false), (gone, true)])
    );
    // He has left by then.
    assert_eq!(w.learns(supper, "Tobias"), just(&[(sound, false)]));
}

#[test]
fn what_is_said_is_held_against_what_they_believe() {
    let all = supper().json(&["conversation", "learns", "The Memorial Supper"]);
    let person = |name: &str| {
        let people = all["people"].as_array().unwrap();
        people.iter().find(|p| p["name"] == name).unwrap().clone()
    };
    let (linnet, wren, tobias) = (
        person("Linnet Quill"),
        person("Wren Marrin"),
        person("Tobias Quill"),
    );
    assert_eq!(linnet["learns"][0]["case"], "lie");
    assert_eq!(linnet["learns"][0]["already"], "knows false");
    assert_eq!(wren["learns"][0]["already"], "believes");
    assert_eq!(wren["learns"][0]["via"], "Salt Company");
    assert_eq!(wren["misses"][0]["says"], "Tobias wants the gate books gone");
    assert_eq!(tobias["tells"][0]["link"], "The Drowning#^gate-rotten");
    assert_eq!(linnet["tells"][0]["case"], "truth");
}

#[test]
fn it_works_with_knowledge_switched_off() {
    let w = supper();
    let out = w.on(vec![&CONVERSATIONS], |v, s| {
        let words = ["conversation", "learns", "The Memorial Supper", "--who", "Wren"];
        run(w.root(), v, s, &words, false).unwrap()
    });
    // The word written beside the link still says he is lying.
    assert!(out.contains("learns The Drowning#^gate-rotten (lie)"), "{out}");
    assert!(!out.contains("already"), "{out}");
}

#[test]
fn hearing_it_as_somebody_gives_nothing_else_away() {
    let w = supper();
    let as_ = |who| w.run(&["conversation", "read", "The Memorial Supper", "--as", who]);
    let wren = as_("Wren");
    assert!(
        wren.contains("Tobias Quill (quietly to Linnet): [too quiet to hear]"),
        "{wren}"
    );
    for secret in ["travellers", "record room", "books gone", "lie"] {
        assert!(!wren.contains(secret), "{secret}: {wren}");
    }
    let tobias = as_("Tobias");
    assert!(!tobias.contains("page missing"), "{tobias}");
    let hidden = as_("travellers");
    assert!(
        hidden.contains("record room") && !hidden.contains("Not here"),
        "{hidden}"
    );
}

#[test]
fn every_way_counts_loops_too() {
    // B may walk out before the secret, and the talk may go round as often as it likes.
    let w = World::talk(
        "\n## One\n\n**A:** Well?\n\n- [[#Two]]\n- [[#Three]]\n\n\
         ## Two\n\nleaves:: B\n\n- [[#One]]\n- [[#Three]]\n\n\
         ## Three\n\n**A:** It was me.\ntells:: A did it\n\n- [[#One]]\n- [[#End]]\n\n## End\n\nenters:: B\n",
    );
    assert_eq!(w.learns("Talk", "B"), just(&[("A did it", true)]));
    let read = w.json(&["conversation", "read", "Talk"]);
    let line = |part: usize| read["parts"][part]["steps"][0].clone();
    assert_eq!(line(0)["heard_by"][0]["sometimes"], true);
    assert_eq!(line(2)["heard_by"][0]["sometimes"], true);
    // One that never ends can still be left at any point.
    let round = World::talk("\n## One\n\n**A:** Hi.\ntells:: A is here\n\n- [[#One]]\n");
    assert_eq!(round.learns("Talk", "B"), just(&[("A is here", false)]));
}

#[test]
fn speaking_up_ends_the_hiding() {
    let w = World::with(&[(
        "Talk",
        "---\ncomponents: [conversation]\npresent: [A]\nlistening: [B]\n---\n\
         **B** (quietly, to himself): Hm.\n\n**A:** One.\n\n**B:** Enough!\n\n**A:** Two.\n",
    )]);
    let read = w.json(&["conversation", "read", "Talk"]);
    let steps = &read["parts"][0]["steps"];
    assert_eq!(steps[1]["heard_by"][0]["hidden"], true);
    assert_eq!(steps[3]["heard_by"][0]["hidden"], Json::Null);
}

#[test]
fn the_rules_find_what_cannot_be() {
    assert_eq!(
        supper().findings().iter().filter(|f| f.contains("line ")).count(),
        0
    );
    let w = World::talk(
        "tells:: too soon\n\n**A:** Hi.\ntells:: [[The Drowning#^gone]]\n\n\
         **C:** Me too.\n\n**A** (quietly to D): You?\n\n- [[#Nowhere]]\n\n## Lost\n\n**A:** Hello?\n",
    );
    let found = w.findings();
    for (kind, says) in [
        ("tells with no speaker", "line 5: tells::"),
        ("tells an unknown claim", "line 7: tells [[The Drowning#^gone]]"),
        ("speaks without being there", "line 10: C speaks in 'Start'"),
        ("speaks without being there", "line 12: D is spoken to"),
        ("way to no part", "line 14: 'Nowhere' leads to 'Nowhere'"),
        ("part nothing leads to", "line 16: no way leads to 'Lost'"),
    ] {
        let one = |f: &&String| f.starts_with(kind) && f.contains(says);
        assert_eq!(found.iter().filter(one).count(), 1, "{kind}, {says}: {found:#?}");
    }
}

#[test]
fn the_players_never_read_who_listens_or_what_is_given_away() {
    let body = "**A:** Hello.\ntells:: A lies\n\nlistens:: C\n\n\
                **A** (quietly to B, overheard by C): The key\nis gone.\n\n**B:** I see.\n";
    let w = World::talk(body);
    let left = w.on(vec![&CONVERSATIONS], |_, _| cut(body, Trust::Shared));
    assert_eq!(left, "**A:** Hello.\n\n\n\n**B:** I see.\n");
}

#[test]
fn a_new_one_has_its_people_and_stays_private() {
    let w = supper();
    let new = "conversation new";
    let mut words: Vec<&str> = new.split(' ').collect();
    words.extend([
        "Salt Talk",
        "--present",
        "tobias quill",
        "--present",
        "A cook",
        "--listening",
        "The clerk",
        "--location",
        "Carrow Top",
    ]);
    w.run(&words);
    let text = std::fs::read_to_string(w.root().join("docs/Conversations/Salt Talk.md")).unwrap();
    for line in [
        "- \"[[Tobias Quill]]\"",
        "- A cook",
        "- \"[[Wren Marrin]]\"",
        "location: \"[[Carrow Top]]\"",
        "publish: false",
        "## Opening",
    ] {
        assert!(text.contains(line), "{line}: {text}");
    }
    let mine = w.json(&["conversations", "--with", "Tobias Quill"]);
    assert_eq!(mine["conversations"].as_array().unwrap().len(), 2);
    assert_eq!(w.run(&["conversations", "--with", "Hob"]), "No conversations.");
    let err = w
        .try_run(&["conversation", "read", "Carrow Top"], false)
        .unwrap_err();
    assert!(err.contains("not a conversation"), "{err}");
}

// The board.

fn board(w: &World) -> Driver {
    let spec = CONVERSATIONS.panels().remove(0);
    let schema = Schema::load(&w.root().join(".types")).unwrap();
    let mut d = Driver::open(spec.make, Vault::open(w.root()).unwrap(), Some(schema));
    d.open_note("The Memorial Supper");
    d
}

/// Work on the board with the plugins on.
fn on_the_board(w: &World, f: impl FnOnce(&World, &mut Driver)) {
    w.on(vec![&KNOWLEDGE, &CONVERSATIONS], |_, _| f(w, &mut board(w)));
}

/// The key of what has these words on the board.
fn key(d: &Driver, words: &str) -> String {
    let all = d.shapes("board");
    let found = all.iter().find(|s| s.text.contains(words));
    found
        .unwrap_or_else(|| panic!("no '{words}' on the board"))
        .key
        .clone()
}

fn body(d: &Driver) -> String {
    let all = &d.vault().notes;
    all.iter()
        .find(|n| n.stem == "The Memorial Supper")
        .unwrap()
        .body
        .clone()
}

/// Make the changes that were asked for, in the folder, as the app does.
fn make(w: &World, d: &mut Driver) {
    for asked in d.asked() {
        if let Request::Change { key, change, .. } = asked {
            for e in &change.edits {
                let file = w.root().join("docs").join(&e.rel);
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                std::fs::write(file, e.after.as_ref().unwrap()).unwrap();
            }
            d.change_vault(Vault::open(w.root()).unwrap());
            d.done(&key, Ok(""));
        }
    }
}

fn save(w: &World, d: &mut Driver) {
    d.click("save");
    make(w, d);
}

#[test]
fn the_board_has_a_card_for_each_part_and_an_arrow_for_each_choice() {
    on_the_board(&supper(), |_, d| {
        let shapes = d.shapes("board");
        assert_eq!(
            shapes.iter().filter(|s| s.props.get("arrow").is_some()).count(),
            4
        );
        for words in [
            "The toast",
            "To those the rotten oak took from us.",
            "The gate was rotten · lie",
            "Ends here",
        ] {
            assert!(shapes.iter().any(|s| s.text == words), "{words}");
        }
        // Tobias goes as the last part opens, so it doesn't also say that he leaves.
        assert!(shapes.iter().any(|s| s.text == "Tobias has left ·"));
        assert!(!shapes.iter().any(|s| s.text.contains("leaves")));
        // No card lies on another.
        let cards: Vec<_> = shapes
            .iter()
            .filter(|s| s.kind == "rect" && s.key.starts_with("part:"))
            .collect();
        assert_eq!(cards.len(), 4);
        for (i, a) in cards.iter().enumerate() {
            for b in &cards[i + 1..] {
                let apart = |f: fn(&lorewright_panel::Point) -> f64| {
                    f(&a.points[1]) <= f(&b.points[0]) || f(&b.points[1]) <= f(&a.points[0])
                };
                assert!(apart(|p| p.x) || apart(|p| p.y));
            }
        }
        assert!(d.shows("4 parts · 8 lines · 1 ending"), "{:?}", d.words());
    });
}

#[test]
fn a_line_chosen_says_who_hears_it() {
    on_the_board(&supper(), |_, d| {
        let line = key(d, "Have those books");
        d.click_shape("board", &line);
        for words in [
            "The line",
            "Hears it",
            "spoken to",
            "hidden",
            "there, but it's quiet",
        ] {
            assert!(d.shows(words), "{words}: {:?}", d.words());
        }
        // A form nobody typed in is out of the way again.
        d.click(&line.replace("line", "edit"));
        assert!(d.find("form:words").is_some());
        d.set("hear", "Wren Marrin");
        assert!(d.find("form:words").is_none());
        d.set("hear", "*");
        // A choice leads on to its part.
        let way = key(d, "→ Press him");
        d.click_shape("board", &way);
        assert!(d.shows("Add a choice"));
        assert!(d.shows("Press him about the books"));
    });
}

#[test]
fn heard_as_one_of_them_it_keeps_what_they_miss_from_them() {
    on_the_board(&supper(), |_, d| {
        d.set("hear", "Wren Marrin");
        let texts: Vec<String> = d.shapes("board").iter().map(|s| s.text.clone()).collect();
        assert!(texts.iter().any(|t| t == "Wren can't hear this"), "{texts:?}");
        for secret in ["Have those books", "Tobias wants the gate", "travellers"] {
            assert!(!texts.iter().any(|t| t.contains(secret)), "{secret}");
        }
        for words in ["Learns", "Says", "Misses", "There in every part"] {
            assert!(d.shows(words), "{words}: {:?}", d.words());
        }
        // Tobias isn't there for the end, and the card stays in its place.
        d.set("hear", "Tobias Quill");
        assert!(d.shows("There in 3 of 4 parts"), "{:?}", d.words());
        assert!(
            d.shapes("board")
                .iter()
                .any(|s| s.text == "Tobias isn't there for this")
        );
    });
}

#[test]
fn a_line_is_changed_where_it_stands() {
    on_the_board(&supper(), |w, d| {
        let was = body(d);
        let line = key(d, "My grandfather's books");
        d.click_shape("board", &line);
        d.click(&line.replace("line", "edit"));
        // The name shows without its link, and keeps it.
        assert_eq!(d.node("form:who").props.text("value"), Some("Wren Marrin"));
        assert!(!d.panel().unsaved());
        d.typing("form:words", "It was sound.\n\nI have it in writing.");
        assert!(d.panel().unsaved());
        save(w, d);
        let want = was.replace(
            "My grandfather's books say the oak was sound.",
            "It was sound.\nI have it in writing.",
        );
        assert_eq!(body(d), want);
        assert!(!d.panel().unsaved() && d.shows("The line"), "{:?}", d.words());
    });
}

#[test]
fn words_that_would_be_read_as_something_else_are_kept_to_put_right() {
    on_the_board(&supper(), |w, d| {
        let was = body(d);
        let line = key(d, "My grandfather's books");
        d.click_shape("board", &line);
        d.click(&line.replace("line", "edit"));
        d.typing("form:words", "Well.\n## And another thing");
        save(w, d);
        assert_eq!(body(d), was);
        assert!(
            d.shows("That would be read as something other"),
            "{:?}",
            d.words()
        );
        // Another note doesn't take the board away from it.
        d.open_note("Carrow Top");
        assert_eq!(
            d.node("form:words").props.text("value"),
            Some("Well.\n## And another thing")
        );
        d.click("cancel");
        assert!(d.find("form:words").is_none());
    });
}

#[test]
fn a_part_and_a_line_in_it_by_somebody_new() {
    on_the_board(&supper(), |w, d| {
        let part = key(d, "Let it pass");
        d.click_shape("board", &part);
        d.click("add-part");
        d.typing("form:name", "The cook comes in");
        d.typing("form:label", "Ring for more wine");
        save(w, d);
        let text = body(d);
        assert!(
            text.contains("- [[#The cook comes in|Ring for more wine]]\n"),
            "{text}"
        );
        assert!(text.trim_end().ends_with("## The cook comes in"), "{text}");

        let part = key(d, "The cook comes in");
        assert!(part.starts_with("part:"), "{part}");
        d.click(&part.replace("part", "after"));
        d.typing("form:who", "The cook");
        d.typing("form:words", "There is none.");
        save(w, d);
        assert!(
            body(d).contains("**The cook:** There is none."),
            "{:?}",
            d.words()
        );
        // Nobody had said the cook was there.
        let note = d
            .vault()
            .notes
            .iter()
            .find(|n| n.stem == "The Memorial Supper")
            .unwrap();
        assert!(note.values("present").contains(&"The cook".to_string()));
        // The line that was added is the one chosen, though the note's fields grew above it.
        assert!(
            d.shows("The line") && d.shows("There is none."),
            "{:?}",
            d.words()
        );

        let line = key(d, "There is none.");
        d.click(&line.replace("line", "remove"));
        make(w, d);
        assert!(!body(d).contains("There is none."));
    });
}

#[test]
fn a_choice_back_and_the_script() {
    on_the_board(&supper(), |w, d| {
        let part = key(d, "After he has gone");
        // The first with those words is a choice: the card's own name is its part's.
        assert!(part.starts_with("way:"));
        d.click_shape("board", &part);
        let part = d
            .shapes("board")
            .iter()
            .find(|s| s.text == "After he has gone")
            .unwrap()
            .key
            .clone();
        d.click(&part.replace("part", "choice"));
        d.set("form:to", "The toast");
        d.typing("form:label", "Raise it again");
        save(w, d);
        assert!(body(d).trim_end().ends_with("- [[#The toast|Raise it again]]"));
        assert_eq!(
            d.shapes("board")
                .iter()
                .filter(|s| s.props.get("arrow").is_some())
                .count(),
            5
        );
        d.set("mode", "script");
        assert!(d.shows("→ Raise it again: The toast"), "{:?}", d.words());
        let line = d
            .tree()
            .walk()
            .find(|n| n.key.starts_with("line:"))
            .unwrap()
            .key
            .clone();
        d.click(&line);
        assert!(d.shows("The line"));
    });
}

#[test]
fn with_none_open_it_lists_them_and_starts_one() {
    let w = supper();
    w.on(vec![&CONVERSATIONS], |v, _| {
        let spec = CONVERSATIONS.panels().remove(0);
        let schema = || Some(Schema::load(&w.root().join(".types")).unwrap());
        let mut d = Driver::open(spec.make, Vault::open(&v.root).unwrap(), schema());
        assert!(d.shows("The Memorial Supper"), "{:?}", d.words());
        d.click("new");
        d.typing("form:name", "Salt Talk");
        save(&w, &mut d);
        let new = d.vault().notes.iter().find(|n| n.stem == "Salt Talk").unwrap();
        assert_eq!(new.value("publish"), Some("false"));
        d.open_note("Salt Talk");
        assert!(d.shapes("board").iter().any(|s| s.text == "Opening"));

        // Shut and opened again, it is where it was, with no note open.
        let saved = d.panel().save();
        let again = Driver::reopen(
            CONVERSATIONS.panels().remove(0).make,
            saved,
            Vault::open(w.root()).unwrap(),
            schema(),
        );
        assert!(again.shows("Salt Talk") && again.shows("1 part · 0 lines · 1 ending"));
    });
}

/// The panel in a note, as a block that says this.
fn block(w: &World, note: &str, says: &str) -> Driver {
    let spec = CONVERSATIONS.panels().remove(0);
    let schema = Schema::load(&w.root().join(".types")).unwrap();
    let shared = Props::new()
        .with("block", says)
        .with("note", format!("{note}.md"));
    let vault = Vault::open(w.root()).unwrap();
    Driver::reopen(spec.make, Saved::default().with(shared), vault, Some(schema))
}

#[test]
fn a_block_shows_a_conversation_in_a_note() {
    let w = supper();
    w.on(vec![&KNOWLEDGE, &CONVERSATIONS], |_, _| {
        let mut d = block(&w, "Carrow Top", "note: \"[[The Memorial Supper]]\"");
        assert!(
            d.shows("The Memorial Supper") && d.shows("4 parts · 8 lines · 1 ending"),
            "{:?}",
            d.words()
        );
        // Another note opened, it still shows its own.
        d.open_note("Wren Marrin");
        let line = key(&d, "My grandfather's");
        assert!(d.find("tab").is_some() && !d.shows("Hear it as"));
        // What is known of a line is under it, and it is edited there.
        d.click_shape("board", &line);
        assert!(d.shows("Edit"), "{:?}", d.words());
        d.send(Event::Clicked(Click::on("board").shape(&line).count(2)));
        d.typing("form:words", "The oak was sound, by his own books.");
        d.send(Event::dismissed("form"));
        assert!(d.find("form:words").is_some(), "what was typed is kept");
        d.click("cancel");
        assert!(d.find("form:words").is_none());
        d.asked();
        d.click("tab");
        assert!(matches!(&d.asked()[..], [Request::Hand { to, query }]
                if to == "conversations.board" && query == "path == \"The Memorial Supper.md\""));
        let mut whole = board(&w);
        whole.open_note("Carrow Top");
        whole.send(Event::Query("path == \"The Memorial Supper.md\"".into()));
        assert!(whole.shows("The Memorial Supper"));

        // In the conversation's own note it needn't be named.
        let d = block(&w, "The Memorial Supper", "as: Wren\nshow: script");
        assert!(
            d.shows("Can't be heard") && !d.shows("Have those books"),
            "{:?}",
            d.words()
        );
        for (says, why) in [
            ("", "say which conversation"),
            ("note: Nothing", "no conversation called"),
            ("note: Wren Marrin", "isn't a conversation"),
            ("note: The Memorial Supper\nas: Nobody", "is nobody in"),
            ("where: x == y", "no key “where”"),
        ] {
            let d = block(&w, "Carrow Top", says);
            assert!(
                d.words().iter().any(|t| t.contains(why)),
                "{says}: {:?}",
                d.words()
            );
        }
    });
}

/// All that readers trusted this far get for a block in the note on Carrow Top.
fn printed(v: &Vault, reader: Trust, says: &str) -> String {
    let at = v.index_of("Carrow Top.md");
    let md = Reader::new(v, reader).draw(&format!("```conversation\n{says}\n```\n"), at);
    let code = md.lines().find(|l| l.starts_with("{\"w\""));
    match code.and_then(Drawing::read) {
        Some(d) => {
            let words = d.shapes.iter().flat_map(|s| [s.text.as_str(), s.key.as_str()]);
            let words: Vec<&str> = words
                .chain([d.about.as_str()])
                .filter(|t| !t.is_empty())
                .collect();
            words.join("\n")
        }
        None => md,
    }
}

#[test]
fn a_page_tells_no_more_of_a_conversation_than_its_own_does() {
    const BLOCK: &str = "note: The Memorial Supper";
    let hidden = supper();
    hidden.on(vec![&KNOWLEDGE, &CONVERSATIONS], |v, _| {
        let all = printed(v, Trust::Full, BLOCK);
        for shown in [
            "The travellers, hidden",
            "The gate was rotten · lie",
            "note:The Memorial Supper",
        ] {
            assert!(all.contains(shown), "{shown}: {all}");
        }
        // One that isn't published isn't there for anybody else, and nothing says that there is one.
        for reader in [Trust::Public, Trust::Shared] {
            for says in [BLOCK, "note: The Memorial Supper\nas: Wren", "note: Carrow Top"] {
                let seen = printed(v, reader, says);
                assert!(
                    !seen.contains("Supper") && !seen.contains("conversation"),
                    "{seen}"
                );
            }
        }
    });

    let text = SUPPER
        .replace("publish: false\n", "")
        .replace(
            "  - \"[[Wren Marrin]]\"\n",
            "  - \"[[Wren Marrin]]\"\n  - \"[[The Spy]]\"\n",
        )
        .replace(
            "leaves:: Tobias\n",
            "leaves:: Tobias\n\nleaves:: The travellers\n",
        )
        + "\n- [[Her confession]]\n";
    let confession =
        "---\ncomponents: [conversation]\npublish: false\n---\n## Alone\n\n**Linnet:** It was me.\n";
    let spy = "---\ncomponents: [person]\npublish: false\n---\n";
    let open = World::with(&[
        ("The Memorial Supper", &text),
        ("The Spy", spy),
        ("Her confession", confession),
    ]);
    open.on(vec![&KNOWLEDGE, &CONVERSATIONS], |v, _| {
        let secrets = [
            "travellers",
            "record room",
            "rotten ",
            "lie",
            "Spy",
            "confession",
            "paid",
            "oak was sound\n",
        ];
        let all = printed(v, Trust::Full, BLOCK);
        for s in ["travellers", "record", "lie", "Spy", "confession"] {
            assert!(all.contains(s), "{s}: {all}");
        }
        for says in [
            BLOCK.to_string(),
            format!("{BLOCK}\nshow: script"),
            format!("{BLOCK}\nas: Linnet"),
        ] {
            for reader in [Trust::Public, Trust::Shared] {
                let seen = printed(v, reader, &says);
                assert!(seen.contains("Then we drink to him as well."), "{seen}");
                assert!(seen.contains("Tobias"), "{seen}");
                let told: Vec<&str> = (secrets.into_iter())
                    .filter(|s| seen.replace("To those the rotten oak", "").contains(s))
                    .collect();
                assert!(told.is_empty(), "{told:?} in {seen}");
            }
        }
        // Nor is it given away by asking as somebody who isn't said to be there.
        let seen = printed(v, Trust::Public, &format!("{BLOCK}\nas: The travellers"));
        assert!(!seen.contains("travellers"), "{seen}");
    });
}
