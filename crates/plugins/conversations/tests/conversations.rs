//! Conversations in a real folder of notes: who hears what, what they learn, the rules, what is kept from
//! the players, and the commands.

use std::path::Path;

use lorewright_conversations::CONVERSATIONS;
use lorewright_core::visibility::{Trust, cut};
use lorewright_core::{Schema, Vault, check};
use lorewright_knowledge::KNOWLEDGE;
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
        "publish: 'false'",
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
