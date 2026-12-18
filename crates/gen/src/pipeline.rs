//! Pipelines: generators chained into one run (a village, its leader, its households...), kept as a
//! draft that can be pinned, rerolled and fixed before it is locked in.
//!
//! `.lorewright/pipelines/<name>.toml`:
//!
//! ```toml
//! description = "A village and the people in it"
//! [[stage]]
//! id = "village"
//! generator = "village"
//! [[stage]]
//! id = "leader"
//! generator = "headperson"
//! from = "village"          # each draft of that stage starts one (or `n`) of these
//! [[stage]]
//! id = "households"
//! generator = "household"
//! from = "village"
//! n = [3, 6]
//! optional = true           # can be switched off when the run starts
//! ```
//!
//! A run is a [`Request`]; the same request always gives the same drafts. Every draft has a key
//! (`households.2`): pins, seeds and kept conflicts hang on it. A fixer changes the request, never the
//! drafts, so a fix is just a rerun.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use toml::Value as T;

use crate::rules::Registry;
use crate::{Draft, Gens, Rng, World};
use lorewright_core::ops::Fields;

#[derive(Debug, Default, Clone, Deserialize)]
pub struct Pipeline {
    #[serde(skip)]
    pub id: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub stage: Vec<Stage>,
}

#[derive(Debug, Default, Clone, Deserialize)]
pub struct Stage {
    pub id: String,
    pub generator: String,
    /// A stage id, or `start` (the note the run starts from). Default: `start`.
    #[serde(default)]
    pub from: Option<String>,
    /// How many per starting draft: `2` or `[1, 3]`. Default 1.
    #[serde(default)]
    pub n: Option<T>,
    /// Can be switched off when the run starts.
    #[serde(default)]
    pub optional: bool,
}

/// A generator run, as it travels between the app, the host and the plugin (JSON).
#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq)]
pub struct Request {
    /// A pipeline, a generator preset, or a trait.
    pub run: String,
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub seed: u64,
    /// Optional stages switched off.
    #[serde(default)]
    pub off: Vec<String>,
    /// key -> field -> values given by hand. `name` pins the name.
    #[serde(default)]
    pub pins: BTreeMap<String, BTreeMap<String, Vec<String>>>,
    /// key -> its own seed (a reroll).
    #[serde(default)]
    pub seeds: BTreeMap<String, u64>,
    /// Conflict ids accepted as they are.
    #[serde(default)]
    pub keep: Vec<String>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq)]
pub struct Made {
    pub key: String,
    pub stage: String,
    /// The name it was staged under (a stand-in when it has none yet).
    pub staged_as: String,
    pub draft: Draft,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq)]
pub struct Conflict {
    /// `<rule>:<key>`: what `keep` and fixes name.
    pub id: String,
    pub rule: String,
    pub key: String,
    pub message: String,
    pub fixers: Vec<String>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq)]
pub struct Outcome {
    pub drafts: Vec<Made>,
    pub conflicts: Vec<Conflict>,
}

/// A world the run can stage notes into, so later stages can start from them.
pub trait Stager: World {
    /// Stage a draft as a note under `name`; returns its path.
    fn stage(&mut self, d: &Draft, name: &str) -> Result<String, String>;
}

/// Stands in for a name that hasn't been picked, so the draft can still be staged and linked to.
pub fn stand_in(d: &Draft, key: &str) -> String {
    let t = d.traits.first().map(String::as_str).unwrap_or("note");
    format!("Unnamed {t} {key}")
}

fn mix(seed: u64, key: &str) -> u64 {
    // FNV-1a over the key, folded into the seed and stirred once.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in key.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    Rng::new(seed ^ h).next_u64()
}

fn seed_for(req: &Request, key: &str) -> u64 {
    req.seeds.get(key).copied().unwrap_or_else(|| mix(req.seed, key))
}

