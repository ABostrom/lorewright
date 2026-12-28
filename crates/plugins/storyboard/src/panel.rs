//! The panel beside the note. On a scene it is the scene's context, or its chapter's, with a box to tick
//! for each part; on a story, the story in outline; on a thread, the scenes that are part of it.

use std::collections::BTreeSet;

use lorewright_core::Vault;
use lorewright_core::fm::as_link;
use lorewright_core::note::plain_links;
use lorewright_core::ops::Ops;
use lorewright_panel::{
    Answer, Cx, Dock, Event, Node, Panel, PanelSpec, Request, Saved, Value, badge, button, card, choice,
    column, divider, heading, icon_button, input, nothing, option, pick_note, row, scroll, space, text,
};
use lorewright_parts::{UNDO, bar, checkbox, count, page, section, undo, undone};
use lorewright_plugin::{Job, JobCx};
use serde::{Deserialize, Serialize};

use crate::context::{Context, Of, Part};
use crate::lore::{Lore, in_link};
use crate::read::{SCENE, STORY, Story, THREAD, full_text, prose, said, stories, to_settle, words};
use crate::write;

pub fn spec() -> PanelSpec {
    PanelSpec::new("storyboard.context", "Context", Dock::Right, &|_, saved| {
        Box::new(ContextPanel {
            // What another version wrote is no reason not to open.
            kept: serde_json::from_str(&saved.own).unwrap_or_default(),
            ..Default::default()
        })
    })
    .tip("The context of a scene, and a story in outline")
    .icon("book-open-text")
    .keys(&UNDO)
}

const SAVE: &str = "save-text";

pub fn save_job() -> Job {
    Job::new(SAVE, "Writes a story or a context to a file", &save)
}

/// Which text to copy or to save. Notes are by path.
#[derive(Clone, Serialize, Deserialize)]
enum Text {
    Story(String),
    /// The context of a scene, or of the chapter it is in.
    Context {
        scene: String,
        chapter: bool,
    },
}

impl Text {
    fn read(&self, vault: &Vault) -> Result<String, String> {
        let find = |rel: &str| {
            vault
                .index_of(rel)
                .ok_or("That note isn't there any more.".to_string())
        };
        Ok(match self {
            Text::Story(rel) => full_text(vault, &Story::read(vault, find(rel)?)).0,
            Text::Context { scene, chapter } => context(vault, find(scene)?, *chapter).text(vault),
        })
    }
}

fn save(cx: &JobCx, json: &str) -> Result<Answer, String> {
    let what: Text = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let file = cx.picked.first().ok_or("no file was picked")?;
    std::fs::write(file, what.read(cx.vault)?).map_err(|e| e.to_string())?;
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    Ok(Answer::new(format!("Saved {name}")))
}

pub fn context(vault: &Vault, scene: usize, chapter: bool) -> Context {
    let story = Story::of(vault, scene);
    let at = story.as_ref().and_then(|s| s.place(scene)).filter(|_| chapter);
    let of = at.map_or(Of::Scene(scene), |(c, _)| Of::Chapter(c - 1));
    Context::read(vault, story.as_ref(), of)
}

/// What the panel keeps while it is shut.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// The context of the whole chapter.
    chapter: bool,
    /// The story, thread or scene last open: it stays while its lore is read.
    note: String,
}

#[derive(Default)]
struct ContextPanel {
    kept: Kept,
    /// Lore whose sections are listed, by path.
    unfolded: BTreeSet<String>,
    /// What is being named, with what couldn't be used and why.
    naming: Option<Naming>,
    refused: Option<(String, String)>,
    /// What is saved once a file is picked.
    saving: Option<Text>,
}

#[derive(PartialEq)]
enum Naming {
    Story,
    Thread,
    /// A scene, in the chapter with this place in the story.
    Scene(Option<usize>),
    Chapter,
}

/// `1,234 words`.
pub fn many(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(d);
    }
    out
}

pub fn number(n: usize) -> Node {
    text(many(n)).small().muted()
}

