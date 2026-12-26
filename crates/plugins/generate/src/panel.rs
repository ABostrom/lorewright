//! The Generate panel, as plain data (docs/Panels.md). Run one of the vault's generators or pipelines
//! into a draft, change it (reroll a piece or one field of it, choose a field's value, name it by hand,
//! switch stages off, apply a conflict's fixer), and lock it in as one change. Nothing is written before
//! that. The vault's lists can be read, rolled on and copied from on their own.

use lorewright_core::note::Note;
use lorewright_core::ops::Ops;
use lorewright_core::vault::Target;
use lorewright_gen::existing::{self, Found as There};
use lorewright_gen::pipeline::{self, Made, Outcome, Request};
use lorewright_gen::service::Entry;
use lorewright_gen::threads::Loose;
use lorewright_gen::{Choices, Generators, List, Rng, here};
use lorewright_map_api::places::{POINT, Spot};
use lorewright_panel::{
    Answer, Cx, Dock, Event, Node, Panel, PanelSpec, Saved, Slot, Value, badge, button, card, column, group,
    heading, icon_button, input, pick_note, row, scroll, space, text,
};
use serde::{Deserialize, Serialize};

use crate::advanced::{Advanced, PRESET};
use crate::jobs::{CHECK, Found};

pub fn spec() -> PanelSpec {
    PanelSpec::new("generate", "Generate", Dock::Centre, &|cx, saved| {
        Box::new(GeneratePanel::new(cx, saved))
    })
    .tip("Generate villages, people and buildings from the open note or a map point")
    .icon("dices")
    .slots(vec![
        Slot::new("Everything", Dock::Right)
            .stack(1)
            .order(1)
            .height(300.),
    ])
    .was(&["GenView"])
}

/// How many of a field's choices, and of a list's entries, are shown at once.
const SHOWN: usize = 60;
const ENTRIES: usize = 200;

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

