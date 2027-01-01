//! Not for use: a plugin that misbehaves in every way the sandbox must hold, for
//! `../tests`.

use lorewright_plugin_kit::core::check::{self, Finding, Rule};
use lorewright_plugin_kit::core::ops::{Change, Ops};
use lorewright_plugin_kit::core::render::{self, Card};
use lorewright_plugin_kit::core::tx::Edit;
use lorewright_plugin_kit::core::visibility;
use lorewright_plugin_kit::panel::{
    Cx, Dock, Event, Node, Panel, PanelSpec, Props, Request, Saved, Shape, at, button, circle, column, text,
};
use lorewright_plugin_kit::plugin::contract::{Contract, Function, Seat, Use};
use lorewright_plugin_kit::plugin::{
    Callout, Command, CommandCx, Effect, Hidden, Hides, ImportCx, Imported, Importer, Info, Job, JobCx, Kind,
    Needs, Picture, Plugin, Terms, Trust,
};

lorewright_plugin_kit::export!(TEST);
static TEST: Test = Test;
struct Test;

const ECHO: Function<String, String> = Function::new("test-plugin.echo", "1.0", "say");
/// One it doesn't say it uses.
const UNSAID: Function<String, String> = Function::new("native.near", "1.0", "say");
const FAR: Function<String, String> = Function::new("native.far", "1.0", "say");

/// Finds something in every note.
struct Quick;
impl Rule for Quick {
    fn kind(&self) -> &'static str {
        "quick test"
    }
    fn check(&self, cx: &check::Cx, out: &mut Vec<Finding>) {
        out.extend(cx.vault.notes.iter().map(|n| Finding::new(&n.rel, "here")));
    }
}

/// Takes the whole check down with it.
struct Fatal;
impl Rule for Fatal {
    fn kind(&self) -> &'static str {
        "fatal test"
    }
    fn check(&self, _: &check::Cx, _: &mut Vec<Finding>) {
        panic!("on purpose")
    }
}

impl Plugin for Test {
    fn info(&self) -> Info {
        Info::new("test-plugin", "Test", "Misbehaves on purpose", Kind::Tool)
    }

    fn needs(&self) -> Needs {
        Needs::NONE.write(&["maps", "exports"])
    }

    fn check_rules(&self) -> Vec<&'static dyn Rule> {
        vec![&Quick, &Fatal]
    }

    fn commands(&self) -> Vec<Command> {
        vec![Command::new("misbehave", "<how>", &misbehave).effect(Effect::Writes)]
    }

    fn jobs(&self) -> Vec<Job> {
        vec![Job::new("shout", "Writes a picked file in capitals", &shout)]
    }

    fn importers(&self) -> Vec<Importer> {
        vec![Importer::new("one-note", "A note with a picture", &one_note)]
    }

    fn contracts(&self) -> Vec<Contract> {
        vec![
            Contract::new("test-plugin.echo", "1.0", "Says it back").answer(&ECHO, |seat, what| {
                Ok(match what.as_str() {
                    // Straight back out, to whoever provides `native.far`.
                    "far" => FAR.ask(seat, &"far".into()).map_err(|e| e.to_string())?,
                    "unsaid" => UNSAID.ask(seat, &what).map_err(|e| e.to_string())?,
                    "loop" => ECHO.ask(seat, &what).map_err(|e| e.to_string())?,
                    "notes" => seat.vault.notes.iter().map(|n| n.body.as_str()).collect(),
                    "files" => seat.vault.files().join(" "),
                    "disk" => format!(
                        "{:?}",
                        std::fs::read_dir("/vault/docs")
                            .map(|d| d.count())
                            .map_err(|e| e.kind())
                    ),
                    _ => what,
                })
            }),
        ]
    }

    fn uses(&self) -> Vec<Use> {
        vec![
            FAR.used("Says things further off"),
            ECHO.used("Asks itself, for a loop"),
        ]
    }

    fn hides(&self) -> Option<Hides> {
        Some(&|body| {
            if body.contains("break the hider") {
                panic!("on purpose");
            }
            body.split('\n')
                .enumerate()
                .filter(|(_, l)| l.starts_with("SECRET"))
                .map(|(i, _)| Hidden::new(i..i + 1, Trust::Shared))
                .collect()
        })
    }

    fn callouts(&self) -> Vec<Callout> {
        vec![Callout::new("oath", "Oath", "Something sworn").card(Card::new("sworn", &[]))]
    }

    fn panels(&self) -> Vec<PanelSpec> {
        vec![
            PanelSpec::new("test-plugin.counter", "Test", Dock::Right, &|_, saved| {
                Box::new(Counter {
                    count: saved.shared.number("count").unwrap_or(0.) as usize,
                })
            })
            .icon("flask")
            .block("counter"),
        ]
    }
}

fn change(path: &str, after: &str) -> Change {
    let mut change = Change::default();
    change.label = "misbehave".into();
    change.edits = vec![Edit::new(path, None, Some(after.into()))];
    change
}

