//! What the app and the CLI call: the vault's generators, read fresh from its files each time (they
//! are small), run inside a transaction the caller owns.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use lorewright_core::Vault;
use lorewright_core::ops::Ops;
use lorewright_core::types::Schema;
use lorewright_map_api::places::{All, MAPS, Map, New, PUT, Put};
use lorewright_plugin::contract::{Problem, Seat};
use serde::{Deserialize, Serialize};

use crate::pipeline::{self, Outcome, Request, Stage};
use crate::rules::Registry;
use crate::threads::{self, Loose};
use crate::{Choices, Draft, Gens, List, Saved, existing, moving};

/// How often a field is rerolled for a value it doesn't have.
const TRIES: usize = 8;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    pub id: String,
    /// `pipeline` or `generator`.
    pub kind: String,
    #[serde(default)]
    pub description: String,
    /// A pipeline's stages, in order: (id, can be switched off).
    #[serde(default)]
    pub stages: Vec<(String, bool)>,
    /// The traits a starting note must have one of (`settlement`), or none when it can start
    /// from anything (or from nothing).
    #[serde(default)]
    pub starts_from: Vec<String>,
}

impl Entry {
    /// Whether a run can start from a note with these traits.
    pub fn fits(&self, traits: &[String]) -> bool {
        self.starts_from.is_empty() || self.starts_from.iter().any(|t| traits.contains(t))
    }
}

/// Transaction paths run from the notes' folder: the way from there to the vault's own.
fn to_root(v: &Vault) -> &'static str {
    if v.docs == v.root { "" } else { "../" }
}

/// Where a preset is kept. Its name is the file's, so it can't hold what a file's can't.
fn preset_file(v: &Vault, name: &str) -> Result<String, String> {
    let name = name.trim();
    let bad = |c: char| c.is_control() || r#"\/:*?"<>|"#.contains(c);
    if name.is_empty() || name.starts_with('.') || name.ends_with('.') || name.contains(bad) {
        return Err(format!("'{name}' can't be the name of a preset"));
    }
    Ok(format!("{}.lorewright/presets/{name}.toml", to_root(v)))
}

/// A stage, and what it makes.
#[derive(Debug, Clone)]
pub struct Kind {
    pub stage: Stage,
    /// The traits of its notes. None for a stage of ties.
    pub makes: Vec<String>,
    /// Whether they are people, who can share a surname.
    pub people: bool,
}

pub struct Generators {
    root: PathBuf,
}

impl Generators {
    pub fn new(root: &Path) -> Self {
        Generators {
            root: root.to_path_buf(),
        }
    }

    pub fn registry(&self) -> Result<Registry, String> {
        Ok(Registry::new(Gens::load(&self.root)?))
    }

    /// Pipelines first, then generator files.
    pub fn catalog(&self) -> Result<Vec<Entry>, String> {
        let g = Gens::load(&self.root)?;
        let from =
            |id: &str| -> Option<Vec<String>> { g.presets.get(id).map(|p| p.from.keys().cloned().collect()) };
        let mut out: Vec<Entry> = g
            .pipelines
            .values()
            .map(|p| {
                // What the stages that start from the open note accept; one that takes anything
                // makes the whole pipeline take anything.
                let mut starts: Vec<String> = Vec::new();
                let mut any = false;
                for s in p
                    .stage
                    .iter()
                    .filter(|s| s.to.is_none() && s.from.as_deref().is_none_or(|f| f == "start"))
                {
                    match from(&s.generator) {
                        Some(f) if !f.is_empty() => starts.extend(f),
                        _ if s.generator.is_empty() => {}
                        _ => any = true,
                    }
                }
                // A village can start the run that would make one.
                let makes = |s: &pipeline::Stage| g.presets.get(&s.generator)?.makes.first().cloned();
                starts.extend(p.first().and_then(makes));
                starts.sort();
                starts.dedup();
                Entry {
                    id: p.id.clone(),
                    kind: "pipeline".into(),
                    description: p.description.clone(),
                    stages: p.stage.iter().map(|s| (s.id.clone(), s.optional)).collect(),
                    starts_from: if any { vec![] } else { starts },
                }
            })
            .collect();
        // One that only adds to the notes of a pipeline has nothing to start by itself.
        let adds = |id: &str| {
            let mut uses = (g.pipelines.values())
                .flat_map(|p| &p.stage)
                .filter(|s| s.generator == id)
                .peekable();
            uses.peek().is_some() && uses.all(|s| s.to.is_some())
        };
        out.extend(g.presets.values().filter(|p| !adds(&p.id)).map(|p| Entry {
            id: p.id.clone(),
            kind: "generator".into(),
            description: p.description.clone(),
            stages: vec![],
            starts_from: p.from.keys().cloned().collect(),
        }));
        Ok(out)
    }