pub(crate) struct GeneratePanel {
    pub(crate) gens: Generators,
    catalog: Vec<Entry>,
    /// Why there is no catalogue.
    broken: String,
    next: u64,
    /// The run being drafted, and what it gave.
    pub(crate) req: Option<Request>,
    pub(crate) out: Option<Result<Outcome, String>>,
    pub(crate) advanced: Advanced,
    /// What is unsettled around the open note.
    pub(crate) loose: Result<Vec<Loose>, String>,
    /// Which run is on show, so that a check of an earlier one is passed over.
    run: usize,
    /// The last run sent to the vault check.
    checked: usize,
    /// Errors the vault check would add once it is written.
    new_errors: usize,
    /// The draft picked for renaming, and what is typed so far.
    picked: Option<String>,
    typed: String,
    /// The field being chosen, by draft key and name, what it could be, and what is typed so far.
    field: Option<(String, String)>,
    choices: Result<Choices, String>,
    own: String,
    /// The vault's lists with how many entries each has, the one that is open, and what was rolled on it.
    lists: Vec<(String, usize)>,
    list: Option<(String, List)>,
    rolled: Option<String>,
    pub(crate) note: String,
    /// The notes placed at the point last clicked, and the one of them to start from.
    near: Vec<String>,
    from_near: Option<String>,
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
            advanced: Advanced::new(false),
            loose: Ok(Vec::new()),
            run: 0,
            checked: 0,
            new_errors: 0,
            picked: None,
            typed: String::new(),
            field: None,
            choices: Ok(Choices::default()),
            own: String::new(),
            lists: Vec::new(),
            list: None,
            rolled: None,
            near: Vec::new(),
            from_near: None,
            note: String::new(),
            at_point: kept.at_point,
            locking: None,
        };
        p.load();
        p.find_loose(cx);
        p.look_round(cx);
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
        self.lists = self.gens.lists().unwrap_or_default();
        self.lists.retain(|(_, n)| *n > 0);
        // One that is open is read again too, and shut if it is gone.
        if let Some((name, _)) = self.list.take() {
            self.open_list(&name);
        }
    }

    fn open_list(&mut self, name: &str) {
        self.list = self.gens.list(name).ok().map(|l| (name.to_string(), l));
        self.rolled = None;
    }

    /// Which notes are placed at the point last clicked on the map.
    fn look_round(&mut self, cx: &Cx) {
        let ops = Ops::new(cx.vault, cx.schema, "generate (point)");
        self.near = Self::point(cx).map_or_else(Vec::new, |at| here::placed_at(&ops, at));
        self.from_near.take_if(|n| !self.near.contains(n));
    }

    pub(crate) fn seed(&mut self) -> u64 {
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
        self.offer_choices(cx);
        self.look_up(cx);
    }

    /// Find what the field being chosen could be, now that the draft may have changed round it.
    fn offer_choices(&mut self, cx: &Cx) {
        let (Some(req), Some(Ok(out)), Some((key, field))) = (&self.req, &self.out, &self.field) else {
            self.field = None;
            return;
        };
        if !out.drafts.iter().any(|m| m.key == *key) {
            self.field = None;
            return;
        }
        let mut ops = Ops::new(cx.vault, cx.schema, "generate (choices)");
        self.choices = self.gens.choices(&mut ops, req, key, field);
    }

    /// Give the field being chosen these values by hand; none lets its picker decide.
    fn choose(&mut self, values: Vec<String>, cx: &mut Cx) {
        let Some((key, field)) = self.field.clone() else {
            return;
        };
        self.change(
            |_, r| {
                Ok(match values.is_empty() {
                    true => pipeline::unpin(r, &key, &field),
                    false => pipeline::pin(r, &key, &field, values),
                })
            },
            cx,
        );
    }

    /// What the field being chosen holds now.
    fn held(&self) -> Vec<String> {
        let (Some((key, field)), Some(Ok(out))) = (&self.field, &self.out) else {
            return Vec::new();
        };
        let made = out.drafts.iter().find(|m| m.key == *key);
        made.and_then(|m| m.draft.get(field)).cloned().unwrap_or_default()
    }

    /// The choice at a place in the list: taken, or for a field that has several, put in or taken out.
    fn chose(&mut self, at: &str, cx: &mut Cx) {
        let Ok(choices) = &self.choices else { return };
        let Some(c) = at.parse().ok().and_then(|i: usize| choices.choices.get(i)) else {
            return;
        };
        let value = c.value.clone();
        if !choices.several {
            self.choose(vec![value], cx);
            return self.shut_field();
        }
        let mut held = self.held();
        match held.iter().position(|v| *v == value) {
            Some(i) => drop(held.remove(i)),
            None => held.push(value),
        }
        self.choose(held, cx);
    }

    fn shut_field(&mut self) {
        self.field = None;
        self.own.clear();
    }

    /// Show what a request makes, and have the vault check look at it.
    pub(crate) fn go(&mut self, req: Request, cx: &mut Cx) {
        self.draft(req, cx);
        self.check(cx);
    }

    fn check(&mut self, cx: &mut Cx) {
        self.checked = self.run;
        if let (Some(req), Some(Ok(_))) = (&self.req, &self.out) {
            cx.start_quietly(&format!("{CHECKED}{}", self.run), CHECK, req);
        }
    }

    pub(crate) fn change(
        &mut self,
        f: impl FnOnce(&Generators, &Request) -> Result<Request, String>,
        cx: &mut Cx,
    ) {
        let Some(req) = &self.req else { return };
        match f(&self.gens, req) {
            Ok(req) => self.go(req, cx),
            Err(why) => self.note = why,
        }
    }

    pub(crate) fn discard(&mut self) {
        self.req = None;
        self.out = None;
        self.advanced.clear();
        self.picked = None;
        self.typed.clear();
        self.shut_field();
    }

    /// The point last clicked on the world map, if a map shared one.
    fn point(cx: &Cx) -> Option<[f64; 2]> {
        let spot = cx.shared::<Spot>(POINT)?;
        spot.map.is_none().then_some(spot.at)
    }

    /// Start a new run of `id`, from the open note or at the map point.
    fn start(&mut self, id: &str, cx: &mut Cx) {
        let at = Self::point(cx).filter(|_| self.at_point);
        // Made at a map point, it reads the land there instead of an open note.
        let from = match at {
            Some(_) => self.from_near.clone(),
            None => cx.note.map(|n| n.stem.clone()),
        };
        let req = Request {
            run: id.to_string(),
            from,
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
            if let Some(why) = out.conflicts.iter().find_map(|c| c.refusal()) {
                return Err(why);
            }
            let new = out.drafts.iter().filter(|m| !m.existing);
            let names: Vec<&str> = new.map(|m| m.draft.name.as_str()).collect();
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
            "loose" => self.start_loose(rest, cx),
            "at-point" => self.at_point = !self.at_point,
            "near" => {
                let on = self.from_near.as_deref() == Some(rest);
                self.from_near = (!on).then(|| rest.to_string());
            }
            "reroll-all" => {
                let seed = self.seed();
                self.change(
                    |_, r| {
                        Ok(Request {
                            seed,
                            seeds: Default::default(),
                            rolls: Default::default(),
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
            "field" => {
                let field = rest.split_once('=').map(|(k, f)| (k.to_string(), f.to_string()));
                let again = self.field == field;
                self.shut_field();
                if !again {
                    self.picked = None;
                    self.field = field;
                    self.offer_choices(cx);
                }
            }
            "shut-field" => self.shut_field(),
            "choose" => self.chose(rest, cx),
            "use-own" => {
                let typed =
                    (self.choices.as_ref()).map_or_else(|_| vec![self.own.clone()], |c| c.typed(&self.own));
                let several = self.choices.as_ref().is_ok_and(|c| c.several);
                if typed.is_empty() {
                    return;
                }
                self.own.clear();
                if several {
                    let mut held = self.held();
                    held.extend(
                        typed
                            .into_iter()
                            .filter(|v| !held.contains(v))
                            .collect::<Vec<_>>(),
                    );
                    self.choose(held, cx);
                } else {
                    self.choose(typed, cx);
                    self.shut_field();
                }
            }
            "roll" => {
                let Some((key, field)) = rest.split_once('=') else {
                    return;
                };
                let (vault, schema) = (cx.vault, cx.schema);
                self.change(|g, r| g.reroll_field(vault, schema, r, key, field), cx);
            }
            "new" => self.change(|_, r| Ok(existing::make_new(r, rest)), cx),
            "unpin" => {
                if let Some((key, field)) = rest.split_once('=') {
                    self.change(|_, r| Ok(pipeline::unpin(r, key, field)), cx);
                }
            }
            "list" => match self.list.as_ref().is_some_and(|(name, _)| name == rest) {
                true => self.list = None,
                false => self.open_list(rest),
            },
            "roll-list" => {
                let mut rng = Rng::new(self.seed());
                let rolled = self.list.as_ref().map(|(_, l)| l.roll(&mut rng, 1));
                self.rolled = rolled.and_then(|r| r.into_iter().next());
            }
            "copy-rolled" => copy(self.rolled.clone(), cx),
            "copy" => {
                let entry = self.list.as_ref().zip(rest.parse::<usize>().ok());
                copy(
                    entry.and_then(|((_, l), i)| Some(l.choices().get(i)?.value.clone())),
                    cx,
                );
            }
            "rename" => {
                self.shut_field();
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
            _ if self.pressed(what, rest, cx) || self.move_pressed(what, rest, cx) => {}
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
            } if key
                .strip_prefix("name:")
                .is_some_and(|k| self.picked.as_deref() == Some(k)) =>
            {
                self.typed = name;
            }
            Event::Changed {
                key,
                value: Value::Text(note),
                ..
            } if key.starts_with("use:") => {
                self.shut_field();
                self.picked = None;
                self.change(|_, r| Ok(existing::use_note(r, &key[4..], &note)), cx);
            }
            Event::Changed {
                key,
                value: Value::Text(own),
                ..
            } if key == "own" => self.own = own,
            Event::Changed { key, .. } if key.starts_with("choose:") => self.chose(&key[7..], cx),
            Event::Changed { key, .. } if key.starts_with("drop:") => {
                let mut held = self.held();
                if let Some(i) = key[5..].parse().ok().filter(|i| *i < held.len()) {
                    held.remove(i);
                    self.choose(held, cx);
                }
            }
            Event::Changed {
                key,
                value,
                done: true,
                ..
            } if self.told_by(&key, &value, cx) || self.move_told(&key, &value, cx) => {}
            Event::VaultChanged => {
                self.load();
                self.find_loose(cx);
                self.look_round(cx);
                // The draft was made for the vault as it was: a name may be taken now.
                if self.locking.is_none()
                    && let Some(req) = self.req.clone()
                {
                    let note = std::mem::take(&mut self.note);
                    self.go(req, cx);
                    self.note = note;
                }
            }
            Event::Done { key, result, .. } if key == LOCK => self.locked(result),
            Event::Done { key, result, .. } if key == PRESET => {
                self.note = match result {
                    Ok(_) => String::new(),
                    Err(why) => why,
                };
                self.look_up(cx);
            }
            Event::Done { key, result, .. } => match key.strip_prefix(CHECKED) {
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
            Event::NoteOpened if self.checked != self.run => {
                self.find_loose(cx);
                self.check(cx);
            }
            Event::Shared { .. } => self.look_round(cx),
            Event::NoteOpened => self.find_loose(cx),
            _ => cx.same(),
        }
    }

    fn save(&self) -> Saved {
        let kept = Kept {
            next: Some(self.next),
            at_point: self.at_point,
            draft: self.req.clone(),
        };
        Saved::own(serde_json::to_string(&kept).unwrap_or_default())
    }

    fn view(&mut self, cx: &Cx) -> Node {
        let mut page = vec![heading(1, "Generate")];
        let point = Self::point(cx);
        if let Some([x, y]) = point {
            let (label, style) = match self.at_point {
                true => ("Using the map point", "primary"),
                false => ("Use the map point", "plain"),
            };
            page.push(row([
                button("at-point", label).style(style),
                small(format!("Last clicked on the map: {x:.3}, {y:.3}")),
            ]));
        }
        let at_point = self.at_point && point.is_some();
        if at_point && !self.near.is_empty() {
            let mut all = vec![small("Placed here:")];
            for name in &self.near {
                let on = self.from_near.as_ref() == Some(name);
                let style = if on { "primary" } else { "plain" };
                all.push(
                    button(format!("near:{name}"), format!("Start from {name}"))
                        .style(style)
                        .small(),
                );
            }
            page.push(row(all).prop("wrap", true).gap(3.5));
        }
        page.push(small(match cx.note {
            _ if at_point => format!(
                "Starts from {}. Nothing is written until you choose Create notes.",
                match &self.from_near {
                    Some(name) => format!("{name}, at the map point"),
                    None => "the map point".into(),
                }
            ),
            Some(n) => format!(
                "Starts from the open note: {}. Nothing is written until you choose Create notes.",
                n.stem
            ),
            None => {
                "Open a note to start from it (a city, a house…). Nothing is written until you choose Create notes."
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
        page.extend(self.loose_ends());
        // Made at a map point with no note, every one may be tried.
        let near = self.from_near.as_ref();
        page.extend(self.offers(match at_point {
            true => near.and_then(|n| match cx.vault.resolve(n)? {
                Target::Note(i) => Some(&cx.vault.notes[i]),
                Target::File => None,
            }),
            false => cx.note,
        }));
        page.extend(self.browse());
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
            (self.catalog.iter()).partition(|e| note.is_none_or(|n| e.fits(&n.traits)));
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
            let mut list = vec![small("Unavailable for this note")];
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
        page.push(self.advanced(req));
        page.push(
            row([
                button("reroll-all", "Reroll everything"),
                button("lock", "Create notes")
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
        page.extend(there(out));
        page.extend(self.conflicts(out));
        page.extend(out.moves.iter().map(crate::moves::card));
        page.extend(gaps(out));
        page.extend(surroundings(out));
        page.extend(out.drafts.iter().map(|m| self.made(req, m)));
        page.extend(changed(out));
        page.push(small(format!(
            "Seed {}. Reroll changes one item. Pinned fields and custom names are kept.",
            req.seed
        )));
        page
    }

    fn conflicts(&self, out: &Outcome) -> Option<Node> {
        if out.conflicts.is_empty() && self.new_errors == 0 {
            return None;
        }
        let mut list = vec![strong("Conflicts")];
        for c in &out.conflicts {
            let fixers = (c.fixers.iter()).map(|f| button(format!("fix:{}={f}", c.id), capital(f)).small());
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
            true => "(unnamed)",
            false => d.name.as_str(),
        };
        let mut top = vec![strong(title)];
        if m.existing {
            top.push(badge("existing note"));
        }
        if req.pins.get(key).is_some_and(|p| p.contains_key("name")) {
            top.push(small("named by hand"));
        }
        top.push(small(format!("{key} · {} · {}", d.traits.join(" + "), d.folder)));
        top.push(space().grow());
        let use_note = |label: &str| {
            let one = d.traits.first().map(String::as_str).unwrap_or("note");
            let pick = pick_note(format!("use:{key}"), label, format!("Choose {}", a_an(one)));
            pick.prop("traits", vec![one.to_string()]).style("ghost").small()
        };
        if !m.existing {
            top.push(button(format!("rename:{key}"), "Set name").style("ghost").small());
            top.push(use_note("Use existing note"));
            top.push(button(format!("reroll:{key}"), "Reroll").small());
        } else if req.existing.contains_key(key) {
            top.push(use_note("Choose another"));
            top.push(button(format!("new:{key}"), "Make a new one").small());
        }
        if m.existing && !d.picked.is_empty() {
            top.push(button(format!("reroll:{key}"), "Reroll").small());
        }
        let mut all = vec![row(top).prop("wrap", true)];
        let picked = self.picked.as_ref() == Some(key);
        if picked {
            all.push(row([
                input(format!("name:{key}"), self.typed.as_str())
                    .prop("placeholder", "Custom name")
                    .prop("focus", true)
                    .small()
                    .width(260.),
                button(format!("use-name:{key}"), "Use this name").prop("enter", true),
                button(format!("roll:{key}=name"), "Reroll name").style("ghost"),
            ]));
        }
        // `_` fields only steer the other picks and are never written.
        let shown = |f: &str| f != "status" && f != "name" && !f.starts_with('_');
        let passed_on = d.fields.iter().map(|(f, _)| f).filter(|f| !d.picked.contains(f));
        for f in passed_on.chain(&d.picked).filter(|f| shown(f)) {
            let value = match d.get(f).filter(|v| !v.is_empty()) {
                Some(v) => text(v.join(", ")),
                None if d.ask.contains(f) => text("To fill in").muted(),
                None if d.blank.contains(f) => text("Empty").muted(),
                None => continue,
            };
            // In a note that is there, only what is filled in or given by hand can be chosen again.
            let ours = d.picked.contains(f) || req.pins.get(key).is_some_and(|p| p.contains_key(f));
            if m.existing && !ours {
                all.push(row([text(f.as_str()).muted().width(120.), value.grow()]));
                continue;
            }
            all.extend(self.field_row(req, m, f, value));
        }
        if m.existing && all.len() == 1 {
            all.push(small("Nothing in this note changes."));
        }
        card(all)
            .gap(3.5)
            .pad(7.)
            .prop("border", if picked { "accent" } else { "border" })
    }
}

// Choosing a value, and the lists on their own.
impl GeneratePanel {
    /// A field of a draft: its value, which a click changes, and under it what it could be.
    fn field_row(&self, req: &Request, m: &Made, f: &str, value: Node) -> Vec<Node> {
        let key = &m.key;
        let at = format!("{key}={f}");
        let pinned = req.pins.get(key).is_some_and(|p| p.contains_key(f));
        let mut line = vec![text(f).muted().width(120.), value.grow()];
        if pinned {
            line.push(small("pinned"));
            line.push(icon_button(format!("unpin:{at}"), "pin-off", format!("Unpin {f}")).small());
        }
        // One the starting note passed on has nothing to roll.
        if m.draft.picked.iter().any(|p| p == f) {
            line.push(icon_button(format!("roll:{at}"), "dices", format!("Reroll {f}")).small());
        }
        let open = (self.field.as_ref()).is_some_and(|(k, name)| k == key && name == f);
        let line = row(line)
            .key(format!("field:{at}"))
            .prop("clicks", true)
            .tip(format!("Choose {f}"))
            .gap(5.);
        std::iter::once(line)
            .chain(open.then(|| self.chooser()))
            .collect()
    }

    /// What the field could be, narrowed by what is typed, which may be used as it is too.
    fn chooser(&self) -> Node {
        let mut all = vec![row([
            input("own", self.own.as_str())
                .prop("placeholder", "Filter, or type a value")
                .prop("live", true)
                .prop("focus", true)
                .small()
                .grow(),
            button("use-own", "Use this value")
                .prop("enter", true)
                .small()
                .disabled(self.own.trim().is_empty()),
            icon_button("shut-field", "x", "Close").small(),
        ])];
        let choices = match &self.choices {
            Ok(c) => c,
            Err(why) => {
                all.push(text(why.as_str()).colour("danger"));
                return boxed(all);
            }
        };
        if let Some([low, high]) = choices.range {
            all.push(small(format!("A number from {low} to {high}")));
        } else if choices.choices.is_empty() {
            all.push(small("Nothing to choose from: type a value."));
        }
        let held = self.held();
        let wanted = self.own.trim().to_lowercase();
        let found: Vec<_> = (choices.choices.iter().enumerate())
            .filter(|(_, c)| c.value.to_lowercase().contains(&wanted))
            .collect();
        let weighted = uneven(choices.choices.iter().map(|c| c.weight));
        let mut list = Vec::new();
        // What it holds that isn't among them, typed or put there by a tie, can be taken out too.
        for (i, v) in held.iter().enumerate().filter(|_| choices.several) {
            if !choices.choices.iter().any(|c| c.value == *v) {
                list.push(row([ticked(format!("drop:{i}"), v, true)]).prop("pad-x", 5.));
            }
        }
        for (i, c) in found.iter().take(SHOWN) {
            let (key, on) = (format!("choose:{i}"), held.contains(&c.value));
            let mut line = vec![match choices.several {
                true => ticked(key.as_str(), &c.value, on),
                false => text(c.value.as_str()).grow(),
            }];
            if weighted {
                line.push(small(weight(c.weight)));
            }
            let line = row(line).prop("pad-x", 5.).prop("rounded", 3.);
            list.push(match choices.several {
                true => line,
                false if on => line.key(key).prop("clicks", true).prop("background", "hover"),
                false => line.key(key).prop("clicks", true),
            });
        }
        if found.len() > SHOWN {
            list.push(small(format!("{} more: type to filter", found.len() - SHOWN)));
        }
        if !list.is_empty() {
            all.push(
                scroll("choices", [column(list).gap(2.)])
                    .prop("fit", true)
                    .prop("max-height", 220.),
            );
        }
        boxed(all)
    }

    /// The vault's lists, to read, roll on or copy from without making anything.
    fn browse(&self) -> Option<Node> {
        if self.lists.is_empty() {
            return None;
        }
        let name = self.list.as_ref().map(|(name, _)| name);
        let buttons = self.lists.iter().map(|(l, n)| {
            button(format!("list:{l}"), format!("{l} ({n})"))
                .style(if name == Some(l) { "primary" } else { "plain" })
                .small()
        });
        let mut all = vec![row(buttons).prop("wrap", true).gap(3.5)];
        if let Some((_, list)) = &self.list {
            let mut roll = vec![button("roll-list", "Roll").small()];
            if let Some(rolled) = &self.rolled {
                roll.push(strong(rolled.as_str()).grow());
                roll.push(icon_button("copy-rolled", "copy", "Copy").small());
            }
            all.push(row(roll));
            let entries = list.choices();
            let weighted = uneven(entries.iter().map(|c| c.weight));
            let mut lines: Vec<Node> = (entries.iter().enumerate().take(ENTRIES))
                .map(|(i, c)| {
                    let mut line = vec![
                        text((i + 1).to_string()).muted().width(28.),
                        text(c.value.as_str()).grow(),
                    ];
                    if weighted {
                        line.push(small(weight(c.weight)));
                    }
                    line.push(icon_button(format!("copy:{i}"), "copy", format!("Copy {}", c.value)).small());
                    row(line)
                })
                .collect();
            if entries.len() > ENTRIES {
                lines.push(small(format!("{} more", entries.len() - ENTRIES)));
            }
            all.push(
                scroll("entries", [column(lines).gap(2.)])
                    .prop("fit", true)
                    .prop("max-height", 260.),
            );
        }
        Some(group("lists", "Lists", [column(all).gap(7.)]).prop("folded", true))
    }
}

fn capital(word: &str) -> String {
    let mut c = word.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

fn copy(words: Option<String>, cx: &mut Cx) {
    if let Some(words) = words {
        cx.say(format!("Copied: {words}"));
        cx.copy(words);
    }
}

/// Whether some come up more often than others.
fn uneven(weights: impl IntoIterator<Item = f64>) -> bool {
    let mut all = weights.into_iter();
    all.next().is_some_and(|first| all.any(|w| w != first))
}

fn weight(w: f64) -> String {
    format!("weight {w}")
}

fn ticked(key: impl Into<String>, words: &str, on: bool) -> Node {
    let node = Node::new("checkbox").key(key).prop("text", words);
    node.prop("on", on).grow()
}

fn boxed(all: Vec<Node>) -> Node {
    column(all)
        .gap(5.)
        .pad(7.)
        .prop("border", "accent")
        .prop("rounded", 5.)
}

/// What was there already, that a stage made none of or fewer for.
fn there(out: &Outcome) -> Option<Node> {
    (!out.found.is_empty()).then(|| {
        let line = |f: &There| {
            let name = small(format!("{} of {}", f.stage, f.of)).width(200.);
            row([name, text(f.notes.join(", ")).grow()])
        };
        column(std::iter::once(strong("Already there")).chain(out.found.iter().map(line))).gap(3.5)
    })
}

/// What it changes in notes the vault has.
fn changed(out: &Outcome) -> Option<Node> {
    (!out.changes.is_empty()).then(|| {
        let mut all = vec![strong("Changes to existing notes")];
        for c in &out.changes {
            let added = c.now.iter().filter(|v| !c.was.contains(v));
            let gone = c.was.iter().filter(|v| !c.now.contains(v));
            let mut said: Vec<String> = added.map(|v| format!("adds {v}")).collect();
            said.extend(gone.map(|v| format!("removes {v}")));
            all.push(row([
                small(format!("{} · {}", c.note, c.field)).width(200.),
                text(said.join(", ")).grow(),
            ]));
        }
        card(all).gap(3.5).pad(7.)
    })
}

/// What the world didn't say, that the run had to guess around: lore to write.
fn gaps(out: &Outcome) -> Option<Node> {
    let gaps: std::collections::BTreeSet<&String> = out.drafts.iter().flat_map(|m| &m.draft.gaps).collect();
    (!gaps.is_empty()).then(|| {
        let lines = gaps.into_iter().map(|g| small(g.as_str()));
        column(std::iter::once(strong("Missing information")).chain(lines)).gap(3.5)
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

pub(crate) fn a_an(word: &str) -> String {
    let an = word.starts_with(['a', 'e', 'i', 'o', 'u']);
    format!("{} {word}", if an { "an" } else { "a" })
}

pub(crate) fn small(t: impl Into<String>) -> Node {
    text(t).style("small").muted()
}

pub(crate) fn strong(t: impl Into<String>) -> Node {
    text(t).style("strong")
}
