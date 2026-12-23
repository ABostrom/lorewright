//! The task board on a real folder of notes: the board and the page's panel driven as the app drives
//! them, the commands, the rules and the contract.

use std::path::Path;

use lorewright_core::action::{self, ActionCx};
use lorewright_core::ops::{Ops, today};
use lorewright_core::{Schema, Vault, check};
use lorewright_panel::{Click, Driver, Event, PanelSpec, Props, Request, Saved};
use lorewright_plugin::contract::Seat;
use lorewright_plugin::note_view::{Block, DRAW};
use lorewright_plugin::{CommandCx, Plugin, Plugins, Settings};
use lorewright_tasks::TASK_BOARD;
use lorewright_tasks_api::{FINISH, LIST, One, Task, Which};

/// Two pages, a page of the same name elsewhere, and tasks at every stage.
const NOTES: &[(&str, &str)] = &[
    (
        "Systems/Save system",
        "components: [system]\n---\nWrites it all down.\n",
    ),
    ("Systems/Tide engine", "components: [system]\n---\nUp and down.\n"),
    ("Old/Tide engine", "components: [system]\n---\nThe one before.\n"),
    (
        "Tasks/Fix the weather",
        "components: [task]\nstatus: To do\npriority: urgent\nowner: \"[[Mira]]\"\ntags: [saves]\nabout: [\"[[Save system]]\"]\n---\n# Fix the weather\n\nIt is lost.\n\n- [x] Find it\n- [ ] Save it\n\n```\n- [ ] not one\n```\n",
    ),
    ("Tasks/Draw the pier", "components: [task]\nstatus: To do\n---\n"),
    ("Tasks/Name the pier", "components: [task]\nstatus: to do\n---\n"),
    (
        "Tasks/Paint the pier",
        "components: [task]\nstatus: To do\npriority: high\nblocked_by: \"[[Draw the pier]]\"\n---\n",
    ),
    (
        "Tasks/Colour the tide",
        "components: [task]\nstatus: Doing\nowner: Jonah\n---\n",
    ),
    (
        "Tasks/Build the pier",
        "components: [task]\nstatus: Done\nfinished: '2020-02-03'\nabout: \"[[Save system]]\"\n---\n",
    ),
];

struct World {
    folder: tempfile::TempDir,
    settings: Settings,
}

impl World {
    fn new() -> World {
        let folder = tempfile::tempdir().unwrap();
        for (path, text) in NOTES {
            let file = folder.path().join("docs").join(format!("{path}.md"));
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, format!("---\n{text}")).unwrap();
        }
        let types = folder.path().join(".types");
        std::fs::create_dir(&types).unwrap();
        std::fs::write(types.join("system.toml"), "name = \"system\"\n").unwrap();
        let mut settings = Settings::default();
        settings.set(&TASK_BOARD.info(), true);
        World { folder, settings }
    }

    fn root(&self) -> &Path {
        self.folder.path()
    }

    fn set(&self, key: &str, value: &str) {
        lorewright_plugin::config::set(self.root(), "tasks", &TASK_BOARD.settings(), key, value).unwrap();
    }

    /// With the plugin on, as the vault has it set.
    fn on<T>(&self, f: impl FnOnce() -> T) -> T {
        let plugins = Plugins::new(vec![&TASK_BOARD]);
        plugins.installed(&self.settings, Some(self.root())).with(f)
    }

    fn vault(&self) -> Vault {
        Vault::open(self.root()).unwrap()
    }

    fn schema(&self) -> Option<Schema> {
        Schema::load(&self.root().join(".types")).ok()
    }

    fn panel(&self, role: &str) -> Driver {
        let spec: PanelSpec = (TASK_BOARD.panels().into_iter())
            .find(|p| p.role == role)
            .unwrap();
        Driver::open(spec.make, self.vault(), self.schema())
    }

    fn board(&self) -> Driver {
        self.panel("tasks.board")
    }

    /// Make the changes a panel asked for, on disk, where the next one reads the notes from.
    fn make(&self, d: &mut Driver) {
        let asked = d.asked();
        assert!(!asked.is_empty(), "nothing was asked for");
        for r in asked {
            let Request::Change { key, change, .. } = r else {
                panic!("{r:?}")
            };
            for e in &change.edits {
                std::fs::write(self.root().join("docs").join(&e.rel), e.after.as_ref().unwrap()).unwrap();
            }
            d.change_vault(self.vault());
            d.done(&key, Ok(""));
        }
    }

    /// Run a command as the CLI does; what it says and how it exits.
    fn try_run(&self, words: &[&str], json: bool) -> (Result<String, String>, u8) {
        let (vault, schema) = (self.vault(), self.schema());
        let cx = CommandCx::new(self.root(), &vault, schema.as_ref(), words[0]).json(json);
        let command = lorewright_plugin::command(words[0]).unwrap();
        let args: Vec<String> = words[1..].iter().map(|w| w.to_string()).collect();
        (command.call(&cx, &args), cx.exit.get())
    }

    fn run(&self, words: &[&str]) -> String {
        self.try_run(words, false).0.unwrap()
    }

    fn json(&self, words: &[&str]) -> serde_json::Value {
        serde_json::from_str(&self.try_run(words, true).0.unwrap()).unwrap()
    }

    fn findings(&self) -> Vec<String> {
        let found = check::check(&self.vault(), &self.schema().unwrap());
        let mine = found.iter().filter(|(kind, _)| kind.contains("task"));
        mine.flat_map(|(_, f)| f.iter().map(|f| format!("{}: {}", f.rel, f.message)))
            .collect()
    }
}

