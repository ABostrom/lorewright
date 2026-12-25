//! The inventory on a real folder of notes: the panel driven as the app drives it, and the commands.

use std::path::Path;

use lorewright_core::{Schema, Vault};
use lorewright_inventory::INVENTORY;
use lorewright_panel::{Driver, PanelSpec, Request};
use lorewright_plugin::{CommandCx, Plugin, Plugins, Settings};

const NOTES: &[(&str, &str)] = &[
    (
        "People/Wren Marrin",
        "components: [character]\nlocation: \"[[Old Harbour]]\"\ncarries:\n  - silver x14\n  - lamp oil, 3 flasks\n---\n",
    ),
    ("People/Tobias Quill", "components: [character]\n---\n"),
    ("Groups/Salt Company", "components: [faction]\n---\n"),
    ("Places/Old Harbour", "components: [settlement]\n---\n"),
    ("Places/Gate Room", "components: [ruin]\n---\n"),
    ("Events/The Drowning", "components: [event]\ndate: '212'\n---\n"),
    (
        "Items/Listening Shell",
        "components: [item]\nkind: shell\nrarity: rare\nowner: \"[[Wren Marrin]]\"\nbearers: [\"[[Tobias Quill]]\"]\n---\n",
    ),
    (
        "Items/Net Knife",
        "components: [item]\nkind: knife\nrarity: common\nowner: \"[[Wren Marrin]]\"\n---\n",
    ),
    (
        "Items/Ninth Lantern",
        "components: [item]\nkind: lantern\nrarity: Legendary\nlocation: \"[[Gate Room]]\"\ncurse: It drowns them\nproperties:\n  - Burns under water\n  - Hates [[Wren Marrin]]\nrules: Net Knife\nlost_in: \"[[The Drowning]]\"\nhidden_fields: [curse, location]\n---\n",
    ),
    (
        "Items/Lost Ring",
        "components: [item]\nlocation: somewhere in the north\n---\n",
    ),
    ("Items/Spare Oar", "components: [item]\n---\n"),
];

const TYPES: &[(&str, &str)] = &[
    (
        "character",
        "name = \"character\"\n[fields]\nlocation = { type = \"link\" }\ncarries = { type = \"list<text>\" }\n",
    ),
    ("faction", "name = \"faction\"\n"),
    (
        "event",
        "name = \"event\"\n[fields]\ndate = { type = \"text\" }\n",
    ),
    (
        "settlement",
        "name = \"settlement\"\nplace = true\n[fields]\nstock = { type = \"list<text>\" }\n",
    ),
    ("ruin", "name = \"ruin\"\nplace = true\n"),
];

struct World {
    folder: tempfile::TempDir,
    settings: Settings,
}

impl World {
    fn new() -> World {
        World::of(NOTES, TYPES)
    }

