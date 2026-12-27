//! The Advanced section of the Generate panel: a row for each stage of the run, unfolded to change how
//! many it makes, how often, from which notes, and what their fields may be.

use lorewright_core::vault::Target;
use lorewright_gen::options::{self, Limit, Options};
use lorewright_gen::pipeline::{Outcome, Request};
use lorewright_gen::service::Kind;
use lorewright_gen::{Choices, existing};
use lorewright_panel::{
    Cx, Node, Value, button, choice, column, divider, icon, icon_button, input, option, pick_note, row,
    space, text,
};

use crate::panel::{GeneratePanel, a_an, small, strong};

/// The most notes a stage may be asked for at once.
pub(crate) const MOST: usize = 100;
/// A change that keeps or deletes a preset.
pub(crate) const PRESET: &str = "preset";
/// How many values are offered at once for a field.
const OFFERED: usize = 200;

/// What the section shows.
pub(crate) struct Advanced {
    open: bool,
    /// The stages of the run.
    pub(crate) kinds: Vec<Kind>,
    /// The stage that is unfolded, and what the fields of its drafts could be.
    stage: Option<String>,
    could: Result<Vec<Choices>, String>,
    /// Fields of it on show that aren't limited yet.
    added: Vec<String>,
    /// The presets for this run, and the one in use.
    pub(crate) presets: Vec<(String, options::Saved)>,
    preset: Option<String>,
    /// What is typed for the name of a preset, while one is being named.
    naming: Option<String>,
}

impl Advanced {
    pub(crate) fn new(open: bool) -> Self {
        Advanced {
            open,
            kinds: Vec::new(),
            stage: None,
            could: Ok(Vec::new()),
            added: Vec::new(),
            presets: Vec::new(),
            preset: None,
            naming: None,
        }
    }

    /// The same with nothing in it, for another run.
    pub(crate) fn clear(&mut self) {
        *self = Advanced::new(self.open);
    }
}

impl GeneratePanel {
    /// Read what the section shows again: the files, the vault or the run have changed.
    pub(crate) fn look_up(&mut self, cx: &Cx) {
        let Some(req) = &self.req else {
            return;
        };
        self.advanced.kinds = self.gens.kinds(&req.run, cx.schema).unwrap_or_default();
        let all = self.gens.presets().unwrap_or_default().into_iter();
        self.advanced.presets = all.filter(|(_, p)| p.run == req.run).collect();
        if let Some(stage) = &self.advanced.stage {
            let mut ops = lorewright_core::ops::Ops::new(cx.vault, cx.schema, "generate (fields)");
            self.advanced.could = self.gens.fields(&mut ops, req, stage);
        }
    }

    fn told(&mut self, stage: &str, change: impl FnOnce(&mut Options), cx: &mut Cx) {
        self.change(|_, r| Ok(options::set(r, stage, change)), cx);
    }

    fn limit(&mut self, at: &str, change: impl FnOnce(&mut Limit), cx: &mut Cx) {
        if let Some((stage, field)) = at.split_once('.') {
            self.change(|_, r| Ok(options::limit(r, stage, field, change)), cx);
        }
    }

    fn could_be(&self, field: &str) -> Option<&Choices> {
        let all = self.advanced.could.as_ref().ok()?;
        all.iter().find(|c| c.field == field)
    }

    fn kind(&self, stage: &str) -> Option<&Kind> {
        self.advanced.kinds.iter().find(|k| k.stage.id == stage)
    }