/// A card's heading, with something at the end of its line.
fn head(title: &str, end: String) -> Node {
    row([text(title).style("strong").grow(), text(end).small().muted()])
}

fn boxes(rows: Vec<Node>) -> Node {
    card(rows).gap(4.)
}

impl ContextPanel {
    /// The note the panel is about: the open one if it is part of a story, or else the last that was.
    fn subject(&self, cx: &Cx) -> Option<usize> {
        let own = |i: &usize| {
            let n = &cx.vault.notes[*i];
            [STORY, THREAD, SCENE].iter().any(|t| n.is_a(t))
        };
        let open = cx.note.and_then(|n| cx.vault.index_of(&n.rel)).filter(own);
        open.or_else(|| cx.vault.index_of(&self.kept.note).filter(own))
    }

    /// The box for a new note's name.
    fn namer(&self, hint: &str) -> Node {
        let typed = self.refused.as_ref();
        row([
            input("name", typed.map_or("", |(t, _)| t))
                .prop("placeholder", hint)
                .prop("enter", true)
                .prop("focus", true)
                .prop("small", true)
                .maybe("error", typed.map(|(_, why)| why.clone()))
                .grow(),
            button("add", "Add").small().prop("enter", true),
            icon_button("stop", "x", "Cancel").small(),
        ])
    }

    // ---- A scene ----

    fn part(&self, p: &Part, fixed: bool) -> Node {
        // A plan is what the context is for: it is always there.
        let tick = match p.name {
            "Plan" => text(&p.about).grow(),
            name => {
                let label = match name {
                    "Voice" => "Voice".to_string(),
                    _ => p.about.clone(),
                };
                let tick = checkbox(format!("part:{name}"), label, p.on).disabled(fixed);
                tick.when(!p.on, Node::muted).grow()
            }
        };
        row([tick, number(words(&p.text))])
    }

    fn lore(&self, l: &Lore, fixed: bool, cx: &Cx) -> Vec<Node> {
        let n = &cx.vault.notes[l.index];
        let titled = l.sections.iter().filter(|s| !s.title.is_empty()).count();
        let on = l.sections.iter().filter(|s| s.on && !s.title.is_empty()).count();
        let unfolded = self.unfolded.contains(&n.rel);
        let (icon, tip) = match unfolded {
            true => ("chevron-down", "Hide the sections"),
            false => ("chevron-right", "Show the sections"),
        };
        let fold = icon_button(format!("fold:{}", n.rel), icon, tip)
            .small()
            .style("ghost")
            .disabled(titled == 0);
        let some = (l.on && on < titled).then(|| text(format!("{on} of {titled} sections")).small().muted());
        let hidden = (l.on && l.sections.iter().any(|s| s.on && s.hidden))
            .then(|| badge("Hidden text").tip("Part of what goes in is kept from the public"));
        let (has, all) = l.size();
        let mut rows = vec![
            row([
                fold,
                checkbox(format!("note:{}", n.rel), "", l.on).disabled(fixed),
                cx.link(n).when(!l.on, Node::muted),
            ]
            .into_iter()
            .chain(some)
            .chain(hidden)
            .chain([space().grow(), number(if l.on { has } else { all })]))
            .gap(6.),
        ];
        // What it goes without is always there to see.
        for (i, s) in l.sections.iter().enumerate() {
            let shown = unfolded || (l.on && !s.on && !l.above_off(i));
            if s.title.is_empty() || !shown {
                continue;
            }
            let key = format!("section:{}#{i}", n.rel);
            let off = fixed || !l.on || l.above_off(i);
            let tick = checkbox(key, &s.title, s.on && l.on).disabled(off);
            let hidden = s.hidden.then(|| text("Hidden").small().muted());
            rows.push(row([
                space().width(26. + 16. * s.depth as f32),
                tick.when(!s.on || !l.on, Node::muted).grow(),
            ]
            .into_iter()
            .chain(hidden)
            .chain((s.words > 0).then(|| number(s.words)))));
        }
        rows
    }

