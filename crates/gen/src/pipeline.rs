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

use crate::existing::{self, Change, Found};
use crate::moving::{Move, Moving};
use crate::rules::{REPLACE, REPLACES, Registry};
use crate::{Choices, Draft, Gens, Options, Rng, World, options};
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
    /// Instead of making notes, add to those of an earlier stage: `to = "households"` runs the generator
    /// from each, and gives that note what it picks. It can link to whatever was made in between.
    #[serde(default)]
    pub to: Option<String>,
    /// With `to`, a note the vault has is added to as well, where it is blank: what somebody wrote stays.
    #[serde(default)]
    pub fill: bool,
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
    /// A query for what is already there of this kind, about the starting note (`existing = 'character &&
    /// role == head && role_of == "{it}"'`). They count towards `n`, so a run for a place that has people
    /// adds only what is missing.
    #[serde(default)]
    pub existing: Option<String>,
    /// Fields that join several of those into one (`together = ["spouse", "children"]`): a couple and the
    /// parent who lives with them are one household.
    #[serde(default)]
    pub together: Vec<String>,
}

impl Stage {
    /// How few and how many its file asks for.
    pub fn usual(&self) -> [usize; 2] {
        let whole = |v: Option<&T>| v.and_then(T::as_integer).map(|n| n.max(0) as usize);
        match &self.n {
            Some(T::Array(a)) => {
                let low = whole(a.first()).unwrap_or(1);
                [low, whole(a.get(1)).unwrap_or(low).max(low)]
            }
            n => [whole(n.as_ref()).unwrap_or(1); 2],
        }
    }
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
    /// key -> a note the vault has, that fills this place instead of a new one.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub existing: BTreeMap<String, String>,
    /// stage -> what is changed about it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub options: BTreeMap<String, Options>,
    /// `<key>.<field>` -> who comes along with an existing note that moves, and what it leaves behind.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub moves: BTreeMap<String, Move>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq)]
pub struct Made {
    pub key: String,
    pub stage: String,
    /// The name it was staged under (a stand-in when it has none yet).
    pub staged_as: String,
    pub draft: Draft,
    /// A note the vault has. Its draft holds only what the run gives it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub existing: bool,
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
    /// What was there already, by stage.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub found: Vec<Found>,
    /// What changes in notes the vault already has.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<Change>,
    /// Who moves house.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moves: Vec<Moving>,
}

/// A world the run can stage notes into, so later stages can start from them.
pub trait Stager: World {
    /// Stage a draft as a note under `name`; returns its path.
    fn stage(&mut self, d: &Draft, name: &str) -> Result<String, String>;
    /// Add `item` to the list `field` on the note called `on`.
    fn link(&mut self, on: &str, field: &str, item: &str) -> Result<(), String>;
    /// Set `field`, whatever it held, on the note called `on`.
    fn put(&mut self, on: &str, field: &str, values: &[String]) -> Result<(), String>;
    /// Give a note the vault has these values: added to a list, or in place of what a single field held.
    fn give(&mut self, on: &str, field: &str, values: &[String]) -> Result<(), String> {
        let note = self.note(&self.resolve(on)?)?;
        let known = self.schema().and_then(|s| s.field(&note.traits, field));
        match known.is_some_and(|f| f.kind.starts_with("list")) {
            true => values.iter().try_for_each(|v| self.link(on, field, v)),
            false => self.put(on, field, values),
        }
    }
}

/// Whether the note called `name` passes a stage's `when`. A draft's own working (`_field`) is never in
/// its note, so that is read from the draft.
fn passes(world: &dyn World, made: &[Made], name: &str, w: &When) -> bool {
    let Ok(rel) = world.resolve(name) else {
        return false;
    };
    let Ok(n) = world.note(&rel) else { return false };
    let working = (made.iter().find(|m| m.staged_as == name))
        .filter(|_| w.field.starts_with('_'))
        .and_then(|m| m.draft.get(&w.field).cloned());
    let vals: Vec<String> = working
        .unwrap_or_else(|| lorewright_core::query::values(&n, &w.field))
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
    run_asking(reg, world, req, &mut |_, _, _, _, _| Ok(()))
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
    run_asking(reg, world, req, &mut |at, _, world, ask, draft| {
        if !keys.iter().any(|k| k == at) {
            keys.push(at.to_string());
        }
        // A stage that adds to the draft says what the fields it picks could be.
        if at == key && (found.is_none() || draft.picked.iter().any(|f| f == field)) {
            let from = reg.generator(ask.generator);
            found = Some(from.choices(world, ask, draft, field)?);
        }
        Ok(())
    })?;
    found.ok_or_else(|| format!("no draft called '{key}' (there is {})", keys.join(", ")))
}

/// What each field a picker fills could be, in the first new draft of `stage`: what limits can be set.
pub fn fields(
    reg: &Registry,
    world: &mut dyn Stager,
    req: &Request,
    stage: &str,
) -> Result<Vec<Choices>, String> {
    let mut found = None;
    run_asking(reg, world, req, &mut |_, of, world, ask, draft| {
        if found.is_none() && of == stage {
            let from = reg.generator(ask.generator);
            let all = draft.picked.iter().map(|f| from.choices(world, ask, draft, f));
            found = Some(all.collect::<Result<Vec<_>, _>>()?);
        }
        Ok(())
    })?;
    Ok(found.unwrap_or_default())
}

/// Told of each draft before it is staged: its key, its stage, the world so far, what was asked and what was made.
type Told<'t> = dyn FnMut(&str, &str, &dyn World, &crate::Request, &Draft) -> Result<(), String> + 't;

fn run_asking(
    reg: &Registry,
    world: &mut dyn Stager,
    req: &Request,
    told: &mut Told,
) -> Result<Outcome, String> {
    let stages = stages_of(&reg.gens, &req.run);
    let mut made: Vec<Made> = Vec::new();
    // Found before each draft is staged: afterwards the old link is gone.
    let mut noticed: Vec<Conflict> = Vec::new();
    let mut there: Vec<Found> = Vec::new();
    let whole = reg.gens.pipelines.contains_key(&req.run);
    for st in &stages {
        if st.optional && req.off.contains(&st.id) {
            continue;
        }
        if let Some(field) = &st.ties {
            tie(world, req, st, field, &mut made, &there)?;
            continue;
        }
        if let Some(to) = &st.to {
            noticed.extend(add(reg, world, req, st, to, &mut made, told)?);
            continue;
        }
        let own = req.options.get(&st.id);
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
            // Started from what its first stage would make, a run adds to that.
            let itself = (parent.as_deref())
                .filter(|p| prefix.is_empty() && existing::stands_for(&reg.gens, &*world, &req.run, st, p));
            if let Some(note) = itself {
                let key = format!("{}.0", st.id);
                let (draft, _) = existing::cast(&reg.gens, &*world, st, (&key, note), None, req)?;
                made.push(Made {
                    key,
                    stage: st.id.clone(),
                    staged_as: draft.name.clone(),
                    draft,
                    existing: true,
                });
                continue;
            }
            if let (Some(w), Some(p)) = (&st.when, parent)
                && !passes(&*world, &made, p, w)
            {
                continue;
            }
            let mut count_rng = Rng::new(mix(req.seed, &format!("{prefix}{}#n", st.id)));
            let mut n = crate::count(st.n.as_ref(), &mut count_rng);
            if let Some(p) = parent {
                let notes = existing::found(&reg.gens, &*world, st, p, &made)
                    .map_err(|e| format!("stage '{}': {e}", st.id))?;
                // A generator run by itself was asked for one more.
                if whole {
                    n = n.saturating_sub(notes.len());
                }
                if !notes.is_empty() {
                    there.push(Found {
                        stage: st.id.clone(),
                        of: p.clone(),
                        notes,
                    });
                }
            }
            if let Some([low, high]) = own.and_then(|o| o.count) {
                n = between(&mut count_rng, low, high);
            }
            // Room for every existing note given a place here.
            let place = |k: &String| {
                k.strip_prefix(&format!("{prefix}{}.", st.id))?
                    .parse::<usize>()
                    .ok()
            };
            n = (req.existing.keys().filter_map(place)).fold(n, |n, i| n.max(i + 1));
            for i in 0..n {
                let key = format!("{prefix}{}.{i}", st.id);
                if let Some(note) = req.existing.get(&key) {
                    let (draft, elsewhere) =
                        existing::cast(&reg.gens, &*world, st, (&key, note), parent.as_deref(), req)
                            .map_err(|e| format!("{key}: {e}"))?;
                    let name = draft.name.clone();
                    if let Some(m) = made.iter().find(|m| m.staged_as == name) {
                        return Err(format!("{name} is already used at {}", m.key));
                    }
                    noticed.extend(elsewhere);
                    noticed.extend(crate::rules::replaced(&*world, &key, &name, &draft));
                    for (field, values) in &draft.fields {
                        world.give(&name, field, values)?;
                    }
                    if let (Some(f), Some(p)) = (&st.link_back, parent) {
                        world.link(p, f, &format!("[[{name}]]"))?;
                    }
                    made.push(Made {
                        key,
                        stage: st.id.clone(),
                        staged_as: name,
                        draft,
                        existing: true,
                    });
                    continue;
                }
                // A pin on the key makes it whatever the odds said.
                if let Some(c) = own.and_then(|o| o.chance).or(st.chance)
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
                let surnames = match own.is_some_and(|o| o.same_surnames) {
                    true => Default::default(),
                    false => (made.iter().map(|m| &m.staged_as))
                        .chain(there.iter().flat_map(|f| &f.notes))
                        .filter_map(|n| Some(options::surname(n)?.to_lowercase()))
                        .collect(),
                };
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
                    limits: own.map(|o| o.fields.clone()).unwrap_or_default(),
                    surnames,
                    adds: false,
                };
                let d = reg
                    .generator(&st.generator)
                    .generate(&*world, &ask, Rng::new(seed_for(req, &key)))
                    .map_err(|e| format!("{key}: {e}"))?;
                told(&key, &st.id, &*world, &ask, &d).map_err(|e| format!("{key}: {e}"))?;
                let staged_as = if d.name.trim().is_empty() {
                    stand_in(&d, &key)
                } else {
                    d.name.clone()
                };
                noticed.extend(crate::rules::replaced(&*world, &key, &staged_as, &d));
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
                    existing: false,
                });
            }
        }
    }
    noticed.retain(|c| !req.keep.contains(&c.id));
    let mut conflicts = reg.validate(&*world, req, &made);
    conflicts.extend(noticed);
    Ok(Outcome {
        drafts: made,
        conflicts,
        found: there,
        changes: Vec::new(),
        moves: Vec::new(),
    })
}

