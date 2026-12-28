//! A story on a real folder of notes: the panel driven as the app drives it, and the commands.

use std::path::Path;

use lorewright_core::{Schema, Vault};
use lorewright_panel::{Driver, PanelSpec, Request};
use lorewright_plugin::{CommandCx, JobCx, Plugin, Plugins, Settings};
use lorewright_storyboard::STORYBOARD;

const NOTES: &[(&str, &str)] = &[
    (
        "Stories/The Ninth Bell/The Ninth Bell",
        "components: [story]\n---\n# The Ninth Bell\n\n## Premise\n\nA bell nobody rings.\n\n## Voice\n\nShort sentences. %% like the old songs %%\n\n## Chapters\n\n### The Harbour\n\n- [[Low Tide]]\n- [[The Count]]\n\n%%\n### Cut\n- [[Loose End]]\n%%\n\n### The Gate\n\n- [[Two Lanterns]]\n\n## Notes\n\n- [[Loose End]]\n",
    ),
    (
        "Stories/The Ninth Bell/Threads/The Debt",
        "components: [story-thread]\nstory: \"[[The Ninth Bell]]\"\nsummary: What Wren owes, and to whom.\nabout: [\"[[Salt Company]]\"]\n---\n",
    ),
    (
        "Stories/The Ninth Bell/Scenes/Low Tide",
        "components: [story-scene]\nstory: \"[[The Ninth Bell]]\"\nsummary: Wren finds the boat gone.\n---\n# Low Tide\n\nThe boat was gone.\n\nShe had [[Tobias Quill|Tobias]] to thank. %% check %%\n",
    ),
    (
        "Stories/The Ninth Bell/Scenes/The Count",
        "components: [story-scene]\nstory: \"[[The Ninth Bell]]\"\nsummary: Tobias counts the coins.\ncaused_by: [\"[[Low Tide]]\"]\n---\n",
    ),
    (
        "Stories/The Ninth Bell/Scenes/Two Lanterns",
        "components: [story-scene]\nstory: \"[[The Ninth Bell]]\"\nsummary: Wren pays.\nquestion: Will she pay?\npoint_of_view: \"[[Wren Marrin]]\"\npeople: [\"[[Wren Marrin]]\", \"[[Tobias Quill]]\", \"[[Edda]]\"]\nplace: \"[[Gate Room]]\"\nthreads: [\"[[The Debt]]\"]\ncaused_by: [\"[[The Count]]\"]\nhold_back: [Who rang the bell]\nto_settle: [How wide the gate is]\n---\nTwo lanterns burned.\n",
    ),
    (
        "Stories/The Ninth Bell/Scenes/Loose End",
        "components: [story-scene]\nstory: \"[[The Ninth Bell]]\"\n---\n",
    ),
    (
        "People/Wren Marrin",
        "components: [character]\nlocation: \"[[Old Harbour]]\"\ncreated: 2026-01-01\n---\nA diver.\n\n![[wren.png]]\n\n## Past\n\nBorn at sea.\n\n### Childhood\n\nOn a barge.\n\n## Secrets | old\n\n> [!secret] What she did\n> She rang it.\n\n## Empty\n",
    ),
    ("People/Tobias Quill", "components: [character]\n---\nA clerk.\n"),
    ("Groups/Salt Company", "components: [faction]\n---\nThey lend.\n"),
    ("Places/Old Harbour", "components: [settlement]\n---\nWet.\n"),
    ("Places/Gate Room", "components: [ruin]\n---\nNine gates.\n"),
];

