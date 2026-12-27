//! The typed extension points: generators make drafts, validators find conflicts in a run, fixers
//! turn a conflict into a changed request. Everything built in is written against these same traits,
//! and anything a vault adds later (in Rust now, perhaps wrapped as a plugin one day) plugs in the
//! same way through a [`Registry`].

use std::collections::BTreeMap;

use lorewright_core::note::Note;
use lorewright_core::types::Schema;

use crate::pipeline::{Conflict, Made, Request, reroll};
use crate::{Choices, Draft, Gens, Rng, World, echoes, existing};

/// Makes one draft. `req.generator` names what to make; `rng` is already seeded for this draft.
pub trait Generator {
    fn generate(&self, world: &dyn World, req: &crate::Request, rng: Rng) -> Result<Draft, String>;

    /// What `field` of a draft it made could be instead. One written in code that doesn't say leaves
    /// the user to type a value.
    fn choices(
        &self,
        _world: &dyn World,
        _req: &crate::Request,
        _made: &Draft,
        field: &str,
    ) -> Result<Choices, String> {
        Ok(Choices::none(field))
    }
}

/// The vault's own generator files: presets, lists and name grammars.
impl Generator for Gens {
    fn generate(&self, world: &dyn World, req: &crate::Request, rng: Rng) -> Result<Draft, String> {
        crate::Generator::new(self, world, rng).draft(req)
    }

    fn choices(
        &self,
        world: &dyn World,
        req: &crate::Request,
        made: &Draft,
        field: &str,
    ) -> Result<Choices, String> {
        crate::Generator::new(self, world, Rng::new(0)).choices(req, made, field)
    }
}

/// Finds conflicts in a run's drafts. Validators only read: they never change anything.
pub trait Validator {
    /// The rule's id: the part of a conflict id before the `:`.
    fn id(&self) -> &'static str;
    fn check(&self, world: &dyn World, req: &Request, made: &[Made]) -> Vec<Conflict>;
}

/// Mends a conflict by changing the request (a new seed, a dropped pin...), never the drafts, so a
/// fix is just a rerun and stays undoable.
pub trait Fixer {
    /// The rule it fixes.
    fn rule(&self) -> &'static str;
    fn fixers(&self) -> &'static [&'static str];
    fn fix(&self, req: &Request, key: &str, fixer: &str) -> Result<Request, String>;
}

/// Everything a run can use.
pub struct Registry {
    pub gens: Gens,
    /// Generators written in code, by name. They win over a file of the same name.
    pub generators: BTreeMap<String, Box<dyn Generator>>,
    pub validators: Vec<Box<dyn Validator>>,
    pub fixers: Vec<Box<dyn Fixer>>,
}

impl Registry {
    /// The vault's files plus the built-in rules.
    pub fn new(gens: Gens) -> Self {
        Registry {
            gens,
            generators: BTreeMap::new(),
            validators: vec![
                Box::new(Unnamed),
                Box::new(NameEcho),
                Box::new(LeftToFill),
                Box::new(OnWater),
                Box::new(AgeOrder),
            ],
            fixers: vec![
                Box::new(Unnamed),
                Box::new(NameEcho),
                Box::new(AgeOrder),
                Box::new(Replaces),
                Box::new(Elsewhere),
            ],
        }
    }

    pub fn generator(&self, name: &str) -> &dyn Generator {
        match self.generators.get(name) {
            Some(g) => g.as_ref(),
            None => &self.gens,
        }
    }

    /// Every validator's conflicts, minus the ones the request keeps.
    pub fn validate(&self, world: &dyn World, req: &Request, made: &[Made]) -> Vec<Conflict> {
        let mut out: Vec<Conflict> = self
            .validators
            .iter()
            .flat_map(|v| v.check(world, req, made))
            .collect();
        out.retain(|c| !req.keep.contains(&c.id));
        out
    }

    /// Apply one of a conflict's fixers. `keep` works for every rule.
    pub fn fix(&self, req: &Request, conflict: &str, fixer: &str) -> Result<Request, String> {
        let (rule, key) = conflict
            .split_once(':')
            .ok_or_else(|| format!("'{conflict}' isn't a conflict id (rule:key)"))?;
        if fixer == "keep" {
            let mut r = req.clone();
            if !r.keep.iter().any(|k| k == conflict) {
                r.keep.push(conflict.to_string());
            }
            return Ok(r);
        }
        self.fixers
            .iter()
            .find(|f| f.rule() == rule && f.fixers().contains(&fixer))
            .ok_or_else(|| format!("{rule} has no fixer called '{fixer}'"))?
            .fix(req, key, fixer)
    }
}