    /// The stages a run has.
    pub fn stages(&self, run: &str) -> Result<Vec<Stage>, String> {
        Ok(pipeline::stages_of(&Gens::load(&self.root)?, run))
    }

    /// The stages of a run with what each makes.
    pub fn kinds(&self, run: &str, schema: Option<&Schema>) -> Result<Vec<Kind>, String> {
        let g = Gens::load(&self.root)?;
        let kind = |stage: Stage| {
            let preset = g.preset(&stage.generator, schema).ok();
            Kind {
                people: preset.as_ref().is_some_and(crate::options::names_people),
                makes: preset.map(|p| p.makes).unwrap_or_default(),
                stage,
            }
        };
        Ok(pipeline::stages_of(&g, run).into_iter().map(kind).collect())
    }

    /// What the fields of a stage's drafts could be, to limit them. None when it makes nothing new.
    /// `ops` is thrown away after.
    pub fn fields(&self, ops: &mut Ops, req: &Request, stage: &str) -> Result<Vec<Choices>, String> {
        pipeline::fields(&self.registry()?, ops, req, stage)
    }

    /// What is unsettled around a note.
    pub fn loose(&self, ops: &Ops, note: &str) -> Result<Vec<Loose>, String> {
        threads::around(&Gens::load(&self.root)?, ops, note)
    }

    /// The presets kept in this vault, by name.
    pub fn presets(&self) -> Result<BTreeMap<String, Saved>, String> {
        Ok(Gens::load(&self.root)?.saved)
    }

    /// Keep what a request says about its stages as a preset, inside `ops`.
    pub fn save_preset(&self, ops: &mut Ops, name: &str, req: &Request) -> Result<(), String> {
        let rel = preset_file(ops.vault(), name)?;
        let text = toml::to_string(&Saved::of(req)).map_err(|e| e.to_string())?;
        ops.tx_mut().write(&rel, text);
        ops.log.push(format!("saved the preset {}", name.trim()));
        Ok(())
    }

    /// Delete a preset, inside `ops`.
    pub fn delete_preset(&self, ops: &mut Ops, name: &str) -> Result<(), String> {
        let rel = preset_file(ops.vault(), name)?;
        ops.tx_mut().delete(&rel);
        ops.log.push(format!("deleted the preset {}", name.trim()));
        Ok(())
    }

    /// Run a request inside `ops`: its drafts are staged there. Commit the plan to lock it in.
    pub fn run(&self, ops: &mut Ops, req: &Request) -> Result<Outcome, String> {
        let reg = self.registry()?;
        let mut out = pipeline::run(&reg, ops, req)?;
        out.moves = moving::apply(&reg.gens, ops, req, &out.drafts)?;
        out.changes = existing::changes(ops.vault(), &ops.tx_mut().staged());
        Ok(out)
    }