/// The stages a run has: a pipeline's, or one stage for a lone generator.
pub fn stages_of(gens: &Gens, run: &str) -> Vec<Stage> {
    // `gen:<name>` runs a generator even where a pipeline has the same name.
    if let Some(g) = run.strip_prefix("gen:") {
        return vec![Stage {
            id: g.to_string(),
            generator: g.to_string(),
            ..Default::default()
        }];
    }
    match gens.pipelines.get(run) {
        Some(p) => p.stage.clone(),
        None => vec![Stage {
            id: run.to_string(),
            generator: run.to_string(),
            ..Default::default()
        }],
    }
}

/// Run a request: draft every stage, staging each draft so the next stages can start from it.
pub fn run(reg: &Registry, world: &mut dyn Stager, req: &Request) -> Result<Outcome, String> {
    let stages = stages_of(&reg.gens, &req.run);
    let mut made: Vec<Made> = Vec::new();
    for st in &stages {
        if st.optional && req.off.contains(&st.id) {
            continue;
        }
        // Each starting draft (or the run's own start) gets its own children. A child's key is its
        // path (`village.0/households.2`), so rerolling or resizing one branch leaves the others be.
        let parents: Vec<(Option<String>, String)> = match st.from.as_deref() {
            None | Some("start") => vec![(req.from.clone(), String::new())],
            Some(s) => {
                if !stages.iter().any(|x| x.id == s) {
                    return Err(format!(
                        "stage '{}' starts from '{s}', which isn't a stage",
                        st.id
                    ));
                }
                made.iter()
                    .filter(|m| m.stage == s)
                    .map(|m| (Some(m.staged_as.clone()), format!("{}/", m.key)))
                    .collect()
            }
        };
        for (parent, prefix) in &parents {
            let mut count_rng = Rng::new(mix(req.seed, &format!("{prefix}{}#n", st.id)));
            let n = crate::count(st.n.as_ref(), &mut count_rng);
            for i in 0..n {
                let key = format!("{prefix}{}.{i}", st.id);
                let pins = req.pins.get(&key);
                let set: Fields = pins
                    .map(|p| {
                        p.iter()
                            .filter(|(f, _)| f.as_str() != "name")
                            .map(|(f, v)| (f.clone(), v.clone()))
                            .collect()
                    })
                    .unwrap_or_default();
                let name = pins.and_then(|p| p.get("name")).and_then(|v| v.first()).cloned();
                let ask = crate::Request {
                    generator: &st.generator,
                    from: parent.as_deref(),
                    set,
                    name,
                    folder: None,
                };
                let d = reg
                    .generator(&st.generator)
                    .generate(&*world, &ask, Rng::new(seed_for(req, &key)))
                    .map_err(|e| format!("{key}: {e}"))?;
                let staged_as = if d.name.trim().is_empty() {
                    stand_in(&d, &key)
                } else {
                    d.name.clone()
                };
                world.stage(&d, &staged_as).map_err(|e| format!("{key}: {e}"))?;
                made.push(Made {
                    key,
                    stage: st.id.clone(),
                    staged_as,
                    draft: d,
                });
            }
        }
    }
    let conflicts = reg.validate(&*world, req, &made);
    Ok(Outcome {
        drafts: made,
        conflicts,
    })
}

/// Reroll one draft: a new seed, and its hand-given name dropped.
pub fn reroll(req: &Request, key: &str) -> Request {
    let mut r = req.clone();
    let next = mix(seed_for(req, key), "reroll");
    r.seeds.insert(key.to_string(), next);
    if let Some(p) = r.pins.get_mut(key) {
        p.remove("name");
        if p.is_empty() {
            r.pins.remove(key);
        }
    }
    r
}

/// Give a field by hand. It stays put through rerolls of anything else.
pub fn pin(req: &Request, key: &str, field: &str, values: Vec<String>) -> Request {
    let mut r = req.clone();
    r.pins
        .entry(key.to_string())
        .or_default()
        .insert(field.to_string(), values);
    r
}