const TYPES: &[(&str, &str)] = &[
    (
        "character",
        "name = \"character\"\n[fields]\nlocation = { type = \"link\" }\n",
    ),
    ("faction", "name = \"faction\"\n"),
    ("settlement", "name = \"settlement\"\nplace = true\n"),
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
        std::fs::create_dir_all(folder.path().join("docs")).unwrap();
        for (name, text) in types {
            std::fs::write(dir.join(format!("{name}.toml")), text).unwrap();
        }
        let mut settings = Settings::default();
        settings.set(&STORYBOARD.info(), true);
        World { folder, settings }
    }

    fn root(&self) -> &Path {
        self.folder.path()
    }

    /// With the plugin on, as the vault has it set.
    fn on<T>(&self, f: impl FnOnce() -> T) -> T {
        let plugins = Plugins::new(vec![&STORYBOARD]);
        plugins.installed(&self.settings, Some(self.root())).with(f)
    }

    fn vault(&self) -> Vault {
        Vault::open(self.root()).unwrap()
    }

    fn schema(&self) -> Option<Schema> {
        Schema::load(&self.root().join(".types")).ok()
    }

    fn panel(&self, note: &str) -> Driver {
        let spec: PanelSpec = STORYBOARD.panels().remove(1);
        let mut d = Driver::open(spec.make, self.vault(), self.schema());
        if !note.is_empty() {
            d.open_note(note);
        }
        d
    }

    fn board(&self) -> Driver {
        let spec: PanelSpec = STORYBOARD.panels().remove(0);
        Driver::open(spec.make, self.vault(), self.schema())
    }

    fn outline(&self) -> String {
        self.run(&["story", "outline", "The Ninth Bell"])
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
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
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

    fn json(&self, words: &[&str]) -> serde_json::Value {
        serde_json::from_str(&self.try_run(words, true).unwrap()).unwrap()
    }

    fn context(&self, scene: &str) -> String {
        self.run(&["story", "context", scene])
    }

    fn field(&self, name: &str, field: &str) -> Vec<String> {
        let v = self.vault();
        let n = v.notes.iter().find(|n| n.stem == name).unwrap();
        n.values(field).into_iter().filter(|v| !v.is_empty()).collect()
    }

    fn body(&self, name: &str) -> String {
        let v = self.vault();
        v.notes.iter().find(|n| n.stem == name).unwrap().body.clone()
    }
}

const WREN: &str = "note:People/Wren Marrin.md";

#[test]
fn a_scenes_context_is_everything_it_needs_in_order() {
    let w = World::new();
    w.on(|| {
        let text = w.context("Two Lanterns");
        let whole = "\
# Context: 2.1 Two Lanterns

The Ninth Bell, 2. The Gate

## Plan

- Summary: Wren pays.
- Question: Will she pay?
- Point of view: Wren Marrin
- People: Wren Marrin, Tobias Quill, Edda
- Place: Gate Room
- Caused by: 1.2 The Count
- Hold back: Who rang the bell

### Threads

- The Debt: What Wren owes, and to whom.

## Voice

Short sentences.

## Earlier scenes

- 1.1 Low Tide: Wren finds the boat gone.
- 1.2 The Count: Tobias counts the coins.

## This scene

Two lanterns burned.

## Lore

### Wren Marrin

- Location: Old Harbour

A diver.

#### Past

Born at sea.

##### Childhood

On a barge.

#### Secrets | old

##### What she did

She rang it.

### Tobias Quill

A clerk.

### Gate Room

Nine gates.

## Not settled

- How wide the gate is
- Edda has no note yet
- Whatever the lore above doesn't say. Don't make it up: add it to the scene's `to_settle`";
        assert_eq!(text, whole, "{text}");
    });
}

#[test]
fn the_scene_before_is_read_to_its_end_and_the_one_after_only_named() {
    let w = World::new();
    w.on(|| {
        let text = w.context("The Count");
        assert!(
            text.contains(
                "## Previous scene: the end of 1.1 Low Tide\n\nThe boat was gone.\n\nShe had Tobias to thank."
            ),
            "{text}"
        );
        assert!(
            text.contains("## Next scene\n\n- 2.1 Two Lanterns: Wren pays."),
            "{text}"
        );
        assert!(text.contains("- Leads to: 2.1 Two Lanterns"), "{text}");
        // One that is in no chapter has nothing before it, and no number.
        let text = w.context("Loose End");
        assert!(
            text.starts_with("# Context: Loose End\n\nThe Ninth Bell\n"),
            "{text}"
        );
        assert!(!text.contains("Earlier scenes"), "{text}");
    });
}

