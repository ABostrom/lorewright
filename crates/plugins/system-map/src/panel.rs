//! The System map panel: the map, and beside it what is known of the system clicked. Reading the
//! repository is a job, begun when the panel opens and when notes change; the rest is read here.

use std::collections::BTreeSet;

use lorewright_code_wiki_api::Stands;
use lorewright_fields::name_in_link;
use lorewright_panel::{
    Answer, Click, Cx, Dock, Event, Node, Panel, PanelSpec, Props, Saved, Shape, Slot, Takes, Value, at,
    button, canvas, choice, column, divider, icon_button, layer, note, nothing, option, row, space, text,
};
use lorewright_parts::{
    Narrow, UNDO, as_tab, bar, beside, block as framed, cant_show, caption, count, foot, head, in_a_note,
    in_new_tab, name_of, open_note, page, section, side, sign, under, undo, undone,
};
use lorewright_plugin::contract::Seat;
use lorewright_plugin::{Job, JobCx};
use lorewright_tasks_api::{self as tasks, FINISH, One, Task};
use serde::{Deserialize, Serialize};

use crate::block::{InNote, LANG};
use crate::draw;
use crate::facts::{self, Code, Fact, short};
use crate::model::{Fields, Systems, title};
use crate::plan::{self, Plan};

const ROLE: &str = "system-map.map";
const MAP: &str = "map";
/// How many changed files a page lists.
const MOST: usize = 12;

pub fn spec() -> PanelSpec {
    PanelSpec::new(ROLE, "System map", Dock::Centre, &|_, saved| {
        Box::new(MapPanel {
            // What another version wrote is no reason not to open.
            kept: serde_json::from_str(&saved.own).unwrap_or_default(),
            narrow: Narrow::new(saved.shared.text("query").unwrap_or_default()),
            block: (saved.shared.text("block"))
                .map(|text| InNote::new(text, saved.shared.text("note").map(Into::into))),
            ..Default::default()
        })
    })
    .tip("The project's systems, what each uses, and which need work")
    .icon("workflow")
    .block(LANG)
    .keys(&UNDO)
    .slots(vec![Slot::new("Everything", Dock::Centre).order(4)])
    .takes(Takes::new(
        "on the system map",
        "The systems among them, and what they use",
    ))
}

pub fn job() -> Job {
    Job::new("look", "Reading the code repository", &|cx: &JobCx, _: &str| {
        let code = Code::ask(&cx.seat());
        let json = serde_json::to_string(&code).map_err(|e| e.to_string())?;
        Ok(Answer::new("").json(json))
    })
}

/// What the panel keeps while it is shut, besides the query.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// Only systems that are behind or have open tasks.
    needs_work: bool,
    /// Lines for links in the text too. None: only when no system says what it uses.
    mentions: Option<bool>,
    /// The system chosen, by its note.
    chosen: Option<String>,
}

/// The map as it was last worked out.
struct Now {
    systems: Systems,
    facts: Vec<Fact>,
    /// None: the Task board is off.
    tasks: Option<Vec<Task>>,
    mentions: bool,
    shown: BTreeSet<usize>,
    plan: Plan,
}

#[derive(Default)]
struct MapPanel {
    /// The block it stands in for, when it is in a note.
    block: Option<InNote>,
    kept: Kept,
    narrow: Narrow,
    /// None until the repository has been read once.
    code: Option<Code>,
    /// It is being read, and must be once more after.
    reading: bool,
    again: bool,
    now: Option<Result<Now, String>>,
    /// Goes up when the shapes change.
    rev: u64,
}

impl Now {
    fn read(of: &MapPanel, cx: &Cx) -> Result<Now, String> {
        let systems = Systems::read(cx.vault, cx.schema, &Fields::set())?;
        let tasks = facts::tasks(&Seat::new(cx.vault, cx.schema));
        let code = of.code.as_ref().unwrap_or(&Code::Off);
        let facts = facts::facts(cx.vault, &systems, code, tasks.as_deref().unwrap_or_default());
        let fits = of.narrow.fits(cx.schema);
        let wanted = |s: &usize| {
            let note = &cx.vault.notes[systems.all[*s].index];
            (!of.kept.needs_work || facts[*s].needs_work()) && fits(note, &|| words_on(&systems, *s))
        };
        let shown: BTreeSet<usize> = match &of.block {
            Some(block) => block.shown(cx.vault, cx.schema, &systems)?,
            None => (0..systems.all.len()).filter(wanted).collect(),
        };
        let mentions = of.block.as_ref().map_or(of.kept.mentions, |b| b.mentions);
        let mentions = mentions.unwrap_or(!systems.says_uses());
        let plan = plan::plan(&systems, &facts, &shown, mentions);
        Ok(Now {
            systems,
            facts,
            tasks,
            mentions,
            shown,
            plan,
        })
    }
}