fn card(name: &str) -> String {
    format!("card:Tasks/{name}.md")
}

/// The names in a column, from the top.
fn column(d: &Driver, at: usize) -> Vec<String> {
    let cards = d.node(&format!("cards:{at}")).children.iter();
    let names = cards.filter_map(|c| c.key.strip_prefix("card:Tasks/"));
    names.map(|n| n.trim_end_matches(".md").to_string()).collect()
}

/// A field, as the note has it after the changes made so far.
fn text(d: &Driver, name: &str, field: &str) -> String {
    let note = d.vault().notes.iter().find(|n| n.stem == name).unwrap();
    note.value(field).unwrap_or_default().into()
}

#[test]
fn cards_stand_in_their_columns_the_most_pressing_first() {
    let w = World::new();
    w.on(|| {
        let d = w.board();
        assert_eq!(
            column(&d, 0),
            [
                "Fix the weather",
                "Paint the pier",
                "Draw the pier",
                "Name the pier"
            ]
        );
        assert_eq!(column(&d, 1), ["Colour the tide"]);
        assert_eq!(column(&d, 2), ["Build the pier"]);
        for shown in [
            "Urgent",
            "saves",
            "Mira",
            "1/2",
            "Waits for Draw the pier",
            "3 Feb 2020",
        ] {
            assert!(d.shows(shown), "{shown}");
        }
        let labels = d.tree().walk().filter(|n| n.kind == "badge");
        let labels: Vec<_> = labels.filter_map(|b| b.props.text("text")).collect();
        assert_eq!(labels, ["Urgent", "saves", "Mira", "High", "Jonah"]);
    });
}

#[test]
fn a_card_goes_where_it_is_dropped() {
    let w = World::new();
    w.on(|| {
        let mut d = w.board();
        // On another card: above it, though two there have the same place.
        d.drag_onto(&card("Fix the weather"), &card("Name the pier"));
        w.make(&mut d);
        assert_eq!(
            column(&d, 0),
            [
                "Paint the pier",
                "Draw the pier",
                "Fix the weather",
                "Name the pier"
            ]
        );
        // On a column: at its end.
        d.drag_onto(&card("Paint the pier"), "column:1");
        w.make(&mut d);
        assert_eq!(column(&d, 1), ["Colour the tide", "Paint the pier"]);
        assert_eq!(text(&d, "Paint the pier", "status"), "Doing");
        // On what is done: finished today, and in order of the day.
        d.drag_onto(&card("Paint the pier"), &card("Build the pier"));
        w.make(&mut d);
        assert_eq!(column(&d, 2), ["Paint the pier", "Build the pier"]);
        assert_eq!(text(&d, "Paint the pier", "finished"), today());
        // And back again, as if it had never been.
        d.drag_onto(&card("Paint the pier"), "column:0");
        w.make(&mut d);
        assert_eq!(text(&d, "Paint the pier", "finished"), "");
        // On itself: nothing to do.
        d.drag_onto(&card("Paint the pier"), &card("Paint the pier"));
        assert!(d.asked().is_empty());
    });
}