#[test]
fn what_is_left_out_stays_out_until_it_is_ticked_again() {
    let w = World::new();
    w.on(|| {
        let mut d = w.panel("Two Lanterns");
        for shown in [
            "2.1 Two Lanterns",
            "Voice",
            "Summaries of 2 scenes before",
            "As written so far",
        ] {
            assert!(d.shows(shown), "{shown}: {:?}", d.words());
        }
        d.click("fold:People/Wren Marrin.md");
        for shown in ["Past", "Childhood", "What she did"] {
            assert!(d.shows(shown), "{shown}: {:?}", d.words());
        }
        // Its past, and with it her childhood.
        d.set("section:People/Wren Marrin.md#1", false);
        w.make(&mut d);
        d.set("section:People/Wren Marrin.md#3", false);
        w.make(&mut d);
        d.set("part:Voice", false);
        w.make(&mut d);
        d.set("note:People/Tobias Quill.md", false);
        w.make(&mut d);
        assert_eq!(
            w.field("Two Lanterns", "leave_out"),
            [
                "[[Wren Marrin#Past]]",
                "[[Wren Marrin#Secrets old]]",
                "Voice",
                "[[Tobias Quill]]"
            ]
        );
        assert!(d.shows("0 of 4 sections"), "{:?}", d.words());
        let text = w.context("Two Lanterns");
        for gone in ["Born at sea", "On a barge", "She rang it", "## Voice", "A clerk"] {
            assert!(!text.contains(gone), "{gone}: {text}");
        }
        assert!(text.contains("A diver."));
        for (key, on) in [
            ("section:People/Wren Marrin.md#1", "Born at sea"),
            ("section:People/Wren Marrin.md#3", "She rang it"),
            ("part:Voice", "## Voice"),
            ("note:People/Tobias Quill.md", "A clerk"),
        ] {
            d.set(key, true);
            w.make(&mut d);
            assert!(w.context("Two Lanterns").contains(on), "{on}");
        }
        assert!(w.field("Two Lanterns", "leave_out").is_empty());
        d.set(WREN, false);
        w.make(&mut d);
        assert!(!w.context("Two Lanterns").contains("### Wren Marrin"));
    });
}

#[test]
fn notes_its_lore_and_threads_link_to_are_suggested() {
    let w = World::new();
    w.on(|| {
        let mut d = w.panel("Two Lanterns");
        assert!(d.shows("linked from The Debt") && d.shows("linked from Wren Marrin"));
        d.click("suggest:Groups/Salt Company.md");
        w.make(&mut d);
        assert_eq!(w.field("Two Lanterns", "lore"), ["[[Salt Company]]"]);
        assert!(d.find("suggest:Groups/Salt Company.md").is_none());
        d.set("lore", "Places/Old Harbour.md");
        w.make(&mut d);
        assert_eq!(w.field("Two Lanterns", "lore").len(), 2);
        assert!(w.context("Two Lanterns").contains("They lend."));
    });
}

#[test]
fn a_chapter_has_what_any_of_its_scenes_has() {
    let w = World::new();
    w.on(|| {
        let mut d = w.panel("Low Tide");
        d.set("part:Voice", false);
        w.make(&mut d);
        d.set("lore", "People/Wren Marrin.md");
        w.make(&mut d);
        d.click("fold:People/Wren Marrin.md");
        d.set("section:People/Wren Marrin.md#1", false);
        w.make(&mut d);
        let chapter = || w.run(&["story", "context", "The Ninth Bell", "--chapter", "1"]);
        assert!(chapter().contains("## Voice") && !chapter().contains("Born at sea"));
        assert_eq!(
            chapter(),
            w.run(&["story", "context", "The Ninth Bell", "--chapter", "the harbour"])
        );
        let mut d = w.panel("The Count");
        d.set("lore", "People/Wren Marrin.md");
        w.make(&mut d);
        assert!(chapter().contains("Born at sea"));
        d.set("which", "chapter");
        assert!(d.shows("1. The Harbour") && d.node("part:Voice").props.flag("disabled"));
        assert!(chapter().contains("### 1.2 The Count\n\n- Summary: Tobias counts"));
    });
}