    fn scene(&self, scene: usize, cx: &Cx) -> Node {
        let v = cx.vault;
        let story = Story::of(v, scene);
        let placed = story.as_ref().is_some_and(|s| s.place(scene).is_some());
        let fixed = self.kept.chapter && placed;
        let found = context(v, scene, fixed);
        let which = choice(
            "which",
            if fixed { "chapter" } else { "scene" },
            [option("chapter", "Chapter"), option("scene", "Scene")],
        )
        .prop("small", true)
        .disabled(!placed);
        let bar = bar([
            which,
            text(format!("{} words", many(words(&found.text(v)))))
                .small()
                .muted(),
            space().grow(),
            icon_button("save", "download", "Save as file").small(),
            button("copy", "Copy").small().style("primary"),
        ]);

        let mut rows = Vec::new();
        let title = heading(3, &found.title);
        let at = story.as_ref().map(|s| {
            let home = &v.notes[s.index];
            cx.link(home)
                .prop("text", found.at.clone())
                .prop("style", "small")
        });
        rows.push(column([title].into_iter().chain(at)).gap(2.));

        let some = |names: &[&str]| -> Vec<&Part> {
            found.parts.iter().filter(|p| names.contains(&p.name)).collect()
        };
        for (title, names) in [
            ("Plan", &["Plan"][..]),
            (
                "Story so far",
                &["Earlier scenes", "Previous scene", "This scene", "Next scene"],
            ),
            ("Style", &["Voice"]),
        ] {
            let parts = some(names);
            if parts.is_empty() {
                continue;
            }
            let on = parts.iter().filter(|p| p.on).map(|p| words(&p.text)).sum();
            let mut inside = vec![head(title, format!("{} words", many(on)))];
            inside.extend(parts.into_iter().map(|p| self.part(p, fixed)));
            rows.push(boxes(inside));
        }

        let (has, all) = found.lore_words();
        let size = match has == all {
            true => format!("{} words", many(all)),
            false => format!("{} of {} words", many(has), many(all)),
        };
        let mut inside = vec![head("Lore", size)];
        inside.extend(found.lore.iter().flat_map(|l| self.lore(l, fixed, cx)));
        if found.lore.is_empty() {
            inside.push(
                text("No people, place or lore in the scene's fields.")
                    .small()
                    .muted(),
            );
        }
        if fixed {
            inside.push(text("Ticks are set scene by scene.").small().muted());
        } else {
            inside.push(row([pick_note(
                "lore",
                "Add note…",
                "Add a note to the scene's lore",
            )
            .small()]));
        }
        rows.push(boxes(inside));

        if !found.suggested.is_empty() && !fixed {
            let mut inside = vec![head("Suggested", String::new())];
            for (i, from) in &found.suggested {
                let n = &v.notes[*i];
                inside.push(row([
                    icon_button(format!("suggest:{}", n.rel), "plus", "Add to the scene's lore")
                        .small()
                        .style("ghost"),
                    cx.link(n).grow(),
                    text(format!("linked from {}", v.notes[*from].stem))
                        .small()
                        .muted()
                        .prop("lines", 1),
                ]));
            }
            rows.push(boxes(inside));
        }
        let unwritten = found.unwritten.iter().map(|u| format!("{u} has no note"));
        let open: Vec<String> = found.open.iter().cloned().chain(unwritten).collect();
        if !open.is_empty() {
            let mut inside = vec![head("To settle", String::new())];
            inside.extend(open.into_iter().map(text));
            rows.push(boxes(inside));
        }
        let key = format!("scene:{}:{fixed}", v.notes[scene].rel);
        page(bar, scroll(&key, rows).pad(12.).gap(10.).grow(), None)
    }

    // ---- A story ----