#[test]
fn a_page_dropped_on_a_card_is_what_the_task_is_about() {
    let w = World::new();
    w.on(|| {
        let mut d = w.board();
        // Two pages have that name, so each is linked by its path, whichever the disk lists first.
        for (page, onto) in [
            ("Old/Tide engine", "Draw the pier"),
            ("Systems/Tide engine", "Paint the pier"),
        ] {
            d.drop(&[&format!("note:{page}.md")], &card(onto));
            w.make(&mut d);
            assert!(text(&d, onto, "about").contains(&format!("\"[[{page}]]\"")));
        }
        d.drop(&["note:Old/Tide engine.md"], "column:0");
        assert!(matches!(&d.asked()[..], [Request::Say { error: true, .. }]));
    });
}

#[test]
fn adding_a_card_is_a_name_and_enter() {
    let w = World::new();
    w.on(|| {
        let mut d = w.board();
        d.click("start-adding:1");
        d.enter("name:1", "What's behind [[The Gate|the gate]]?");
        w.make(&mut d);
        assert!(column(&d, 1).contains(&"What's behind the gate".to_string()));
        assert_eq!(text(&d, "What's behind the gate", "status"), "Doing");
        assert_eq!(text(&d, "What's behind the gate", "publish"), "false");
        // The box is there for the next, and a name that is taken stays in it.
        assert_eq!(d.node("name:1").props.text("value"), Some(""));
        d.enter("name:1", "Draw the pier");
        assert!(d.asked().is_empty());
        assert_eq!(d.node("name:1").props.text("value"), Some("Draw the pier"));
        assert!(d.node("name:1").props.text("error").unwrap().contains("exists"));
        d.click("stop-adding");
        assert!(d.find("name:1").is_none());
    });
}

#[test]
fn the_board_narrows_to_what_is_asked_for() {
    let w = World::new();
    w.on(|| {
        let mut d = w.board();
        d.click("ready");
        assert_eq!(
            column(&d, 0),
            ["Fix the weather", "Draw the pier", "Name the pier"]
        );
        assert!(column(&d, 1).is_empty());
        d.click("ready");
        d.set("whose", "Jonah");
        assert_eq!((column(&d, 0).len(), column(&d, 1).len()), (0, 1));
        d.set("whose", "");
        d.set("query", "tags == saves");
        assert_eq!(column(&d, 0), ["Fix the weather"]);
        // Words find what is written on a card.
        d.set("query", "saves urgent");
        assert!(column(&d, 0).len() <= 1);
        d.set("query", "FIX weather");
        assert_eq!(column(&d, 0), ["Fix the weather"]);
        d.asked();
        d.click("for-note");
        let asked = d.asked();
        let copied = asked.iter().find_map(|r| match r {
            Request::Copy(t) => Some(t.clone()),
            _ => None,
        });
        let block = copied
            .expect("a block")
            .replace("```board\n", "")
            .replace("```\n", "");
        assert!(block.contains("name contains"), "{block}");
        assert!(
            asked
                .iter()
                .any(|r| matches!(r, Request::Say { error: false, .. }))
        );
        // One that isn't a query yet leaves the cards there and says why.
        d.set("query", "tags ==");
        assert_eq!(column(&d, 0).len(), 4);
        assert!(d.node("query").props.text("error").is_some());
        // What it shows is kept for next time.
        d.set("query", "tags == saves");
        d.set("view", "list");
        let saved: Saved = d.panel().save();
        let make = TASK_BOARD.panels()[0].make;
        let mut again = Driver::reopen(make, saved, w.vault(), w.schema());
        assert_eq!(again.row_keys("tasks"), ["row:Tasks/Fix the weather.md"]);
    });
}

