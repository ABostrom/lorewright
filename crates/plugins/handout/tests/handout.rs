//! Every control of the Handout panel, driven as the app drives it, with the jobs it starts, and the
//! two commands.

use std::path::Path;

use lorewright_core::visibility::{Hidden, Hider, Idle, set_idle};
use lorewright_core::{Schema, Vault};
use lorewright_handout::HANDOUT;
use lorewright_panel::{Driver, Event, Request};
use lorewright_plugin::contract::Contract;
use lorewright_plugin::{CommandCx, Info, JobCx, Kind, Plugin, Plugins, Settings, write::Disk};
use lorewright_print_api as print;

const NOTES: &[(&str, &str)] = &[
    (
        "Story/Embers/Handouts/Summons.md",
        "---\ncomponents: [handout]\nformat: letter\ncampaign: Embers\nreveals:\n  - \"[[Tamsin]]\"\n---\n# Summons\n\n\
         On *cheap* paper.\n\n> [!quote] For the players\n> Come to [[Old Mill|the mill]] at once.\n> ![[mill.png]]\n\
         >\n> ## Bring\n> - rope\n> * a **lamp**\n>\n> | What | Why |\n> |---|---|\n> | Salt | Wards |\n>\n> *Tamsin*\n\n\
         ## Behind the Screen\n\nIt is a trap.\n",
    ),
    (
        "Story/Embers/Handouts/Notice.md",
        "---\ncomponents: [handout]\nformat: notice\ncampaign: Embers\n---\n# Notice\n\nBy order: stay out.\n",
    ),
    (
        "Story/Embers/Session 1.md",
        "---\ncomponents: [session]\n---\n# Session 1\n\nGive them [[Summons]] and [[Notice]].\n",
    ),
    (
        "Story/Embers/Embers.md",
        "---\ncomponents: [campaign]\n---\n# Embers\n",
    ),
    ("Old Mill.md", "---\ncomponents: [landmark]\n---\n# Old Mill\n"),
    (
        "Tamsin.md",
        "---\ncomponents: [character]\n---\n# Tamsin\n\nThe reeve.\n\n## Behind the Screen\n\nA traitor.\n",
    ),
];

const TYPE: &str = "name = \"handout\"\n[fields]\ncampaign = { type = \"text\" }\n\
    reveals = { type = \"list<link>\" }\n";

/// Prints without a browser: the file is what was asked for.
struct FakePrint;

impl Plugin for FakePrint {
    fn info(&self) -> Info {
        Info {
            id: "print",
            name: "Print",
            about: "",
            kind: Kind::Tool,
            on_by_default: true,
            experimental: false,
        }
    }

    fn contracts(&self) -> Vec<Contract> {
        vec![
            Contract::new(print::NAME, print::VERSION, "").answer(&print::PAGE, |_, p| {
                let file = format!("{:?} {}x{} {}", p.kind, p.width_mm, p.height_mm, p.html);
                Ok(print::Printed::new(file.as_bytes()))
            }),
        ]
    }
}

const ALL: [&dyn Plugin; 3] = [&HANDOUT, &lorewright_gm_notes::GM_NOTES, &FakePrint];

struct GmHider;

impl Hider for GmHider {
    fn hidden(&self, body: &str) -> Vec<Hidden> {
        lorewright_gm_notes::GM_NOTES.hides().unwrap()(body)
    }
}

/// With every plugin on but `off`.
fn without<T>(off: &str, f: impl FnOnce() -> T) -> T {
    let mut settings = Settings::default();
    settings.plugins.insert(off.into(), false);
    // What the app and the CLI record as they install. The tests share it, which is harmless: where GM
    // notes is on, what it hides is gone already.
    set_idle(vec![Idle {
        id: "gm-notes",
        name: "GM notes",
        hider: std::sync::Arc::new(GmHider),
    }]);
    Plugins::new(ALL.to_vec()).installed(&settings, None).with(f)
}

fn with_all<T>(f: impl FnOnce() -> T) -> T {
    Plugins::new(ALL.to_vec())
        .installed(&Default::default(), None)
        .with(f)
}