impl MapPanel {
    /// Work the map out again.
    fn renew(&mut self, cx: &Cx) {
        self.now = Some(Now::read(self, cx));
        self.rev += 1;
    }

    /// The same, and show all of it: for when what is on it has changed at the user's asking.
    fn renew_and_show(&mut self, cx: &mut Cx) {
        self.renew(cx);
        if let Some(Ok(now)) = &self.now
            && !now.plan.boxes.is_empty()
            && self.block.is_none()
        {
            cx.show(MAP, now.plan.corners().to_vec());
        }
    }

    fn look(&mut self, cx: &mut Cx) {
        if self.reading {
            self.again = true;
        } else {
            self.reading = true;
            cx.start_quietly("look", "look", &());
        }
    }

    fn choose(&mut self, note: Option<String>) {
        if self.kept.chosen != note {
            self.kept.chosen = note;
            self.rev += 1;
        }
    }

    /// Choose the open note's system, if it has one.
    fn follow(&mut self, cx: &Cx) {
        if self.block.is_some() {
            return;
        }
        let (Some(Ok(now)), Some(open)) = (&self.now, cx.note) else {
            return;
        };
        let has = |s: &crate::model::System| {
            s.note == open.rel || s.pages.iter().any(|&p| cx.vault.notes[p].rel == open.rel)
        };
        if let Some(s) = now.systems.all.iter().find(|s| has(s)) {
            self.choose(Some(s.note.clone()));
        }
    }

    fn bar(&self, now: &Now) -> Node {
        let shown = if self.kept.needs_work { "work" } else { "all" };
        bar([
            choice(
                "shown",
                shown,
                [option("all", "All"), option("work", "Needs work")],
            )
            .prop("small", true),
            button("mentions", "Mentions")
                .small()
                .icon("spline")
                .selected(now.mentions)
                .tip("Also draw, as dashed arrows, the systems a page only links to in its text"),
            self.narrow.view("query", "tags == gameplay"),
            icon_button("look", "refresh-cw", "Look at the code again")
                .small()
                .disabled(self.reading),
        ])
    }

    fn foot(&self, now: &Now) -> Node {
        let behind = now.facts.iter().filter(|f| f.is_behind()).count();
        let open: BTreeSet<usize> = now.facts.iter().flat_map(|f| f.tasks.iter().copied()).collect();
        let mut said = vec![count(now.systems.all.len(), "system")];
        match &self.code {
            Some(Code::Read { .. }) => said.push(format!("{behind} behind")),
            Some(Code::Failed(why)) => said.push(format!("the code can't be read: {why}")),
            None => said.push("reading the code…".into()),
            Some(Code::Off) => {}
        }
        if now.tasks.is_some() {
            said.push(count(open.len(), "open task"));
        }
        let means = if now.systems.says_uses() || !now.mentions {
            "An arrow points to what a system uses".to_string()
        } else {
            let field = Fields::set().depends_on.join(" or ");
            format!("These arrows are only links. Say what a page uses in its {field}")
        };
        let means = match now.plan.lines.iter().any(|l| l.quiet) {
            true => format!("{means}. Point at one to see its own"),
            false => means,
        };
        let small = |t: String| text(t).small().muted();
        foot([small(said.join(" · ")), space().grow(), small(means)])
    }

