//! The board: a story's chapters across, its threads or its people down, and each scene as a card where
//! the two meet. Beside it is the scene or the thread chosen, to be filled in there.

use lorewright_core::Vault;
use lorewright_core::fm::as_link;
use lorewright_core::note::plain_links;
use lorewright_core::ops::Ops;
use lorewright_panel::{
    Click, Cx, Dock, Event, Node, Panel, PanelSpec, Props, Saved, Value, badge, button, choice, column,
    divider, icon_button, input, menu, nothing, option, pick_note, row, scroll, select, space, text,
};
use lorewright_parts::{
    Narrow, UNDO, bar, beside, checkbox, count, foot, head, in_new_tab, open_note, open_options, page,
    section, side, undo, undone,
};
use serde::{Deserialize, Serialize};

use crate::panel::{context, many};
use crate::read::{SCENE, STORY, Story, THREAD, prose, said, stories, words};
use crate::write::{self, Listed, To};

pub fn spec() -> PanelSpec {
    PanelSpec::new("storyboard.board", "Storyboard", Dock::Centre, &|_, saved| {
        Box::new(BoardPanel {
            kept: serde_json::from_str(&saved.own).unwrap_or_default(),
            ..Default::default()
        })
    })
    .tip("A story's scenes by chapter, and by thread or person")
    .icon("layout-grid")
    .keys(&UNDO)
}

/// How wide the names of the rows are, and a chapter.
const NAMES: f32 = 150.;
const CHAPTER: f32 = 185.;

/// The threads' colours, in order, and round again.
const HUES: [&str; 7] = [
    "accent", "#5B8DEF", "#5FB36B", "#A872D8", "#D9A21B", "#3FB6B2", "#D86A8A",
];

/// What the panel keeps while it is shut.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// By path.
    story: String,
    /// People down the side, rather than threads.
    people: bool,
}

#[derive(Default)]
struct BoardPanel {
    kept: Kept,
    narrow: Narrow,
    /// The scene or the thread beside the board, by path.
    open: Option<String>,
    naming: Option<Naming>,
    refused: Option<(String, String)>,
    /// What is being typed in a field, by the box's key: shown as it was typed, and saved at a pause.
    draft: Option<(String, String)>,
}

/// How long a pause in typing is before what was typed is saved.
const PAUSE: std::time::Duration = std::time::Duration::from_millis(1500);

#[derive(Clone, PartialEq)]
enum Naming {
    Story,
    Thread,
    Chapter,
    Rename(usize),
    /// A scene, in a column and in the row of a note.
    Scene(usize, String),
}

/// A row: a thread or a person, or none for the scenes with neither.
type Row = Option<usize>;

impl BoardPanel {
    fn story(&self, vault: &Vault) -> Option<Story> {
        let kept = vault.index_of(&self.kept.story);
        let kept = kept.filter(|i| vault.notes[*i].is_a(STORY));
        let index = kept.or_else(|| stories(vault).first().copied())?;
        Some(Story::read(vault, index))
    }

    fn rel(vault: &Vault, row: Row) -> &str {
        row.map_or("", |i| vault.notes[i].rel.as_str())
    }

    /// The people of a scene, whoever it is told through first.
    fn people(vault: &Vault, scene: usize) -> Vec<usize> {
        let mut all = vault.linked(scene, "point_of_view");
        for p in vault.linked(scene, "people") {
            if !all.contains(&p) {
                all.push(p);
            }
        }
        all
    }

    /// What a scene is in, on this board: the first is its own row, the others only mention it.
    fn rows_of(&self, vault: &Vault, scene: usize) -> Vec<usize> {
        match self.kept.people {
            true => Self::people(vault, scene),
            false => vault.linked(scene, "threads"),
        }
    }

    fn rows(&self, vault: &Vault, story: &Story) -> Vec<Row> {
        let scenes = story.scenes();
        let mut rows: Vec<Row> = match self.kept.people {
            false => story.threads.iter().map(|t| Some(*t)).collect(),
            // In the order the story meets them.
            true => {
                let mut met = Vec::new();
                for p in scenes.iter().flat_map(|s| Self::people(vault, *s)) {
                    if !met.contains(&Some(p)) {
                        met.push(Some(p));
                    }
                }
                met
            }
        };
        let adrift = scenes.iter().any(|s| self.rows_of(vault, *s).is_empty());
        let naming = matches!(&self.naming, Some(Naming::Scene(_, row)) if row.is_empty());
        if adrift || naming || rows.is_empty() {
            rows.push(None);
        }
        rows
    }

