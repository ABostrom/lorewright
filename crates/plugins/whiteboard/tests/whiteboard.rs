//! Whiteboards in a real folder of notes: the board one works on, notes that move, the rule, and the
//! commands.

use std::path::Path;

use lorewright_core::ops::Ops;
use lorewright_core::tx::Gate;
use lorewright_core::visibility::Trust;
use lorewright_core::{Schema, Vault, check};
use lorewright_dataview::Reader;
use lorewright_drawing::Drawing;
use lorewright_panel::{Camera, Click, Drag, Driver, Event, Mods, Point, Props, Request, Saved, Shape, at};
use lorewright_plugin::{CommandCx, Plugin, Plugins, Settings};
use lorewright_whiteboard::WHITEBOARD;
use serde_json::Value as Json;

const BOARD: &str = "docs/Boards/The gate.canvas";
const CANVAS: &str = "board:Boards/The gate.canvas";

/// As another app writes one, with the repository's folder open in it.
const GATE: &str = r##"{
	"nodes":[
		{"id":"known","type":"group","x":-20,"y":-40,"width":600,"height":220,"label":"What they know"},
		{"id":"tobias","type":"file","file":"docs/People/Tobias.md","x":0,"y":0,"width":260,"height":120},
		{"id":"oak","type":"text","text":"**The oak was rotten**\nSays [[Tobias]].","x":300,"y":0,"width":240,"height":100,"color":"3","own":"kept"},
		{"id":"mill","type":"file","file":"docs/Places/Mill.md","x":800,"y":0,"width":260,"height":120}
	],
	"edges":[
		{"id":"says","fromNode":"tobias","fromSide":"right","toNode":"oak","toSide":"left","label":"says"}
	]
}"##;

struct World(tempfile::TempDir);

impl World {
    fn new() -> World {
        let w = World(tempfile::tempdir().unwrap());
        for (file, text) in [
            (
                "docs/People/Tobias.md",
                "---\ncomponents: [person]\n---\n# Tobias\n\nMaster of the [[Mill]], and *proud* of it.\n",
            ),
            ("docs/Places/Mill.md", "# Mill\n\nIt grinds.\n"),
            (
                "docs/Index.md",
                "See [[The gate.canvas]] and [[Boards/The gate.canvas|the board]].\n",
            ),
            (".types/person.toml", "name = \"person\"\n"),
            (BOARD, GATE),
        ] {
            w.write(file, text);
        }
        w
    }

    fn root(&self) -> &Path {
        self.0.path()
    }