    fn of(notes: &[(&str, &str)], types: &[(&str, &str)]) -> World {
        let folder = tempfile::tempdir().unwrap();
        for (path, text) in notes {
            let file = folder.path().join("docs").join(format!("{path}.md"));
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, format!("---\n{text}")).unwrap();
        }
        let dir = folder.path().join(".types");
        std::fs::create_dir(&dir).unwrap();
        for (name, text) in types {
            std::fs::write(dir.join(format!("{name}.toml")), text).unwrap();
        }
        let mut settings = Settings::default();
        settings.set(&INVENTORY.info(), true);
        World { folder, settings }
    }

    fn root(&self) -> &Path {
        self.folder.path()
    }

    /// With the plugin on, as the vault has it set.
    fn on<T>(&self, f: impl FnOnce() -> T) -> T {
        let plugins = Plugins::new(vec![&INVENTORY]);
        plugins.installed(&self.settings, Some(self.root())).with(f)
    }

    fn vault(&self) -> Vault {
        Vault::open(self.root()).unwrap()
    }

    fn schema(&self) -> Option<Schema> {
        Schema::load(&self.root().join(".types")).ok()
    }

    fn panel(&self) -> Driver {
        let spec: PanelSpec = INVENTORY.panels().remove(0);
        Driver::open(spec.make, self.vault(), self.schema())
    }

    /// Make the changes the panel asked for, on disk.
    fn make(&self, d: &mut Driver) {
        let asked = d.asked();
        assert!(!asked.is_empty(), "nothing was asked for");
        for r in asked {
            let Request::Change { key, change, .. } = r else {
                panic!("{r:?}")
            };
            for e in &change.edits {
                let file = self.root().join("docs").join(&e.rel);
                std::fs::write(file, e.after.as_ref().unwrap()).unwrap();
            }
            d.change_vault(self.vault());
            d.done(&key, Ok(""));
        }
    }

    fn try_run(&self, words: &[&str], json: bool) -> Result<String, String> {
        let (vault, schema) = (self.vault(), self.schema());
        let cx = CommandCx::new(self.root(), &vault, schema.as_ref(), words[0]).json(json);
        let command = lorewright_plugin::command(words[0]).unwrap();
        let args: Vec<String> = words[1..].iter().map(|w| w.to_string()).collect();
        command.call(&cx, &args)
    }

    fn run(&self, words: &[&str]) -> String {
        self.try_run(words, false).unwrap()
    }

    fn field(&self, name: &str, field: &str) -> Vec<String> {
        let v = self.vault();
        let n = v.notes.iter().find(|n| n.stem == name).unwrap();
        n.values(field).into_iter().filter(|v| !v.is_empty()).collect()
    }
}

const WREN: &str = "row:People/Wren Marrin.md";
const ROOM: &str = "row:Places/Gate Room.md";
const SHELL: &str = "item:Items/Listening Shell.md";

#[test]
fn everybody_with_something_is_listed_and_the_rarest_comes_first() {
    let w = World::new();
    w.on(|| {
        let mut d = w.panel();
        assert_eq!(
            d.row_keys("holders"),
            ["head:People", WREN, "head:Places", ROOM, "head:Other", "row:-"]
        );
        // It opens on the first, with the first of what they have beside it.
        for shown in [
            "Rare",
            "shell",
            "silver",
            "14",
            "3 flasks",
            "Tobias Quill",
            "2 items · 2 goods",
        ] {
            assert!(d.shows(shown), "{shown}");
        }
        d.choose("holders", &[ROOM]);
        for shown in [
            "Legendary",
            "GM only",
            "It drowns them",
            "Burns under water",
            "The Drowning",
            "212",
        ] {
            assert!(d.shows(shown), "{shown}");
        }
        // A value that is a note opens it; one that only names a note stays words.
        let opens = |name: &str| {
            d.tree()
                .walk()
                .any(|n| n.kind == "note" && n.props.text("text") == Some(name))
        };
        assert!(opens("Net Knife") && !opens("Wren Marrin") && d.shows("Hates Wren Marrin"));
        d.choose("holders", &["row:-"]);
        assert!(d.shows("Lost Ring") && d.shows("Spare Oar") && d.shows("somewhere in the north"));
    });
}

#[test]
fn an_item_given_away_remembers_who_had_it() {
    let w = World::new();
    w.on(|| {
        let mut d = w.panel();
        d.click(SHELL);
        d.set("move:Items/Listening Shell.md", "Places/Old Harbour.md");
        w.make(&mut d);
        assert_eq!(w.field("Listening Shell", "owner"), Vec::<String>::new());
        assert_eq!(w.field("Listening Shell", "location"), ["[[Old Harbour]]"]);
        assert_eq!(
            w.field("Listening Shell", "bearers"),
            ["[[Tobias Quill]]", "[[Wren Marrin]]"]
        );
        // Dropped on somebody, it is theirs again.
        d.choose("holders", &["row:Places/Old Harbour.md"]);
        d.drop(&["note:Items/Listening Shell.md"], WREN);
        w.make(&mut d);
        assert_eq!(w.field("Listening Shell", "owner"), ["[[Wren Marrin]]"]);
        assert_eq!(w.field("Listening Shell", "bearers").len(), 2);
    });
}

