//! The Generate panel, as plain data (docs/Panels.md). Run one of the vault's generators or pipelines
//! into a draft, change it (reroll a piece, name it by hand, switch stages off, apply a conflict's
//! fixer), and lock it in as one change. Nothing is written before that.

use lorewright_core::note::Note;
use lorewright_core::ops::Ops;
use lorewright_gen::pipeline::{self, Made, Outcome, Request};
use lorewright_gen::service::Entry;
use lorewright_gen::{Generators, Rng};
use lorewright_map_api::places::{POINT, Spot};
use lorewright_panel::{
    Answer, Cx, Dock, Event, Node, Panel, PanelSpec, Saved, Slot, Value, button, card, column, heading,
    input, row, scroll, space, text,
};
use serde::{Deserialize, Serialize};

use crate::jobs::{CHECK, Found};

pub fn spec() -> PanelSpec {
    PanelSpec {
        role: "generate",
        title: "Generate",
        tip: "Generate villages, people and buildings from the open note or a map point",
        icon: "dices",
        home: Dock::Centre,
        slots: vec![Slot {
            workspace: "Everything".into(),
            dock: Dock::Right,
            stack: 1,
            order: 1,
            height: Some(300.),
        }],
        takes: None,
        keys: &[],
        was: &["GenView"],
        make: &|cx, saved| Box::new(GeneratePanel::new(cx, saved)),
    }
}

const LOCK: &str = "lock";
/// A check of the draft on show: `check:<which run>`.
const CHECKED: &str = "check:";

/// What it keeps while it is shut: the draft too, so names given by hand aren't lost.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// Where the next seed comes from.
    next: Option<u64>,
    at_point: bool,
    draft: Option<Request>,
}

struct GeneratePanel {
    gens: Generators,
    catalog: Vec<Entry>,
    /// Why there is no catalogue.
    broken: String,
    next: u64,
    /// The run being drafted, and what it gave.
    req: Option<Request>,
    out: Option<Result<Outcome, String>>,
    /// Which run is on show, so that a check of an earlier one is passed over.
    run: usize,
    /// The last run sent to the vault check.
    checked: usize,
    /// Errors the vault check would add once it is written.
    new_errors: usize,
    /// The draft picked for renaming, and what is typed so far.
    picked: Option<String>,
    typed: String,
    note: String,
    /// Make the next run at the point last clicked on the map.
    at_point: bool,
    /// The change is being written; the names it put on a map.
    locking: Option<Vec<String>>,
}

impl GeneratePanel {
    fn new(cx: &Cx, saved: Saved) -> Self {
        let kept: Kept = serde_json::from_str(&saved.own).unwrap_or_default();
        let mut p = GeneratePanel {
            gens: Generators::new(&cx.vault.root),
            catalog: Vec::new(),
            broken: String::new(),
            next: kept.next.unwrap_or_else(|| Rng::from_time().next_u64()),
            req: None,
            out: None,
            run: 0,
            checked: 0,
            new_errors: 0,
            picked: None,
            typed: String::new(),
            note: String::new(),
            at_point: kept.at_point,
            locking: None,
        };
        p.load();
        if let Some(req) = kept.draft {
            p.draft(req, cx);
        }
        p
    }

    /// Read the vault's generator files.
    fn load(&mut self) {
        match self.gens.catalog() {
            Ok(all) => {
                self.catalog = all;
                self.broken.clear();
            }
            Err(why) => self.broken = why,
        }
    }

    fn seed(&mut self) -> u64 {
        let seed = self.next;
        self.next = Rng::new(seed).next_u64();
        seed
    }

    /// Run a request into a throwaway change, to show what it makes.
    fn draft(&mut self, req: Request, cx: &Cx) {
        let mut ops = Ops::new(cx.vault, cx.schema, "generate (preview)");
        self.out = Some(self.gens.run(&mut ops, &req));
        self.req = Some(req);
        self.run += 1;
        self.new_errors = 0;
        self.note.clear();
    }