    /// Put what a run made on the maps, inside `ops`, so that it is undone, checked and synced with the
    /// notes: the first draft of a run made at a point goes there on the world map, and a place made
    /// inside a town goes on the town's own map. Only places do (`place = true` in `.types`): a person
    /// or a faction made at a point reads the land there and gets no pin. Whichever plugin keeps
    /// the maps says how (`lorewright.places`). Gives the names placed.
    pub fn place(&self, ops: &mut Ops, req: &Request, out: &Outcome) -> Result<Vec<String>, String> {
        let named = || {
            out.drafts
                .iter()
                .filter(|m| !m.existing)
                .map(|m| &m.draft)
                .filter(|d| !d.name.trim().is_empty())
        };
        let is_place = |d: &Draft| ops.schema().is_some_and(|s| s.is_place(&d.traits));
        let first = out.drafts.first().filter(|m| !m.existing).map(|m| &m.draft);
        let at = req
            .at
            .zip(first.filter(|d| !d.name.trim().is_empty() && is_place(d)));
        if !named().any(is_place) {
            return Ok(Vec::new());
        }
        let seat = Seat::new(ops.vault(), ops.schema());
        let maps = match MAPS.ask(&seat, &All {}) {
            Ok(maps) => maps,
            // Made at no point, it does without a map.
            Err(Problem::Unavailable) if at.is_none() => return Ok(Vec::new()),
            Err(Problem::Unavailable) => {
                return Err(
                    "no map plugin is on, so it can't go at that point: turn one on, or make it at no point"
                        .into(),
                );
            }
            Err(why) => return Err(format!("putting it on the map: {why}")),
        };
        let mut said = Vec::new();
        let mut new = Vec::new();
        if let Some((at, d)) = at {
            let world = maps.first().ok_or("this vault has no world map")?;
            // A name already on the map stays where it was put.
            if !world.places.contains_key(&d.name) {
                said.push(d.name.clone());
                new.push(New {
                    name: d.name.clone(),
                    map: None,
                    at: Some(at),
                });
            }
        }
        // The first place it sits in that has a map of its own.
        let fields = ops.schema().map(|s| s.place_fields()).unwrap_or_default();
        for d in named().filter(|d| is_place(d)) {
            let on_a_map = maps.iter().any(|m| m.places.contains_key(&d.name));
            if on_a_map || new.iter().any(|n| n.name == d.name) {
                continue;
            }
            let sits_in = fields.iter().filter_map(|f| d.get(f)).flatten();
            let town = sits_in.flat_map(|v| lorewright_core::note::links(v)).find(|p| {
                let of = |m: &Map| m.of.as_deref().is_some_and(|o| o.eq_ignore_ascii_case(p));
                maps.iter().any(of)
            });
            if let Some(town) = town {
                said.push(format!("{} ({town})", d.name));
                new.push(New {
                    name: d.name.clone(),
                    map: Some(town),
                    at: None,
                });
            }
        }
        if new.is_empty() {
            return Ok(said);
        }
        let change = PUT.ask(&seat, &Put { places: new }).map_err(|e| e.to_string())?;
        // The maps sit beside the notes.
        let up = to_root(ops.vault());
        for f in change.files {
            ops.tx_mut().write(&format!("{up}{}", f.path), f.text);
        }
        Ok(said)
    }

    pub fn fix(&self, req: &Request, conflict: &str, fixer: &str) -> Result<Request, String> {
        self.registry()?.fix(req, conflict, fixer)
    }

    pub fn reroll(&self, req: &Request, key: &str) -> Request {
        pipeline::reroll(req, key)
    }

    /// What `field` of the draft `key` could be instead. `ops` is thrown away after.
    pub fn choices(&self, ops: &mut Ops, req: &Request, key: &str, field: &str) -> Result<Choices, String> {
        pipeline::choices(&self.registry()?, ops, req, key, field)
    }

    /// Reroll one field, leaving the rest of the draft. A few tries are made for a value it doesn't have
    /// now.
    pub fn reroll_field(
        &self,
        vault: &Vault,
        schema: Option<&Schema>,
        req: &Request,
        key: &str,
        field: &str,
    ) -> Result<Request, String> {
        let reg = self.registry()?;
        let value = |req: &Request| -> Result<Vec<String>, String> {
            let out = pipeline::run(&reg, &mut Ops::new(vault, schema, "generate (reroll)"), req)?;
            let made = out.drafts.iter().find(|m| m.key == key);
            let d = &made.ok_or_else(|| format!("no draft called '{key}'"))?.draft;
            // Rules of a plugin's own may not say what they pick.
            if field != "name" && !d.picked.is_empty() && !d.picked.iter().any(|f| f == field) {
                return Err(format!("no picker fills '{field}' of {key}: set it with a pin"));
            }
            Ok(match field {
                "name" => vec![d.name.clone()],
                _ => d.get(field).cloned().unwrap_or_default(),
            })
        };
        let now = value(req)?;
        let mut next = pipeline::reroll_field(req, key, field);
        for _ in 1..TRIES {
            if value(&next)? != now {
                break;
            }
            next = pipeline::reroll_field(&next, key, field);
        }
        Ok(next)
    }