    /// A button of the section's was pressed. False when it isn't one.
    pub(crate) fn pressed(&mut self, what: &str, rest: &str, cx: &mut Cx) -> bool {
        match what {
            "advanced" => self.advanced.open = !self.advanced.open,
            "open-stage" => {
                let again = self.advanced.stage.as_deref() == Some(rest);
                self.advanced.stage = (!again).then(|| rest.to_string());
                self.advanced.added.clear();
                self.look_up(cx);
            }
            "reset-all" => {
                self.advanced.preset = None;
                self.advanced.added.clear();
                self.change(
                    |_, r| {
                        Ok(Request {
                            off: Vec::new(),
                            options: Default::default(),
                            existing: Default::default(),
                            ..r.clone()
                        })
                    },
                    cx,
                );
            }
            "remove-note" => self.change(|_, r| Ok(existing::make_new(r, rest)), cx),
            "reset-count" => self.told(rest, |o| o.count = None, cx),
            "reset-field" => {
                if let Some((_, field)) = rest.split_once('.') {
                    self.advanced.added.retain(|f| f != field);
                }
                self.limit(rest, |l| *l = Limit::default(), cx);
            }
            "disallow" => {
                if let Some((at, i)) = rest.rsplit_once('=') {
                    let i: usize = i.parse().unwrap_or(usize::MAX);
                    let without = |l: &mut Limit| {
                        if i < l.only.len() {
                            l.only.remove(i);
                        }
                    };
                    self.limit(at, without, cx);
                }
            }
            "not-between" => {
                if let Some((stage, i)) = rest.rsplit_once('=') {
                    let i: usize = i.parse().unwrap_or(usize::MAX);
                    let without = |o: &mut Options| {
                        if i < o.between.len() {
                            o.between.remove(i);
                        }
                    };
                    self.told(stage, without, cx);
                }
            }
            "name-preset" => {
                self.advanced.naming = match self.advanced.naming {
                    Some(_) => None,
                    None => Some(self.advanced.preset.clone().unwrap_or_default()),
                };
            }
            "save-preset" => self.save_preset(cx),
            "delete-preset" => {
                if let Some(name) = self.advanced.preset.take() {
                    let asked =
                        cx.change_here(PRESET, "Delete preset", |ops| self.gens.delete_preset(ops, &name));
                    self.note = asked.err().unwrap_or_default();
                }
            }
            _ => return false,
        }
        true
    }

    /// A control of the section's has a new value. False when it isn't one.
    pub(crate) fn told_by(&mut self, key: &str, value: &Value, cx: &mut Cx) -> bool {
        let (what, rest) = key.split_once(':').unwrap_or((key, ""));
        let said = match value {
            Value::Text(t) => t.trim(),
            _ => "",
        };
        match what {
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
            "count-low" | "count-high" => {
                let Some(n) = said.parse::<usize>().ok().map(|n| n.min(MOST)) else {
                    return true;
                };
                let usual = self.kind(rest).map(|k| k.stage.usual()).unwrap_or([1, 1]);
                let high = what == "count-high";
                let set = |o: &mut Options| {
                    let [a, b] = o.count.unwrap_or(usual);
                    let now = if high { [a.min(n), n] } else { [n, b.max(n)] };
                    // Leaving a box without changing it isn't a change.
                    if now != [a, b] {
                        o.count = Some(now);
                    }
                };
                self.told(rest, set, cx);
            }
            "chance" => self.told(rest, |o| o.chance = odds(said), cx),
            "surnames" => self.told(rest, |o| o.same_surnames = said == "allow", cx),
            "add-note" if !said.is_empty() => {
                let Some(place) = self.free_place(rest) else {
                    return true;
                };
                self.change(|_, r| Ok(existing::use_note(r, &place, said)), cx);
            }
            "between" | "with" if !said.is_empty() => {
                // The picker gives a path.
                let note = |i: usize| cx.vault.notes[i].stem.clone();
                let who = match cx.vault.resolve(said) {
                    Some(Target::Note(i)) if what == "with" => note(i),
                    _ => said.to_string(),
                };
                self.told(rest, |o| o.between.push(who), cx);
            }
            "low" | "high" => {
                let Ok(n) = said.parse::<i64>() else {
                    return true;
                };
                let field = rest.split_once('.').map_or("", |(_, f)| f);
                let usual = self.could_be(field).and_then(Choices::numbers).unwrap_or([n, n]);
                let high = what == "high";
                let set = |l: &mut Limit| {
                    let [a, b] = l.range.unwrap_or(usual);
                    let now = if high { [a.min(n), n] } else { [n, b.max(n)] };
                    if now != [a, b] {
                        l.range = Some(now);
                    }
                };
                self.limit(rest, set, cx);
            }
            "allow" => {
                let field = rest.split_once('.').map_or("", |(_, f)| f);
                let typed = self.could_be(field).map(|c| c.typed(said)).unwrap_or_default();
                let add = |l: &mut Limit| {
                    for v in typed {
                        if !l.only.contains(&v) {
                            l.only.push(v);
                        }
                    }
                };
                self.limit(rest, add, cx);
            }
            "odds" => self.limit(rest, |l| l.chance = odds(said), cx),
            "add-field" => self.advanced.added.push(said.to_string()),
            "presets" => {
                let all = &self.advanced.presets;
                if let Some((name, p)) = all.iter().find(|(name, _)| name == said).cloned() {
                    self.change(|_, r| Ok(p.onto(r)), cx);
                    self.advanced.preset = Some(name);
                }
            }
            "preset-name" => self.advanced.naming = Some(said.to_string()),
            _ => return false,
        }
        true
    }