    /// The map inside a note: what the block asks for, and under it what is known of the system clicked.
    fn in_note(&self, block: &InNote, now: &Now, cx: &Cx) -> Node {
        let title = match block.spec.title.as_str() {
            "" => "Systems",
            title => title,
        };
        let caption = caption(title, count(now.shown.len(), "system"), [as_tab()]);
        let map = match now.shown.is_empty() {
            true => text("No systems to show here.").small().muted().pad(12.),
            false => {
                let [from, to] = now.plan.corners();
                in_a_note(canvas(MAP, from, to, [layer("systems", self.rev)]).prop("focus-hover", true))
            }
        };
        let chosen = self.chosen(now).map(|s| self.about(now, s, cx));
        framed(
            [caption, divider(), map]
                .into_iter()
                .chain(chosen.into_iter().flat_map(|about| [divider(), under(about)])),
        )
    }

    fn chosen(&self, now: &Now) -> Option<usize> {
        self.kept.chosen.as_ref().and_then(|n| now.systems.named(n))
    }

    /// What is known of one system.
    fn about(&self, now: &Now, s: usize, cx: &Cx) -> Node {
        let of = &now.systems.all[s];
        let head = head(&of.name, [open_note(&of.note)]);
        let inside = now.systems.around(of.inside).map(|g| &now.systems.groups[g]);
        let inside: Vec<&str> = inside.map(|g| g.name.as_str()).collect();
        let inside =
            (!inside.is_empty()).then(|| text(format!("Part of {}", inside.join(", in "))).small().muted());

        let mut col = vec![head];
        col.extend(inside);
        let code = self.code.as_ref().unwrap_or(&Code::Off);
        col.extend(code.page(&of.note).and_then(|p| behind(p, code)));
        if let Some(open) = &now.tasks
            && !now.facts[s].tasks.is_empty()
        {
            let board = (cx.takers().iter().any(|t| t.role == BOARD)).then(|| {
                button(format!("board:{}", of.note), "Board")
                    .small()
                    .style("ghost")
                    .icon("square-kanban")
            });
            col.push(row([section("Open tasks"), space().grow()]
                .into_iter()
                .chain(board)));
            col.extend(now.facts[s].tasks.iter().map(|&t| tasks::line(&open[t])));
        }
        // One that uses this and is used by it is in both lists.
        let to = |part: &str, list: &[usize]| -> Vec<Node> {
            let all = list.iter().flat_map(|&t| {
                let there = &now.systems.all[t];
                let word = now.facts[t].word.as_ref().filter(|w| w.loud);
                let go = button(format!("go:{part}:{}", there.note), &there.name).style("link");
                let why = match part {
                    "uses" => of.why.get(&t),
                    "used-by" => there.why.get(&s),
                    _ => None,
                };
                let line = row([go, space().grow()].into_iter().chain(word.map(loud)));
                [line]
                    .into_iter()
                    .chain(why.map(|w| text(w.as_str()).small().muted()))
            });
            all.collect()
        };
        let parts: Vec<usize> = (0..now.systems.all.len())
            .filter(|&p| of.holds.is_some() && now.systems.all[p].inside == of.holds)
            .collect();
        let pages = of.pages.iter().map(|&p| {
            let there = &cx.vault.notes[p];
            let link = note(&there.rel).prop("text", title(cx.vault, p)).prop("lines", 1);
            let word = code.page(&there.rel).map(facts::word).filter(|w| w.loud);
            row([link, space().grow()].into_iter().chain(word.as_ref().map(loud)))
        });
        for (title, rows) in [
            ("Uses", to("uses", &of.uses)),
            ("Used by", to("used-by", &of.used_by)),
            (
                "Mentions",
                to("mentions", if now.mentions { &of.mentions } else { &[] }),
            ),
            ("Parts", to("parts", &parts)),
            ("Pages", pages.collect()),
        ] {
            if !rows.is_empty() {
                col.push(section(title));
                col.push(column(rows).gap(2.));
            }
        }
        side(&of.note, col)
    }