#[test]
fn a_secret_stays_one_wherever_the_item_goes() {
    let w = World::new();
    w.on(|| {
        w.run(&["move-item", "Ninth Lantern", "Tobias Quill"]);
        assert_eq!(w.field("Ninth Lantern", "hidden_fields"), ["curse", "owner"]);
        assert!(w.field("Ninth Lantern", "location").is_empty());
        // That Tobias had it is a secret too.
        w.run(&["move-item", "Ninth Lantern", "Salt Company"]);
        assert_eq!(w.field("Ninth Lantern", "bearers"), ["[[Tobias Quill]]"]);
        assert_eq!(
            w.field("Ninth Lantern", "hidden_fields"),
            ["curse", "owner", "bearers"]
        );
        w.run(&["move-item", "Ninth Lantern", "--no-holder"]);
        assert!(w.field("Ninth Lantern", "owner").is_empty());
        assert_eq!(w.field("Ninth Lantern", "hidden_fields"), ["curse", "bearers"]);
    });
}

#[test]
fn a_holder_is_hidden_and_shown_from_the_menu() {
    let w = World::new();
    w.on(|| {
        let mut d = w.panel();
        d.set("more:Items/Listening Shell.md", "hide:owner");
        w.make(&mut d);
        assert_eq!(w.field("Listening Shell", "hidden_fields"), ["owner"]);
        assert!(d.shows("GM only"));
        d.set("more:Items/Listening Shell.md", "show:owner");
        w.make(&mut d);
        assert!(w.field("Listening Shell", "hidden_fields").is_empty());
    });
}

#[test]
fn items_and_goods_are_added_where_one_is() {
    let w = World::new();
    w.on(|| {
        let mut d = w.panel();
        d.click("new");
        d.enter("name", "Tide Bell");
        w.make(&mut d);
        assert_eq!(w.field("Tide Bell", "owner"), ["[[Wren Marrin]]"]);
        d.click("new");
        d.enter("name", "Tide Bell");
        assert!(d.shows("already exists") || d.node("name").props.get("error").is_some());
        d.click("stop");
        d.click("new-goods");
        d.enter("goods", "ink, 2 pots");
        w.make(&mut d);
        assert_eq!(w.field("Wren Marrin", "carries").len(), 3);
        d.click("drop:0");
        w.make(&mut d);
        assert_eq!(
            w.field("Wren Marrin", "carries"),
            ["lamp oil, 3 flasks", "ink, 2 pots"]
        );
    });
}

#[test]
fn all_items_are_a_table_narrowed_by_rarity_and_words() {
    let w = World::new();
    w.on(|| {
        let mut d = w.panel();
        d.set("view", "all");
        assert_eq!(d.row_keys("items").len(), 5);
        assert_eq!(d.row_keys("items")[0], "row:Items/Ninth Lantern.md");
        d.set("query", "wren");
        assert_eq!(d.row_keys("items").len(), 2);
        d.set("rarity", "rare");
        assert_eq!(d.row_keys("items"), ["row:Items/Listening Shell.md"]);
        d.set("query", "");
        d.set("view", "held");
        assert_eq!(d.row_keys("holders"), ["head:People", WREN]);
    });
}

#[test]
fn the_commands_say_the_same() {
    let w = World::new();
    w.on(|| {
        let all = w.run(&["inventory"]);
        assert!(
            all.contains("Gate Room\n  Ninth Lantern  (legendary; lantern; GM only)"),
            "{all}"
        );
        assert!(all.contains("No holder\n  "), "{all}");
        assert_eq!(w.run(&["inventory", "Tobias Quill"]), "Tobias Quill\n  nothing");
        let json = w.try_run(&["inventory", "--rarity", "rare"], true).unwrap();
        let json: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(json["holders"][0]["items"][0]["name"], "Listening Shell");
        assert_eq!(json["holders"].as_array().unwrap().len(), 1);
        assert!(
            w.try_run(&["move-item", "Wren Marrin", "Old Harbour"], false)
                .is_err()
        );
        assert!(
            w.try_run(&["move-item", "Net Knife", "The Drowning"], false)
                .is_err()
        );
    });
}