/// A stage that adds to the drafts of another: what its generator picks from each becomes part of it, and is
/// pinned and rerolled with the draft's own key.
fn add(
    reg: &Registry,
    world: &mut dyn Stager,
    req: &Request,
    st: &Stage,
    to: &str,
    made: &mut [Made],
    told: &mut Told,
) -> Result<Vec<Conflict>, String> {
    let own = req.options.get(&st.id);
    let mut noticed = Vec::new();
    let barred: Vec<bool> = (made.iter())
        .map(|m| match &st.when {
            Some(w) if m.stage == to => !passes(&*world, made, &m.staged_as, w),
            _ => false,
        })
        .collect();
    let named = made.iter_mut().zip(barred);
    for (m, _) in named.filter(|(m, barred)| m.stage == to && (st.fill || !m.existing) && !barred) {
        let seed = mix(seed_for(req, &m.key), &st.id);
        let odds = own.and_then(|o| o.chance).or(st.chance);
        if odds.is_some_and(|c| Rng::new(mix(seed, "chance")).unit() >= c) {
            continue;
        }
        // What an existing note says is as good as given by hand.
        let said = match m.existing {
            true => existing::said(&world.note(&world.resolve(&m.staged_as)?)?),
            false => Fields::new(),
        };
        let pins = req.pins.get(&m.key).into_iter().flatten();
        let ask = crate::Request {
            generator: &st.generator,
            from: Some(&m.staged_as),
            set: (said.iter().map(|(f, v)| (f, v)))
                .chain(pins)
                .map(|(f, v)| (f.clone(), v.clone()))
                .collect(),
            name: Some(m.staged_as.clone()),
            folder: None,
            at: None,
            rolls: req.rolls.get(&m.key).cloned().unwrap_or_default(),
            limits: own.map(|o| o.fields.clone()).unwrap_or_default(),
            surnames: Default::default(),
            adds: true,
        };
        let at = |e: String| format!("{}, {}: {e}", m.key, st.id);
        let from = reg.generator(&st.generator);
        let mut d = from.generate(&*world, &ask, Rng::new(seed)).map_err(at)?;
        told(&m.key, &st.id, &*world, &ask, &d).map_err(at)?;
        // Only what it picks: the note has the rest.
        d.picked.retain(|f| !said.iter().any(|(s, _)| s == f));
        d.fields.retain(|(f, _)| d.picked.contains(f));
        noticed.extend(crate::rules::replaced(&*world, &m.key, &m.staged_as, &d));
        for (field, values) in d.fields {
            if !field.starts_with('_') {
                world.put(&m.staged_as, &field, &values).map_err(at)?;
            }
            m.draft.put(&field, values);
        }
        let new = |all: &[String], more: Vec<String>| -> Vec<String> {
            more.into_iter().filter(|f| !all.contains(f)).collect()
        };
        for (all, more) in [
            (&mut m.draft.picked, d.picked),
            (&mut m.draft.blank, d.blank),
            (&mut m.draft.ask, d.ask),
            (&mut m.draft.gaps, d.gaps),
        ] {
            let more = new(all, more);
            all.extend(more);
        }
    }
    Ok(noticed)
}