    fn write(&self, file: &str, text: &str) {
        let file = self.root().join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    fn read(&self, file: &str) -> String {
        std::fs::read_to_string(self.root().join(file)).unwrap()
    }

    fn vault(&self) -> Vault {
        Vault::open(self.root()).unwrap()
    }

    fn schema(&self) -> Schema {
        Schema::load(&self.root().join(".types")).unwrap()
    }

    /// With the plugin on.
    fn on<T>(&self, f: impl FnOnce() -> T) -> T {
        let mut settings = Settings::default();
        settings.set(&WHITEBOARD.info(), true);
        Plugins::new(vec![&WHITEBOARD as &'static dyn Plugin])
            .installed(&settings, Some(self.root()))
            .with(f)
    }

    fn board(&self) -> Driver {
        let make = WHITEBOARD.panels().remove(0).make;
        Driver::open(make, self.vault(), Some(self.schema()))
    }

    /// Change the notes as a command does.
    fn change(&self, f: impl FnOnce(&mut Ops)) {
        self.on(|| {
            let (vault, schema) = (self.vault(), self.schema());
            let mut ops = Ops::new(&vault, Some(&schema), "test");
            f(&mut ops);
            ops.plan().commit(Gate::Warn, None).unwrap();
        });
    }

    fn try_run(&self, words: &[&str], json: bool) -> Result<String, String> {
        self.on(|| {
            let (vault, schema) = (self.vault(), self.schema());
            let command = WHITEBOARD
                .commands()
                .into_iter()
                .find(|c| c.name == words[0])
                .unwrap();
            let args: Vec<String> = words[1..].iter().map(|w| w.to_string()).collect();
            let cx = CommandCx::new(self.root(), &vault, Some(&schema), words[0]).json(json);
            command.call(&cx, &args)
        })
    }

    fn run(&self, words: &[&str]) -> String {
        self.try_run(words, false).unwrap()
    }

    fn json(&self, words: &[&str]) -> Json {
        serde_json::from_str(&self.try_run(words, true).unwrap()).unwrap()
    }
}

/// Make the changes asked for in the folder, as the app does, until no more are; and say how many.
fn save(w: &World, d: &mut Driver) -> usize {
    let mut made = 0;
    loop {
        let changes: Vec<Request> = d.asked().into_iter().collect();
        let mut any = false;
        for asked in changes {
            let Request::Change { key, change, .. } = asked else {
                continue;
            };
            for e in &change.edits {
                let file = w.root().join("docs").join(&e.rel);
                match &e.after {
                    Some(text) => {
                        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                        std::fs::write(file, text).unwrap();
                    }
                    None => std::fs::remove_file(file).unwrap(),
                }
            }
            d.change_vault(w.vault());
            d.done(&key, Ok(""));
            (made, any) = (made + 1, true);
        }
        if !any {
            return made;
        }
    }
}

fn with_words<'a>(d: &'a Driver, words: &str) -> &'a Shape {
    let all = d.shapes(CANVAS);
    all.into_iter()
        .find(|s| s.text.contains(words))
        .unwrap_or_else(|| panic!("no '{words}' on the board"))
}

fn bare(d: &mut Driver, count: u8, at: Point) {
    d.send(Event::Clicked(Click::on(CANVAS).at(at).count(count)));
}

fn drag(d: &mut Driver, shape: &str, by: (f64, f64)) {
    let from = d.shape(CANVAS, shape).points[0];
    d.drag_shape(CANVAS, shape, at(from.x + by.0, from.y + by.1));
}

/// The lines of the file that aren't as they were.
fn changed(w: &World) -> Vec<String> {
    let now = w.read(BOARD);
    now.lines()
        .filter(|l| {
            !GATE
                .lines()
                .any(|was| was.trim_end_matches(',') == l.trim_end_matches(','))
        })
        .map(|l| l.trim().trim_end_matches(',').to_string())
        .collect()
}

#[test]
fn the_board_shows_what_the_file_has() {
    let w = World::new();
    w.on(|| {
        let mut d = w.board();
        for words in [
            "What they know",
            "Tobias",
            "Master of the Mill, and proud",
            "The oak was rotten",
            "says",
        ] {
            with_words(&d, words);
        }
        assert!(
            d.shows("4 cards") || d.shows("3 cards, 2 of them notes · 1 arrow"),
            "{:?}",
            d.words()
        );
        d.click_shape(CANVAS, "card:tobias");
        assert!(d.shows("Tobias") && d.shows("person · People"));
        d.click("open");
        assert!(matches!(&d.asked()[..], [Request::OpenNote { note, .. }] if note == "People/Tobias.md"));
        assert_eq!(w.read(BOARD), GATE);
    });
}

#[test]
fn a_dragged_card_is_the_one_line_that_changes() {
    let w = World::new();
    w.on(|| {
        let mut d = w.board();
        drag(&mut d, "card:oak", (13., 47.));
        assert_eq!(save(&w, &mut d), 1);
        let now = changed(&w);
        assert_eq!(now.len(), 1, "{now:?}");
        assert!(now[0].contains("\"x\":310,\"y\":50,") && now[0].contains("\"own\":\"kept\""));
    });
}

#[test]
fn a_group_takes_its_cards_along() {
    let w = World::new();
    w.on(|| {
        let mut d = w.board();
        drag(&mut d, "card:known", (0., 100.));
        save(&w, &mut d);
        let now = changed(&w);
        assert_eq!(now.len(), 3, "{now:?}");
        assert!(!now.iter().any(|l| l.contains("mill")));
        // Several chosen go together too.
        d.click_shape(CANVAS, "card:mill");
        let at = d.shape(CANVAS, "card:oak").points[0];
        let shift = Mods {
            shift: true,
            ..Default::default()
        };
        d.send(Event::Clicked(
            Click::on(CANVAS).shape("card:oak").at(at).count(1).mods(shift),
        ));
        assert!(d.shows("2 chosen"));
        drag(&mut d, "card:oak", (0., 50.));
        save(&w, &mut d);
        let b = w.json(&["whiteboard", "read", "The gate"]);
        let y = |id: &str| {
            let cards = b["cards"].as_array().unwrap().iter();
            cards.clone().find(|c| c["id"] == id).unwrap()["at"][1]
                .as_f64()
                .unwrap()
        };
        assert_eq!((y("mill"), y("oak"), y("tobias")), (50., 150., 100.));
    });
}

#[test]
fn arrows_are_drawn_from_a_dot() {
    let w = World::new();
    w.on(|| {
        let mut d = w.board();
        d.click_shape(CANVAS, "card:oak");
        d.drag_shape(CANVAS, "from:right", at(900., 60.));
        save(&w, &mut d);
        let b = w.json(&["whiteboard", "read", "The gate"]);
        let new = &b["arrows"][1];
        assert_eq!((&new["from"], &new["to"]), (&"oak".into(), &"mill".into()));
        // What it says is typed at the side, and shown as it is.
        let label = format!("label:{}", new["id"].as_str().unwrap());
        d.typing(&label, "owned by");
        with_words(&d, "owned by");
        assert!(d.panel().unsaved());
        assert_eq!(save(&w, &mut d), 0);
        d.set(&label, "owned by");
        save(&w, &mut d);
        assert!(w.read(BOARD).contains("\"label\":\"owned by\""));
        assert!(!d.panel().unsaved());
        // Over nothing, it leads to a new card.
        d.click_shape(CANVAS, "card:mill");
        d.drag_shape(CANVAS, "from:bottom", at(930., 500.));
        save(&w, &mut d);
        let b = w.json(&["whiteboard", "read", "The gate"]);
        assert_eq!(
            (
                b["cards"].as_array().unwrap().len(),
                b["arrows"].as_array().unwrap().len()
            ),
            (4, 3)
        );
    });
}

#[test]
fn notes_that_link_are_offered_an_arrow() {
    let w = World::new();
    w.on(|| {
        let mut d = w.board();
        d.click_shape(CANVAS, "card:mill");
        assert!(d.shows("Linked, and on this board"));
        d.click("join:tobias");
        save(&w, &mut d);
        let b = w.json(&["whiteboard", "read", "The gate"]);
        // The way the link goes.
        assert_eq!(
            (&b["arrows"][1]["from"], &b["arrows"][1]["to"]),
            (&"tobias".into(), &"mill".into())
        );
        assert!(!d.shows("Linked, and on this board"));
    });
}

#[test]
fn typing_waits_for_the_change_before_it() {
    let w = World::new();
    w.on(|| {
        let mut d = w.board();
        bare(&mut d, 2, at(300., 400.));
        let key = d
            .tree()
            .walk()
            .find(|n| n.key.starts_with("text:"))
            .unwrap()
            .key
            .clone();
        // Before the new card is written.
        d.typing(&key, "Who has the");
        d.set(&key, "Who has the key?");
        assert_eq!(save(&w, &mut d), 2);
        assert!(w.read(BOARD).contains("\"text\":\"Who has the key?\""));
        with_words(&d, "Who has the key?");
        d.send(Event::command("remove", CANVAS, ""));
        save(&w, &mut d);
        assert_eq!(w.read(BOARD), GATE);
    });
}

#[test]
fn what_others_write_isnt_lost() {
    let w = World::new();
    w.on(|| {
        let mut d = w.board();
        // Written by another program, with no word of it yet.
        w.write(BOARD, &GATE.replace("The oak was rotten", "The oak was sound"));
        drag(&mut d, "card:mill", (100., 0.));
        save(&w, &mut d);
        let now = w.read(BOARD);
        assert!(now.contains("The oak was sound") && now.contains("\"x\":900"));
        // A file that isn't one is never written over.
        w.write(BOARD, "{\"nodes\":[");
        d.change_vault(w.vault());
        assert!(d.shows("isn't a board"));
        assert!(d.find("card").is_none());
        // A change that fails leaves the board as the file has it.
        w.write(BOARD, GATE);
        d.change_vault(w.vault());
        drag(&mut d, "card:mill", (100., 0.));
        d.asked();
        d.done("save", Err("no"));
        assert_eq!(d.shape(CANVAS, "card:mill").points[0], at(800., 0.));
    });
}

#[test]
fn a_card_becomes_a_note() {
    let w = World::new();
    w.on(|| {
        let mut d = w.board();
        d.click_shape(CANVAS, "card:oak");
        d.click("into-note");
        assert_eq!(save(&w, &mut d), 1);
        let note = w.read("docs/The oak was rotten.md");
        assert!(note.contains("Says [[Tobias]]."), "{note}");
        let now = changed(&w);
        assert_eq!(now.len(), 1);
        assert!(now[0].contains("docs/The oak was rotten.md") && !now[0].contains("\"text\":"));
    });
}

#[test]
fn boards_are_started_renamed_and_deleted() {
    let w = World::new();
    w.on(|| {
        let mut d = w.board();
        d.click("new");
        d.typing("form:name", "The gate");
        d.click("name");
        assert!(d.shows("There is a board called 'The gate' already."));
        d.typing("form:name", "Next");
        d.click("name");
        save(&w, &mut d);
        assert!(w.root().join("docs/Boards/Next.canvas").exists());
        assert!(d.shows("No cards yet"));
        d.set("board", "Boards/The gate.canvas");
        with_words(&d, "Tobias");
        d.set("more", "rename");
        d.typing("form:name", "The long gate");
        d.click("name");
        save(&w, &mut d);
        assert_eq!(w.read("docs/Boards/The long gate.canvas"), GATE);
        assert!(!w.root().join(BOARD).exists());
        assert_eq!(
            w.read("docs/Index.md"),
            "See [[The long gate.canvas]] and [[Boards/The long gate.canvas|the board]].\n"
        );
        d.set("more", "delete");
        d.click("delete");
        save(&w, &mut d);
        assert!(!w.root().join("docs/Boards/The long gate.canvas").exists());
        assert!(d.shows("No cards yet"));
    });
}

#[test]
fn dropped_notes_become_cards() {
    let w = World::new();
    w.on(|| {
        let mut d = w.board();
        d.drop(&["note:People/Tobias.md", "note:Places/Mill.md"], CANVAS);
        save(&w, &mut d);
        let now = w.read(BOARD);
        assert_eq!(now.matches("docs/People/Tobias.md").count(), 2);
        assert_eq!(now.matches("docs/Places/Mill.md").count(), 2);
    });
}

/// It would open over the card, and the second click of two would be on the side.
#[test]
fn the_side_waits_for_a_second_click_where_it_opens() {
    let w = World::new();
    w.on(|| {
        let mut d = w.board();
        let camera = |x| {
            let mut c = Camera::default();
            (c.x, c.y, c.zoom_x, c.zoom_y) = (x, 100., 1., 1.);
            Event::camera(CANVAS, c, 1000., 700.)
        };
        let mill = d.shape(CANVAS, "card:mill").points[0];
        let click = |count| {
            let mut c = Click::on(CANVAS);
            (c.shape, c.at, c.count) = ("card:mill".into(), at(mill.x + 5., mill.y + 5.), count);
            Event::Clicked(c)
        };
        d.send(camera(mill.x - 400.));
        d.send(click(1));
        assert!(!d.shows("Colour"));
        d.send(Event::tick("side"));
        assert!(d.shows("Colour"));
        d.send(Event::command("let-go", "", ""));
        // Nothing to wait for on the other side of the board.
        d.send(camera(mill.x + 400.));
        d.send(click(1));
        assert!(d.shows("Colour"));
    });
}

#[test]
fn sizes_and_escape() {
    let w = World::new();
    w.on(|| {
        let mut d = w.board();
        d.click_shape(CANVAS, "card:mill");
        let from = d.shape(CANVAS, "size").points[0];
        d.drag_shape(CANVAS, "size", at(1101., 203.));
        save(&w, &mut d);
        assert!(w.read(BOARD).contains("\"width\":300,\"height\":200"));
        // Let go of by Escape, which ends the drag where it began.
        let was = w.read(BOARD);
        let from2 = d.shape(CANVAS, "size").points[0];
        assert_ne!(from, from2);
        d.send(Event::Dragged(Drag::new(CANVAS, "size", from2, at(2000., 900.))));
        d.send(Event::Dragged(
            Drag::new(CANVAS, "size", from2, from2).ended(true),
        ));
        save(&w, &mut d);
        assert_eq!(w.read(BOARD), was);
    });
}

#[test]
fn cards_follow_notes_that_are_renamed_or_moved() {
    let w = World::new();
    w.change(|ops| ops.rename("Tobias", "Tobias Quill", false).unwrap());
    assert!(w.read(BOARD).contains("\"file\":\"docs/People/Tobias Quill.md\""));
    w.change(|ops| ops.move_to("Tobias Quill", "Company").unwrap());
    assert!(
        w.read(BOARD)
            .contains("\"file\":\"docs/Company/Tobias Quill.md\"")
    );
    w.change(|ops| ops.move_folder("Company", "Old/Company").unwrap());
    assert!(
        w.read(BOARD)
            .contains("\"file\":\"docs/Old/Company/Tobias Quill.md\"")
    );
    assert_eq!(changed(&w).len(), 1);
}

#[test]
fn a_card_of_a_missing_note_is_found() {
    let w = World::new();
    let found = || {
        w.on(|| {
            let found = check::check(&w.vault(), &w.schema());
            found
                .into_values()
                .flatten()
                .map(|f| f.message)
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(found(), Vec::<String>::new());
    // Moved with the plugin off, it is still found by its name.
    std::fs::rename(
        w.root().join("docs/Places/Mill.md"),
        w.root().join("docs/Mill.md"),
    )
    .unwrap();
    assert_eq!(found(), Vec::<String>::new());
    std::fs::remove_file(w.root().join("docs/Mill.md")).unwrap();
    assert_eq!(
        found(),
        ["has a card for docs/Places/Mill.md, which isn't in the vault"]
    );
}

#[test]
fn commands_read_and_change_boards() {
    let w = World::new();
    assert_eq!(
        w.run(&["whiteboards"]),
        "The gate  (3 cards, 1 arrow; Boards/The gate.canvas)"
    );
    assert_eq!(w.run(&["whiteboards", "--with", "Index"]), "No whiteboards.");
    let read = w.run(&["whiteboard", "read", "the gate"]);
    assert_eq!(
        read,
        "The gate (3 cards, 1 arrow; Boards/The gate.canvas)

What they know  (known)
- [[Tobias]]  (tobias)
- **The oak was rotten**
    Says [[Tobias]].  (oak)

In no group
- [[Mill]]  (mill)

Arrows
- Tobias -> The oak was rotten: says  (says)"
    );
    w.run(&["whiteboard", "new", "Next"]);
    w.run(&["whiteboard", "add", "Next", "--area", "To settle"]);
    for text in ["Who has the key?", "Where is it?", "And why?"] {
        w.run(&[
            "whiteboard",
            "add",
            "Next",
            "--text",
            text,
            "--group",
            "To settle",
            "--colour",
            "yellow",
        ]);
    }
    w.run(&["whiteboard", "add", "Next", "--note", "Mill"]);
    w.run(&[
        "whiteboard",
        "join",
        "Next",
        "Who has",
        "Mill",
        "--label",
        "the miller",
    ]);
    let b = w.json(&["whiteboard", "read", "Next"]);
    let cards = b["cards"].as_array().unwrap();
    let group = &b["groups"][0]["id"];
    assert_eq!(cards.iter().filter(|c| &c["group"] == group).count(), 3, "{b}");
    assert_eq!(cards[0]["colour"], "3");
    assert_eq!(cards[3]["note"], "Places/Mill.md");
    let rects: Vec<Vec<f64>> = (cards.iter())
        .map(|c| {
            c["at"]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_f64().unwrap())
                .collect()
        })
        .collect();
    for (i, a) in rects.iter().enumerate() {
        for b in &rects[i + 1..] {
            let apart =
                a[0] + a[2] <= b[0] || b[0] + b[2] <= a[0] || a[1] + a[3] <= b[1] || b[1] + b[3] <= a[1];
            assert!(apart, "{a:?} lies on {b:?}");
        }
    }
    // Named the way the other board names its notes.
    assert!(w.read("docs/Boards/Next.canvas").contains("docs/Places/Mill.md"));
    w.run(&["whiteboard", "remove", "Next", "Mill"]);
    let b = w.json(&["whiteboard", "read", "Next"]);
    assert_eq!(
        (
            b["cards"].as_array().unwrap().len(),
            b["arrows"].as_array().unwrap().len()
        ),
        (3, 0)
    );
    let wrong = w.try_run(&["whiteboard", "read", "Nxt"], false).unwrap_err();
    assert_eq!(wrong, "no board called 'Nxt': did you mean Next?");
}

/// The panel in a note, as a block that says this.
fn block(w: &World, says: &str) -> Driver {
    let shared = Props::new().with("block", says).with("note", "Index.md");
    let make = WHITEBOARD.panels().remove(0).make;
    Driver::reopen(make, Saved::default().with(shared), w.vault(), Some(w.schema()))
}

#[test]
fn a_block_shows_the_board_in_a_note_and_changes_it() {
    let w = World::new();
    w.on(|| {
        let mut d = block(&w, "board: [[The gate]]\ntitle: What we know");
        assert!(d.shows("What we know") && d.shows("3 cards"), "{:?}", d.words());
        assert!(!d.shows("New board"));
        with_words(&d, "Master of the Mill");
        // The picture stays as it is under a card that is dragged past its edge, and then has room for it.
        let corners = |d: &Driver| {
            let c = d.find(CANVAS).unwrap();
            ["x0", "y0", "x1", "y1"].map(|p| c.props.number(p).unwrap())
        };
        let before = corners(&d);
        let from = d.shape(CANVAS, "card:mill").points[0];
        let to = |ended| Drag::new(CANVAS, "card:mill", from, at(from.x + 500., from.y)).ended(ended);
        d.send(Event::Dragged(to(false)));
        assert_eq!(corners(&d), before);
        d.send(Event::Dragged(to(true)));
        assert_eq!(save(&w, &mut d), 1);
        assert_eq!(corners(&d), [before[0], before[1], before[2] + 500., before[3]]);
        assert!(changed(&w)[0].contains("\"x\":1300"));
        // What is chosen is told of under it, and a new card is put below the rest.
        d.click_shape(CANVAS, "card:tobias");
        assert!(d.shows("person · People"));
        d.click("card");
        save(&w, &mut d);
        assert!(
            w.read(BOARD).contains("\"text\":\"\",\"x\":-20,\"y\":200"),
            "{}",
            w.read(BOARD)
        );

        d.asked();
        d.click("tab");
        let asked = d.asked();
        let [Request::Hand { to, query }] = &asked[..] else {
            panic!("{asked:?}")
        };
        assert_eq!(to, "whiteboard.board");
        w.write("docs/A board.canvas", "{}");
        let mut whole = w.board();
        assert!(whole.find(CANVAS).is_none(), "the first one is on show");
        whole.send(Event::Query(query.clone()));
        assert!(whole.find(CANVAS).is_some());

        for (says, why) in [
            ("", "say which board"),
            ("board: The gaet", "did you mean The gate?"),
            ("sort: name", "no key “sort”"),
        ] {
            let d = block(&w, says);
            assert!(
                d.words().iter().any(|t| t.contains(why)),
                "{says}: {:?}",
                d.words()
            );
        }
    });
}

#[test]
fn a_page_for_its_keeper_has_the_board_as_a_picture_and_one_for_others_nothing() {
    let w = World::new();
    w.write("docs/map.png", "");
    w.write(
        "docs/Sea.canvas",
        r#"{"nodes":[{"id":"a","type":"file","file":"docs/map.png","x":0,"y":0,"width":200,"height":100}],"edges":[]}"#,
    );
    w.on(|| {
        let vault = w.vault();
        let draw = |reader, board: &str| {
            let md = format!("Before\n\n```whiteboard\nboard: {board}\n```\n\nAfter\n");
            Reader::new(&vault, reader).draw(&md, vault.index_of("Index.md"))
        };
        let read = |md: String| {
            let line = md.lines().find(|l| l.starts_with("{\"w\"")).map(str::to_string);
            line.and_then(|l| Drawing::read(&l))
                .unwrap_or_else(|| panic!("{md}"))
        };
        let d = read(draw(Trust::Full, "The gate"));
        assert!(
            d.shapes
                .iter()
                .any(|s| s.key == "note:Tobias" && s.text == "Tobias")
        );
        assert!(
            d.about.contains("Tobias leads to The oak was rotten (says)."),
            "{}",
            d.about
        );
        let d = read(draw(Trust::Full, "Sea"));
        assert!(d.shapes.iter().any(|s| s.text == "map.png"), "{:?}", d.shapes);
        for reader in [Trust::Public, Trust::Shared] {
            // Nor is it told that there is one, or that there isn't.
            for board in ["The gate", "Nothing like it"] {
                let md = draw(reader, board);
                assert_eq!(
                    md.split_whitespace().collect::<Vec<_>>(),
                    ["Before", "After"],
                    "{md}"
                );
            }
        }
    });
}