#[test]
fn the_list_has_them_all_and_sorts() {
    let w = World::new();
    w.on(|| {
        let mut d = w.board();
        d.set("view", "list");
        assert_eq!(d.row_keys("tasks").len(), 6);
        d.click("sort:name");
        assert_eq!(d.row_keys("tasks")[0], "row:Tasks/Build the pier.md");
        d.click("sort:name");
        assert_eq!(d.row_keys("tasks")[0], "row:Tasks/Paint the pier.md");
        d.right_click("row:Tasks/Paint the pier.md", "priority:low");
        w.make(&mut d);
        assert_eq!(text(&d, "Paint the pier", "priority"), "low");
        d.double_click("row:Tasks/Paint the pier.md");
        assert!(d.find("card").is_some());
    });
}

#[test]
fn an_open_card_can_be_changed_all_over() {
    let w = World::new();
    w.on(|| {
        let mut d = w.board();
        d.click(&card("Fix the weather"));
        let n = "Tasks/Fix the weather.md";
        // Its text, without the title or the lines to tick, and none from a block of code.
        assert!(d.shows("It is lost.") && !d.shows("# Fix the weather"));
        assert!(d.shows("To tick off: 1 of 2"));
        let boxes = (d.tree().walk())
            .filter(|n| n.kind == "checkbox")
            .map(|b| b.key.clone());
        let boxes: Vec<String> = boxes.collect();
        assert_eq!(boxes.len(), 2);
        d.set(&boxes[1], true);
        w.make(&mut d);
        assert!(d.shows("To tick off: 2 of 2"));
        d.set(&format!("priority:{n}"), "low");
        w.make(&mut d);
        d.set(&format!("field:due:{n}"), "2020-01-01");
        w.make(&mut d);
        d.set(&format!("owner:{n}"), "");
        w.make(&mut d);
        d.set(&format!("link:blocked_by:{n}"), "Tasks/Name the pier.md");
        w.make(&mut d);
        d.click(&format!("unlink:about:{n}>Systems/Save system.md"));
        w.make(&mut d);
        for (field, value) in [
            ("priority", "low"),
            ("due", "2020-01-01"),
            ("owner", ""),
            ("about", "[]"),
        ] {
            assert_eq!(text(&d, "Fix the weather", field), value, "{field}");
        }
        assert!(d.shows("Waits for Name the pier"));
        // Leaving a box as it was changes nothing.
        d.set(&format!("field:due:{n}"), "2020-01-01");
        assert!(d.asked().is_empty());
        d.click(&format!("finish:{n}"));
        w.make(&mut d);
        assert!(d.find("card").is_none());
        assert_eq!(column(&d, 2), ["Fix the weather", "Build the pier"]);
    });
}

#[test]
fn a_field_of_the_vaults_own_is_on_the_card_and_typed_as_its_kind() {
    let w = World::new();
    let own = "name = \"task\"\n[fields]\nstatus = { type = \"enum\", values = [\"To do\", \"Doing\", \"Done\"] }\nhours = { type = \"number\" }\nsystem = { type = \"link\", to = [\"system\"] }\n";
    std::fs::write(w.root().join(".types/task.toml"), own).unwrap();
    w.on(|| {
        let mut d = w.board();
        d.click(&card("Fix the weather"));
        let n = "Tasks/Fix the weather.md";
        let (hours, system) = (format!("field:hours:{n}"), format!("field:system:{n}"));
        d.typing(&hours, "many");
        assert!(d.asked().is_empty(), "nothing is written while one types");
        d.set(&hours, "many");
        assert!(d.asked().is_empty() && d.node(&hours).props.text("error").is_some());
        d.set(&hours, "3");
        w.make(&mut d);
        assert_eq!(text(&d, "Fix the weather", "hours"), "3");
        d.typing(&system, "sav");
        d.set(&system, "Save system");
        w.make(&mut d);
        assert_eq!(text(&d, "Fix the weather", "system"), "[[Save system]]");
        d.set(&system, "+ Weather engine");
        w.make(&mut d);
        assert!(w.vault().resolve("Weather engine").is_some());
    });
}