    fn story(&self, index: usize, cx: &Cx) -> Node {
        let v = cx.vault;
        let story = Story::read(v, index);
        let length = |s: &usize| words(&prose(&v.notes[*s]));
        let total: usize = story.placed().map(|p| length(&p.2)).sum();
        let bar = bar([
            text(format!("{} words", many(total))).small().muted(),
            space().grow(),
            icon_button("save", "download", "Save as file")
                .small()
                .disabled(total == 0),
            button("copy", "Copy text")
                .small()
                .style("primary")
                .disabled(total == 0),
        ]);
        let line = |s: &usize| {
            let n = &v.notes[*s];
            let link = cx.link(n).prop("text", story.name(v, *s));
            let written = match length(s) {
                0 => text("Not written").small().muted(),
                n => number(n),
            };
            let about = said(n, "summary").join(" ");
            let about = (!about.is_empty()).then(|| text(about).small().muted().prop("lines", 2));
            column([row([link.grow(), written])].into_iter().chain(about)).gap(1.)
        };
        let naming = |what: Naming, hint: &str| (self.naming == Some(what)).then(|| self.namer(hint));
        let add = |key: String| icon_button(key, "plus", "Add scene").small().style("ghost");

        let home = &v.notes[index];
        let mut rows = vec![heading(3, &home.stem)];
        for (i, c) in story.chapters.iter().enumerate() {
            let title = text(format!("{}. {}", i + 1, c.title)).style("strong");
            let mut inside = vec![row([title.grow(), add(format!("add-scene:{i}"))])];
            inside.extend(c.scenes.iter().map(line));
            inside.extend(naming(Naming::Scene(Some(i)), "Scene name"));
            rows.push(boxes(inside));
        }
        let naming_loose = naming(Naming::Scene(None), "Scene name");
        if !story.loose.is_empty() || naming_loose.is_some() {
            let mut inside = vec![text("No chapter").style("strong")];
            inside.extend(story.loose.iter().map(line));
            inside.extend(naming_loose);
            rows.push(boxes(inside));
        }
        rows.extend(naming(Naming::Chapter, "Chapter name"));
        rows.push(
            row([
                button("new-chapter", "Add chapter").small().icon("plus"),
                button("add-scene:", "Add scene").small().icon("plus"),
            ])
            .prop("wrap", true),
        );
        rows.push(section("Threads"));
        for t in &story.threads {
            let theirs = self.of_thread(&story, *t, v).len();
            rows.push(row([
                cx.link(&v.notes[*t]).grow(),
                text(count(theirs, "scene")).small().muted(),
            ]));
        }
        rows.extend(naming(Naming::Thread, "Thread name"));
        rows.push(row([button("new-thread", "Add thread").small().icon("plus")]));
        let open = to_settle(v, &story);
        if !open.is_empty() {
            rows.push(section("To settle"));
            for (s, what) in open {
                rows.push(divider());
                rows.push(text(what));
                rows.push(cx.link(&v.notes[s]).prop("style", "small"));
            }
        }
        page(
            bar,
            scroll(&format!("story:{}", home.rel), rows)
                .pad(12.)
                .gap(8.)
                .grow(),
            None,
        )
    }

    fn of_thread(&self, story: &Story, thread: usize, vault: &Vault) -> Vec<usize> {
        let mut all = story.scenes();
        all.retain(|s| vault.linked(*s, "threads").contains(&thread));
        all
    }

    fn thread(&self, index: usize, cx: &Cx) -> Node {
        let v = cx.vault;
        let n = &v.notes[index];
        let mut rows = vec![heading(3, &n.stem)];
        let about = said(n, "summary").join(" ");
        rows.extend((!about.is_empty()).then(|| text(about).muted()));
        let Some(story) = Story::of(v, index) else {
            rows.push(nothing("This thread's story field names no story."));
            return scroll(&format!("thread:{}", n.rel), rows).pad(12.).gap(8.).grow();
        };
        rows.push(cx.link(&v.notes[story.index]).prop("style", "small"));
        rows.push(section("Scenes"));
        let theirs = self.of_thread(&story, index, v);
        if theirs.is_empty() {
            rows.push(text("None").muted());
        }
        for s in theirs {
            rows.push(cx.link(&v.notes[s]).prop("text", story.name(v, s)));
            let about = said(&v.notes[s], "summary").join(" ");
            rows.extend((!about.is_empty()).then(|| text(about).small().muted()));
        }
        scroll(&format!("thread:{}", n.rel), rows).pad(12.).gap(8.).grow()
    }