    /// Show what a request makes, and have the vault check look at it.
    fn go(&mut self, req: Request, cx: &mut Cx) {
        self.draft(req, cx);
        self.check(cx);
    }

    fn check(&mut self, cx: &mut Cx) {
        self.checked = self.run;
        if let (Some(req), Some(Ok(_))) = (&self.req, &self.out) {
            cx.start_quietly(&format!("{CHECKED}{}", self.run), CHECK, req);
        }
    }

    fn change(&mut self, f: impl FnOnce(&Generators, &Request) -> Result<Request, String>, cx: &mut Cx) {
        let Some(req) = &self.req else { return };
        match f(&self.gens, req) {
            Ok(req) => self.go(req, cx),
            Err(why) => self.note = why,
        }
    }

    fn discard(&mut self) {
        self.req = None;
        self.out = None;
        self.picked = None;
        self.typed.clear();
    }

    /// The point last clicked on the world map, if a map shared one.
    fn point(cx: &Cx) -> Option<[f64; 2]> {
        let spot = cx.shared::<Spot>(POINT)?;
        spot.map.is_none().then_some(spot.at)
    }

    /// Start a new run of `id`, from the open note or at the map point.
    fn start(&mut self, id: &str, cx: &mut Cx) {
        let at = Self::point(cx).filter(|_| self.at_point);
        let req = Request {
            run: id.to_string(),
            // Made at a map point, it reads the land there instead of an open note.
            from: cx.note.filter(|_| at.is_none()).map(|n| n.stem.clone()),
            seed: self.seed(),
            at,
            ..Default::default()
        };
        self.discard();
        self.go(req, cx);
    }

    /// Write what is on show, on the maps too, as one change.
    fn lock(&mut self, cx: &mut Cx) {
        let Some(req) = &self.req else { return };
        let mut placed = Vec::new();
        let asked = cx.change(LOCK, &format!("Generate {}", req.run), |ops| {
            let out = self.gens.run(ops, req)?;
            if let Some(c) = out.conflicts.iter().find(|c| c.rule == "unnamed") {
                return Err(format!("{}: give it a name or reroll it first", c.message));
            }
            let names: Vec<&str> = out.drafts.iter().map(|m| m.draft.name.as_str()).collect();
            ops.log.insert(0, format!("Made {}", names.join(", ")));
            placed = self.gens.place(ops, req, &out)?;
            Ok(())
        });
        match asked {
            Ok(()) => {
                self.note.clear();
                self.locking = Some(placed);
            }
            Err(why) => self.note = why,
        }
    }

    fn locked(&mut self, result: Result<Answer, String>) {
        let placed = self.locking.take().unwrap_or_default();
        match result {
            Ok(a) => {
                self.note = a.line;
                if !placed.is_empty() {
                    self.note += &format!(". On the map: {}", placed.join(", "));
                }
                self.discard();
            }
            Err(why) => self.note = why,
        }
    }

    fn clicked(&mut self, key: &str, cx: &mut Cx) {
        let (what, rest) = key.split_once(':').unwrap_or((key, ""));
        match what {
            "run" => self.start(rest, cx),
            "at-point" => self.at_point = !self.at_point,
            "stage" => self.change(
                |_, r| {
                    let mut r = r.clone();
                    match r.off.iter().position(|o| o == rest) {
                        Some(i) => drop(r.off.remove(i)),
                        None => r.off.push(rest.into()),
                    }
                    Ok(r)
                },
                cx,
            ),
            "reroll-all" => {
                let seed = self.seed();
                self.change(
                    |_, r| {
                        Ok(Request {
                            seed,
                            seeds: Default::default(),
                            ..r.clone()
                        })
                    },
                    cx,
                );
            }
            "reroll" => self.change(|g, r| Ok(g.reroll(r, rest)), cx),
            // A conflict's id has a ':' of its own; a fixer's name doesn't.
            "fix" => {
                if let Some((conflict, fixer)) = rest.rsplit_once('=') {
                    self.change(|g, r| g.fix(r, conflict, fixer), cx);
                }
            }
            "rename" => {
                self.picked = Some(rest.into());
                self.typed.clear();
            }
            "use-name" => {
                let name = std::mem::take(&mut self.typed).trim().to_string();
                if !name.is_empty() {
                    self.change(|_, r| Ok(pipeline::pin(r, rest, "name", vec![name])), cx);
                }
            }
            "lock" => self.lock(cx),
            "discard" => {
                self.discard();
                self.note.clear();
            }
            _ => cx.same(),
        }
    }
}