/// A board inside a note, or what that note's kind carries.
fn in_note(w: &World, block: &str, note: &str) -> Driver {
    let spec = (TASK_BOARD.panels().into_iter()).find(|p| p.role == "tasks.board");
    let shared = Props::new().with("block", block).with("note", note);
    Driver::reopen(
        spec.unwrap().make,
        Saved::default().with(shared),
        w.vault(),
        w.schema(),
    )
}

#[test]
fn a_note_has_a_board_of_its_own() {
    let w = World::new();
    w.on(|| {
        let page = "Systems/Save system.md";
        let mut d = in_note(&w, "via: about\ntitle: Still to do\n", page);
        assert!(d.shows("Still to do") && d.shows("1 open"));
        assert_eq!(column(&d, 0), ["Fix the weather"]);
        assert_eq!(column(&d, 2), ["Build the pier"]);
        // A new one is about the page, so that it shows, and the page stays open.
        d.click("start-adding:0");
        d.enter("name:0", "Keep three slots");
        let asked = d.asked();
        assert!(matches!(&asked[..], [Request::Change { change, .. }] if change.created.is_empty()));
        for r in asked {
            let Request::Change { change, .. } = r else {
                panic!()
            };
            for e in &change.edits {
                std::fs::write(w.root().join("docs").join(&e.rel), e.after.as_ref().unwrap()).unwrap();
            }
        }
        d.change_vault(w.vault());
        assert_eq!(column(&d, 0), ["Fix the weather", "Keep three slots"]);
        // Cards are dragged and opened as they are on the whole board.
        d.drag_onto(&card("Keep three slots"), "column:1");
        w.make(&mut d);
        assert_eq!(column(&d, 1), ["Keep three slots"]);
        d.click(&card("Keep three slots"));
        assert!(d.find("card").is_some());
        d.click("shut");
        d.click("tab");
        let asked = d.asked();
        let Some(Request::Hand { query, .. }) = asked.first() else {
            panic!("{asked:?}")
        };
        let mut whole = w.board();
        whole.send(Event::Query(query.clone()));
        assert_eq!(column(&whole, 0), ["Fix the weather"]);
        assert_eq!(column(&whole, 1), ["Keep three slots"]);
        // Narrowed, a new one is made to fit there too.
        whole.click("start-adding:0");
        whole.enter("name:0", "Test it");
        w.make(&mut whole);
        assert_eq!(column(&whole, 0), ["Fix the weather", "Test it"]);
    });
}

#[test]
fn a_block_says_which_columns_and_in_what_order() {
    let w = World::new();
    w.on(|| {
        let mut d = in_note(
            &w,
            "sort: name\ncolumns: To do\nwhere: owner != Mira",
            "Old/Tide engine.md",
        );
        assert_eq!(
            column(&d, 0),
            ["Draw the pier", "Name the pier", "Paint the pier"]
        );
        assert!(d.find("column:1").is_none());
        d.click(&card("Draw the pier"));
        assert!(d.find("card").is_some());
        for (wrong, why) in [
            ("columns: Later", "no column 'Later'"),
            ("group: owner", "has no “group”"),
            ("wher: x", "did you mean “where”"),
        ] {
            let d = in_note(&w, wrong, "Old/Tide engine.md");
            assert!(d.shows("This board can't be shown") && d.shows(why), "{wrong}");
        }
    });
}