    fn save_preset(&mut self, cx: &mut Cx) {
        let (Some(name), Some(req)) = (&self.advanced.naming, &self.req) else {
            return;
        };
        let asked = cx.change_here(PRESET, "Save preset", |ops| self.gens.save_preset(ops, name, req));
        self.note = match asked {
            Ok(()) => {
                self.advanced.preset = self.advanced.naming.take();
                String::new()
            }
            Err(why) => why,
        };
    }

    /// The first place of a stage that no note of the vault's fills, when its places all hang on one note.
    fn free_place(&self, stage: &str) -> Option<String> {
        let (req, prefix) = (self.req.as_ref()?, self.only_parent(stage)?);
        let mut places = (0..).map(|i| format!("{prefix}{stage}.{i}"));
        places.find(|k| !req.existing.contains_key(k))
    }

    /// What the keys of a stage's drafts start with, when they all start alike.
    fn only_parent(&self, stage: &str) -> Option<String> {
        let from = self.kind(stage)?.stage.from.as_deref();
        let Some(from) = from.filter(|f| *f != "start") else {
            return Some(String::new());
        };
        let Some(Ok(out)) = &self.out else { return None };
        let mut parents = out.drafts.iter().filter(|m| m.stage == from);
        let first = parents.next().filter(|_| parents.next().is_none())?;
        Some(format!("{}/", first.key))
    }

    /// The section.
    pub(crate) fn advanced(&self, req: &Request) -> Node {
        let adv = &self.advanced;
        let changes =
            req.off.len() + req.existing.len() + req.options.values().map(Options::changes).sum::<usize>();
        let mut title = vec![arrow(adv.open), strong("Advanced")];
        match changes {
            0 => {}
            1 => title.push(small("1 change")),
            n => title.push(small(format!("{n} changes"))),
        }
        let title = row(title).key("advanced").prop("clicks", true).gap(5.).grow();
        let mut head = vec![title];
        if !adv.presets.is_empty() {
            let one = |(name, _): &(String, _)| {
                let on = adv.preset.as_ref() == Some(name);
                option(name.as_str(), name.as_str()).prop("checked", on)
            };
            let menu = lorewright_panel::menu("presets", "Presets", adv.presets.iter().map(one));
            head.push(menu.small());
        }
        if adv.preset.is_some() {
            head.push(button("delete-preset", "Delete preset").style("ghost").small());
        }
        if !req.options.is_empty() || !req.off.is_empty() {
            head.push(button("name-preset", "Save preset").small());
        }
        if changes > 0 {
            head.push(button("reset-all", "Reset all").style("ghost").small());
        }
        let mut all = vec![row(head).prop("wrap", true).gap(5.)];
        if let Some(name) = &adv.naming {
            all.push(row([
                input("preset-name", name.as_str())
                    .prop("placeholder", "Preset name")
                    .prop("focus", true)
                    .small()
                    .width(260.),
                button("save-preset", "Save").prop("enter", true).small(),
            ]));
        }
        if adv.open {
            for k in &adv.kinds {
                all.push(divider());
                all.push(self.stage_row(req, k));
                if adv.stage.as_deref() == Some(&k.stage.id) && !req.off.contains(&k.stage.id) {
                    all.extend(self.stage_options(req, k));
                }
            }
        }
        column(all)
            .gap(5.)
            .pad(7.)
            .prop("border", "border")
            .prop("rounded", 5.)
    }