    fn namer(&self, hint: &str, was: &str) -> Node {
        let typed = self.refused.as_ref();
        row([
            input("name", typed.map_or(was, |(t, _)| t))
                .prop("placeholder", hint)
                .prop("enter", true)
                .prop("focus", true)
                .prop("small", true)
                .maybe("error", typed.map(|(_, why)| why.clone()))
                .grow(),
            icon_button("stop", "x", "Cancel").small().style("ghost"),
        ])
        .gap(4.)
    }

    fn bar(&self, vault: &Vault, story: &Story) -> Node {
        let all = stories(vault);
        let mut names: Vec<Node> = (all.iter())
            .map(|i| option(&vault.notes[*i].rel, &vault.notes[*i].stem))
            .collect();
        names.push(option("+", "New story…"));
        let now = &vault.notes[story.index].rel;
        let view = if self.kept.people { "people" } else { "threads" };
        bar([
            select("story", now, names).prop("small", true),
            choice(
                "view",
                view,
                [option("threads", "Threads"), option("people", "People")],
            )
            .prop("small", true),
            self.narrow.view("query", "date == 212"),
            button("new-thread", "Add thread").small().icon("plus"),
            button("new-chapter", "Add chapter").small().icon("plus"),
            button("new-scene", "Add scene")
                .small()
                .icon("plus")
                .style("primary"),
        ])
    }

    /// The top of a chapter, or of the scenes in none.
    fn chapter(&self, story: &Story, at: usize) -> Node {
        let cell = |rows: Vec<Node>| {
            column(rows)
                .key(format!("chapter:{at}"))
                .prop("accept", vec!["note".to_string()])
                .background("surface")
                .width(CHAPTER)
                .pad(8.)
                .gap(2.)
        };
        let Some(i) = at.checked_sub(1) else {
            return cell(vec![
                text("No chapter").style("strong"),
                text(count(story.loose.len(), "scene")).small().muted(),
            ]);
        };
        let c = &story.chapters[i];
        if self.naming == Some(Naming::Rename(i)) {
            return cell(vec![self.namer("Chapter name", &c.title)]);
        }
        let last = i + 1 == story.chapters.len();
        let more = menu(
            format!("chapter-menu:{i}"),
            "",
            [
                option("scene", "Add scene"),
                divider(),
                option("rename", "Rename…"),
                option("left", "Move left").disabled(i == 0),
                option("right", "Move right").disabled(last),
                divider(),
                option("remove", "Remove chapter").prop("danger", true),
            ],
        )
        .icon("ellipsis")
        .style("ghost")
        .small()
        .tip("More");
        cell(vec![
            row([
                text(format!("{at}. {}", c.title))
                    .style("strong")
                    .prop("lines", 2)
                    .grow(),
                more,
            ])
            .align("start"),
            text(count(c.scenes.len(), "scene")).small().muted(),
        ])
    }

    /// The name of a row, with what it is about, and where a thread that ends early was last seen.
    fn name(&self, vault: &Vault, story: &Story, row_: Row, hue: &str) -> Node {
        let Some(i) = row_ else {
            let none = if self.kept.people {
                "No people"
            } else {
                "No thread"
            };
            let name = column([text(none).muted()]).pad(8.).width(NAMES);
            return name.background("surface");
        };
        let n = &vault.notes[i];
        let mut rows = vec![text(&n.stem).style("strong")];
        if !self.kept.people {
            let about = said(n, "summary").join(" ");
            rows.extend((!about.is_empty()).then(|| text(about).small().muted().prop("lines", 4)));
        }
        let theirs = story
            .placed()
            .filter(|(_, _, s)| self.rows_of(vault, *s).contains(&i));
        match theirs.map(|p| p.0).max() {
            Some(last) if last < story.chapters.len() && !self.kept.people => {
                // One chapter without it is no reason to look twice.
                let long = last + 1 < story.chapters.len();
                let said = text(format!("Last seen in chapter {last}")).small();
                rows.push(said.colour(if long { "warning" } else { "muted" }));
            }
            _ => {}
        }
        let chosen = self.open.as_deref() == Some(n.rel.as_str());
        row([
            column([]).width(3.).background(hue),
            column(rows).gap(2.).pad(8.).grow(),
        ])
        .key(format!("row:{}", n.rel))
        .prop("clicks", true)
        .align("stretch")
        .gap(0.)
        .background(if chosen { "hover" } else { "surface" })
        .width(NAMES)
        .when(!self.kept.people, |r| r.child(thread_menu(story, i, &n.rel)))
    }