impl Panel for GeneratePanel {
    fn event(&mut self, event: Event, cx: &mut Cx) {
        match event {
            Event::Clicked(click) => self.clicked(&click.key, cx),
            Event::Changed {
                key,
                value: Value::Text(name),
                ..
            } if key.strip_prefix("name:") == self.picked.as_deref() => self.typed = name,
            Event::VaultChanged => {
                self.load();
                // The draft was made for the vault as it was: a name may be taken now.
                if self.locking.is_none()
                    && let Some(req) = self.req.clone()
                {
                    let note = std::mem::take(&mut self.note);
                    self.go(req, cx);
                    self.note = note;
                }
            }
            Event::Done { key, result } if key == LOCK => self.locked(result),
            Event::Done { key, result } => match key.strip_prefix(CHECKED) {
                Some(run) if run == self.run.to_string() => match result.map(|a| a.json) {
                    Ok(Some(json)) => {
                        let found: Found = serde_json::from_str(&json).unwrap_or_default();
                        self.new_errors = found.new_errors;
                    }
                    Ok(None) => {}
                    Err(why) => self.note = why,
                },
                _ => cx.same(),
            },
            // A draft kept from last time couldn't be checked while the panel was being made.
            Event::NoteOpened if self.checked != self.run => self.check(cx),
            Event::NoteOpened | Event::Shared { .. } => {}
            _ => cx.same(),
        }
    }

    fn save(&self) -> Saved {
        let kept = Kept {
            next: Some(self.next),
            at_point: self.at_point,
            draft: self.req.clone(),
        };
        Saved {
            own: serde_json::to_string(&kept).unwrap_or_default(),
            ..Default::default()
        }
    }

    fn view(&mut self, cx: &Cx) -> Node {
        let mut page = vec![heading(1, "Generate")];
        let point = Self::point(cx);
        if let Some([x, y]) = point {
            let (label, style) = match self.at_point {
                true => ("Making it at the map point", "primary"),
                false => ("Make it at the map point", "plain"),
            };
            page.push(row([
                button("at-point", label).style(style),
                small(format!("Last clicked on the map: {x:.3}, {y:.3}")),
            ]));
        }
        page.push(small(match cx.note {
            Some(n) => format!(
                "Starts from the open note: {}. Nothing is written until you lock it in.",
                n.stem
            ),
            None => {
                "Open a note to start from it (a city, a house…). Nothing is written until you lock it in."
                    .into()
            }
        }));
        if !self.broken.is_empty() {
            page.push(text(self.broken.as_str()).colour("danger"));
        } else if self.catalog.is_empty() {
            page.push(small(
                "This vault has no generators yet: add pipelines and generators under .lorewright/ (see docs/Generators.md).",
            ));
        }
        // Made at a map point, nothing starts from a note, so every one fits.
        page.extend(self.offers(cx.note.filter(|_| !self.at_point || point.is_none())));
        page.extend(self.drafted());
        // The room round the page scrolls with it, so nothing is cut off short of the panel's edge.
        scroll("generate", [column(page).gap(10.5).pad(14.)])
    }
}