fn conflict(rule: &str, key: &str, message: String, fixers: &[&str]) -> Conflict {
    Conflict {
        id: format!("{rule}:{key}"),
        rule: rule.to_string(),
        key: key.to_string(),
        message,
        fixers: fixers.iter().map(|f| f.to_string()).collect(),
    }
}

/// A draft with no name can't be written.
pub struct Unnamed;

impl Validator for Unnamed {
    fn id(&self) -> &'static str {
        "unnamed"
    }
    fn check(&self, _: &dyn World, _: &Request, made: &[Made]) -> Vec<Conflict> {
        made.iter()
            .filter(|m| m.draft.name.trim().is_empty())
            .map(|m| {
                conflict(
                    "unnamed",
                    &m.key,
                    format!("{} has no name yet", m.key),
                    &["reroll"],
                )
            })
            .collect()
    }
}

impl Fixer for Unnamed {
    fn rule(&self) -> &'static str {
        "unnamed"
    }
    fn fixers(&self) -> &'static [&'static str] {
        &["reroll"]
    }
    fn fix(&self, req: &Request, key: &str, _: &str) -> Result<Request, String> {
        Ok(reroll(req, key))
    }
}

/// A name given by hand that sounds too like one already in the vault. (Generated names never do:
/// the name grammars refuse echoes.)
pub struct NameEcho;

impl Validator for NameEcho {
    fn id(&self) -> &'static str {
        "name-echo"
    }
    fn check(&self, world: &dyn World, req: &Request, made: &[Made]) -> Vec<Conflict> {
        let names = world.existing_names();
        let mut out = Vec::new();
        for m in made {
            let by_hand = req.pins.get(&m.key).is_some_and(|p| p.contains_key("name"));
            if m.draft.name.trim().is_empty() || !by_hand {
                continue;
            }
            let own = m.staged_as.to_lowercase();
            let others: Vec<String> = names.iter().filter(|n| **n != own).cloned().collect();
            if echoes(&m.draft.name, &others) {
                out.push(conflict(
                    "name-echo",
                    &m.key,
                    format!("{} sounds too like a name already in the vault", m.draft.name),
                    &["reroll", "keep"],
                ));
            }
        }
        out
    }
}

impl Fixer for NameEcho {
    fn rule(&self) -> &'static str {
        "name-echo"
    }
    fn fixers(&self) -> &'static [&'static str] {
        &["reroll"]
    }
    fn fix(&self, req: &Request, key: &str, _: &str) -> Result<Request, String> {
        Ok(reroll(req, key))
    }
}

/// The rule for a draft that would take another note's place in a link that holds only one.
pub const REPLACES: &str = "replaces";
/// Its fixer: let it.
pub const REPLACE: &str = "replace";

/// The fields in which `target` links back when a note of these traits links to it in `field`.
pub(crate) fn backs(schema: &Schema, traits: &[String], field: &str, target: &Note) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in schema.two_way() {
        let down = traits.contains(&r.child) && r.child_field == field && target.is_a(&r.parent);
        let up = traits.contains(&r.parent) && r.parent_field == field && target.is_a(&r.child);
        if down {
            out.push(r.parent_field);
        } else if up {
            out.push(r.child_field);
        }
    }
    out.sort();
    out.dedup();
    out
}

/// The links that writing `d` as `name` would take from notes that have them now. A field that holds one
/// link, kept two-way (`spouse`), can only point at the draft by letting go of what it points at.
pub(crate) fn replaced(world: &dyn World, key: &str, name: &str, d: &Draft) -> Vec<Conflict> {
    let Some(schema) = world.schema() else {
        return Vec::new();
    };
    let mut out: Vec<Conflict> = Vec::new();
    for (field, values) in &d.fields {
        for target in values.iter().flat_map(|v| crate::links(v)) {
            let Ok(note) = world.resolve(&target).and_then(|rel| world.note(&rel)) else {
                continue;
            };
            for back in backs(schema, &d.traits, field, &note) {
                let one = (schema.field(&note.traits, &back)).is_some_and(|f| !f.kind.starts_with("list"));
                let now: Vec<String> = note.values(&back).iter().flat_map(|v| crate::links(v)).collect();
                let id = format!("{REPLACES}:{key}.{back}.{}", note.stem);
                if !one || now.is_empty() || now == [name] || out.iter().any(|c| c.id == id) {
                    continue;
                }
                out.push(Conflict {
                    id,
                    rule: REPLACES.into(),
                    key: key.into(),
                    message: format!(
                        "{name} would replace {} as {back} of {}",
                        now.join(", "),
                        note.stem
                    ),
                    fixers: vec![REPLACE.into()],
                });
            }
        }
    }
    out
}

/// Allows a replacement. Until then a run with one can't be written.
pub struct Replaces;