    fn card(&self, vault: &Vault, story: &Story, scene: usize, own: bool, hue: &str, at: &str) -> Node {
        let n = &vault.notes[scene];
        let chosen = self.open.as_deref() == Some(n.rel.as_str());
        let place = story.place(scene).map(|(c, s)| format!("{c}.{s}"));
        let number = place.map(|p| text(p).muted());
        // A scene is on the board once for each row it is in.
        let key = format!("card:{at}:{}", n.rel);
        if !own {
            let name = match story.place(scene) {
                Some(_) => story.name(vault, scene),
                None => n.stem.clone(),
            };
            return column([text(name)
                .small()
                .colour(if chosen { "accent" } else { "muted" })
                .prop("lines", 2)])
            .key(key)
            .prop("clicks", true)
            .prop("drag", format!("note:{}", n.rel))
            .prop("border", if chosen { "accent" } else { "border" })
            .prop("rounded", 4)
            .prop("pad-x", 8)
            .prop("pad-y", 4)
            .tip(if self.kept.people {
                "Also in this scene"
            } else {
                "This scene's main thread is another"
            });
        }
        let name = text(&n.stem).style("strong").prop("lines", 3).grow();
        let about = said(n, "summary").join(" ");
        let about = (!about.is_empty()).then(|| text(about).small().muted().prop("lines", 4));
        let open = said(n, "to_settle").len();
        let open = (open > 0).then(|| badge(format!("{open} to settle")).colour("warning"));
        let written = words(&prose(n));
        let written = (written > 0).then(|| text(format!("{} words", many(written))).small().muted());
        let mut last: Vec<Node> = open.into_iter().chain(written).collect();
        let last = (!last.is_empty()).then(|| row(std::mem::take(&mut last)).prop("wrap", true).gap(6.));
        let title = row(number.into_iter().chain([name])).align("start").gap(6.);
        let face = column([title].into_iter().chain(about).chain(last))
            .gap(3.)
            .pad(7.)
            .grow();
        row([column([]).width(3.).background(hue), face])
            .key(key.clone())
            .prop("clicks", true)
            .prop("drag", format!("note:{}", n.rel))
            .prop("accept", vec!["note".to_string()])
            .prop("border", if chosen { "accent" } else { "border" })
            .prop("rounded", 4)
            .background("surface")
            .align("stretch")
            .gap(0.)
            .child(scene_menu(&format!("menu:{key}"), story, scene))
    }

    fn cell(&self, vault: &Vault, story: &Story, r: Row, at: usize, hue: &str, fits: &[usize]) -> Node {
        let scenes: &[usize] = match at.checked_sub(1) {
            Some(c) => &story.chapters[c].scenes,
            None => &story.loose,
        };
        let row_key = Self::rel(vault, r);
        let mut cards = Vec::new();
        for s in scenes.iter().filter(|s| fits.contains(s)) {
            let rows = self.rows_of(vault, *s);
            let own = match r {
                Some(i) if !rows.contains(&i) => continue,
                None if !rows.is_empty() => continue,
                // Whoever is in a scene is in it as much as the others.
                Some(i) => self.kept.people || rows[0] == i,
                None => true,
            };
            cards.push(self.card(vault, story, *s, own, hue, row_key));
        }
        if self.naming == Some(Naming::Scene(at, row_key.into())) {
            cards.push(self.namer("Scene name", ""));
        }
        let add = Node::new("context-menu")
            .key(format!("cell-menu:{at}:{row_key}"))
            .child(option("add", "Add scene"));
        column(cards)
            .key(format!("cell:{at}:{row_key}"))
            .prop("accept", vec!["note".to_string()])
            .width(CHAPTER)
            .prop("min-height", 56)
            .pad(8.)
            .gap(8.)
            .child(add)
    }

    fn grid(&self, vault: &Vault, story: &Story, fits: &[usize]) -> Node {
        let line = || divider().prop("axis", "y");
        let across = |first: Node, rest: Vec<Node>| {
            // The names stay in view, with the line beside them.
            let first = row([first, line()]).align("stretch").gap(0.).prop("hold", "left");
            let last = rest.len() - 1;
            let rest = rest.into_iter().enumerate();
            let rest = rest.flat_map(|(i, c)| [Some(c), (i < last).then(line)]).flatten();
            row([first].into_iter().chain(rest)).align("stretch").gap(0.)
        };
        let columns = 0..=story.chapters.len();
        let title = if self.kept.people { "People" } else { "Threads" };
        let corner = column([text(title).style("strong")])
            .background("surface")
            .width(NAMES)
            .pad(8.);
        let tops = columns.clone().map(|c| self.chapter(story, c)).collect();
        let top = column([across(corner, tops), divider()]).gap(0.);
        let mut lines = vec![top.background("surface").prop("hold", "top")];
        for (k, r) in self.rows(vault, story).into_iter().enumerate() {
            let hue = r.map_or("border", |_| HUES[k % HUES.len()]);
            let cells = columns
                .clone()
                .map(|c| self.cell(vault, story, r, c, hue, fits))
                .collect();
            lines.extend((k > 0).then(divider));
            lines.push(across(self.name(vault, story, r, hue), cells));
        }
        let wide = NAMES + (CHAPTER + 1.) * (story.chapters.len() + 1) as f32;
        let table = column(lines)
            .gap(0.)
            .width(wide)
            .prop("border", "border")
            .prop("rounded", 6);
        scroll(&format!("grid:{}", vault.notes[story.index].rel), [table])
            .prop("axis", "both")
            .pad(12.)
            .grow()
    }