    fn list(&self, cx: &Cx) -> Node {
        let v = cx.vault;
        let all = stories(v);
        let mut rows = vec![heading(3, "Stories")];
        if all.is_empty() {
            rows.push(text("No stories yet.").muted());
        }
        for i in all {
            let scenes = Story::read(v, i).scenes().len();
            rows.push(row([
                cx.link(&v.notes[i]).grow(),
                text(count(scenes, "scene")).small().muted(),
            ]));
        }
        rows.extend((self.naming == Some(Naming::Story)).then(|| self.namer("Story name")));
        rows.push(row([button("new-story", "New story").small().icon("plus")]));
        scroll("stories", rows).pad(12.).gap(8.).grow()
    }

    // ---- What is done ----

    fn change(&mut self, cx: &mut Cx, label: &str, f: impl FnOnce(&mut Ops) -> Result<(), String>) {
        if let Err(why) = cx.change_here("change", label, f) {
            cx.say_error(why);
        }
    }

    /// A box was ticked, or not.
    fn tick(&mut self, key: &str, on: bool, cx: &mut Cx) {
        let v = cx.vault;
        let Some(scene) = self.subject(cx).filter(|i| v.notes[*i].is_a(SCENE)) else {
            return cx.same();
        };
        let (what, of) = key.split_once(':').unwrap_or((key, ""));
        let name = |rel: &str| v.index_of(rel).map(|i| (i, v.link_to(i)));
        let named = match what {
            "part" => Some(of.to_string()),
            "note" => name(of).map(|(_, n)| as_link(&n)),
            _ => of.rsplit_once('#').and_then(|(rel, k)| {
                let (i, n) = name(rel)?;
                let k: usize = k.parse().ok()?;
                let found = context(v, scene, false);
                let lore = found.lore.iter().find(|l| l.index == i)?;
                Some(as_link(&format!("{n}#{}", in_link(&lore.sections.get(k)?.title))))
            }),
        };
        let Some(named) = named else { return cx.same() };
        let label = format!(
            "context {} {}",
            if on { "with" } else { "without" },
            plain_links(&named)
        );
        self.change(cx, &label, |ops| write::leave_out(ops, scene, &named, !on));
    }

    fn add_lore(&mut self, rel: &str, cx: &mut Cx) {
        let v = cx.vault;
        let scene = self.subject(cx).filter(|i| v.notes[*i].is_a(SCENE));
        let (Some(scene), Some(note)) = (scene, v.index_of(rel)) else {
            return cx.same();
        };
        let label = format!("lore: {}", v.notes[note].stem);
        self.change(cx, &label, |ops| write::add_lore(ops, scene, note));
    }

    /// A new note's name was typed.
    fn named(&mut self, name: &str, cx: &mut Cx) {
        self.refused = None;
        let Some(what) = self.naming.as_ref().filter(|_| !name.trim().is_empty()) else {
            return;
        };
        let label = format!("new: {}", name.trim());
        let story = self.subject(cx).map(|i| Story::read(cx.vault, i));
        let gone = || "That story isn't there any more.".to_string();
        let done = match what {
            // This one is opened: it has a premise and a voice to write.
            Naming::Story => cx.change("change", &label, |ops| write::new_story(ops, name).map(|_| ())),
            Naming::Thread => cx.change_here("change", &label, |ops| {
                write::new_thread(ops, &story.ok_or_else(gone)?, name).map(|_| ())
            }),
            Naming::Scene(at) => cx.change_here("change", &label, |ops| {
                let story = story.ok_or_else(gone)?;
                let to = at.map_or(write::Listed::Nowhere, write::Listed::Chapter);
                write::new_scene(ops, &story, name, to).map(|_| ())
            }),
            Naming::Chapter => cx.change_here("change", &label, |ops| {
                write::new_chapter(ops, &story.ok_or_else(gone)?, name)
            }),
        };
        match done {
            Ok(()) => self.naming = None,
            Err(why) => self.refused = Some((name.into(), why)),
        }
    }