#[test]
fn a_block_is_a_list_everywhere_else() {
    let w = World::new();
    w.on(|| {
        let (vault, schema) = (w.vault(), w.schema());
        let seat = Seat::new(&vault, schema.as_ref());
        let ask = |text: &str, note: &str| {
            let block = Block {
                lang: "board".into(),
                text: text.into(),
                note: Some(note.into()),
            };
            DRAW.ask(&seat, &block).unwrap()
        };
        assert_eq!(
            ask("via: about\ntitle: Tasks", "Systems/Save system.md"),
            "### Tasks\n\n**To do**\n\n- [ ] [[Fix the weather]] (Urgent, Mira)\n\n**Done**\n\n- [x] [[Build the pier]] (3 Feb 2020)\n\n"
        );
        assert_eq!(
            ask("via: about\nlimit: 1", "Systems/Save system.md"),
            "**To do**\n\n- [ ] [[Fix the weather]] (Urgent, Mira)\n\n*1 more.*\n\n"
        );
        assert_eq!(ask("via: about", "Old/Tide engine.md"), "");
        assert!(ask("columns: To do", "Old/Tide engine.md").contains("waits for Draw the pier"));
    });
}

#[test]
fn a_page_shows_what_is_to_be_done_on_it() {
    let w = World::new();
    w.on(|| {
        let mut d = w.panel("tasks.here");
        assert!(d.shows("Open a note"));
        d.open_note("Save system");
        assert!(d.shows("1 open task") && d.shows("To do · Urgent · Mira") && d.shows("Fix the weather"));
        d.enter("name:Systems/Save system.md", "Keep three slots");
        w.make(&mut d);
        assert!(d.shows("2 open tasks"));
        d.set("tick:Tasks/Keep three slots.md", true);
        w.make(&mut d);
        assert!(d.shows("1 open task"));
        d.open_note("Paint the pier");
        assert!(d.shows("Draw the pier"));
        d.open_note("Save system");
        d.click("board");
        let asked = d.asked();
        let [Request::Hand { to, query, .. }] = &asked[..] else {
            panic!("{asked:?}")
        };
        let mut board = w.board();
        assert_eq!(to, "tasks.board");
        board.send(lorewright_panel::Event::Query(query.clone()));
        assert_eq!(column(&board, 0), ["Fix the weather"]);
    });
}