// What is on show, in order.
impl GeneratePanel {
    /// The generators: those the open note can start, then the rest.
    fn offers(&self, note: Option<&Note>) -> Vec<Node> {
        let (fit, rest): (Vec<_>, Vec<_>) =
            (self.catalog.iter()).partition(|e| note.is_none_or(|n| e.fits(&n.components)));
        let rows = |all: &[&Entry], ok| all.iter().map(|e| self.offer(e, ok)).collect::<Vec<_>>();
        let mut out = Vec::new();
        if !fit.is_empty() {
            out.push(column(rows(&fit, true)).gap(3.5));
        } else if !self.catalog.is_empty() {
            out.push(small(
                "Nothing here starts from this note: open the kind of note a generator below starts from.",
            ));
        }
        if !rest.is_empty() {
            let mut list = vec![small("Need another note open")];
            list.extend(rows(&rest, false));
            out.push(column(list).gap(3.5));
        }
        out
    }

    fn offer(&self, e: &Entry, ok: bool) -> Node {
        let whole = e.kind == "pipeline";
        let id = match whole {
            true => e.id.clone(),
            false => format!("gen:{}", e.id),
        };
        let on = self.req.as_ref().is_some_and(|r| r.run == id);
        let mut said = e.description.clone();
        if whole && !e.stages.is_empty() {
            let stages: Vec<&str> = e.stages.iter().map(|(s, _)| s.as_str()).collect();
            said = format!("{said} (makes: {})", stages.join(", "));
        }
        if !ok {
            let from: Vec<String> = e.starts_from.iter().map(|t| a_an(t)).collect();
            said = format!("Starts from {}: open one first. {said}", from.join(" or "));
        }
        // A generator named like a pipeline (village, and the village pipeline that also makes its
        // people) says it makes the one thing alone.
        let twin = !whole && self.catalog.iter().any(|o| o.kind == "pipeline" && o.id == e.id);
        let label = match twin {
            true => format!("{} alone", e.id),
            false => e.id.clone(),
        };
        row([
            // One width for every button, so the descriptions line up.
            row([button(format!("run:{id}"), label)
                .style(if on { "primary" } else { "plain" })
                .disabled(!ok)])
            .width(130.),
            small(said).grow(),
        ])
        .gap(12.)
    }

    /// The draft: its controls, what is wrong with it, and what it holds.
    fn drafted(&self) -> Vec<Node> {
        let Some(req) = &self.req else {
            let said = (!self.note.is_empty()).then(|| text(self.note.as_str()).colour("accent"));
            return said.into_iter().collect();
        };
        let mut page = Vec::new();
        page.extend(self.stages(req));
        page.push(
            row([
                button("reroll-all", "Reroll everything"),
                button("lock", "Lock it in")
                    .style("primary")
                    .disabled(self.locking.is_some() || !matches!(self.out, Some(Ok(_)))),
                button("discard", "Discard")
                    .style("ghost")
                    .disabled(self.locking.is_some()),
            ])
            .prop("wrap", true),
        );
        if !self.note.is_empty() {
            page.push(text(self.note.as_str()).colour("danger"));
        }
        let out = match &self.out {
            Some(Ok(out)) => out,
            Some(Err(why)) => {
                page.push(text(why.as_str()).colour("danger"));
                return page;
            }
            None => return page,
        };
        page.extend(self.conflicts(out));
        page.extend(gaps(out));
        page.extend(surroundings(out));
        page.extend(out.drafts.iter().map(|m| self.made(req, m)));
        page.push(small(format!(
            "Seed {}. Reroll changes one piece and leaves the rest; names you give by hand stay put.",
            req.seed
        )));
        page
    }

    /// The stages that can be switched off.
    fn stages(&self, req: &Request) -> Option<Node> {
        let whole = |e: &&Entry| e.kind == "pipeline" && e.id == req.run;
        let entry = self.catalog.iter().find(whole)?;
        let mut all = vec![small("Stages:")];
        for (stage, _) in entry.stages.iter().filter(|(_, optional)| *optional) {
            let (label, style) = match req.off.contains(stage) {
                true => (format!("{stage} (off)"), "ghost"),
                false => (stage.clone(), "plain"),
            };
            all.push(button(format!("stage:{stage}"), label).style(style).small());
        }
        (all.len() > 1).then(|| row(all).prop("wrap", true).gap(3.5))
    }