#[test]
fn a_story_reads_in_the_order_of_its_chapters() {
    let w = World::new();
    w.on(|| {
        assert_eq!(
            w.run(&["story", "text", "The Ninth Bell"]),
            "# The Ninth Bell\n\n## The Harbour\n\nThe boat was gone.\n\nShe had Tobias to thank.\n\n## The Gate\n\nTwo lanterns burned."
        );
        assert_eq!(
            w.run(&["story", "outline", "The Ninth Bell"]),
            "The Ninth Bell  (12 words)\n1. The Harbour\n  1.1 Low Tide  (9 words): Wren finds the boat gone.\n  1.2 The Count  (not written): Tobias counts the coins.\n2. The Gate\n  2.1 Two Lanterns  (3 words): Wren pays.\nNo chapter\n  Loose End  (not written)\nThreads: The Debt"
        );
        assert_eq!(w.run(&["stories"]), "The Ninth Bell  (2 chapters, 4 scenes, 12 words)");
        assert_eq!(
            w.run(&["story", "settle", "The Ninth Bell"]),
            "2.1 Two Lanterns: How wide the gate is"
        );
        let j = w.json(&["story", "outline", "The Ninth Bell"]);
        assert_eq!(j["chapters"][0]["scenes"][1]["words"], 0);
        assert_eq!(j["no_chapter"][0]["name"], "Loose End");
        let j = w.json(&["story", "context", "Two Lanterns"]);
        assert_eq!(j["lore"][0]["name"], "Wren Marrin");
        assert_eq!(j["no_note"][0], "Edda");
        for wrong in [
            &["story", "text", "Low Tide"][..],
            &["story", "context", "Wren Marrin"],
            &["story", "context", "The Ninth Bell"],
            &["story", "context", "The Ninth Bell", "--chapter", "9"],
        ] {
            assert!(w.try_run(wrong, false).is_err(), "{wrong:?}");
        }
    });
}

#[test]
fn a_story_is_started_and_filled_from_the_panel() {
    let w = World::of(&[], &[]);
    w.on(|| {
        let mut d = w.panel("");
        assert!(d.shows("No stories yet."));
        d.click("new-story");
        d.enter("name", "Salt");
        w.make(&mut d);
        assert!(w.root().join("docs/Stories/Salt/Salt.md").exists());
        assert_eq!(w.field("Salt", "publish"), ["false"]);
        d.open_note("Salt");
        for (button, name) in [
            ("new-chapter", "The Harbour"),
            ("new-chapter", "The Gate"),
            ("add-scene:0", "Low Tide"),
            ("add-scene:0", "The Count"),
            ("add-scene:1", "Two Lanterns"),
            ("add-scene:", "Loose End"),
            ("new-thread", "The Debt"),
        ] {
            d.click(button);
            d.enter("name", name);
            w.make(&mut d);
        }
        assert_eq!(
            w.body("Salt").trim(),
            "# Salt\n\n## Premise\n\n## Voice\n\n## Chapters\n\n### The Harbour\n\n- [[Low Tide]]\n- [[The Count]]\n\n### The Gate\n\n- [[Two Lanterns]]"
        );
        for shown in ["1.2 The Count", "2.1 Two Lanterns", "Loose End", "The Debt"] {
            assert!(d.shows(shown), "{shown}: {:?}", d.words());
        }
        assert_eq!(w.field("Low Tide", "story"), ["[[Salt]]"]);
        assert!(w.root().join("docs/Stories/Salt/Threads/The Debt.md").exists());
        d.click("new-chapter");
        d.enter("name", "the gate");
        assert!(d.node("name").props.get("error").is_some());
    });
}