#[test]
fn an_agent_can_take_a_task_do_it_and_close_it() {
    let w = World::new();
    w.on(|| {
        // Not Mira's, though it is more pressing, nor one that has to wait.
        let next = w.json(&["task", "next", "--owner", "Claude", "--start"]);
        assert_eq!(next["task"]["name"], "Draw the pier");
        assert_eq!(
            (&next["task"]["status"], &next["task"]["owner"]),
            (&"Doing".into(), &"Claude".into())
        );
        assert_eq!(next["started"], true);
        let task = w.json(&["tasks", "--owner", "claude"])["tasks"][0].clone();
        assert_eq!(task, next["task"]);
        let done = w.json(&["task", "done", "Draw the pier"]);
        assert_eq!(done["now_ready"], serde_json::json!(["Paint the pier"]));
        let next = w.run(&["task", "next", "--about", "Save system"]);
        assert!(next.starts_with("Fix the weather  (urgent; Mira; about Save system)\n\nIt is lost."));

        w.run(&[
            "task",
            "add",
            "Sand the pier",
            "--blocked-by",
            "Paint the pier",
            "--about",
            "Old/Tide engine.md",
            "--priority",
            "high",
            "--due",
            "2020-01-01",
            "--tag",
            "wood",
            "--text",
            "- [ ] Find sand",
        ]);
        let made = w.json(&["tasks", "--where", "tags == wood"])["tasks"][0].clone();
        let made: Task = serde_json::from_value(made).unwrap();
        assert_eq!(made.about, ["Old/Tide engine.md"]);
        assert_eq!(made.waiting_for, ["Tasks/Paint the pier.md"]);
        assert_eq!((made.ready, made.priority.as_str()), (false, "high"));

        w.run(&["task", "move", "Sand the pier", "doing"]);
        let (wrong, _) = w.try_run(&["task", "move", "Sand the pier", "Review"], false);
        assert_eq!(
            wrong.unwrap_err(),
            "the board has no column 'Review', only: To do, Doing, Done"
        );
        assert!(
            w.try_run(&["task", "done", "Save system"], false)
                .0
                .unwrap_err()
                .contains("not a task")
        );
        // Nothing to give is an answer, and an exit code to go by.
        let (none, exit) = w.try_run(&["task", "next", "--about", "Old/Tide engine.md"], true);
        assert_eq!(
            (none.unwrap().as_str(), exit),
            (r#"{"task":null,"waiting":0}"#, 1)
        );
        assert_eq!(w.findings(), [""; 0]);
    });
}

#[test]
fn a_vault_has_the_columns_it_names() {
    let w = World::new();
    w.set("columns", "To do, Doing, Review, Shipped");
    w.on(|| {
        let mut d = w.board();
        // What was done stays done when its column has another name now, and the checker says so.
        assert_eq!(column(&d, 3), ["Build the pier"]);
        let found = w.findings();
        assert!(
            found.len() == 1 && found[0].contains("'Done' is no column"),
            "{found:?}"
        );
        // It offers each column, and leaves the choice open.
        let all = check::check(&w.vault(), &w.schema().unwrap());
        let stray = &all["task in no column"][0];
        assert!(stray.guess);
        let ways = action::for_finding(stray).into_iter().map(|a| a.id);
        assert_eq!(
            ways.collect::<Vec<_>>(),
            ["to-to-do", "to-doing", "to-review", "to-shipped"]
        );
        d.right_click(&card("Colour the tide"), "to:2");
        w.make(&mut d);
        assert_eq!(text(&d, "Colour the tide", "status"), "Review");
        // Every other way to edit a note offers the same ones.
        let schema = w.schema().unwrap();
        let status = &schema.traits["task"].fields["status"];
        assert_eq!(status.values, ["To do", "Doing", "Review", "Shipped"]);
        // One made in any other way starts in the first.
        let vault = w.vault();
        let mut ops = Ops::new(&vault, Some(&schema), "new");
        let made = ops
            .create(&["task".into()], "Oil the crane", "Tasks", &[])
            .unwrap();
        assert_eq!(ops.note(&made).unwrap().value("status"), Some("To do"));
    });
}

#[test]
fn tasks_that_wait_for_each_other_are_found() {
    let w = World::new();
    w.on(|| {
        assert_eq!(w.findings(), [""; 0]);
        let file = w.root().join("docs/Tasks/Draw the pier.md");
        let knot = "---\ncomponents: [task]\nstatus: To do\nblocked_by: \"[[Paint the pier]]\"\n---\n";
        std::fs::write(file, knot).unwrap();
        let found = w.findings();
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found[0].contains("never start"));
    });
}

#[test]
fn a_task_can_be_made_of_selected_text_and_finished_from_the_palette() {
    let w = World::new();
    w.on(|| {
        let (vault, schema) = (w.vault(), w.schema());
        let run = |id: &'static str, note: &str, pick: Option<&str>| {
            let i = vault.notes.iter().position(|n| n.stem == note).unwrap();
            let mut cx = ActionCx::new(&vault, schema.as_ref(), Some(i), id);
            cx.selection = pick.map(|p| {
                let at = vault.notes[i].body.find(p).unwrap();
                at..at + p.len()
            });
            let act = action::get(id).unwrap();
            assert!((act.when)(&cx), "{id} isn't offered");
            let mut ops = Ops::new(&vault, schema.as_ref(), id);
            let said = action::run(&act, &cx, &mut ops).unwrap();
            (said, ops.into_change())
        };
        let (said, change) = run("task-from-selection", "Save system", Some("Writes it all down."));
        assert_eq!(said, "New task: Writes it all down");
        assert_eq!(change.edits[0].rel, "Tasks/Writes it all down.md");
        assert!(
            change.edits[0]
                .after
                .as_ref()
                .unwrap()
                .contains("[[Save system]]")
        );
        let (said, _) = run("finish-task", "Draw the pier", None);
        assert_eq!(said, "Draw the pier is done");
        let done = vault.notes.iter().position(|n| n.stem == "Build the pier");
        let cx = ActionCx::new(&vault, schema.as_ref(), done, "finish-task");
        assert!(!(action::get("finish-task").unwrap().when)(&cx));
    });
}