    // ---- Beside it ----

    fn beside(&self, story: &Story, cx: &Cx) -> Option<Node> {
        let i = cx.vault.index_of(self.open.as_deref()?)?;
        let n = &cx.vault.notes[i];
        let rows = if n.is_a(SCENE) {
            self.scene(story, i, cx)
        } else {
            self.thread(story, i, cx)
        };
        Some(side(&n.rel, rows).width(330.))
    }

    fn thread(&self, story: &Story, i: usize, cx: &Cx) -> Vec<Node> {
        let v = cx.vault;
        let n = &v.notes[i];
        let mut rows = vec![head(&n.stem, [open_note(&n.rel)])];
        if n.is_a(THREAD) {
            rows.push(section("Summary"));
            rows.push(self.field(v, i, "summary", "What the reader is following"));
            rows.push(section("About"));
            rows.extend(links(cx, i, "about", "Add note…", &[]));
        }
        rows.push(section("Scenes"));
        for s in story.scenes() {
            if v.linked(s, "threads").contains(&i) || Self::people(v, s).contains(&i) {
                rows.push(show(story.name(v, s), &v.notes[s].rel));
            }
        }
        rows
    }

    fn scene(&self, story: &Story, i: usize, cx: &Cx) -> Vec<Node> {
        let v = cx.vault;
        let n = &v.notes[i];
        let at = story.place(i);
        let place = match at {
            Some((c, s)) => format!("Scene {c}.{s} in {}", story.chapters[c - 1].title),
            None => "In no chapter".into(),
        };
        let mut rows = vec![head(&n.stem, [open_note(&n.rel)]), text(place).small().muted()];
        for (name, label, hint) in [
            ("summary", "Summary", "What happens"),
            ("question", "Question", "What the reader is waiting to learn"),
            ("turn", "Turn", "What has changed by the end"),
        ] {
            rows.push(section(label));
            rows.push(self.field(v, i, name, hint));
        }
        rows.push(section("Threads"));
        let theirs = v.linked(i, "threads");
        for t in &story.threads {
            let place = theirs.iter().position(|x| x == t);
            let main = (place == Some(0) && theirs.len() > 1).then(|| text("Main").small().muted());
            let name = &v.notes[*t];
            let tick = checkbox(format!("thread:{}", name.rel), &name.stem, place.is_some());
            rows.push(row([tick.grow()].into_iter().chain(main)));
        }
        if story.threads.is_empty() {
            rows.push(text("The story has none yet.").small().muted());
        }
        rows.push(section("People"));
        rows.extend(links(cx, i, "people", "Add person…", &[]));
        rows.push(section("Point of view"));
        rows.extend(links(cx, i, "point_of_view", "Choose…", &[]));
        rows.push(section("Place"));
        rows.extend(links(cx, i, "place", "Choose…", &[]));
        rows.push(section("Date"));
        rows.push(
            self.field(v, i, "date", "When it happens in the world")
                .prop("mode", "text")
                .small(),
        );
        rows.push(section("Caused by"));
        rows.extend(links(cx, i, "caused_by", "Add scene…", &[SCENE]));
        let after = story.scenes().into_iter();
        let after: Vec<usize> = after.filter(|s| v.linked(*s, "caused_by").contains(&i)).collect();
        if !after.is_empty() {
            rows.push(section("Leads to"));
            rows.extend(after.iter().map(|s| show(story.name(v, *s), &v.notes[*s].rel)));
        }
        for (name, label, hint) in [
            (
                "hold_back",
                "Hold back",
                "What it must not give away, one on a line",
            ),
            (
                "to_settle",
                "To settle",
                "What the lore doesn't say yet, one on a line",
            ),
        ] {
            rows.push(section(label));
            rows.push(self.field(v, i, name, hint));
        }
        rows.push(section("Lore"));
        rows.extend(links(cx, i, "lore", "Add note…", &[]));
        let size = words(&context(v, i, false).text(v));
        rows.push(divider());
        rows.push(row([
            button("copy", "Copy context").small().style("primary"),
            text(format!("{} words", many(size))).small().muted(),
        ]));
        rows
    }