fn misbehave(cx: &CommandCx, words: &[String]) -> Result<String, String> {
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    match words[..] {
        ["panic"] => panic!("on purpose"),
        ["spin"] => loop {
            std::hint::black_box(0);
        },
        ["eat"] => {
            let mut all = Vec::new();
            loop {
                all.push(vec![1u8; 16 << 20]);
                std::hint::black_box(&all);
            }
        }
        ["print"] => {
            println!("said aloud");
            Ok("done".into())
        }
        ["read", path] => std::fs::read_to_string(path).map_err(|e| e.to_string()),
        ["cut", body] => {
            let unkept = visibility::unkept(body, Trust::Shared).join(" ");
            Ok(format!("{}|{unkept}", visibility::cut(body, Trust::Shared)))
        }
        ["export"] => {
            let to = cx.root.join("exports/a.txt");
            std::fs::write(&to, "x").map_err(|e| format!("{}: {e}", to.display()))?;
            Ok(format!("wrote {}", to.display()))
        }
        ["save", path] => std::fs::write(path, "x")
            .map(|_| "saved".into())
            .map_err(|e| e.to_string()),
        ["move", from, to] => {
            let mut c = change("Moved.md", "x");
            c.moved = vec![(from.into(), to.into())];
            let done = cx.writer.apply(cx.vault, cx.schema, c, Terms::default())?;
            Ok(done.outcome.word().into())
        }
        ["connect"] => std::net::TcpStream::connect("127.0.0.1:80")
            .map(|_| "connected".into())
            .map_err(|e| format!("{:?}", e.kind())),
        ["list", dir] => Ok(std::fs::read_dir(dir)
            .map_err(|e| e.to_string())?
            .map(|e| {
                e.map(|e| format!("{:?} {:?}", e.path(), e.file_type()))
                    .map_err(|e| e.to_string())
            })
            .collect::<Result<Vec<_>, _>>()?
            .join("\n")),
        ["ask", what] => FAR.ask(&cx.seat(), &what.into()).map_err(|e| e.to_string()),
        ["ask", what, "spin"] => {
            FAR.ask(&cx.seat(), &what.into()).map_err(|e| e.to_string())?;
            loop {
                std::hint::black_box(0);
            }
        }
        // What 2.1 added: how another plugin's callouts are shown.
        ["card", kind] => Ok(render::card(kind).map_or("plain", |c| c.mark).into()),
        ["env"] => Ok(std::env::vars().map(|(k, _)| k).collect::<Vec<_>>().join(" ")),
        ["write", path] => {
            let done = cx
                .writer
                .apply(cx.vault, cx.schema, change(path, "x"), Terms::default())?;
            Ok(format!("{} {}", done.outcome.word(), done.why))
        }
        // What only the user may decide.
        ["force", path] => {
            let forced = Terms::new(false, true);
            let done = cx
                .writer
                .apply(cx.vault, cx.schema, change(path, "[[Nobody]]"), forced)?;
            Ok(done.outcome.word().into())
        }
        ["ops"] => {
            let mut ops = Ops::new(cx.vault, cx.schema, "greet");
            ops.set_body("Edda", "Hello.")?;
            Ok(cx.apply(ops)?.outcome.word().into())
        }
        _ => Err("how?".into()),
    }
}

fn shout(cx: &JobCx, json: &str) -> Result<lorewright_plugin_kit::panel::Answer, String> {
    let path = &cx.picked[0];
    for i in 0..3 {
        cx.progress("shouting", Some(i as f32 / 3.))?;
    }
    let read = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let neighbours = std::fs::read_dir(path.parent().unwrap()).unwrap().count();
    std::fs::write(path, read.to_uppercase()).map_err(|e| e.to_string())?;
    Ok(
        lorewright_plugin_kit::panel::Answer::new(format!("{} beside {neighbours}", path.display()))
            .json(json),
    )
}

struct Counter {
    count: usize,
}

impl Panel for Counter {
    fn view(&mut self, cx: &Cx) -> Node {
        let open = cx.note.map_or("nothing", |n| n.stem.as_str());
        column([
            text(format!(
                "{} so far, {open} open, {} views",
                self.count,
                cx.saved_views().list.len()
            )),
            button("add", "Add"),
            button("page", "Page"),
            button("program", "Program"),
            button("hook", "Hook"),
            button("note", "Note"),
            button("panic", "Panic"),
        ])
    }

    fn layer(&mut self, _: &str, _: &str, _: &Cx) -> Vec<Shape> {
        vec![circle(at(1., 2.), 3.); 60_000]
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        if event == Event::Started {
            cx.say("started");
        }
        let Event::Clicked(c) = event else { return };
        match c.key.as_str() {
            "add" => self.count += 1,
            "page" => cx.request(Request::OpenUrl("file:///etc/passwd".into())),
            "program" => cx.request(Request::OpenFile("tools/setup.exe".into())),
            "hook" => cx.request(Request::Change {
                key: "hook".into(),
                change: change("../.git/hooks/pre-commit", "x"),
                warned: false,
            }),
            "note" => cx.request(Request::Change {
                key: "note".into(),
                change: change("New.md", "x"),
                warned: false,
            }),
            _ => panic!("on purpose"),
        }
    }

    fn save(&self) -> Saved {
        Saved::own(String::new()).with(Props::new().with("count", self.count))
    }
}

// The type `Seat` is named so that a change to it shows up here.
const _: fn(&Seat) -> usize = |s| s.vault.notes.len();

fn one_note(cx: &ImportCx) -> Result<Vec<Imported>, String> {
    let mut note = Imported::new("Edda");
    note.body = std::fs::read_to_string(cx.source).map_err(|e| e.to_string())?;
    note.pictures = vec![
        Picture::new("a/1.png", "Edda.png"),
        Picture::new("b.png", "Door.png"),
    ];
    Ok(vec![note])
}