#[test]
fn a_scene_is_added_where_it_belongs_and_the_rest_stays_as_written() {
    let w = World::new();
    w.on(|| {
        let add = |name: &str, chapter: &str| {
            w.run(&["story", "add-scene", "The Ninth Bell", name, "--chapter", chapter])
        };
        add("Ebb", "1");
        add("After", "The Sea");
        let body = w.body("The Ninth Bell");
        assert!(
            body.contains("- [[The Count]]\n- [[Ebb]]\n\n%%\n### Cut\n"),
            "{body}"
        );
        assert!(
            body.contains("- [[Two Lanterns]]\n\n### The Sea\n\n- [[After]]\n\n## Notes\n\n- [[Loose End]]"),
            "{body}"
        );
        assert!(
            w.run(&["story", "outline", "The Ninth Bell"])
                .contains("  3.1 After")
        );
        w.run(&["story", "add-chapter", "The Ninth Bell", "The End"]);
        w.run(&["story", "move-scene", "After", "--chapter", "The End"]);
        w.run(&["story", "move-scene", "Ebb", "--before", "Low Tide"]);
        w.run(&["story", "move-scene", "The Count", "--no-chapter"]);
        let now = w.run(&["story", "outline", "The Ninth Bell"]);
        assert!(now.contains("4. The End\n  4.1 After"), "{now}");
        assert!(
            now.contains("1. The Harbour\n  1.1 Ebb  (not written)\n  1.2 Low Tide  ("),
            "{now}"
        );
        assert!(now.contains("\n  The Count  ("), "{now}");
        assert!(
            w.try_run(&["story", "move-scene", "Ebb", "--before", "The Count"], false)
                .is_err()
        );
        let refused = &["story", "add-scene", "The Ninth Bell", "X", "--chapter", "7"];
        assert!(w.try_run(refused, false).unwrap_err().contains("The Harbour"));
    });
}

#[test]
fn the_panel_stays_on_the_scene_while_its_lore_is_read() {
    let w = World::new();
    w.on(|| {
        let mut d = w.panel("Two Lanterns");
        d.open_note("Wren Marrin");
        assert!(d.shows("2.1 Two Lanterns"));
        d.open_note("The Debt");
        assert!(d.shows("What Wren owes, and to whom.") && d.shows("2.1 Two Lanterns"));
        d.open_note("The Ninth Bell");
        assert!(d.shows("How wide the gate is") && d.shows("Not written"));
    });
}

#[test]
fn a_context_is_copied_and_saved_as_it_is_printed() {
    let w = World::new();
    w.on(|| {
        let mut d = w.panel("Two Lanterns");
        d.click("copy");
        let copied = d.asked().into_iter().find_map(|r| match r {
            Request::Copy(text) => Some(text),
            _ => None,
        });
        let text = w.context("Two Lanterns");
        assert_eq!(copied.unwrap().trim_end(), text);
        d.click("save");
        assert!(matches!(&d.asked()[..], [Request::Pick { save: true, name, .. }] if name == "Context - Two Lanterns.md"));
        d.done("file", Ok("picked:1"));
        let asked = d.asked();
        let [Request::Start { job, json, picked, .. }] = &asked[..] else {
            panic!("{asked:?}")
        };
        assert_eq!(picked, &["picked:1"]);
        let file = [w.root().join("out.md")];
        let (vault, schema) = (w.vault(), w.schema());
        let cx = JobCx::new(&vault, schema.as_ref(), job, &lorewright_plugin::Disk, &file, &|_, _| true);
        let jobs = STORYBOARD.jobs();
        (jobs[0].run)(&cx, json).unwrap();
        assert_eq!(std::fs::read_to_string(&file[0]).unwrap().trim_end(), text);
    });
}

const S: &str = "Stories/The Ninth Bell/Scenes";
const DEBT: &str = "Stories/The Ninth Bell/Threads/The Debt.md";