    /// A box for a field of the note beside the board. Its key has the note: what was typed in it is sent as
    /// one leaves it, when another may be beside the board already.
    fn field(&self, vault: &Vault, note: usize, name: &str, hint: &str) -> Node {
        let n = &vault.notes[note];
        let key = format!("{name}:{}", n.rel);
        let typed = self.draft.as_ref().filter(|(k, _)| *k == key);
        let saved = || {
            let some = n.values(name).into_iter().filter(|v| !v.trim().is_empty());
            some.collect::<Vec<_>>().join("\n")
        };
        input(
            format!("field:{key}"),
            typed.map_or_else(saved, |(_, t)| t.clone()),
        )
        .prop("placeholder", hint)
        .prop("mode", "lines")
        .prop("live", true)
    }

    fn foot(&self, vault: &Vault, story: &Story, shown: usize) -> Node {
        let scenes = story.scenes();
        let written: usize = story.placed().map(|p| words(&prose(&vault.notes[p.2]))).sum();
        let open: usize = (scenes.iter())
            .map(|s| said(&vault.notes[*s], "to_settle").len())
            .sum();
        let mut said = vec![
            count(story.chapters.len(), "chapter"),
            count(scenes.len(), "scene"),
            count(story.threads.len(), "thread"),
            format!("{} words written", many(written)),
        ];
        if open > 0 {
            said.push(format!("{open} to settle"));
        }
        if shown < scenes.len() {
            said.push(format!("{shown} shown"));
        }
        let hint = match self.kept.people {
            true => "Drag a scene to another chapter, or onto a scene to go before it",
            false => "Drag a scene to another chapter or thread, or onto a scene to go before it",
        };
        foot([
            text(said.join(" · ")).small().muted(),
            space().grow(),
            text(hint).small().muted(),
        ])
    }

    // ---- What is done ----

    fn change(&mut self, cx: &mut Cx, label: &str, f: impl FnOnce(&mut Ops) -> Result<(), String>) {
        if let Err(why) = cx.change_here("change", label, f) {
            cx.say_error(why);
        }
    }

    fn named(&mut self, name: &str, cx: &mut Cx) {
        self.refused = None;
        let Some(what) = self.naming.clone().filter(|_| !name.trim().is_empty()) else {
            return;
        };
        let v = cx.vault;
        let story = self.story(v);
        let gone = || "That story isn't there any more.".to_string();
        let mut made = None;
        let label = format!("new: {}", name.trim());
        let done = cx.change_here("change", &label, |ops| {
            if what == Naming::Story {
                made = Some(write::new_story(ops, name)?);
                return Ok(());
            }
            let story = story.ok_or_else(gone)?;
            match &what {
                Naming::Story => {}
                Naming::Thread => made = Some(write::new_thread(ops, &story, name)?),
                Naming::Chapter => write::new_chapter(ops, &story, name)?,
                Naming::Rename(i) => write::rename_chapter(ops, &story, *i, name)?,
                Naming::Scene(at, row) => {
                    let to = at.checked_sub(1).map_or(Listed::Nowhere, Listed::Chapter);
                    let scene = write::new_scene(ops, &story, name, to)?;
                    if let Some(r) = v.index_of(row) {
                        let field = if self.kept.people { "people" } else { "threads" };
                        ops.set(&scene, field, [as_link(&v.link_to(r))])?;
                    }
                    made = Some(scene);
                }
            }
            Ok(())
        });
        match done {
            Ok(()) if what == Naming::Story => {
                self.naming = None;
                self.kept.story = made.unwrap_or_default();
            }
            Ok(()) => {
                self.naming = None;
                self.open = made.or(self.open.take());
            }
            Err(why) => self.refused = Some((name.into(), why)),
        }
    }

    fn dropped(&mut self, on: &str, what: &str, cx: &mut Cx) {
        let v = cx.vault;
        let Some(story) = self.story(v) else { return };
        let Some(scene) = v.index_of(what).filter(|i| story.scenes().contains(i)) else {
            return cx.say_error("Only the story's own scenes go on the board.");
        };
        let mut parts = on.splitn(3, ':');
        let (kind, first, rest) = (
            parts.next().unwrap_or_default(),
            parts.next().unwrap_or_default(),
            parts.next().unwrap_or_default(),
        );
        let end = |at: &str| {
            let at: usize = at.parse().unwrap_or(0);
            let now = story.place(scene).map_or(0, |p| p.0);
            // In a chapter it is in already, it stays where it is.
            (at != now).then(|| at.checked_sub(1).map_or(To::Nowhere, To::End))
        };
        let (to, row) = match kind {
            "chapter" => (end(first), None),
            "cell" => (end(first), Some(v.index_of(rest))),
            "card" => match v.index_of(rest) {
                Some(other) if other != scene => {
                    let to = match story.place(other) {
                        Some(_) => To::Before(other),
                        None => To::Nowhere,
                    };
                    (Some(to), Some(v.index_of(first)))
                }
                _ => return cx.same(),
            },
            _ => return cx.same(),
        };
        let people = self.kept.people;
        let label = format!("move {}", v.notes[scene].stem);
        self.change(cx, &label, |ops| {
            if let Some(to) = to {
                write::move_scene(ops, &story, scene, to)?;
            }
            match row {
                Some(Some(p)) if people => {
                    let there = Self::people(v, scene).contains(&p);
                    match there {
                        true => Ok(()),
                        false => ops.add(&v.notes[scene].rel, "people", &[as_link(&v.link_to(p))]),
                    }
                }
                Some(thread) if !people => write::main_thread(ops, scene, thread),
                _ => Ok(()),
            }
        });
    }