    /// A stage: whether it is on, and in a few words what it makes.
    fn stage_row(&self, req: &Request, k: &Kind) -> Node {
        let id = &k.stage.id;
        let off = req.off.contains(id);
        let tick = match k.stage.optional {
            true => {
                let tick = Node::new("checkbox").key(format!("stage:{id}")).prop("on", !off);
                tick.tip(format!("Make {id}"))
            }
            false => space(),
        };
        let open = self.advanced.stage.as_ref() == Some(id) && !off;
        let line = row([
            strong(id.as_str()).width(125.),
            small(self.in_short(req, k)).grow(),
            arrow(open),
        ]);
        let line = match off {
            true => line,
            false => line.key(format!("open-stage:{id}")).prop("clicks", true),
        };
        row([row([tick]).width(18.), line.gap(5.).grow()]).gap(5.)
    }

    fn in_short(&self, req: &Request, k: &Kind) -> String {
        let id = &k.stage.id;
        if req.off.contains(id) {
            return "off".into();
        }
        let mut said = Vec::new();
        let own = req.options.get(id);
        if let Some(Ok(out)) = &self.out {
            let made = out.drafts.iter().filter(|m| m.stage == *id);
            let (used, new): (Vec<_>, Vec<_>) = made.partition(|m| m.existing);
            let here = here(out, id);
            if here > 0 {
                said.push(format!("{here} already there"));
            }
            match used.as_slice() {
                [] => {}
                [one] => said.push(format!("{}, existing note", one.draft.name)),
                many => said.push(format!("{} existing notes", many.len())),
            }
            if k.stage.ties.is_some() {
                let count = own.and_then(|o| o.count).unwrap_or(k.stage.usual());
                let pairs = if count == [1, 1] { "pair" } else { "pairs" };
                said.push(format!("{} {pairs}", from_to(count)));
                match own.map(|o| o.between.as_slice()) {
                    Some([a]) => said.push(format!("{} with anyone", called(out, a))),
                    Some([a, b, ..]) => said.push(format!("{} with {}", called(out, a), called(out, b))),
                    _ => {}
                }
            } else if let Some(to) = &k.stage.to {
                said.push(format!("adds to {to}"));
            } else if !new.is_empty() || used.is_empty() {
                said.push(format!("{} new", new.len()));
            }
        }
        match own.map_or(0, |o| o.fields.len()) {
            0 => {}
            1 => said.push("1 field limited".into()),
            n => said.push(format!("{n} fields limited")),
        }
        said.join(" · ")
    }

    /// What can be changed about a stage.
    fn stage_options(&self, req: &Request, k: &Kind) -> Vec<Node> {
        let Some(Ok(out)) = &self.out else {
            return Vec::new();
        };
        let (id, st) = (&k.stage.id, &k.stage);
        let usual = Options::default();
        let own = req.options.get(id).unwrap_or(&usual);
        let mut all = Vec::new();

        let [low, high] = own.count.unwrap_or(st.usual());
        let there = here(out, id);
        let from = out
            .drafts
            .iter()
            .filter(|m| Some(&m.stage) == st.from.as_ref())
            .count();
        let per = match &st.from {
            Some(f) if from > 1 => format!("for each of the {from} {f}. "),
            _ => String::new(),
        };
        let hint = match (own.count.is_some(), there) {
            (false, 0) => format!("{per}Default"),
            (false, n) => format!("{per}Default, counting the {n} already there"),
            (true, 0) => format!("{per}Default {}", from_to(st.usual())),
            (true, n) => format!("{per}New ones, beside the {n} already there"),
        };
        let mut count = vec![
            number(format!("count-low:{id}"), low as i64),
            small("to"),
            number(format!("count-high:{id}"), high as i64),
            small(hint).grow(),
        ];
        if own.count.is_some() {
            count.push(reset(format!("reset-count:{id}"), "count"));
        }
        if st.to.is_none() {
            all.push(line("Count", count));
        }

        if st.chance.is_some() || own.chance.is_some() {
            all.push(line(
                "Chance",
                vec![odds_choice(format!("chance:{id}"), st.chance, own.chance)],
            ));
        }
        if st.ties.is_some() {
            all.push(self.between(out, k, &own.between));
        } else if st.to.is_some() {
            // Only notes that are made are added to.
        } else if let (Some(one), true) = (k.makes.first(), self.only_parent(id).is_some()) {
            let prefix = self.only_parent(id).unwrap_or_default();
            let ours = |key: &&String| {
                let place = key.strip_prefix(&format!("{prefix}{id}."));
                place.is_some_and(|i| i.parse::<usize>().is_ok())
            };
            let mut notes: Vec<Node> = (req.existing.keys().filter(ours))
                .map(|key| chip(format!("remove-note:{key}"), &called(out, key)))
                .collect();
            let filled = notes.len();
            let pick = pick_note(
                format!("add-note:{id}"),
                "Add note",
                format!("Choose {}", a_an(one)),
            );
            notes.push(pick.prop("traits", vec![one.clone()]).small());
            match filled {
                0 => notes.push(small("Used in place of new ones")),
                n => notes.push(small(format!("{n} in place of new ones"))),
            }
            all.push(line("Existing notes", notes));
        }
        if k.people && st.to.is_none() {
            let value = if own.same_surnames { "allow" } else { "avoid" };
            let ways = [option("avoid", "Avoid"), option("allow", "Allow")];
            all.push(line(
                "Shared surnames",
                vec![
                    choice(format!("surnames:{id}"), value, ways).prop("small", true),
                    small("With people they aren't related to"),
                ],
            ));
        }
        if st.ties.is_none() {
            all.extend(self.fields(id, own));
        }
        all
    }

