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

use crate::rules::{REPLACE, REPLACES, Registry};
use crate::{Choices, Draft, Gens, Rng, World};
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
    /// The generator each draft comes from. A `ties` stage has none.
    #[serde(default)]
    pub generator: String,
    /// Instead of making notes, tie together ones made earlier: `ties = "rivals"`, `among =
    /// "households"`, `n = [0, 2]` sets two households' heads as rivals of each other. Both ends get
    /// the field (or `back` on the second end, for ties that read differently each way).
    #[serde(default)]
    pub ties: Option<String>,
    #[serde(default)]
    pub among: Option<String>,
    #[serde(default)]
    pub back: Option<String>,
    /// A stage id, or `start` (the note the run starts from). Default: `start`.
    #[serde(default)]
    pub from: Option<String>,
    /// How many per starting draft: `2` or `[1, 3]`. Default 1.
    #[serde(default)]
    pub n: Option<T>,
    /// Can be switched off when the run starts.
    #[serde(default)]
    pub optional: bool,
    /// The odds each one is made at all (`0.7`): a household has a spouse seven times in ten.
    #[serde(default)]
    pub chance: Option<f64>,
    /// Only for starting notes whose field matches: `when = { field = "profession", is = "smith|miller" }`
    /// (`is` takes the same tests as a `switch` case: `">40"`, `"20-30"`...). `not = true` flips it.
    #[serde(default)]
    pub when: Option<When>,
    /// After each is made, add it to this list on the note it started from (`leadership`), so the
    /// link runs both ways even where the vault keeps no two-way rule for it.
    #[serde(default)]
    pub link_back: Option<String>,
}

#[derive(Debug, Default, Clone, Deserialize)]
pub struct When {
    pub field: String,
    pub is: String,
    #[serde(default)]
    pub not: bool,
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
    /// key -> field -> its own seed (a reroll of that field alone).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub rolls: BTreeMap<String, BTreeMap<String, u64>>,
    /// Conflict ids accepted as they are.
    #[serde(default)]
    pub keep: Vec<String>,
    /// A point on the world map to make it at. The first stage's drafts read their surroundings
    /// (`{here.*}`), and locking in places them there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<[f64; 2]>,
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

impl Conflict {
    /// Why the run can't be written while this conflict stands, if it can't.
    pub fn refusal(&self) -> Option<String> {
        match self.rule.as_str() {
            "unnamed" => Some(format!("{}: give it a name or reroll it first", self.message)),
            REPLACES => Some(format!(
                "{}: choose {REPLACE} to allow it, or start from another note",
                self.message
            )),
            _ => None,
        }
    }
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
    /// Add `item` to the list `field` on the note called `on`.
    fn link(&mut self, on: &str, field: &str, item: &str) -> Result<(), String>;
}

/// Whether the note called `name` passes a stage's `when`.
fn passes(world: &dyn World, name: &str, w: &When) -> bool {
    let Ok(rel) = world.resolve(name) else {
        return false;
    };
    let Ok(n) = world.note(&rel) else { return false };
    let vals: Vec<String> = lorewright_core::query::values(&n, &w.field)
        .iter()
        .map(|v| {
            let v = lorewright_core::note::scalar(v).to_string();
            lorewright_core::note::links(&v).first().cloned().unwrap_or(v)
        })
        .filter(|v| !v.trim().is_empty())
        .collect();
    let mut t = toml::Table::new();
    t.insert(w.is.clone(), T::Boolean(true));
    crate::pick_case(&t, &vals).is_some() != w.not
}

/// Stands in for a name that hasn't been picked, so the draft can still be staged and linked to.
pub fn stand_in(d: &Draft, key: &str) -> String {
    let t = d.traits.first().map(String::as_str).unwrap_or("note");
    // A key is a path (`village.0/folk.2`): no slashes in a file name.
    format!("Unnamed {t} {}", key.replace('/', " "))
}

pub(crate) fn mix(seed: u64, key: &str) -> u64 {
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
    run_asking(reg, world, req, &mut |_, _, _, _| Ok(()))
}

/// What `field` of the draft `key` could be instead, with the drafts before it in place.
pub fn choices(
    reg: &Registry,
    world: &mut dyn Stager,
    req: &Request,
    key: &str,
    field: &str,
) -> Result<Choices, String> {
    let mut found = None;
    let mut keys = Vec::new();
    run_asking(reg, world, req, &mut |at, world, ask, draft| {
        keys.push(at.to_string());
        if at == key {
            let from = reg.generator(ask.generator);
            found = Some(from.choices(world, ask, draft, field)?);
        }
        Ok(())
    })?;
    found.ok_or_else(|| format!("no draft called '{key}' (there is {})", keys.join(", ")))
}

/// Told of each draft before it is staged: its key, the world so far, what was asked and what was made.
type Told<'t> = dyn FnMut(&str, &dyn World, &crate::Request, &Draft) -> Result<(), String> + 't;

fn run_asking(
    reg: &Registry,
    world: &mut dyn Stager,
    req: &Request,
    told: &mut Told,
) -> Result<Outcome, String> {
    let stages = stages_of(&reg.gens, &req.run);
    let mut made: Vec<Made> = Vec::new();
    // Found before each draft is staged: afterwards the old link is gone.
    let mut replaced: Vec<Conflict> = Vec::new();
    for st in &stages {
        if st.optional && req.off.contains(&st.id) {
            continue;
        }
        if let Some(field) = &st.ties {
            tie(world, req, st, field, &mut made)?;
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
            if let (Some(w), Some(p)) = (&st.when, parent)
                && !passes(&*world, p, w)
            {
                continue;
            }
            let mut count_rng = Rng::new(mix(req.seed, &format!("{prefix}{}#n", st.id)));
            let n = crate::count(st.n.as_ref(), &mut count_rng);
            for i in 0..n {
                let key = format!("{prefix}{}.{i}", st.id);
                // A pin on the key makes it whatever the odds said.
                if let Some(c) = st.chance
                    && !req.pins.contains_key(&key)
                    && Rng::new(mix(seed_for(req, &key), "chance")).unit() >= c
                {
                    continue;
                }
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
                    at: if parent == &req.from && prefix.is_empty() {
                        req.at
                    } else {
                        None
                    },
                    rolls: req.rolls.get(&key).cloned().unwrap_or_default(),
                };
                let d = reg
                    .generator(&st.generator)
                    .generate(&*world, &ask, Rng::new(seed_for(req, &key)))
                    .map_err(|e| format!("{key}: {e}"))?;
                told(&key, &*world, &ask, &d).map_err(|e| format!("{key}: {e}"))?;
                let staged_as = if d.name.trim().is_empty() {
                    stand_in(&d, &key)
                } else {
                    d.name.clone()
                };
                replaced.extend(crate::rules::replaced(&*world, &key, &staged_as, &d));
                world.stage(&d, &staged_as).map_err(|e| format!("{key}: {e}"))?;
                if let (Some(f), Some(p)) = (&st.link_back, parent) {
                    world
                        .link(p, f, &format!("[[{staged_as}]]"))
                        .map_err(|e| format!("{key}: {e}"))?;
                }
                made.push(Made {
                    key,
                    stage: st.id.clone(),
                    staged_as,
                    draft: d,
                });
            }
        }
    }
    replaced.retain(|c| !req.keep.contains(&c.id));
    let mut conflicts = reg.validate(&*world, req, &made);
    conflicts.extend(replaced);
    Ok(Outcome {
        drafts: made,
        conflicts,
    })
}