#[test]
fn the_board_has_chapters_across_and_threads_or_people_down() {
    let w = World::new();
    w.on(|| {
        let mut d = w.board();
        for shown in [
            "1. The Harbour",
            "2. The Gate",
            "No chapter",
            "The Debt",
            "No thread",
            "1 to settle",
        ] {
            assert!(d.shows(shown), "{shown}: {:?}", d.words());
        }
        let inside = |d: &Driver, cell: &str, card: &str| d.node(cell).find(card).is_some();
        assert!(inside(
            &d,
            &format!("cell:2:{DEBT}"),
            &format!("card:{DEBT}:{S}/Two Lanterns.md")
        ));
        assert!(inside(&d, "cell:1:", &format!("card::{S}/Low Tide.md")));
        assert!(inside(&d, "cell:0:", &format!("card::{S}/Loose End.md")));
        d.set("view", "people");
        assert!(
            d.find(&format!("card:People/Tobias Quill.md:{S}/Two Lanterns.md"))
                .is_some()
        );
        d.set("query", "lantern");
        assert!(d.shows("1 shown") && d.find(&format!("card::{S}/Low Tide.md")).is_none());
    });
}

#[test]
fn a_scene_is_dragged_to_a_chapter_a_thread_and_a_place_in_the_order() {
    let w = World::new();
    w.on(|| {
        let mut d = w.board();
        let note = |n: &str| format!("note:{S}/{n}.md");
        d.drop(&[&note("Loose End")], &format!("cell:1:{DEBT}"));
        w.make(&mut d);
        assert!(w.outline().contains("  1.3 Loose End"), "{}", w.outline());
        assert_eq!(w.field("Loose End", "threads"), ["[[The Debt]]"]);
        // Onto a scene: before it, and in its row.
        d.drop(&[&note("Loose End")], &format!("card::{S}/Low Tide.md"));
        w.make(&mut d);
        assert!(w.outline().contains("  1.1 Loose End"), "{}", w.outline());
        assert!(w.field("Loose End", "threads").is_empty());
        d.drop(&[&note("Low Tide")], "chapter:2");
        w.make(&mut d);
        d.set(&format!("menu:card::{S}/Loose End.md"), "to:0");
        w.make(&mut d);
        assert!(
            w.outline().contains("1. The Harbour\n  1.1 The Count  (not written): Tobias counts the coins.\n2. The Gate\n  2.1 Two Lanterns  (3 words): Wren pays.\n  2.2 Low Tide"),
            "{}",
            w.outline()
        );
        // What was in a comment, and the rest of the note, is as it was.
        let body = w.body("The Ninth Bell");
        assert!(body.contains("%%\n### Cut\n- [[Loose End]]\n%%"), "{body}");
        assert!(body.contains("## Notes\n\n- [[Loose End]]"), "{body}");
        d.drop(&["note:People/Wren Marrin.md"], "cell:1:");
        assert!(matches!(&d.asked()[..], [Request::Say { error: true, .. }]));
    });
}

#[test]
fn chapters_are_renamed_moved_and_removed() {
    let w = World::new();
    w.on(|| {
        let mut d = w.board();
        d.set("chapter-menu:0", "right");
        w.make(&mut d);
        assert!(
            w.outline().contains("1. The Gate\n  1.1 Two Lanterns"),
            "{}",
            w.outline()
        );
        assert!(
            w.outline().contains("2. The Harbour\n  2.1 Low Tide"),
            "{}",
            w.outline()
        );
        d.set("chapter-menu:1", "left");
        w.make(&mut d);
        assert!(
            w.outline().contains("1. The Harbour\n  1.1 Low Tide"),
            "{}",
            w.outline()
        );
        d.set("chapter-menu:1", "rename");
        d.enter("name", "The Ninth Gate");
        w.make(&mut d);
        assert!(w.outline().contains("2. The Ninth Gate\n  2.1 Two Lanterns"));
        d.set("chapter-menu:1", "remove");
        w.make(&mut d);
        assert!(w.outline().contains("No chapter\n  Loose End"), "{}", w.outline());
        assert!(w.outline().contains("  Two Lanterns  ("));
        assert!(w.body("The Ninth Bell").contains("## Notes"));
    });
}