impl Fixer for Replaces {
    fn rule(&self) -> &'static str {
        REPLACES
    }
    fn fixers(&self) -> &'static [&'static str] {
        &[REPLACE]
    }
    fn fix(&self, req: &Request, which: &str, _: &str) -> Result<Request, String> {
        let mut r = req.clone();
        r.keep.push(format!("{REPLACES}:{which}"));
        Ok(r)
    }
}

/// Links an existing note here that keeps a link elsewhere: somebody moves to the new village.
pub struct Elsewhere;

impl Fixer for Elsewhere {
    fn rule(&self) -> &'static str {
        existing::ELSEWHERE
    }
    fn fixers(&self) -> &'static [&'static str] {
        &[existing::CHANGE, existing::MOVE]
    }
    fn fix(&self, req: &Request, which: &str, _: &str) -> Result<Request, String> {
        existing::change(req, which)
    }
}

/// Fields a generator leaves for the user (`ask`), so they aren't forgotten.
pub struct LeftToFill;

impl Validator for LeftToFill {
    fn id(&self) -> &'static str {
        "ask"
    }
    fn check(&self, _: &dyn World, _: &Request, made: &[Made]) -> Vec<Conflict> {
        made.iter()
            .filter_map(|m| {
                let fields: Vec<&str> = m
                    .draft
                    .ask
                    .iter()
                    .filter(|a| *a != "name")
                    .map(String::as_str)
                    .collect();
                if fields.is_empty() {
                    return None;
                }
                let who = if m.draft.name.is_empty() {
                    m.key.clone()
                } else {
                    m.draft.name.clone()
                };
                Some(conflict(
                    "ask",
                    &m.key,
                    format!("{who} leaves {} for you to fill in", fields.join(", ")),
                    &["keep"],
                ))
            })
            .collect()
    }
}

/// A place made at a point the painted map shows as open water.
pub struct OnWater;

impl Validator for OnWater {
    fn id(&self) -> &'static str {
        "on-water"
    }
    fn check(&self, _: &dyn World, _: &Request, made: &[Made]) -> Vec<Conflict> {
        made.iter()
            .filter(|m| m.draft.here.contains_key("here.on_water"))
            .map(|m| {
                let who = if m.draft.name.is_empty() {
                    m.key.clone()
                } else {
                    m.draft.name.clone()
                };
                conflict(
                    "on-water",
                    &m.key,
                    format!("{who} sits on open water: pick a point on land"),
                    &["keep"],
                )
            })
            .collect()
    }
}

/// A child no younger than a parent made in the same run (an age given by hand, usually), or a
/// parent too young to have had them.
pub struct AgeOrder;

/// The youngest a parent can be at a child's birth.
pub const PARENT_AGE: i64 = 14;

impl Validator for AgeOrder {
    fn id(&self) -> &'static str {
        "age-order"
    }
    fn check(&self, world: &dyn World, _: &Request, made: &[Made]) -> Vec<Conflict> {
        let age = |m: &Made| -> Option<i64> {
            // The draft of an existing note holds only what the run changes in it.
            let own = match m.existing {
                true => world.note(&world.resolve(&m.staged_as).ok()?).ok()?.values("age"),
                false => m.draft.get("age")?.clone(),
            };
            own.first()?.trim().parse::<i64>().ok()
        };
        let by_name = |n: &str| -> Option<&Made> {
            let n = crate::links(n).first().cloned().unwrap_or_else(|| n.to_string());
            made.iter().find(|m| m.staged_as.eq_ignore_ascii_case(&n))
        };
        let mut out = Vec::new();
        for child in made {
            let Some(ca) = age(child) else { continue };
            for p in child.draft.get("parents").into_iter().flatten() {
                let Some(parent) = by_name(p) else { continue };
                let Some(pa) = age(parent) else { continue };
                if pa - ca < PARENT_AGE {
                    let name = |m: &Made| {
                        if m.draft.name.is_empty() {
                            m.key.clone()
                        } else {
                            m.draft.name.clone()
                        }
                    };
                    out.push(conflict(
                        "age-order",
                        &child.key,
                        format!(
                            "{} is {ca} but their parent {} is only {pa}",
                            name(child),
                            name(parent)
                        ),
                        &["reroll", "keep"],
                    ));
                }
            }
        }
        out
    }
}

impl Fixer for AgeOrder {
    fn rule(&self) -> &'static str {
        "age-order"
    }
    fn fixers(&self) -> &'static [&'static str] {
        &["reroll"]
    }
    fn fix(&self, req: &Request, key: &str, _: &str) -> Result<Request, String> {
        // Drop a hand-given age on the child and reroll it.
        let mut r = reroll(req, key);
        if let Some(p) = r.pins.get_mut(key) {
            p.remove("age");
        }
        Ok(r)
    }
}