/// A `ties` stage: pairs of earlier drafts, linked both ways. The pairs follow the run's seed, so a
/// reroll of `<stage>` (its key) draws new pairs.
fn tie(
    world: &mut dyn Stager,
    req: &Request,
    st: &Stage,
    field: &str,
    made: &mut [Made],
) -> Result<(), String> {
    let among = st.among.as_deref().unwrap_or("");
    let pool: Vec<usize> = (0..made.len()).filter(|&i| made[i].stage == among).collect();
    if pool.len() < 2 {
        return Ok(());
    }
    let mut rng = Rng::new(seed_for(req, &st.id));
    let n = crate::count(st.n.as_ref(), &mut rng);
    let back = st.back.as_deref().unwrap_or(field);
    let mut done: Vec<(usize, usize)> = Vec::new();
    let mut tries = 0;
    while done.len() < n && tries < 50 {
        tries += 1;
        let a = pool[(rng.unit() * pool.len() as f64) as usize % pool.len()];
        let b = pool[(rng.unit() * pool.len() as f64) as usize % pool.len()];
        let key = (a.min(b), a.max(b));
        // Two already tied (friends, kin) aren't made rivals as well.
        let linked = made[a]
            .draft
            .fields
            .iter()
            .any(|(_, v)| v.iter().any(|x| x == &format!("[[{}]]", made[b].staged_as)))
            || made[b]
                .draft
                .fields
                .iter()
                .any(|(_, v)| v.iter().any(|x| x == &format!("[[{}]]", made[a].staged_as)));
        if a == b || done.contains(&key) || linked {
            continue;
        }
        done.push(key);
        let (na, nb) = (made[a].staged_as.clone(), made[b].staged_as.clone());
        world.link(&na, field, &format!("[[{nb}]]"))?;
        world.link(&nb, back, &format!("[[{na}]]"))?;
        for (i, f, other) in [(a, field, &nb), (b, back, &na)] {
            let mut v = made[i].draft.get(f).cloned().unwrap_or_default();
            let item = format!("[[{other}]]");
            if !v.contains(&item) {
                v.push(item);
            }
            made[i].draft.put(f, v);
        }
    }
    Ok(())
}

/// Reroll one draft: a new seed, and its hand-given name dropped. Other fields given by hand stay.
pub fn reroll(req: &Request, key: &str) -> Request {
    let mut r = req.clone();
    let next = mix(seed_for(req, key), "reroll");
    r.seeds.insert(key.to_string(), next);
    r.rolls.remove(key);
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

/// Take back a field given by hand, or rerolled alone: its picker decides again.
pub fn unpin(req: &Request, key: &str, field: &str) -> Request {
    let mut r = req.clone();
    if let Some(p) = r.pins.get_mut(key) {
        p.remove(field);
        if p.is_empty() {
            r.pins.remove(key);
        }
    }
    if let Some(p) = r.rolls.get_mut(key) {
        p.remove(field);
        if p.is_empty() {
            r.rolls.remove(key);
        }
    }
    r
}

/// Reroll one field of a draft, leaving the rest: a seed of its own, and its hand-given value dropped.
pub fn reroll_field(req: &Request, key: &str, field: &str) -> Request {
    let last = req.rolls.get(key).and_then(|f| f.get(field)).copied();
    let last = last.unwrap_or_else(|| mix(seed_for(req, key), field));
    let mut r = unpin(req, key, field);
    let next = mix(last, "reroll");
    (r.rolls.entry(key.to_string()).or_default()).insert(field.to_string(), next);
    r
}