#[test]
fn a_scene_is_added_in_a_cell_and_filled_in_beside_the_board() {
    let w = World::new();
    w.on(|| {
        let mut d = w.board();
        d.set(&format!("cell-menu:1:{DEBT}"), "add");
        d.enter("name", "The Ledger");
        w.make(&mut d);
        assert!(w.outline().contains("  1.3 The Ledger"));
        assert_eq!(w.field("The Ledger", "threads"), ["[[The Debt]]"]);
        // It is open beside the board.
        assert!(d.shows("Scene 1.3 in The Harbour"), "{:?}", d.words());
        let ledger = |f: &str| format!("field:{f}:{S}/The Ledger.md");
        d.set(&ledger("summary"), "Linnet reads it,\naloud.");
        w.make(&mut d);
        assert_eq!(w.field("The Ledger", "summary"), ["Linnet reads it, aloud."]);
        // Typing is saved at a pause, and stays as it was typed.
        d.typing(&ledger("turn"), "She shuts ");
        assert!(d.asked().iter().any(|r| matches!(r, Request::After { .. })));
        d.send(lorewright_panel::Event::tick("draft"));
        w.make(&mut d);
        assert_eq!(w.field("The Ledger", "turn"), ["She shuts"]);
        assert_eq!(d.node(&ledger("turn")).props.text("value"), Some("She shuts "));
        d.set(&ledger("to_settle"), "Whose hand it is in\n\nWhat year");
        w.make(&mut d);
        assert_eq!(
            w.field("The Ledger", "to_settle"),
            ["Whose hand it is in", "What year"]
        );
        d.set("pick:people", "People/Wren Marrin.md");
        w.make(&mut d);
        d.set("pick:place", "Places/Gate Room.md");
        w.make(&mut d);
        d.set("pick:caused_by", &*format!("{S}/The Count.md"));
        w.make(&mut d);
        assert_eq!(w.field("The Ledger", "place"), ["[[Gate Room]]"]);
        assert!(d.shows("Caused by"));
        d.click("drop:people:0");
        w.make(&mut d);
        assert!(w.field("The Ledger", "people").is_empty());
        d.set(&format!("thread:{DEBT}"), false);
        w.make(&mut d);
        assert!(w.field("The Ledger", "threads").is_empty());
        d.click(&format!("row:{DEBT}"));
        assert!(d.shows("What Wren owes, and to whom."));
        d.click("shut");
        assert!(d.find("shut").is_none());
    });
}

#[test]
fn a_story_is_started_on_an_empty_board() {
    let w = World::of(&[], &[]);
    w.on(|| {
        let mut d = w.board();
        d.click("new-story");
        d.enter("name", "Salt");
        w.make(&mut d);
        assert!(d.shows("No chapter") && d.shows("0 chapters · 0 scenes · 0 threads · 0 words written"));
        for (button, name) in [
            ("new-chapter", "One"),
            ("new-thread", "The Debt"),
            ("new-scene", "Low Tide"),
        ] {
            d.click(button);
            d.enter("name", name);
            w.make(&mut d);
        }
        assert!(d.shows("1. One") && d.shows("The Debt") && d.shows("Low Tide"));
        d.click("new-thread");
        d.enter("name", "A Bell");
        w.make(&mut d);
        assert_eq!(w.field("Salt", "threads"), ["[[The Debt]]", "[[A Bell]]"]);
        d.set("thread-menu:Stories/Salt/Threads/A Bell.md", "up");
        w.make(&mut d);
        assert_eq!(w.field("Salt", "threads"), ["[[A Bell]]", "[[The Debt]]"]);
    });
}
