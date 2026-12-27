//! What a run can be told about each of its stages, beyond what the pipeline's file says: how many, how
//! often, and what their fields may be. Kept by name, they are a preset (`.lorewright/presets/<name>.toml`).

use std::collections::BTreeMap;

use lorewright_core::note::{Note, links};
use lorewright_core::query::norm;
use serde::{Deserialize, Serialize};
use toml::Value as T;

use crate::generate::{Picked, name_picker, several};
use crate::pick::num;
use crate::pipeline::Request;
use crate::{Choices, Draft, Generator, Preset};

/// What is changed about one stage. Nothing in it leaves the stage as its file has it.
#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Options {
    /// How many new ones to make for each note it starts from, from and to, whatever is there already.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<[usize; 2]>,
    /// The odds each is made at all.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chance: Option<f64>,
    /// Whether somebody new may have the surname of people they aren't related to.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub same_surnames: bool,
    /// For ties: who is in them, by draft key or note name. One has each tie; two have the one between them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub between: Vec<String>,
    /// What each field may be.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, Limit>,
}

/// What a field may be. Its picker still picks it, from what is left.
#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Limit {
    /// One of these. Any when empty.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub only: Vec<String>,
    /// A number between these two.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range: Option<[i64; 2]>,
    /// The odds it has a value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chance: Option<f64>,
}

impl Options {
    pub fn is_empty(&self) -> bool {
        *self == Options::default()
    }

    /// How many things it changes.
    pub fn changes(&self) -> usize {
        let one = [
            self.count.is_some(),
            self.chance.is_some(),
            self.same_surnames,
            !self.between.is_empty(),
        ];
        one.into_iter().filter(|c| *c).count() + self.fields.len()
    }
}

impl Limit {
    pub fn is_empty(&self) -> bool {
        *self == Limit::default()
    }

    /// Whether everything a picker gave is allowed.
    fn allows(&self, values: &[String]) -> bool {
        values.iter().all(|v| {
            let listed = self.only.is_empty() || self.only.iter().any(|o| same(o, v));
            let within = (self.range)
                .is_none_or(|[low, high]| v.trim().parse().is_ok_and(|n: i64| (low..=high).contains(&n)));
            listed && within
        })
    }
}

/// The same value, whether or not either is written as a link.
fn same(a: &str, b: &str) -> bool {
    let plain = |v: &str| norm(links(v).first().map_or(v, String::as_str));
    plain(a) == plain(b)
}

/// A preset: the options of one pipeline or generator, by name.
#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Saved {
    /// What it is for.
    pub run: String,
    /// Stages switched off.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub off: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub stage: BTreeMap<String, Options>,
}

impl Saved {
    /// What a request says that holds for other runs too: not who was chosen for a tie by draft key.
    pub fn of(req: &Request) -> Self {
        let mut stage = req.options.clone();
        for o in stage.values_mut() {
            o.between.retain(|b| !crate::pipeline::is_key(b));
        }
        stage.retain(|_, o| !o.is_empty());
        Saved {
            run: req.run.clone(),
            off: req.off.clone(),
            stage,
        }
    }

    /// The request with these options in place of its own.
    pub fn onto(&self, req: &Request) -> Request {
        Request {
            off: self.off.clone(),
            options: self.stage.clone(),
            ..req.clone()
        }
    }
}

/// Change what a request says about a stage. Options left saying nothing are dropped.
pub fn set(req: &Request, stage: &str, change: impl FnOnce(&mut Options)) -> Request {
    let mut r = req.clone();
    let mut o = r.options.remove(stage).unwrap_or_default();
    change(&mut o);
    o.fields.retain(|_, l| !l.is_empty());
    if !o.is_empty() {
        r.options.insert(stage.to_string(), o);
    }
    r
}

/// Change what a request says a field of a stage may be.
pub fn limit(req: &Request, stage: &str, field: &str, change: impl FnOnce(&mut Limit)) -> Request {
    set(req, stage, |o| {
        change(o.fields.entry(field.to_string()).or_default());
    })
}

/// A picker without its odds, or those of its cases: it gives something whenever it can.
fn always(p: &T) -> T {
    let mut p = p.clone();
    if let T::Table(t) = &mut p {
        t.remove("chance");
        if let Some(T::Table(cases)) = t.get_mut("cases") {
            for case in cases.iter_mut().map(|(_, c)| c) {
                *case = always(case);
            }
        }
    }
    p
}

/// Whether a preset names people.
pub(crate) fn names_people(preset: &Preset) -> bool {
    let Some(p) = name_picker(preset).filter(|p| p.get("names").is_some()) else {
        return false;
    };
    let kind = p.get("kind").and_then(T::as_str).unwrap_or("person");
    kind.split('|').any(|k| k.trim() == "person")
}

/// The last word of a full name. A byname (`Edda of Greyfen`) isn't one.
pub(crate) fn surname(name: &str) -> Option<&str> {
    let (_, last) = name.trim().rsplit_once(' ')?;
    (!name.contains(" of ")).then_some(last)
}

impl Generator<'_, '_> {
    /// Pick a field that is limited. What its picker gives stands where it is allowed, so a limit changes
    /// only the drafts it has to.
    pub(crate) fn pick_within(
        &mut self,
        limit: &Limit,
        p: &T,
        (d, src): (&Draft, Option<&Note>),
        field: &str,
    ) -> Result<Picked, String> {
        let steady;
        let mut p = p;
        if let Some(odds) = limit.chance {
            if self.rng.unit() >= odds {
                return Ok(Picked::Blank);
            }
            steady = always(p);
            p = &steady;
        }
        let got = match self.pick(p, d, src, field)? {
            Picked::Values(v) if !v.is_empty() => v,
            other => return Ok(other),
        };
        if limit.allows(&got) {
            return Ok(Picked::Values(got));
        }
        let mut could = Choices::none(field);
        self.offered(p, d, src, &mut could)?;
        if let Some([low, high]) = limit.range {
            // What the picker could give between the two, or any number between them if it gives none.
            let [from, to] = match (could.numbers(), high.max(low)) {
                (Some([a, b]), high) if a.max(low) <= b.min(high) => [a.max(low), b.min(high)],
                (_, high) => [low, high],
            };
            let n = from + self.rng.below((to - from + 1) as usize) as i64;
            return Ok(Picked::Values(vec![n.to_string()]));
        }
        let all = could.choices.into_iter().map(|c| (c.value, c.weight));
        let mut left: Vec<(String, f64)> = all
            .filter(|(v, _)| limit.only.iter().any(|o| same(o, v)))
            .collect();
        if left.is_empty() {
            left = limit.only.iter().map(|o| (o.clone(), 1.0)).collect();
        }
        let n = if could.several { got.len() } else { 1 };
        Ok(Picked::Values(several(&mut self.rng, &left, n, &[])))
    }
}

/// The odds a picker has a value at all, when its file gives them.
pub(crate) fn odds(p: &T) -> Option<f64> {
    p.get("chance").and_then(num)
}