/// A vault with no types, whose items name their holders in plain words.
#[test]
fn it_works_without_types_or_links() {
    let notes = &[
        ("Wren", "components: [character]\n---\n"),
        ("Knife", "components: [item]\nowner: Wren\n---\n"),
    ];
    let w = World::of(notes, &[]);
    w.on(|| {
        assert_eq!(w.run(&["inventory"]), "Wren\n  Knife");
        w.run(&["move-item", "Knife", "--no-holder"]);
        assert_eq!(w.run(&["inventory"]), "No holder\n  Knife");
    });
}

#[test]
fn what_is_said_of_an_item_is_held_against_its_note() {
    let rumour = |rest: &str| format!("components: [account]\n{rest}\n---\n");
    let shell = "about: \"[[Listening Shell]]\"\n";
    let told = [
        (
            "Now",
            format!("{shell}owner: \"[[Wren Marrin]]\"\ntold_by: [\"[[Salt Company]]\"]"),
        ),
        ("Near", format!("{shell}location: \"[[Old Harbour]]\"")),
        ("Once", format!("{shell}owner: \"[[Tobias Quill]]\"")),
        ("Wrong", format!("{shell}location: \"[[Gate Room]]\"")),
        ("Nowhere", format!("{shell}location: The Lantern House")),
        (
            "Lied",
            format!("{shell}owner: \"[[Salt Company]]\"\ntold_by: [\"[[Tobias Quill]] (lie)\"]"),
        ),
        (
            "Who knows",
            "about: \"[[Spare Oar]]\"\nowner: \"[[Salt Company]]\"".to_string(),
        ),
        ("Its name", format!("{shell}truth: false")),
    ];
    let told = told.map(|(name, text)| (format!("Rumours/{name}"), rumour(&text)));
    let mut notes = NOTES.to_vec();
    notes.extend(told.iter().map(|(p, t)| (p.as_str(), t.as_str())));
    let w = World::of(&notes, TYPES);
    w.on(|| {
        let said = w.run(&["rumours"]);
        for line in [
            "Now  (true; told by Salt Company)",
            "Near  (true)",
            "Once  (out of date)",
            "Wrong  (mistaken)",
            "Nowhere  (mistaken)",
            "Lied  (lie; told by Tobias Quill)",
            "Who knows  (unsettled)",
            "Its name  (mistaken)",
        ] {
            assert!(said.lines().any(|l| l == line), "{line}\n{said}");
        }
        assert_eq!(
            w.run(&["rumours", "Salt Company"]),
            "Now  (true; told by Salt Company)"
        );
        assert_eq!(w.run(&["rumours", "Net Knife"]), "No rumours.");
        let mut d = w.panel();
        d.click(SHELL);
        for shown in ["Rumours", "Out of date", "Lie", "Told by Tobias Quill"] {
            assert!(d.shows(shown), "{shown}");
        }
        // It moves on, and what was true is old news.
        w.run(&["move-item", "Listening Shell", "Salt Company"]);
        let said = w.run(&["rumours"]);
        assert!(said.contains("Now  (out of date"), "{said}");
        assert!(said.contains("Lied  (true"), "{said}");
    });
}

#[test]
fn generate_starts_from_the_holder() {
    let w = World::new();
    w.on(|| {
        let mut d = w.panel();
        d.click("generate");
        let asked = d.asked();
        assert!(
            matches!(&asked[..], [Request::OpenNote { note, .. }, Request::Hand { to, .. }]
                if note == "People/Wren Marrin.md" && to == "generate"),
            "{asked:?}"
        );
    });
}