/// Whether two notes link to each other, either way, in any field.
fn linked(world: &dyn World, a: &str, b: &str) -> bool {
    let one_way = |a: &str, b: &str| {
        let note = world.resolve(a).and_then(|rel| world.note(&rel));
        note.is_ok_and(|n| {
            let mut all = n.meta.iter().flat_map(|(_, v)| crate::links(v));
            all.any(|l| l.eq_ignore_ascii_case(b))
        })
    };
    one_way(a, b) || one_way(b, a)
}

/// A `ties` stage: pairs of earlier drafts, linked both ways, or of a draft and somebody who was there
/// already. The pairs follow the run's seed, so a reroll of `<stage>` (its key) draws new pairs.
fn tie(
    world: &mut dyn Stager,
    req: &Request,
    st: &Stage,
    field: &str,
    made: &mut [Made],
    there: &[Found],
) -> Result<(), String> {
    let among = st.among.as_deref().unwrap_or("");
    let mut pool: Vec<String> = (made.iter().filter(|m| m.stage == among))
        .map(|m| m.staged_as.clone())
        .collect();
    let new = pool.len();
    pool.extend(
        there
            .iter()
            .filter(|f| f.stage == among)
            .flat_map(|f| f.notes.clone()),
    );
    let own = req.options.get(&st.id);
    // Those chosen for it may be any note, among the stage's or not.
    let mut chosen = Vec::new();
    for who in own.map(|o| o.between.as_slice()).unwrap_or_default() {
        chosen.push(match made.iter().find(|m| m.key == *who) {
            Some(m) => m.staged_as.clone(),
            // Its draft isn't made this time.
            None if is_key(who) => continue,
            None => {
                let rel = world.resolve(who).map_err(|e| format!("{}: {e}", st.id))?;
                world.note(&rel)?.stem
            }
        });
    }
    let mut rng = Rng::new(seed_for(req, &st.id));
    let mut n = crate::count(st.n.as_ref(), &mut rng);
    if let Some([low, high]) = own.and_then(|o| o.count) {
        n = between(&mut Rng::new(mix(req.seed, &format!("{}#n", st.id))), low, high);
    }
    let back = st.back.as_deref().unwrap_or(field);
    let mut done: Vec<(String, String)> = Vec::new();
    for _ in 0..50 {
        if done.len() >= n || pool.is_empty() && chosen.len() < 2 {
            break;
        }
        let mut one = |i: usize| {
            let at = (rng.unit() * pool.len() as f64) as usize % pool.len().max(1);
            match chosen.get(i) {
                Some(name) => (name.clone(), true),
                None => (pool[at].clone(), at < new),
            }
        };
        let ((a, a_new), (b, b_new)) = (one(0), one(1));
        // Two who were there already are left as they are, unless they were chosen.
        let asked = a_new || b_new;
        // Two already tied (friends, kin) aren't made rivals as well.
        let again = done.contains(&(a.clone(), b.clone())) || done.contains(&(b.clone(), a.clone()));
        if a == b || again || !asked || linked(world, &a, &b) {
            continue;
        }
        for (one, f, other) in [(&a, field, &b), (&b, back, &a)] {
            let item = format!("[[{other}]]");
            world.link(one, f, &item)?;
            if let Some(m) = made.iter_mut().find(|m| m.staged_as == *one) {
                let mut v = m.draft.get(f).cloned().unwrap_or_default();
                if !v.contains(&item) {
                    v.push(item);
                }
                m.draft.put(f, v);
            }
        }
        done.push((a, b));
    }
    Ok(())
}

/// A whole number between two, either included.
fn between(rng: &mut Rng, low: usize, high: usize) -> usize {
    low + rng.below(high.saturating_sub(low) + 1)
}

/// Whether this is a draft's key (`folk.2`, `village.0/folk.2`) rather than a note's name.
pub fn is_key(k: &str) -> bool {
    k.split('/').all(|part| {
        let number = part.rsplit_once('.').map(|(_, n)| n);
        number.is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    })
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