    fn clicked(&mut self, click: &Click, cx: &mut Cx) {
        if click.key == MAP {
            let note = draw::note(&click.shape).map(String::from);
            match (&note, click.count, in_new_tab(click)) {
                (Some(n), _, true) => cx.open_as(n, true, false),
                (Some(n), 2, _) => cx.open_as(n, false, true),
                _ => self.choose(note),
            }
            return;
        }
        match click.key.split_once(':').unwrap_or((&click.key, "")) {
            ("look", _) => self.look(cx),
            ("mentions", _) => {
                let on = matches!(&self.now, Some(Ok(now)) if now.mentions);
                self.kept.mentions = Some(!on);
                self.renew_and_show(cx);
            }
            ("shut", _) => self.choose(None),
            ("tab", _) => {
                if let (Some(block), Some(Ok(now))) = (&self.block, &self.now) {
                    cx.hand(ROLE, block.query(cx.vault, &now.systems, &now.shown));
                }
            }
            ("open", note) => cx.open_as(note, false, true),
            ("go", rest) => {
                let note = rest.split_once(':').map_or(rest, |(_, note)| note);
                self.choose(Some(note.into()));
                // Its middle: the map moves only if that is out of sight.
                if let Some(Ok(now)) = &self.now
                    && let Some(r) = (now.systems.named(note)).and_then(|s| now.plan.of(&now.systems, s))
                {
                    cx.show(MAP, vec![at((r.x0 + r.x1) / 2., (r.y0 + r.y1) / 2.)]);
                }
            }
            ("board", note) => {
                if let Some(n) = cx.vault.notes.iter().find(|n| n.rel == note) {
                    cx.hand(BOARD, format!("about == [[{}]]", name_in_link(cx.vault, &n.rel)));
                }
            }
            ("checked", note) => {
                let Some(stamp) = self.code.as_ref().and_then(Code::commit) else {
                    return;
                };
                let label = format!("{}: checked", name_of(note));
                if let Err(why) = cx.change("change", &label, |ops| ops.set(note, "verified_at", &[stamp])) {
                    cx.say_error(why);
                }
            }
            _ => cx.same(),
        }
    }

    /// Finish a task, as the Task board says to.
    fn finish(&mut self, note: &str, cx: &mut Cx) {
        let one = One { note: note.into() };
        let done = FINISH
            .ask(&Seat::new(cx.vault, cx.schema), &one)
            .map_err(|e| e.to_string())
            .and_then(|fields| {
                // As the board says it, for Undo.
                let status = fields.set.iter().find(|(f, _)| f == "status");
                let to = status.map_or("Done", |(_, to)| to.as_str());
                cx.change("change", &format!("{} to {to}", name_of(note)), |ops| {
                    for (field, value) in &fields.set {
                        ops.set(note, field, std::slice::from_ref(value))?;
                    }
                    for field in &fields.clear {
                        if ops.note(note)?.value(field).is_some() {
                            ops.clear(note, field)?;
                        }
                    }
                    Ok(())
                })
            });
        if let Err(why) = done {
            cx.say_error(why);
        }
    }
}

/// The Task board's panel, which can be handed a query.
const BOARD: &str = "tasks.board";

/// A few words in the colour of what asks for work.
fn loud(w: &facts::Word) -> Node {
    sign("triangle-alert", w.text.as_str(), "warning")
}

/// What is known of a system in words, for those one looks for.
fn words_on(systems: &Systems, s: usize) -> Vec<String> {
    let of = &systems.all[s];
    let inside = systems.around(of.inside).map(|g| systems.groups[g].name.clone());
    std::iter::once(of.name.clone()).chain(inside).collect()
}

/// What is wrong between a page and its code, with a way to say it has been put right.
fn behind(p: &Stands, code: &Code) -> Option<Node> {
    let word = facts::word(p);
    if !word.loud {
        return None;
    }
    let (title, why) = if !p.changed.is_empty() {
        let since = short(&p.verified_at);
        ("Behind its code", format!("{} since {since}", word.text))
    } else if p.unknown {
        let why = format!("The repository has no commit {}", p.verified_at);
        ("Checked at an unknown commit", why)
    } else {
        (
            "Never checked",
            "The page doesn't say which commit it is right for".into(),
        )
    };
    let small = |t: &str| text(t).small();
    let files = p.changed.iter().take(MOST).map(|f| small(f));
    let more = p.changed.len().saturating_sub(MOST);
    let more = (more > 0).then(|| small(&format!("and {more} more")).muted());
    let checked = button(format!("checked:{}", p.note), "Mark as checked")
        .small()
        .disabled(code.commit().is_none())
        .tip("The page is right for the code as it is now: write today's commit in verified_at. Undo takes it back.");
    let files: Vec<Node> = files.chain(more).collect();
    let files = (!files.is_empty()).then(|| column(files).gap(0.));
    Some(
        Node::new("callout")
            .prop("level", "warning")
            .prop("title", title)
            .child(small(&why).muted())
            .children(files)
            .child(row([checked])),
    )
}

