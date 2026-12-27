//! Loose threads: what is unsettled around a note, found in the vault's own fields. Two people at odds,
//! a forge with nobody in it, a town without a head: each may start a run with the real people in it.
//! `.lorewright/threads/<name>.toml` says how a kind of them is found:
//!
//! ```toml
//! name = "Rivals"
//! from = ["settlement"]                         # the notes it is looked for around
//! query = 'character && location == "{it}"'     # {it} is that note
//! each = "rivals"                               # a thread for every link in this field
//! says = "{it} and {other} are rivals"          # {it} is now the note found
//! run = "job"                                   # what can be started from it
//! start_from = "{its.location}"                 # and what that starts from, when not the note found
//! set = { npcs = ["{it}", "{other}"] }          # fields of the first note it makes
//! ```

use std::collections::BTreeMap;

use lorewright_core::note::links;
use lorewright_core::query::norm;
use serde::{Deserialize, Serialize};

use crate::pipeline::{Request, stages_of};
use crate::{Draft, Generator, Gens, Rng, World};

/// One value, or several.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Values {
    One(String),
    Many(Vec<String>),
}

/// A kind of loose thread.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thread {
    pub name: String,
    /// Traits of the notes it is looked for around. Any when empty.
    #[serde(default)]
    pub from: Vec<String>,
    pub query: String,
    /// A field with links: each is a thread, once for two who name each other.
    #[serde(default)]
    pub each: Option<String>,
    pub says: String,
    /// A pipeline or generator to start from the note found.
    #[serde(default)]
    pub run: Option<String>,
    /// The note it starts from, when that isn't the one found: `"{its.location}"`.
    #[serde(default)]
    pub start_from: Option<String>,
    /// Fields given to the first note that run makes.
    #[serde(default)]
    pub set: BTreeMap<String, Values>,
}

/// One loose thread.
#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq)]
pub struct Loose {
    /// The name of its kind.
    pub name: String,
    pub note: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other: Option<String>,
    pub says: String,
    /// What starts from it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<Request>,
}

/// What is loose around the note called `around`, in the order the files and the notes come.
pub(crate) fn around(gens: &Gens, world: &dyn World, around: &str) -> Result<Vec<Loose>, String> {
    let start = world.note(&world.resolve(around)?)?;
    let g = Generator::new(gens, world, Rng::new(0));
    let mut out: Vec<Loose> = Vec::new();
    for (id, t) in &gens.threads {
        if !t.from.is_empty() && !t.from.iter().any(|f| start.is_a(f)) {
            continue;
        }
        let q = g.fill(&t.query, &Draft::default(), Some(&start));
        let mut notes = (world.query(&q)).map_err(|e| format!("threads/{id}: query '{q}': {e}"))?;
        notes.sort_by_key(|n| n.stem.to_lowercase());
        for n in &notes {
            let others: Vec<Option<String>> = match &t.each {
                None => vec![None],
                Some(f) => n.values(f).iter().flat_map(|v| links(v)).map(Some).collect(),
            };
            for other in others {
                let same = |a: &str, b: &str| norm(a) == norm(b);
                let again = |l: &Loose| {
                    l.name == t.name
                        && other.as_ref().is_some_and(|o| {
                            let there = l.other.as_deref().unwrap_or_default();
                            same(&l.note, o) && same(there, &n.stem)
                                || same(&l.note, &n.stem) && same(there, o)
                        })
                };
                if out.iter().any(again) {
                    continue;
                }
                let mut d = Draft::default();
                if let Some(o) = &other {
                    d.put("other", vec![format!("[[{o}]]")]);
                }
                let start = t.run.as_ref().map(|run| {
                    let from = t.start_from.as_ref().map(|s| g.fill(s, &d, Some(n)));
                    let from = from.map(|s| links(&s).into_iter().next().unwrap_or(s));
                    let from = from
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or_else(|| n.stem.clone());
                    let mut r = Request {
                        run: run.clone(),
                        from: Some(from),
                        ..Default::default()
                    };
                    if let Some(first) = stages_of(gens, run).first() {
                        for (field, texts) in &t.set {
                            let texts = match texts {
                                Values::One(s) => std::slice::from_ref(s),
                                Values::Many(all) => all,
                            };
                            let all = texts.iter().map(|s| g.fill(s, &d, Some(n)));
                            let all: Vec<String> = all.filter(|v| !v.trim().is_empty()).collect();
                            if !all.is_empty() {
                                r = crate::pipeline::pin(&r, &format!("{}.0", first.id), field, all);
                            }
                        }
                    }
                    r
                });
                out.push(Loose {
                    name: t.name.clone(),
                    note: n.stem.clone(),
                    says: g.fill_with(&t.says, &d, Some(n), true),
                    other,
                    start,
                });
            }
        }
    }
    Ok(out)
}