    /// Who a stage's ties are between.
    fn between(&self, out: &Outcome, k: &Kind, chosen: &[String]) -> Node {
        let id = &k.stage.id;
        let among = k.stage.among.as_deref().unwrap_or_default();
        let mut all: Vec<Node> = (chosen.iter().enumerate())
            .map(|(i, who)| chip(format!("not-between:{id}={i}"), &called(out, who)))
            .collect();
        if chosen.len() < 2 {
            let drafts = out.drafts.iter().filter(|m| m.stage == among);
            let drafts = drafts.map(|m| (m.key.clone(), called(out, &m.key)));
            let there = out
                .found
                .iter()
                .filter(|f| f.stage == among)
                .flat_map(|f| &f.notes);
            let mut who: Vec<(String, String)> =
                drafts.chain(there.map(|n| (n.clone(), n.clone()))).collect();
            who.retain(|(key, _)| !chosen.contains(key));
            let one = |(key, name): &(String, String)| option(key.as_str(), name.as_str());
            let anyone = format!("Anyone in {among}");
            let menu = lorewright_panel::menu(format!("between:{id}"), anyone, who.iter().map(one));
            all.push(menu.small().disabled(who.is_empty()));
            all.push(pick_note(format!("with:{id}"), "Choose note", "Choose a note").small());
        }
        line("Between", all)
    }

    /// The fields that are limited, and a menu of the others.
    fn fields(&self, stage: &str, own: &Options) -> Vec<Node> {
        let could = match &self.advanced.could {
            Ok(all) => all,
            Err(why) => return vec![text(why.as_str()).colour("danger")],
        };
        let on_show = |f: &str| own.fields.contains_key(f) || self.advanced.added.iter().any(|a| a == f);
        let plain = Limit::default();
        let mut all: Vec<Node> = (could.iter())
            .filter(|c| on_show(&c.field))
            .map(|c| field_line(stage, c, own.fields.get(&c.field).unwrap_or(&plain)))
            .collect();
        // One this draft doesn't have can still be let go.
        for f in own
            .fields
            .keys()
            .filter(|f| !could.iter().any(|c| c.field == **f))
        {
            let note = small("Not a field of this draft").grow();
            all.push(line(f, vec![note, reset(format!("reset-field:{stage}.{f}"), f)]));
        }
        // `_` fields only steer the others, and one with a single value has nothing to choose.
        let free = |c: &&Choices| {
            let some = c.choices.len() > 1 || c.range.is_some() || c.chance.is_some();
            some && !on_show(&c.field) && !c.field.starts_with('_')
        };
        let rest: Vec<Node> = (could.iter().filter(free))
            .map(|c| option(c.field.as_str(), c.field.as_str()))
            .collect();
        if !rest.is_empty() {
            let menu = lorewright_panel::menu(format!("add-field:{stage}"), "Add field", rest);
            all.push(line(
                "Fields",
                vec![menu.small(), small("Limit what a field may be")],
            ));
        } else if could.is_empty() {
            all.push(line("Fields", vec![small("Nothing new is made here to limit")]));
        }
        all
    }
}