impl Panel for MapPanel {
    fn view(&mut self, cx: &Cx) -> Node {
        if self.now.is_none() {
            self.renew(cx);
        }
        let now = match &self.now {
            Some(Ok(now)) => now,
            Some(Err(why)) if self.block.is_some() => return cant_show("map", why),
            Some(Err(why)) => return nothing(why),
            None => return nothing(""),
        };
        if let Some(block) = &self.block {
            return self.in_note(block, now, cx);
        }
        if now.systems.all.is_empty() {
            return nothing(
                "No systems yet. A page is one when its components have system in them, or when it says in covers: which code it describes.",
            );
        }
        let map = if now.plan.boxes.is_empty() {
            nothing(if self.kept.needs_work && self.narrow.is_empty() {
                "Nothing needs work."
            } else {
                "No system matches."
            })
            .grow()
        } else {
            let [from, to] = now.plan.corners();
            canvas(MAP, from, to, [layer("systems", self.rev)])
                .prop("max-scale", 1.15)
                .prop("focus-hover", true)
                .prop("min-zoom", 0.5)
                .prop("max-zoom", 12)
                .grow()
        };
        let about = self.chosen(now).map(|s| self.about(now, s, cx));
        page(self.bar(now), beside(map, about), Some(self.foot(now)))
    }

    fn layer(&mut self, _: &str, _: &str, _: &Cx) -> Vec<Shape> {
        let Some(Ok(now)) = &self.now else {
            return Vec::new();
        };
        // In a system's own note that one stands out until another is chosen.
        let home = || self.block.as_ref()?.home(&now.systems);
        let chosen = self.chosen(now).or_else(home);
        draw::shapes(&now.systems, &now.facts, &now.plan, chosen)
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        match event {
            Event::Started => {
                self.renew(cx);
                self.look(cx);
            }
            Event::VaultChanged | Event::SettingsChanged => {
                self.renew(cx);
                self.look(cx);
            }
            Event::NoteOpened => self.follow(cx),
            Event::Clicked(click) => self.clicked(&click, cx),
            Event::Changed {
                key,
                value: Value::Text(to),
                done,
                ..
            } => match key.as_str() {
                "shown" => {
                    self.kept.needs_work = to == "work";
                    self.renew_and_show(cx);
                }
                "query" if self.narrow.typed(to, done) => self.renew_and_show(cx),
                _ => {}
            },
            Event::Changed {
                key,
                value: Value::Flag(true),
                ..
            } => {
                if let Some(note) = key.strip_prefix("tick:") {
                    self.finish(note, cx);
                }
            }
            Event::Query(query) | Event::View { query, .. } => {
                self.narrow = Narrow::new(query);
                self.kept.needs_work = false;
                self.renew_and_show(cx);
            }
            Event::Done { key, result, .. } if key == "look" => {
                self.reading = false;
                if std::mem::take(&mut self.again) {
                    return self.look(cx);
                }
                let json = result.map(|a| a.json.unwrap_or_default());
                let code = json.and_then(|j| serde_json::from_str(&j).map_err(|e| e.to_string()));
                let code = code.unwrap_or_else(Code::Failed);
                let first = self.code.is_none();
                if self.code.as_ref() == Some(&code) {
                    return;
                }
                self.code = Some(code);
                // The boxes grow by a line when it is first known how they stand.
                if first {
                    self.renew_and_show(cx);
                } else {
                    self.renew(cx);
                }
            }
            Event::Command { name, .. } if name == "undo" => undo(cx),
            Event::Done {
                key, result: Ok(a), ..
            } if key == "undo" => undone(cx, &a),
            Event::Done { result: Err(why), .. } => cx.say_error(why),
            _ => cx.same(),
        }
    }

    fn save(&self) -> Saved {
        let own = serde_json::to_string(&self.kept).unwrap_or_default();
        Saved::own(own).with(Props::new().with("query", self.narrow.text()))
    }
}
