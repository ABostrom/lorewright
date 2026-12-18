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
        let mut out: Vec<Entry> = g
            .pipelines
            .values()
            .map(|p| Entry {
                id: p.id.clone(),
                kind: "pipeline".into(),
                description: p.description.clone(),
                stages: p.stage.iter().map(|s| (s.id.clone(), s.optional)).collect(),
            })
            .collect();
        out.extend(g.presets.values().map(|p| Entry {
            id: p.id.clone(),
            kind: "generator".into(),
            description: p.description.clone(),
            stages: vec![],
        }));
        Ok(out)
    }

    /// Run a request inside `ops`: its drafts are staged there. Commit the plan to lock it in.
    pub fn run(&self, ops: &mut Ops, req: &Request) -> Result<Outcome, String> {
        pipeline::run(&self.registry()?, ops, req)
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