    fn conflicts(&self, out: &Outcome) -> Option<Node> {
        if out.conflicts.is_empty() && self.new_errors == 0 {
            return None;
        }
        let mut list = vec![strong("Conflicts")];
        for c in &out.conflicts {
            let fixers = (c.fixers.iter()).map(|f| button(format!("fix:{}={f}", c.id), f.as_str()).small());
            let said = text(c.message.as_str()).colour("warning");
            list.push(row(std::iter::once(said).chain(fixers)).prop("wrap", true));
        }
        if self.new_errors > 0 {
            let line = format!(
                "The vault check would find {} new error(s) once this is written.",
                self.new_errors
            );
            list.push(text(line).colour("danger"));
        }
        Some(column(list).gap(3.5))
    }

    /// One note it would make.
    fn made(&self, req: &Request, m: &Made) -> Node {
        let (d, key) = (&m.draft, &m.key);
        let title = match d.name.is_empty() {
            true => "(no name yet)",
            false => d.name.as_str(),
        };
        let mut top = vec![strong(title)];
        if req.pins.get(key).is_some_and(|p| p.contains_key("name")) {
            top.push(small("named by hand"));
        }
        top.push(small(format!("{key} · {} · {}", d.traits.join(" + "), d.folder)));
        top.push(space().grow());
        top.push(button(format!("rename:{key}"), "Name it").style("ghost").small());
        top.push(button(format!("reroll:{key}"), "Reroll").small());
        let mut all = vec![row(top).prop("wrap", true)];
        let picked = self.picked.as_ref() == Some(key);
        if picked {
            all.push(row([
                input(format!("name:{key}"), self.typed.as_str())
                    .prop("placeholder", "A name of your own")
                    .prop("focus", true)
                    .small()
                    .width(260.),
                button(format!("use-name:{key}"), "Use this name").prop("enter", true),
            ]));
        }
        // `_` fields only steer the other picks and are never written.
        let shown = |f: &str, v: &[String]| f != "status" && !f.starts_with('_') && !v.is_empty();
        for (f, v) in d.fields.iter().filter(|(f, v)| shown(f, v)) {
            all.push(row([text(f.as_str()).muted().width(120.), text(v.join(", ")).grow()]).align("start"));
        }
        if !d.ask.is_empty() {
            all.push(small(format!("Left for you: {}", d.ask.join(", "))));
        }
        card(all)
            .gap(3.5)
            .pad(7.)
            .prop("border", if picked { "accent" } else { "border" })
    }
}

/// What the world didn't say, that the run had to guess around: lore to write.
fn gaps(out: &Outcome) -> Option<Node> {
    let gaps: std::collections::BTreeSet<&String> = out.drafts.iter().flat_map(|m| &m.draft.gaps).collect();
    (!gaps.is_empty()).then(|| {
        let lines = gaps.into_iter().map(|g| small(g.as_str()));
        column(std::iter::once(strong("Gaps in the lore")).chain(lines)).gap(3.5)
    })
}

/// What the map shows where it is being made.
fn surroundings(out: &Outcome) -> Option<Node> {
    let here = &out.drafts.first()?.draft.here;
    let hidden = ["here.x", "here.y", "here.settlements", "here.rivers"];
    let parts: Vec<String> = (here.iter())
        .filter(|(k, _)| !hidden.contains(&k.as_str()))
        .map(|(k, v)| format!("{}: {}", k.trim_start_matches("here."), v.join(", ")))
        .collect();
    (!here.is_empty()).then(|| small(format!("On the map: {}", parts.join(" · "))))
}

fn a_an(word: &str) -> String {
    let an = word.starts_with(['a', 'e', 'i', 'o', 'u']);
    format!("{} {word}", if an { "an" } else { "a" })
}

fn small(t: impl Into<String>) -> Node {
    text(t).style("small").muted()
}

fn strong(t: impl Into<String>) -> Node {
    text(t).style("strong")
}
