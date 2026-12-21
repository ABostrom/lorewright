//! What the app and the CLI call: the vault's generators, read fresh from its files each time (they
//! are small), run inside a transaction the caller owns.

use std::path::{Path, PathBuf};

use lorewright_core::ops::Ops;
use lorewright_core::types::Schema;
use serde::{Deserialize, Serialize};

use crate::Gens;
use crate::pipeline::{self, Outcome, Request};
use crate::rules::Registry;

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
                    .filter(|s| s.from.as_deref().is_none_or(|f| f == "start"))
                {
                    match from(&s.generator) {
                        Some(f) if !f.is_empty() => starts.extend(f),
                        _ if s.generator.is_empty() => {}
                        _ => any = true,
                    }
                }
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
        out.extend(g.presets.values().map(|p| Entry {
            id: p.id.clone(),
            kind: "generator".into(),
            description: p.description.clone(),
            stages: vec![],
            starts_from: p.from.keys().cloned().collect(),
        }));
        Ok(out)
    }

    /// Run a request inside `ops`: its drafts are staged there. Commit the plan to lock it in.
    pub fn run(&self, ops: &mut Ops, req: &Request) -> Result<Outcome, String> {
        pipeline::run(&self.registry()?, ops, req)
    }

    /// After a run made at a point is locked in: put its first draft on the world map there (the
    /// map's own file, outside the note transaction). Returns the name placed, if any.
    pub fn place(&self, ops: &mut Ops, req: &Request, out: &Outcome) -> Result<Vec<String>, String> {
        use lorewright_map_data::map::Feature;
        let mut said = Vec::new();
        // Made at a point on the world map: the first draft goes there.
        if let Some(at) = req.at
            && let Some(first) = out.drafts.first()
            && !first.draft.name.trim().is_empty()
        {
            let files = lorewright_map_data::Config::load(&self.root)?
                .map_files(&self.root)
                .ok_or("this vault has no world map")?;
            let name = first.draft.name.clone();
            if put_on_map(ops, &files.data, |feats| {
                feats.insert(name.clone(), Feature::Point { at }).is_none()
            })? {
                said.push(name);
            }
        }
        // A place made inside a town (a building, a district) goes on the town's own map: the
        // first place it sits in that has one.
        let atlas = lorewright_map_data::atlas::Atlas::load(&self.root);
        for m in &out.drafts {
            let d = &m.draft;
            if d.name.is_empty()
                || !d
                    .traits
                    .iter()
                    .any(|t| lorewright_map_data::PLACES.contains(&t.as_str()))
                || !atlas.holding(&d.name).is_empty()
            {
                continue;
            }
            let parents: Vec<String> = ["inside", "settlement", "location", "province"]
                .iter()
                .filter_map(|f| d.get(f))
                .flatten()
                .flat_map(|v| lorewright_core::note::links(v))
                .collect();
            let Some((map_of, i)) = parents
                .iter()
                .find_map(|p| atlas.of_place(p).map(|i| (p.clone(), i)))
            else {
                continue;
            };
            let map = &atlas.maps[i];
            let img = lorewright_map_data::trace::open(&map.image).ok();
            let name = d.name.clone();
            if put_on_map(ops, &map.data, |feats| {
                if feats.contains_key(&name) {
                    return false;
                }
                let at = lorewright_map_data::atlas::free_spot(feats, img.as_ref(), [0.5, 0.5], 0.04);
                feats.insert(name.clone(), Feature::Point { at });
                true
            })? {
                said.push(format!("{name} ({map_of})"));
            }
        }
        Ok(said)
    }

    pub fn fix(&self, req: &Request, conflict: &str, fixer: &str) -> Result<Request, String> {
        self.registry()?.fix(req, conflict, fixer)
    }

    pub fn reroll(&self, req: &Request, key: &str) -> Request {
        pipeline::reroll(req, key)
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
                let known = g.presets.contains_key(&st.generator)
                    || schema.is_some_and(|s| s.traits.contains_key(&st.generator));
                if !known {
                    out.push(format!(
                        "pipelines/{}: stage '{}' uses unknown generator '{}'",
                        p.id, st.id, st.generator
                    ));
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

/// Change a map file inside the transaction (so it is undone, checked and synced with the notes it
/// places) rather than on disk. `f` edits the places and says whether anything changed.
fn put_on_map(
    ops: &mut Ops,
    data: &Path,
    f: impl FnOnce(&mut std::collections::BTreeMap<String, lorewright_map_data::map::Feature>) -> bool,
) -> Result<bool, String> {
    let v = ops.vault();
    let from_root = data
        .strip_prefix(&v.root)
        .map_err(|_| format!("{} is outside the vault", data.display()))?;
    // Transaction paths run from docs/; the maps sit beside it.
    let up = if v.docs == v.root { "" } else { "../" };
    let rel = format!("{up}{}", from_root.to_string_lossy().replace('\\', "/"));
    let text = ops.text(&rel)?;
    let mut feats = lorewright_map_data::map::parse(&text)?;
    if !f(&mut feats) {
        return Ok(false);
    }
    let new = lorewright_map_data::map::render(&text, &feats)?;
    ops.tx_mut().write(&rel, new);
    Ok(true)
}