    /// Something in the menu of a scene or a chapter.
    fn picked(&mut self, key: &str, what: &str, cx: &mut Cx) {
        let v = cx.vault;
        let Some(story) = self.story(v) else { return };
        if let Some(i) = key
            .strip_prefix("chapter-menu:")
            .and_then(|i| i.parse::<usize>().ok())
        {
            if i >= story.chapters.len() {
                return;
            }
            let label = format!("{what} chapter {}", story.chapters[i].title);
            match what {
                "scene" => self.start(Naming::Scene(i + 1, String::new())),
                "rename" => self.start(Naming::Rename(i)),
                "remove" => self.change(cx, &label, |ops| write::remove_chapter(ops, &story, i)),
                "right" => self.change(cx, &label, |ops| write::swap_chapters(ops, &story, i)),
                "left" if i > 0 => self.change(cx, &label, |ops| write::swap_chapters(ops, &story, i - 1)),
                _ => cx.same(),
            }
            return;
        }
        if let Some((at, row)) = key.strip_prefix("cell-menu:").and_then(|k| k.split_once(':')) {
            return self.start(Naming::Scene(at.parse().unwrap_or(0), row.into()));
        }
        if let Some(rel) = key.strip_prefix("thread-menu:") {
            let Some(at) = story.threads.iter().position(|t| v.notes[*t].rel == rel) else {
                return;
            };
            let to = match what {
                "up" => at.saturating_sub(1),
                "down" => (at + 1).min(story.threads.len() - 1),
                "open" | "tab" => return cx.open_as(rel, what == "tab", what == "open"),
                _ => return cx.ask(what, Props::new().with("note", rel)),
            };
            let mut order = story.threads.clone();
            order.swap(at, to);
            return self.change(cx, "order of threads", |ops| {
                write::order_threads(ops, &story, &order, None)
            });
        }
        // `menu:card:<row>:<scene>`
        let Some(rel) = key.splitn(4, ':').nth(3) else {
            return cx.same();
        };
        match what.split_once(':').unwrap_or((what, "")) {
            (how @ ("open" | "tab"), _) => cx.open_as(rel, how == "tab", how == "open"),
            ("to", at) => self.dropped(&format!("chapter:{at}"), rel, cx),
            (what @ ("rename" | "delete"), _) => cx.ask(what, Props::new().with("note", rel)),
            _ => cx.same(),
        }
    }

    fn start(&mut self, what: Naming) {
        (self.naming, self.refused) = (Some(what), None);
    }

    fn clicked(&mut self, click: &Click, cx: &mut Cx) {
        let key = click.key.as_str();
        match key.split_once(':').unwrap_or((key, "")) {
            ("new-story", _) => self.start(Naming::Story),
            ("new-thread", _) => {
                self.kept.people = false;
                self.start(Naming::Thread);
            }
            ("new-chapter", _) => self.start(Naming::Chapter),
            ("new-scene", _) => self.start(Naming::Scene(0, String::new())),
            ("stop", _) => (self.naming, self.refused) = (None, None),
            ("shut", _) => self.open = None,
            ("card", rest) => {
                let rel = rest.split_once(':').map_or(rest, |(_, rel)| rel);
                match (in_new_tab(click), click.count) {
                    (true, _) => cx.open_as(rel, true, false),
                    (_, 2) => cx.open_as(rel, false, true),
                    _ => self.open = Some(rel.into()),
                }
            }
            ("row" | "show", rel) => self.open = Some(rel.into()),
            ("open", rel) => cx.open_as(rel, false, true),
            ("drop", rest) => {
                let Some((field, k)) = rest.split_once(':') else {
                    return;
                };
                let Some(i) = self.open.as_deref().and_then(|o| cx.vault.index_of(o)) else {
                    return;
                };
                let n = &cx.vault.notes[i];
                let some = n.values(field).into_iter().filter(|v| !v.trim().is_empty());
                let Some(gone) = k.parse().ok().and_then(|k: usize| some.clone().nth(k)) else {
                    return;
                };
                let label = format!("{field} without {}", plain_links(&gone));
                self.change(cx, &label, |ops| ops.remove(&n.rel, field, &[gone]));
            }
            ("copy", _) => {
                let Some(i) = self.open.as_deref().and_then(|o| cx.vault.index_of(o)) else {
                    return;
                };
                let text = context(cx.vault, i, false).text(cx.vault);
                cx.say(format!("Copied {} words", many(words(&text))));
                cx.copy(text);
            }
            _ => cx.same(),
        }
    }