/// What a field may be.
fn field_line(stage: &str, c: &Choices, own: &Limit) -> Node {
    let at = format!("{stage}.{}", c.field);
    let mut all = Vec::new();
    if c.chance.is_some() || own.chance.is_some() {
        all.push(odds_choice(format!("odds:{at}"), c.chance, own.chance));
    }
    if let Some([low, high]) = c.numbers() {
        let [a, b] = own.range.unwrap_or([low, high]);
        all.push(number(format!("low:{at}"), a));
        all.push(small("to"));
        all.push(number(format!("high:{at}"), b));
        all.push(small(format!("Default {low} to {high}")));
    } else {
        let chips = own.only.iter().enumerate();
        all.extend(chips.map(|(i, v)| chip(format!("disallow:{at}={i}"), &plain(v))));
        let left = c.choices.iter().filter(|c| !own.only.contains(&c.value));
        let offers = left
            .take(OFFERED)
            .map(|c| option(c.value.as_str(), plain(&c.value)));
        all.push(
            input(format!("allow:{at}"), "")
                .prop("placeholder", "Add value")
                .prop("enter", true)
                .small()
                .width(130.)
                .children(offers),
        );
        all.push(small(match own.only.len() {
            0 => "Any value".to_string(),
            n => format!("{n} of {} allowed", c.choices.len().max(n)),
        }));
    }
    all.push(space().grow());
    all.push(reset(format!("reset-field:{at}"), &c.field));
    line(&c.field, all)
}

/// How many notes a stage found there already.
fn here(out: &Outcome, stage: &str) -> usize {
    let found = out.found.iter().filter(|f| f.stage == stage);
    found.map(|f| f.notes.len()).sum()
}

/// The name of whoever is at a draft's key, or of the note that this is.
fn called(out: &Outcome, who: &str) -> String {
    let made = out.drafts.iter().find(|m| m.key == who);
    made.map_or_else(|| who.to_string(), |m| m.staged_as.clone())
}

fn plain(value: &str) -> String {
    let links = lorewright_core::note::links(value);
    links.into_iter().next().unwrap_or_else(|| value.to_string())
}

fn from_to([low, high]: [usize; 2]) -> String {
    match low == high {
        true => low.to_string(),
        false => format!("{low} to {high}"),
    }
}

fn odds(said: &str) -> Option<f64> {
    match said {
        "never" => Some(0.),
        "always" => Some(1.),
        _ => None,
    }
}

fn odds_choice(key: String, usual: Option<f64>, own: Option<f64>) -> Node {
    let value = match own {
        Some(c) if c <= 0. => "never",
        Some(c) if c >= 1. => "always",
        _ => "sometimes",
    };
    let between = own.filter(|c| (0.001..0.999).contains(c)).or(usual);
    let sometimes = match between {
        Some(c) => format!("Sometimes, {}%", (c * 100.).round()),
        None => "Default".into(),
    };
    let ways = [
        option("never", "Never"),
        option("sometimes", sometimes),
        option("always", "Always"),
    ];
    choice(key, value, ways).prop("small", true)
}

/// Something chosen, which a click lets go.
fn chip(key: String, name: &str) -> Node {
    button(key, name).icon("x").small().tip(format!("Remove {name}"))
}

fn number(key: String, n: i64) -> Node {
    input(key, n.to_string())
        .prop("mode", "number")
        .small()
        .width(64.)
}

fn reset(key: String, what: &str) -> Node {
    icon_button(key, "rotate-ccw", format!("Reset {what}")).small()
}

fn arrow(open: bool) -> Node {
    icon(if open { "chevron-down" } else { "chevron-right" }).prop("size", 14.)
}

fn line(name: &str, controls: Vec<Node>) -> Node {
    row([
        space().width(18.),
        text(name).muted().width(125.),
        row(controls).prop("wrap", true).gap(5.).grow(),
    ])
    .gap(5.)
}