#[test]
fn a_vault_with_no_types_has_tasks_too() {
    let w = World::new();
    std::fs::remove_dir_all(w.root().join(".types")).unwrap();
    w.on(|| {
        assert!(w.schema().is_none());
        w.run(&[
            "task",
            "add",
            "Sweep up",
            "--about",
            "Save system",
            "--blocked-by",
            "Draw the pier",
        ]);
        let made = w.json(&["tasks", "--about", "Save system"])["tasks"][1].clone();
        assert_eq!(made["name"], "Sweep up");
        assert_eq!(made["waiting_for"], serde_json::json!(["Tasks/Draw the pier.md"]));
        w.run(&["task", "done", "Sweep up"]);
    });
}

#[test]
fn other_plugins_can_ask_what_is_to_be_done_on_a_page() {
    let w = World::new();
    w.on(|| {
        let vault = w.vault();
        let ask = |open| {
            let about = Some("Systems/Save system.md".to_string());
            let mut which = Which::default();
            (which.about, which.open) = (about, open);
            LIST.ask(&Seat::new(&vault, None), &which).unwrap().tasks
        };
        assert_eq!(ask(false).len(), 2);
        let open = ask(true);
        assert_eq!(open.len(), 1);
        assert_eq!(
            (open[0].name.as_str(), open[0].owner.as_str()),
            ("Fix the weather", "Mira")
        );
        assert!(open[0].ready);
    });
}

#[test]
fn finishing_by_contract_writes_what_the_command_does() {
    let w = World::new();
    let note = "Tasks/Fix the weather.md";
    let one = One { note: note.into() };
    w.on(|| {
        // Dragged somewhere first, so that it has a place in its column to lose.
        let file = w.root().join("docs").join(note);
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::write(
            &file,
            text.replacen("status: To do", "status: To do\norder: 2", 1),
        )
        .unwrap();
        let vault = w.vault();
        let fields = FINISH.ask(&Seat::new(&vault, None), &one).unwrap();
        let mut ops = Ops::new(&vault, None, "finish");
        for (field, value) in &fields.set {
            ops.set(note, field, [value]).unwrap();
        }
        for field in &fields.clear {
            ops.clear(note, field).unwrap();
        }
        let asked = ops.text(note).unwrap();
        assert!(
            asked.contains("status: Done") && !asked.contains("order: 2"),
            "{asked}"
        );
        w.run(&["task", "done", "Fix the weather"]);
        assert_eq!(asked, std::fs::read_to_string(&file).unwrap());
        // It is done now, so there is nothing more to write.
        let again = FINISH.ask(&Seat::new(&w.vault(), None), &one).unwrap();
        assert!(again.set.is_empty() && again.clear.is_empty());
    });
}

#[test]
fn a_ctrl_click_opens_the_note_in_a_tab_and_ctrl_z_takes_back() {
    let w = World::new();
    w.on(|| {
        let mut d = w.board();
        d.asked();
        let mods = lorewright_panel::Mods {
            ctrl: true,
            ..Default::default()
        };
        let card = "card:Tasks/Fix the weather.md";
        d.click_as(card, Click::on(card).mods(mods));
        let asked = d.asked();
        assert!(
            matches!(&asked[..], [Request::OpenNote { tab: true, .. }]),
            "{asked:?}"
        );
        assert!(d.find("card").is_none(), "the card stays shut");
        d.send(Event::command("undo", "", ""));
        assert!(matches!(&d.asked()[..], [Request::Undo { .. }]));
        d.done("undo", Ok("Fix the weather to Done"));
        assert!(
            (d.asked().iter()).any(|r| matches!(r, Request::Say { line, .. } if line.starts_with("Undid: ")))
        );
    });
}