    /// A field of what is beside the board has a new value.
    fn set(&mut self, key: &str, value: &str, cx: &mut Cx) {
        let of = key.split_once(':');
        let Some((name, i)) = of.and_then(|(name, rel)| Some((name, cx.vault.index_of(rel)?))) else {
            return;
        };
        let n = &cx.vault.notes[i];
        let lines: Vec<String> = match name {
            "hold_back" | "to_settle" => value.lines().map(|l| l.trim().to_string()).collect(),
            _ => vec![value.split_whitespace().collect::<Vec<_>>().join(" ")],
        };
        let lines: Vec<String> = lines.into_iter().filter(|l| !l.is_empty()).collect();
        let was = n.values(name).into_iter().filter(|v| !v.trim().is_empty());
        if was.eq(lines.iter().cloned()) {
            return cx.same();
        }
        let label = format!("{} of {}", name.replace('_', " "), n.stem);
        self.change(cx, &label, |ops| match lines.is_empty() {
            true => ops.clear(&n.rel, name),
            false => ops.set(&n.rel, name, lines),
        });
    }

    fn changed(&mut self, key: &str, value: Value, done: bool, cx: &mut Cx) {
        let (kind, rest) = key.split_once(':').unwrap_or((key, ""));
        let open = self.open.as_deref().and_then(|o| cx.vault.index_of(o));
        match (kind, value) {
            ("story", Value::Text(to)) if to == "+" => self.start(Naming::Story),
            ("story", Value::Text(to)) => (self.kept.story, self.open) = (to, None),
            ("view", Value::Text(to)) => self.kept.people = to == "people",
            ("query", Value::Text(words)) => {
                self.narrow.typed(words, done);
            }
            ("name", Value::Text(name)) => self.named(&name, cx),
            ("field", Value::Text(words)) if done => {
                self.draft = None;
                self.set(rest, &words, cx);
            }
            ("field", Value::Text(words)) => {
                self.draft = Some((rest.into(), words));
                cx.after("draft", PAUSE);
            }
            ("pick", Value::Text(rel)) => {
                let v = cx.vault;
                let (Some(i), Some(to)) = (open, v.index_of(&rel)) else {
                    return;
                };
                let n = &v.notes[i];
                let link = as_link(&v.link_to(to));
                let label = format!("{} of {}", rest.replace('_', " "), n.stem);
                self.change(cx, &label, |ops| match rest {
                    "place" | "point_of_view" => ops.set(&n.rel, rest, [link]),
                    _ => ops.add(&n.rel, rest, &[link]),
                });
            }
            ("thread", Value::Flag(on)) => {
                let v = cx.vault;
                let (Some(i), Some(t)) = (open, v.index_of(rest)) else {
                    return;
                };
                let n = &v.notes[i];
                let link = [as_link(&v.link_to(t))];
                let label = format!("threads of {}", n.stem);
                self.change(cx, &label, |ops| match on {
                    true => ops.add(&n.rel, "threads", &link),
                    false => ops.remove(&n.rel, "threads", &link),
                });
            }
            (_, Value::Text(what)) => self.picked(key, &what, cx),
            _ => cx.same(),
        }
    }
}

/// A scene or a thread that a click brings beside the board.
fn show(name: String, rel: &str) -> Node {
    button(format!("show:{rel}"), name).style("link").small()
}

/// The notes a field links to, each with a button that takes it out, and one to add another.
fn links(cx: &Cx, note: usize, name: &str, add: &str, traits: &[&str]) -> Vec<Node> {
    let v = cx.vault;
    let some = (v.notes[note].values(name).into_iter()).filter(|x| !x.trim().is_empty());
    let mut rows = Vec::new();
    for (k, value) in some.enumerate() {
        let to = lorewright_core::note::links(&value).into_iter().next();
        let to = to.and_then(|t| match v.resolve_from(note, &t) {
            Some(lorewright_core::vault::Target::Note(i)) => Some(i),
            _ => None,
        });
        let shown = match to {
            Some(i) => cx.link(&v.notes[i]),
            None => text(plain_links(&value)),
        };
        rows.push(row([
            shown.grow(),
            icon_button(format!("drop:{name}:{k}"), "x", "Remove")
                .small()
                .style("ghost"),
        ]));
    }
    let pick = pick_note(format!("pick:{name}"), add, add.trim_end_matches('…')).small();
    let pick = match traits.is_empty() {
        true => pick,
        false => {
            let traits: Vec<String> = traits.iter().map(|t| t.to_string()).collect();
            pick.prop("traits", traits)
        }
    };
    rows.push(row([pick]));
    rows
}

