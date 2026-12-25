//! What a generator can see of the vault. The app and CLI hand it an [`Ops`] (so it sees what the
//! run has staged so far); a plugin hands it the host's answers, which come from the same `Ops`.

use lorewright_core::note::{Note, scalar};
use lorewright_core::ops::{Fields, Ops};
use lorewright_core::query;
use lorewright_core::types::Schema;
use lorewright_map_api::places::{All, MAPS, Map};
use lorewright_plugin::contract::Seat;
use std::collections::BTreeMap;

pub trait World {
    fn schema(&self) -> Option<&Schema>;
    /// A note's vault path from its name (or a link to it).
    fn resolve(&self, name: &str) -> Result<String, String>;
    fn note(&self, rel: &str) -> Result<Note, String>;
    /// The fields a new note of `trait_` gets for starting from `from`, and the folder it goes in.
    fn context(&self, trait_: &str, from: &str) -> Result<(String, Fields), String>;
    fn query(&self, q: &str) -> Result<Vec<Note>, String>;
    /// The folder notes whose first component is `trait_` mostly live in.
    fn home_of(&self, trait_: &str) -> String;
    /// Every note name and alias, lower-cased, staged ones included.
    fn existing_names(&self) -> Vec<String>;
    /// The world map, from whichever plugin keeps the maps (`lorewright.places`); None without one.
    fn world_map(&self) -> Option<Map> {
        None
    }
    /// The vault's root folder, where its pictures are.
    fn root(&self) -> Option<std::path::PathBuf> {
        None
    }
}

impl World for Ops<'_> {
    fn world_map(&self) -> Option<Map> {
        let seat = Seat::new(self.vault(), Ops::schema(self));
        MAPS.ask(&seat, &All {}).ok()?.into_iter().next()
    }
    fn root(&self) -> Option<std::path::PathBuf> {
        Some(self.vault().root.clone())
    }
    fn schema(&self) -> Option<&Schema> {
        Ops::schema(self)
    }
    fn resolve(&self, name: &str) -> Result<String, String> {
        Ops::resolve(self, name)
    }
    fn note(&self, rel: &str) -> Result<Note, String> {
        Ops::note(self, rel)
    }
    fn context(&self, trait_: &str, from: &str) -> Result<(String, Fields), String> {
        Ops::context(self, trait_, from)
    }
    fn query(&self, q: &str) -> Result<Vec<Note>, String> {
        Ops::query(self, q)
    }
    fn home_of(&self, trait_: &str) -> String {
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for n in &self.vault().notes {
            if n.traits.first().is_some_and(|c| c == trait_) {
                *counts.entry(self.kind_folder(&n.rel)).or_default() += 1;
            }
        }
        counts
            .into_iter()
            .max_by_key(|(_, c)| *c)
            .map(|(d, _)| d)
            .unwrap_or_default()
    }
    fn existing_names(&self) -> Vec<String> {
        let mut out = Vec::new();
        for n in &self.vault().notes {
            out.push(n.stem.to_lowercase());
            for a in query::values(n, "aliases") {
                let a = scalar(&a).trim().to_lowercase();
                if !a.is_empty() {
                    out.push(a);
                }
            }
        }
        for (n, _) in self.created() {
            out.push(n.to_lowercase());
        }
        out
    }
}

impl crate::pipeline::Stager for Ops<'_> {
    fn stage(&mut self, d: &crate::Draft, name: &str) -> Result<String, String> {
        // `_field`s are the generator's own working: they steer later picks but are never written.
        let fields: lorewright_core::ops::Fields = d
            .fields
            .iter()
            .filter(|(k, _)| !k.starts_with('_'))
            .cloned()
            .collect();
        self.create(&d.traits, name, &d.folder, &fields)
    }
    fn link(&mut self, on: &str, field: &str, item: &str) -> Result<(), String> {
        self.add(on, field, &[item.to_string()])
    }
    fn put(&mut self, on: &str, field: &str, values: &[String]) -> Result<(), String> {
        self.set(on, field, values)
    }
}