fn vault(notes: &[(&str, &str)]) -> (tempfile::TempDir, Vault) {
    let dir = tempfile::tempdir().unwrap();
    for (rel, text) in notes {
        let file = dir.path().join(rel);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    let v = Vault::open(dir.path()).unwrap();
    (dir, v)
}

fn open(v: &Vault, note: &str) -> Driver {
    let types = tempfile::tempdir().unwrap();
    std::fs::write(types.path().join("handout.toml"), TYPE).unwrap();
    let schema = Schema::load(types.path()).unwrap();
    let mut p = Driver::open(HANDOUT.panels()[0].make, v.clone(), Some(schema));
    assert!(p.shows("Open a handout note to see it as the players will."));
    p.open_note(note);
    p
}

/// Run the job the panel started, as the app would; how many times it said how far it was.
fn run_job(p: &mut Driver, v: &Vault) -> usize {
    let (key, name, json) = (p.asked().into_iter())
        .find_map(|r| match r {
            Request::Start { key, job, json, .. } => Some((key, job, json)),
            _ => None,
        })
        .expect("the panel started a job");
    let said = std::cell::RefCell::new(Vec::new());
    let jobs = HANDOUT.jobs();
    let job = jobs.iter().find(|j| j.name == name).unwrap();
    let cx = JobCx {
        vault: v,
        schema: None,
        job: job.name,
        writer: &Disk,
        picked: &[],
        tell: &|line, part| {
            said.borrow_mut().push((line.to_string(), part));
            true
        },
    };
    let result = job.call(&cx, &json);
    let said = said.into_inner();
    for (line, part) in &said {
        p.send(Event::Progress {
            key: key.clone(),
            line: line.clone(),
            part: *part,
        });
        assert!(p.shows(&format!("Writing {line}…")));
    }
    p.send(Event::Done { key, result });
    said.len()
}

fn read(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap()
}

#[test]
fn a_handout_is_sketched_without_the_gms_parts() {
    with_all(|| {
        let (_d, v) = vault(NOTES);
        let p = open(&v, "Summons");
        for words in [
            "The prop (not printed): On cheap paper.",
            "Names, not in reveals: Old Mill",
            "Pictures not in the vault (left off the page): mill.png",
            "Come to the mill at once.",
            "[picture: mill.png]",
            "•  rope",
            "•  a lamp",
            "What  ·  Why",
            "Salt  ·  Wards",
        ] {
            assert!(p.shows(words), "{words}: {:?}", p.words());
        }
        assert!(!p.shows("trap") && !p.shows("---"));
        assert!(!p.shows("Summons"), "a letter has no title");
        let bring = p.tree().walk().find(|n| n.props.text("text") == Some("Bring"));
        assert_eq!(bring.unwrap().props.text("style"), Some("heading3"));
        let sign = p.tree().walk().find(|n| n.props.text("text") == Some("Tamsin"));
        assert!(sign.unwrap().props.flag("italic"));

        let p = open(&v, "Notice");
        assert!(p.shows("No \"For the players\" callout"));
        assert!(
            p.shows("By order: stay out.") && p.shows("Notice"),
            "with its title"
        );
    });
}

/// Whether this style is the one picked.
fn on(p: &Driver, key: &str) -> bool {
    p.node(key).props.text("style") == Some("primary")
}

#[test]
fn the_style_and_the_title_are_this_notes_own() {
    with_all(|| {
        let (d, v) = vault(NOTES);
        let css = d.path().join(".lorewright/handouts");
        std::fs::create_dir_all(&css).unwrap();
        std::fs::write(css.join("burnt.css"), "").unwrap();
        let mut p = open(&v, "Summons");
        assert!(on(&p, "style:letter"));
        assert_eq!(
            p.node("style:burnt").props.text("tip"),
            Some("This vault's own style")
        );
        p.click("style:notice");
        assert!(on(&p, "style:notice"));
        assert!(!on(&p, "style:letter"));
        assert!(p.shows("Summons"), "a notice has a title");
        p.set("title", false);
        assert!(!p.shows("Summons"));

        p.open_note("Notice");
        assert!(p.shows("Notice"), "the title was turned off for the other note");
        p.click("style:letter");
        p.open_note("Summons");
        assert!(on(&p, "style:letter"));

        // A style added while the panel is open.
        std::fs::write(css.join("soaked.css"), "").unwrap();
        p.change_vault(v.clone());
        assert!(p.find("style:soaked").is_some());
    });
}

#[test]
fn exports_go_to_the_exports_folder() {
    with_all(|| {
        let (d, v) = vault(NOTES);
        let mut p = open(&v, "Summons");
        p.click("style:plain");
        p.set("title", true);
        p.click("pdf");
        assert!(p.shows("Writing PDF…"));
        assert!(p.node("pdf").props.flag("disabled") && p.node("open").props.flag("disabled"));
        assert_eq!(run_job(&mut p, &v), 1);
        assert!(p.shows("Wrote ") && p.shows("Summons.pdf"));
        assert!(!p.node("pdf").props.flag("disabled") && p.find("stop").is_none());
        let pdf = read(d.path(), "exports/handouts/Summons.pdf");
        assert!(
            pdf.starts_with("Pdf 210x297 ") && pdf.contains("Come to"),
            "{pdf}"
        );
        assert!(!pdf.contains("trap"));
        assert!(read(d.path(), "exports/.gitignore").contains("\n*\n"));

        p.click("png");
        run_job(&mut p, &v);
        assert!(read(d.path(), "exports/handouts/Summons.png").starts_with("Png "));
        assert!(!p.asked().iter().any(|r| matches!(r, Request::OpenFile(_))));

        // What it says belongs to the note it was about.
        p.open_note("Notice");
        assert!(!p.shows("Wrote "));
        p.click("open");
        run_job(&mut p, &v);
        assert!(p.shows("Opened exports/handouts/Notice.html in the browser. Print from there."));
        assert!(matches!(&p.asked()[..], [Request::OpenFile(f)] if f == "exports/handouts/Notice.html"));
        assert!(read(d.path(), "exports/handouts/Notice.html").contains("stay out"));
    });
}

#[test]
fn an_export_can_be_stopped_and_can_fail() {
    let (_d, v) = vault(NOTES);
    without("print", || {
        let mut p = open(&v, "Summons");
        p.click("pdf");
        run_job(&mut p, &v);
        assert!(p.shows("need the Print plugin"), "{:?}", p.words());
        p.click("pdf");
        p.asked();
        p.click("stop");
        assert!(matches!(&p.asked()[..], [Request::Stop { key }] if key == "job"));
        p.done("job", Err("cancelled"));
        assert!(p.shows("cancelled") && !p.node("pdf").props.flag("disabled"));
    });
}

#[test]
fn a_session_exports_the_handouts_it_links_to() {
    let (d, v) = vault(NOTES);
    with_all(|| {
        let mut p = open(&v, "Session 1");
        assert!(p.shows("Session 1 isn't a handout."));
        assert!(p.shows("Session 1 links to 2 handouts: "));
        assert!(p.shows("Export them all as PDFs (2)"));
        p.click("export-linked");
        assert!(p.node("export-linked").props.flag("disabled"));
        assert_eq!(run_job(&mut p, &v), 2);
        assert!(p.shows("Wrote 2 PDFs to "));
        for name in ["Summons", "Notice"] {
            assert!(read(d.path(), &format!("exports/handouts/{name}.pdf")).starts_with("Pdf"));
        }
    });
    // Without GM notes, the trap would print: the one that has it is refused.
    without("gm-notes", || {
        let mut p = open(&v, "Session 1");
        p.click("export-linked");
        run_job(&mut p, &v);
        assert!(p.shows("1 of 2 failed: refusing to write"), "{:?}", p.words());
        assert!(!read(d.path(), "exports/handouts/Summons.pdf").contains("trap"));
        p.open_note("Summons");
        assert!(p.shows("the players shouldn't read will print. Switch it on in Plugins."));
    });
}

#[test]
fn any_note_can_become_a_handout() {
    with_all(|| {
        let (_d, v) = vault(NOTES);
        let mut p = open(&v, "Tamsin");
        assert!(p.shows("reveals set to Tamsin") && p.find("export-linked").is_none());
        p.click("make:Embers/Tamsin.md");
        assert!(p.shows("Making Tamsin handout…"), "{:?}", p.words());
        let made = p.asked();
        let Request::Change { change, .. } = &made[0] else {
            panic!("a change")
        };
        assert_eq!(change.label, "Make a handout from Tamsin");
        let edit = change.edits.last().unwrap();
        assert_eq!(edit.rel, "Story/Embers/Handouts/Tamsin handout.md");
        let text = edit.after.as_deref().unwrap();
        for words in ["[[Tamsin]]", "Embers", "The reeve."] {
            assert!(text.contains(words), "{words}: {text}");
        }
        assert!(!text.contains("traitor"), "{text}");

        p.click("make:Embers/Tamsin.md");
        p.make_changes();
        assert!(matches!(
            &p.asked()[..],
            [Request::OpenNote { note, .. }] if note == "Story/Embers/Handouts/Tamsin handout.md"
        ));
        p.open_note("Tamsin handout");
        assert!(p.shows("Made Tamsin handout. Trim its text to what the players should see."));

        // The name is taken now.
        p.open_note("Tamsin");
        p.click("make:Embers/Tamsin.md");
        p.make_changes();
        p.open_note("Tamsin handout 2");
        assert!(p.shows("Made Tamsin handout 2."));

        // Refused: it says why. And a button drawn for another note does nothing.
        p.open_note("Tamsin");
        p.asked();
        p.click("make:Embers/Tamsin.md");
        p.done("made", Err("the disk is full"));
        assert!(p.shows("the disk is full"));
        p.asked();
        p.send(Event::Clicked(lorewright_panel::Click {
            key: "make:Embers/Old Mill.md".into(),
            ..Default::default()
        }));
        assert!(p.asked().is_empty());
    });
}

#[test]
fn a_handout_needs_a_campaign() {
    with_all(|| {
        let (_d, v) = vault(&NOTES[4..]);
        let p = open(&v, "Tamsin");
        assert!(p.shows("make a campaign note under Story/ first."));
    });
}

fn run(v: &Vault, dry_run: bool, json: bool, words: &[&str]) -> Result<String, String> {
    let commands = HANDOUT.commands();
    let c = commands.iter().find(|c| c.name == words[0]).unwrap();
    let cx = CommandCx {
        json,
        dry_run,
        ..CommandCx::new(&v.root, v, None, c.name)
    };
    let args: Vec<String> = words[1..].iter().map(|s| s.to_string()).collect();
    c.call(&cx, &args)
}

#[test]
fn the_handout_command() {
    let (d, v) = vault(NOTES);
    let out = d.path().join("there/letter.html");
    let out = out.to_str().unwrap();
    with_all(|| {
        let said = run(&v, false, true, &["handout", "Summons", "--check"]).unwrap();
        let said: serde_json::Value = serde_json::from_str(&said).unwrap();
        assert_eq!(said["style"], "letter");
        assert_eq!(said["unrevealed"], serde_json::json!(["Old Mill"]));
        assert!(said["out"].is_null() && !d.path().join("exports").exists());

        let said = run(&v, true, false, &["handout", "Summons"]).unwrap();
        assert!(said.contains("Summons.pdf (dry run, nothing written)"), "{said}");
        assert!(!d.path().join("exports").exists());

        run(&v, false, false, &["handout", "Summons", "--out", out]).unwrap();
        assert!(read(d.path(), "there/letter.html").contains("Come to"));
        assert!(!d.path().join("there/.gitignore").exists());

        run(
            &v,
            false,
            false,
            &["handout", "Notice", "--png", "--paper", "Letter"],
        )
        .unwrap();
        assert!(read(d.path(), "exports/handouts/Notice.png").starts_with("Png 215.9x279.4 "));
        for (args, why) in [
            (["handout", "Summons", "--style", "neon"], "no style 'neon'"),
            (["handout", "Summons", "--paper", "A0"], "no paper 'A0'"),
        ] {
            assert!(run(&v, false, false, &args).unwrap_err().contains(why));
        }
        assert!(run(&v, false, false, &["handout", "Summons", "--pdf", "--png"]).is_err());
    });
    without("gm-notes", || {
        let why = run(&v, false, false, &["handout", "Summons"]).unwrap_err();
        assert!(why.contains("--allow-unhidden"), "{why}");
        run(&v, false, false, &["handout", "Summons", "--allow-unhidden"]).unwrap();
    });
}

#[test]
fn the_handouts_command() {
    let (d, v) = vault(NOTES);
    with_all(|| {
        let all = run(&v, false, false, &["handouts"]).unwrap();
        assert!(all.contains("Summons  [Embers]  letter -> letter"), "{all}");
        assert_eq!(all.lines().count(), 2);
        let none = run(&v, false, false, &["handouts", "--campaign", "Ashes"]).unwrap();
        assert_eq!(none, "No handout notes.");
        let none = run(&v, false, false, &["handouts", "--from", "Tamsin"]).unwrap();
        assert_eq!(none, "Tamsin links to no handout notes.");

        let dry = run(&v, true, false, &["handouts", "--export", "pdf"]).unwrap();
        assert!(dry.ends_with("(dry run, nothing written)") && !d.path().join("exports").exists());
        let said = run(
            &v,
            false,
            true,
            &["handouts", "--from", "Session 1", "--export", "HTML"],
        );
        let said: serde_json::Value = serde_json::from_str(&said.unwrap()).unwrap();
        assert_eq!(said.as_array().unwrap().len(), 2);
        assert!(said[0]["out"].as_str().unwrap().ends_with(".html"));
        assert!(run(&v, false, false, &["handouts", "--export", "doc"]).is_err());
    });
}