    /// The text that Copy and Save as file are about, and what a file of it is called.
    fn text(&self, cx: &Cx) -> Option<(Text, String)> {
        let n = &cx.vault.notes[self.subject(cx)?];
        if n.is_a(SCENE) {
            let chapter = self.kept.chapter;
            let what = Text::Context {
                scene: n.rel.clone(),
                chapter,
            };
            return Some((what, format!("Context - {}.md", n.stem)));
        }
        Some((Text::Story(n.rel.clone()), format!("{}.md", n.stem)))
    }

    fn clicked(&mut self, key: &str, cx: &mut Cx) {
        let mut naming = |what| (self.naming, self.refused) = (Some(what), None);
        match key.split_once(':').unwrap_or((key, "")) {
            ("new-story", _) => naming(Naming::Story),
            ("new-thread", _) => naming(Naming::Thread),
            ("new-chapter", _) => naming(Naming::Chapter),
            ("add-scene", at) => naming(Naming::Scene(at.parse().ok())),
            ("stop", _) => (self.naming, self.refused) = (None, None),
            // Its input has sent the text already.
            ("add", _) => {}
            ("fold", rel) => {
                if !self.unfolded.remove(rel) {
                    self.unfolded.insert(rel.into());
                }
            }
            ("suggest", rel) => self.add_lore(rel, cx),
            ("copy", _) => {
                let Some((what, _)) = self.text(cx) else { return };
                match what.read(cx.vault) {
                    Ok(text) => {
                        cx.say(format!("Copied {} words", many(words(&text))));
                        cx.copy(text);
                    }
                    Err(why) => cx.say_error(why),
                }
            }
            ("save", _) => {
                let Some((what, name)) = self.text(cx) else { return };
                self.saving = Some(what);
                cx.request(Request::Pick {
                    key: "file".into(),
                    save: true,
                    folder: false,
                    name,
                });
            }
            _ => cx.same(),
        }
    }

    /// Remember the note that is open, if the panel has something on it.
    fn follow(&mut self, cx: &Cx) {
        let was = self.kept.note.clone();
        if let Some(i) = self.subject(cx) {
            self.kept.note = cx.vault.notes[i].rel.clone();
        }
        if was != self.kept.note {
            (self.naming, self.refused) = (None, None);
        }
    }
}

impl Panel for ContextPanel {
    fn view(&mut self, cx: &Cx) -> Node {
        let Some(i) = self.subject(cx) else {
            return self.list(cx);
        };
        let n = &cx.vault.notes[i];
        if n.is_a(SCENE) {
            self.scene(i, cx)
        } else if n.is_a(STORY) {
            self.story(i, cx)
        } else {
            self.thread(i, cx)
        }
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        match event {
            Event::Started | Event::NoteOpened => self.follow(cx),
            Event::VaultChanged | Event::SettingsChanged => {}
            Event::Clicked(click) => self.clicked(&click.key, cx),
            Event::Command { name, .. } if name == "undo" => undo(cx),
            Event::Changed { key, value, .. } => match (key.as_str(), value) {
                ("which", Value::Text(which)) => self.kept.chapter = which == "chapter",
                ("name", Value::Text(name)) => self.named(&name, cx),
                ("lore", Value::Text(rel)) => self.add_lore(&rel, cx),
                (key, Value::Flag(on)) => self.tick(key, on, cx),
                _ => cx.same(),
            },
            Event::Done { key, result, .. } => match (key.as_str(), result) {
                ("undo", Ok(a)) => undone(cx, &a),
                ("file", Ok(a)) => {
                    if let Some(what) = self.saving.take() {
                        cx.start_with("saved", SAVE, &what, vec![a.line]);
                    }
                }
                ("saved", Ok(a)) => cx.say(a.line),
                (_, Err(why)) => cx.say_error(why),
                _ => cx.same(),
            },
            _ => cx.same(),
        }
    }

    fn save(&self) -> Saved {
        Saved::own(serde_json::to_string(&self.kept).unwrap_or_default())
    }
}