    /// The vault's lists by name, each with how many entries it has. One that only holds groups has none.
    pub fn lists(&self) -> Result<Vec<(String, usize)>, String> {
        let g = Gens::load(&self.root)?;
        Ok((g.lists.iter())
            .map(|(name, l)| (name.clone(), l.choices().len()))
            .collect())
    }

    /// A list by name, in any case.
    pub fn list(&self, name: &str) -> Result<List, String> {
        let mut g = Gens::load(&self.root)?;
        g.lists.remove(&name.trim().to_lowercase()).ok_or_else(|| {
            let all: Vec<&str> = g.lists.keys().map(String::as_str).collect();
            match all.is_empty() {
                true => format!("no list called '{name}': this vault has none in .lorewright/lists"),
                false => format!("no list called '{name}' (there is {})", all.join(", ")),
            }
        })
    }

    /// Problems with the vault's generator files.
    pub fn check(&self, schema: Option<&Schema>) -> Result<Vec<String>, String> {
        let g = Gens::load(&self.root)?;
        let mut out = Vec::new();
        for id in g.presets.keys() {
            out.extend(
                g.check(id, schema)
                    .into_iter()
                    .map(|e| format!("generators/{id}: {e}")),
            );
        }
        for (id, t) in &g.threads {
            if let Err(e) = lorewright_core::query::parse(&t.query) {
                out.push(format!("threads/{id}: query: {e}"));
            }
            let runs = |r: &String| {
                let name = r.strip_prefix("gen:").unwrap_or(r);
                g.pipelines.contains_key(r) || g.presets.contains_key(name)
            };
            if let Some(run) = t.run.as_ref().filter(|r| !runs(r)) {
                out.push(format!("threads/{id}: no pipeline or generator called '{run}'"));
            }
        }
        for (id, saved) in &g.saved {
            let stages = pipeline::stages_of(&g, &saved.run);
            for s in saved.stage.keys().chain(&saved.off) {
                if !stages.iter().any(|st| st.id == *s) {
                    out.push(format!("presets/{id}: {} has no stage called '{s}'", saved.run));
                }
            }
        }
        for p in g.pipelines.values() {
            for st in &p.stage {
                if st.ties.is_some() {
                    match st.among.as_deref() {
                        Some(a) if p.stage.iter().any(|x| x.id == a) => {}
                        _ => out.push(format!(
                            "pipelines/{}: ties stage '{}' needs `among` naming a stage",
                            p.id, st.id
                        )),
                    }
                    continue;
                }
                if let Some(to) = &st.to {
                    let earlier = p.stage.iter().take_while(|x| x.id != st.id);
                    if !earlier
                        .into_iter()
                        .any(|x| x.id == *to && x.ties.is_none() && x.to.is_none())
                    {
                        out.push(format!(
                            "pipelines/{}: stage '{}' adds to '{to}', which isn't an earlier stage that makes notes",
                            p.id, st.id
                        ));
                    }
                }
                if st.fill && st.to.is_none() {
                    out.push(format!(
                        "pipelines/{}: stage '{}' has `fill`, which only counts with `to`",
                        p.id, st.id
                    ));
                }
                let known = g.presets.contains_key(&st.generator)
                    || schema.is_some_and(|s| s.traits.contains_key(&st.generator));
                if !known {
                    out.push(format!(
                        "pipelines/{}: stage '{}' uses unknown generator '{}'",
                        p.id, st.id, st.generator
                    ));
                }
                if let Some(Err(e)) =
                    (st.existing.as_deref()).map(|q| lorewright_core::query::parse(&crate::strip_vars(q)))
                {
                    out.push(format!("pipelines/{}: stage '{}': existing: {e}", p.id, st.id));
                }
                if let Some(f) = st.from.as_deref()
                    && f != "start"
                    && !p.stage.iter().any(|x| x.id == f)
                {
                    out.push(format!(
                        "pipelines/{}: stage '{}' starts from unknown stage '{f}'",
                        p.id, st.id
                    ));
                }
            }
        }
        Ok(out)
    }
}