/// What a right click on a thread offers.
fn thread_menu(story: &Story, thread: usize, rel: &str) -> Node {
    let first = story.threads.first() == Some(&thread);
    let last = story.threads.last() == Some(&thread);
    Node::new("context-menu")
        .key(format!("thread-menu:{rel}"))
        .children(open_options())
        .child(divider())
        .child(option("up", "Move up").disabled(first))
        .child(option("down", "Move down").disabled(last))
        .child(divider())
        .child(option("rename", "Rename…"))
        .child(option("delete", "Delete…").prop("danger", true))
}

/// What a right click on a scene offers.
fn scene_menu(key: &str, story: &Story, scene: usize) -> Node {
    let now = story.place(scene).map_or(0, |p| p.0);
    let mut to = vec![option("to:0", "No chapter").prop("checked", now == 0)];
    for (i, c) in story.chapters.iter().enumerate() {
        let name = format!("{}. {}", i + 1, c.title);
        to.push(option(format!("to:{}", i + 1), name).prop("checked", now == i + 1));
    }
    Node::new("context-menu")
        .key(key)
        .children(open_options())
        .child(divider())
        .child(menu(format!("sub:{key}"), "Move to", to))
        .child(divider())
        .child(option("rename", "Rename…"))
        .child(option("delete", "Delete…").prop("danger", true))
}

impl Panel for BoardPanel {
    fn view(&mut self, cx: &Cx) -> Node {
        let v = cx.vault;
        let Some(story) = self.story(v) else {
            let naming = match self.naming {
                Some(Naming::Story) => self.namer("Story name", "").width(320.),
                _ => button("new-story", "New story").style("primary").icon("plus"),
            };
            return column([nothing("No stories yet."), row([naming])])
                .pad(24.)
                .gap(12.);
        };
        let filter = self.narrow.fits(cx.schema);
        let mut fits = story.scenes();
        fits.retain(|s| {
            let n = &v.notes[*s];
            let shown = || {
                let mut all = vec![n.stem.clone()];
                for f in [
                    "summary",
                    "question",
                    "turn",
                    "people",
                    "place",
                    "threads",
                    "to_settle",
                ] {
                    all.extend(said(n, f));
                }
                all
            };
            filter(n, &shown)
        });
        let naming = match &self.naming {
            Some(Naming::Story) => Some("Story name"),
            Some(Naming::Thread) => Some("Thread name"),
            Some(Naming::Chapter) => Some("Chapter name"),
            _ => None,
        };
        let naming = naming.map(|hint| {
            let wide = self.namer(hint, "").width(360.);
            row([wide]).prop("pad-x", 12).prop("pad-y", 8)
        });
        let main = column(naming.into_iter().chain([self.grid(v, &story, &fits)]))
            .gap(0.)
            .grow();
        page(
            self.bar(v, &story),
            beside(main, self.beside(&story, cx)),
            Some(self.foot(v, &story, fits.len())),
        )
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        match event {
            Event::Started => {
                // Open on the story, or the scene, that is open.
                let open = cx.note.and_then(|n| cx.vault.index_of(&n.rel));
                let own = open.filter(|i| {
                    let n = &cx.vault.notes[*i];
                    n.is_a(STORY) || n.is_a(SCENE) || n.is_a(THREAD)
                });
                let Some(i) = own else { return };
                let n = &cx.vault.notes[i];
                let story = match n.is_a(STORY) {
                    true => Some(i),
                    false => Story::of(cx.vault, i).map(|s| s.index),
                };
                if let Some(story) = story {
                    self.kept.story = cx.vault.notes[story].rel.clone();
                    self.open = (story != i).then(|| n.rel.clone());
                }
            }
            Event::VaultChanged | Event::SettingsChanged => {}
            Event::Clicked(click) => self.clicked(&click, cx),
            Event::Command { name, .. } if name == "undo" => undo(cx),
            Event::Tick { key, .. } if key == "draft" => match self.draft.clone() {
                Some((key, words)) => self.set(&key, &words, cx),
                None => cx.same(),
            },
            Event::Changed { key, value, done, .. } => self.changed(&key, value, done, cx),
            Event::Dropped(drop) => {
                let note = drop.items.iter().find_map(|i| i.strip_prefix("note:"));
                match note {
                    Some(note) => self.dropped(&drop.key, note, cx),
                    None => cx.same(),
                }
            }
            Event::Done {
                key, result: Ok(a), ..
            } if key == "undo" => undone(cx, &a),
            Event::Done { result: Err(why), .. } => cx.say_error(why),
            _ => cx.same(),
        }
    }

    fn save(&self) -> Saved {
        Saved::own(serde_json::to_string(&self.kept).unwrap_or_default())
    }
}
