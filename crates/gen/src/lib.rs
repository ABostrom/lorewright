//! Generators: make new notes from rules kept in the vault.
//!
//! The engine knows only pickers, lists, name grammars and context. What a project generates (and
//! what its fields mean) is data in the vault:
//!
//! - `gen = { ... }` on a field in `.types/<trait>.toml`: how that field is picked whenever a note of
//!   the trait is generated.
//! - `.lorewright/generators/<name>.toml`: a preset. `makes` the traits, `[from.<trait>]` what a
//!   starting note of that trait passes on, `[fields]` pickers that override the trait's own, and
//!   `name` how the note is named.
//! - `.lorewright/lists/<name>.toml`: a named list of values, optionally grouped into `[axes]` whose
//!   members exclude each other.
//! - `.lorewright/names/<name>.toml`: a name grammar (parts, patterns, forbidden rules).
//!
//! A picker is one of:
//!
//! | Picker | Picks |
//! |---|---|
//! | `"ask"` / `{ ask = true }` | nothing: the user fills it in |
//! | `"blank"` | nothing |
//! | `"<text>"` / `{ value = ... }` | that value (`{field}` and `{its.field}` are filled in) |
//! | `{ table = { a = 3, b = 1 } }` or `{ table = ["a", "b"] }` | one entry, by weight |
//! | `{ query = "<query>" }` | a link to a note the query matches |
//! | `{ query = "<query>", field = "race" }` | a value of `race` among the notes it matches, by how common it is |
//! | `{ copy = "its.culture" }` | a field of the starting note (or of a note it links to: `its.province.continent`) |
//! | `{ pick = ["a", "b"], n = [2, 3], exclude = [["a", "b"]] }` | several, never two from one `exclude` group |
//! | `{ list = "<list>", n = 2 }` | several from a named list, at most one per axis |
//! | `{ names = "{culture}\|common", kind = "person" }` | a name from the first grammar that exists |
//!
//! Any picker can add `chance = 0.3` (else blank). Pickers only fill fields that are still empty:
//! what the starting note passes on wins, and `--set` wins over everything. Nothing here writes
//! prose: generated notes get their template's empty headings and `status: draft`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use regex::Regex;
use serde::Deserialize;
use toml::Value as T;

use lorewright_core::note::{Note, links, scalar};
use lorewright_core::ops::Fields;
use lorewright_core::query;
use lorewright_core::types::Schema;

pub mod pipeline;
pub mod rules;
pub mod service;
pub use service::Generators;
pub mod here;
pub mod world;
pub use world::World;

/// A small, fast, seedable generator (SplitMix64), so `--seed` gives the same result everywhere.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed)
    }

    /// Seeded from the clock.
    pub fn from_time() -> Self {
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x5eed);
        Rng(t)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// 0.0 <= x < 1.0
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// 0 <= x < n
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next_u64() % n as u64) as usize
        }
    }

    /// An index into `weights`, by weight. None when nothing has weight.
    pub fn weighted(&mut self, weights: &[f64]) -> Option<usize> {
        let total: f64 = weights.iter().filter(|w| **w > 0.0).sum();
        if total <= 0.0 {
            return None;
        }
        let mut r = self.unit() * total;
        for (i, w) in weights.iter().enumerate() {
            if *w <= 0.0 {
                continue;
            }
            if r < *w {
                return Some(i);
            }
            r -= w;
        }
        weights.iter().rposition(|w| *w > 0.0)
    }
}

/// A preset: `.lorewright/generators/<name>.toml`.
#[derive(Debug, Default, Deserialize)]
pub struct Preset {
    /// File name without `.toml`.
    #[serde(skip)]
    pub id: String,
    #[serde(default)]
    pub description: String,
    /// The new note's traits. A preset named after a trait may leave this out.
    #[serde(default)]
    pub makes: Vec<String>,
    /// What a starting note of each trait passes on: field -> `it` | `its.<field>[.<field>]` | text.
    /// When present, only notes with one of these traits can start it.
    #[serde(default)]
    pub from: BTreeMap<String, BTreeMap<String, String>>,
    /// Pickers that override the traits' own `gen` lines.
    #[serde(default)]
    pub fields: BTreeMap<String, T>,
    /// How to name the note (a picker; usually `{ names = ... }`). Default: ask.
    #[serde(default)]
    pub name: Option<T>,
    /// Keep the built-in context (a note made from a house gets `house`, from a region `province`...).
    #[serde(default = "yes")]
    pub context: bool,
    /// `status:` on the new note. Default `draft`.
    #[serde(default)]
    pub status: Option<String>,
    /// Where the note goes: `same` (beside the note it started from), or a folder with `{field}`s
    /// filled from the draft (`Realms/Renascita/Geography/{continent}/Locations`). Default: the
    /// built-in context's folder, else where most notes of the trait live.
    #[serde(default)]
    pub folder: Option<String>,
}

fn yes() -> bool {
    true
}

/// A named list: `.lorewright/lists/<name>.toml`.
#[derive(Debug, Default, Deserialize)]
pub struct List {
    #[serde(default)]
    pub values: Vec<String>,
    /// Groups whose members exclude each other (tall / short).
    #[serde(default)]
    pub axes: BTreeMap<String, Vec<String>>,
    /// Weights by value (default 1).
    #[serde(default)]
    pub weights: BTreeMap<String, f64>,
    /// Named groups of notes or values, for the `group` picker (`Imperial = ["Firebrand Empire"]`).
    #[serde(default)]
    pub groups: BTreeMap<String, Vec<String>>,
}

impl List {
    /// The group `value` names or belongs to, if any.
    pub fn group_of(&self, value: &str) -> Option<String> {
        let v = links(value)
            .first()
            .cloned()
            .unwrap_or_else(|| value.trim().to_string());
        if v.is_empty() {
            return None;
        }
        self.groups
            .iter()
            .find(|(g, members)| {
                g.eq_ignore_ascii_case(&v) || members.iter().any(|m| m.eq_ignore_ascii_case(&v))
            })
            .map(|(g, _)| g.clone())
    }
}

impl List {
    /// Every value, each with the axis it belongs to (if any).
    fn entries(&self) -> Vec<(String, Option<String>)> {
        let mut out: Vec<(String, Option<String>)> = self.values.iter().map(|v| (v.clone(), None)).collect();
        for (axis, vs) in &self.axes {
            for v in vs {
                out.push((v.clone(), Some(axis.clone())));
            }
        }
        out
    }
}

/// A name grammar: `.lorewright/names/<name>.toml`.
#[derive(Debug, Default, Deserialize)]
pub struct Grammar {
    /// Part name -> entries, a list or a table of weights.
    #[serde(default)]
    pub parts: BTreeMap<String, T>,
    /// Kind (`person`, `place`, `person.female`...) -> patterns like `{start}{mid?}{end}`.
    #[serde(default)]
    pub patterns: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub rules: Rules,
    /// Other names this grammar answers to: the cultures, factions or places whose people it names
    /// (`for = ["Thraysian Magocracy", "Sultanate of Zahirah"]`).
    #[serde(default, rename = "for")]
    pub serves: Vec<String>,
    /// Part -> value -> what it becomes, for parts given outright: `[lookup.trade] smith = "Ferrier"`
    /// turns a smith's trade into a family name. A list picks one. Unknown values are title-cased.
    #[serde(default)]
    pub lookup: BTreeMap<String, BTreeMap<String, T>>,
    /// Parts the generator always gives outright (`place`, `father`): no entries of their own.
    #[serde(default)]
    pub given: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Rules {
    /// Regexes (case-insensitive) a name must not match.
    #[serde(default)]
    pub forbid: Vec<String>,
    #[serde(default)]
    pub min: Option<usize>,
    #[serde(default)]
    pub max: Option<usize>,
}

/// Everything under `.lorewright/` that generators use.
#[derive(Debug, Default)]
pub struct Gens {
    pub presets: BTreeMap<String, Preset>,
    pub lists: BTreeMap<String, List>,
    pub names: BTreeMap<String, Grammar>,
    pub pipelines: BTreeMap<String, pipeline::Pipeline>,
}

/// One file under `.lorewright/<dir>/`.
#[derive(Debug, Clone, serde::Serialize, Deserialize)]
pub struct ConfigFile {
    pub dir: String,
    pub id: String,
    pub text: String,
}

/// The folders generators read.
pub const CONFIG_DIRS: [&str; 4] = ["generators", "lists", "names", "pipelines"];

/// Every generator file in the vault (no folder is fine).
pub fn config_files(root: &Path) -> Result<Vec<ConfigFile>, String> {
    let mut out = Vec::new();
    for dir in CONFIG_DIRS {
        for path in toml_files(&root.join(".lorewright").join(dir)) {
            let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            out.push(ConfigFile {
                dir: dir.to_string(),
                id: id_of(&path),
                text,
            });
        }
    }
    Ok(out)
}

fn toml_files(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut out: Vec<_> = walkdir::WalkDir::new(dir)
        .into_iter()
        .filter_map(Result::ok)
        .map(|e| e.into_path())
        .filter(|p| p.extension().is_some_and(|x| x == "toml"))
        .collect();
    out.sort();
    out
}

fn id_of(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default()
}

impl Gens {
    /// Read `.lorewright/{generators,lists,names,pipelines}` under the vault root. Missing folders are fine.
    pub fn load(root: &Path) -> Result<Self, String> {
        Self::from_files(&config_files(root)?)
    }

    /// The same, from files already read: (folder, file name without `.toml`, text).
    pub fn from_files(files: &[ConfigFile]) -> Result<Self, String> {
        let mut g = Gens::default();
        for f in files {
            let at = |e: toml::de::Error| format!("{}/{}.toml: {e}", f.dir, f.id);
            match f.dir.as_str() {
                "generators" => {
                    let mut p: Preset = toml::from_str(&f.text).map_err(at)?;
                    p.id = f.id.clone();
                    g.presets.insert(p.id.clone(), p);
                }
                "lists" => {
                    g.lists
                        .insert(f.id.to_lowercase(), toml::from_str(&f.text).map_err(at)?);
                }
                "names" => {
                    g.names
                        .insert(f.id.to_lowercase(), toml::from_str(&f.text).map_err(at)?);
                }
                "pipelines" => {
                    let mut p: pipeline::Pipeline = toml::from_str(&f.text).map_err(at)?;
                    p.id = f.id.clone();
                    g.pipelines.insert(p.id.clone(), p);
                }
                _ => {}
            }
        }
        Ok(g)
    }

    /// The grammar called `id`, or one that names `id` in its `for` list (case doesn't matter).
    pub fn grammar(&self, id: &str) -> Option<(&str, &Grammar)> {
        let id = id.trim().to_lowercase();
        if id.is_empty() {
            return None;
        }
        if let Some((k, g)) = self.names.get_key_value(&id) {
            return Some((k.as_str(), g));
        }
        self.names
            .iter()
            .find(|(_, g)| g.serves.iter().any(|s| s.trim().to_lowercase() == id))
            .map(|(k, g)| (k.as_str(), g))
    }

    /// A preset by name, or a bare one for a trait (its own `gen` lines only).
    pub fn preset(&self, name: &str, schema: Option<&Schema>) -> Result<Preset, String> {
        if let Some(p) = self.presets.get(name) {
            let mut p = p.clone_shallow();
            if p.makes.is_empty() {
                p.makes = vec![name.to_string()];
            }
            return Ok(p);
        }
        if schema.is_some_and(|s| s.traits.contains_key(name)) {
            return Ok(Preset {
                id: name.to_string(),
                makes: vec![name.to_string()],
                context: true,
                ..Default::default()
            });
        }
        Err(format!("no generator or trait called '{name}'"))
    }

    /// Presets (and traits with `gen` lines) that can start from a note with these traits.
    pub fn starting_from(&self, traits: &[String], schema: Option<&Schema>) -> Vec<String> {
        let mut out: Vec<String> = self
            .presets
            .values()
            .filter(|p| p.from.is_empty() || p.from.keys().any(|k| traits.contains(k)))
            .map(|p| p.id.clone())
            .collect();
        if let Some(s) = schema {
            for (name, t) in &s.traits {
                if !out.contains(name) && t.fields.values().any(|f| f.r#gen.is_some()) {
                    out.push(name.clone());
                }
            }
        }
        out
    }

    /// Problems with a preset: unknown traits or fields, lists or grammars it names that don't exist.
    pub fn check(&self, name: &str, schema: Option<&Schema>) -> Vec<String> {
        let mut out = Vec::new();
        let Ok(p) = self.preset(name, schema) else {
            return vec![format!("no generator called '{name}'")];
        };
        let Some(schema) = schema else {
            return out;
        };
        for t in p.makes.iter().chain(p.from.keys()) {
            if !schema.traits.contains_key(t) {
                out.push(format!("unknown trait '{t}'"));
            }
        }
        let known = |f: &str| {
            p.makes
                .iter()
                .any(|t| schema.field(std::slice::from_ref(t), f).is_some())
        };
        let mut pickers: Vec<(String, &T)> = p.fields.iter().map(|(k, v)| (k.clone(), v)).collect();
        for (k, _) in &pickers {
            if !known(k)
                && !k.starts_with('_')
                && !["name", "status", "aliases", "tags"].contains(&k.as_str())
            {
                out.push(format!("field '{k}' isn't on {}", p.makes.join(" + ")));
            }
        }
        for m in p.from.values() {
            for k in m.keys() {
                if !known(k) {
                    out.push(format!("from: field '{k}' isn't on {}", p.makes.join(" + ")));
                }
            }
        }
        if let Some(n) = &p.name {
            pickers.push(("name".into(), n));
        }
        for t in &p.makes {
            if let Some(tr) = schema.traits.get(t) {
                for (k, f) in &tr.fields {
                    if let Some(g) = &f.r#gen {
                        pickers.push((format!("{t}.{k}"), g));
                    }
                }
            }
        }
        // Pickers inside `cases` and `else` count too.
        let mut all: Vec<(String, &T)> = Vec::new();
        fn walk<'v>(k: &str, v: &'v T, out: &mut Vec<(String, &'v T)>) {
            out.push((k.to_string(), v));
            if let Some(c) = v.get("cases").and_then(T::as_table) {
                for (case, inner) in c {
                    walk(&format!("{k} [{case}]"), inner, out);
                }
            }
            if let Some(e) = v.get("else") {
                walk(&format!("{k} (else)"), e, out);
            }
        }
        for (k, v) in &pickers {
            walk(k, v, &mut all);
        }
        for (k, v) in all {
            if let Some(l) = v.get("list").and_then(T::as_str) {
                for one in l.split('+').map(str::trim).filter(|x| !x.contains('{')) {
                    if !self.lists.contains_key(&one.to_lowercase()) {
                        out.push(format!("{k}: no list called '{one}'"));
                    }
                }
            }
            if let Some(l) = v.get("group").and_then(T::as_str)
                && !self.lists.contains_key(&l.to_lowercase())
            {
                out.push(format!("{k}: no list called '{l}'"));
            }
            if let Some(q) = v.get("query").and_then(T::as_str)
                && let Err(e) = query::parse(&strip_vars(q))
            {
                out.push(format!("{k}: query: {e}"));
            }
            if let Some(n) = v.get("names").and_then(T::as_str) {
                let fixed: Vec<&str> = n.split('|').filter(|s| !s.contains('{')).collect();
                if !n.contains('{')
                    && !fixed
                        .iter()
                        .any(|s| self.names.contains_key(&s.trim().to_lowercase()))
                {
                    out.push(format!("{k}: no name grammar called '{n}'"));
                }
            }
        }
        for (gname, g) in &self.names {
            for pats in g.patterns.values() {
                for pat in pats {
                    for part in parts_in(pat) {
                        if !g.parts.contains_key(&part)
                            && !g.lookup.contains_key(&part)
                            && !g.given.contains(&part)
                        {
                            out.push(format!(
                                "names/{gname}: pattern '{pat}' uses unknown part '{part}'"
                            ));
                        }
                    }
                }
            }
            for f in &g.rules.forbid {
                if let Err(e) = Regex::new(&format!("(?i){f}")) {
                    out.push(format!("names/{gname}: forbid '{f}': {e}"));
                }
            }
        }
        out
    }
}

impl Preset {
    fn clone_shallow(&self) -> Preset {
        Preset {
            id: self.id.clone(),
            description: self.description.clone(),
            makes: self.makes.clone(),
            from: self.from.clone(),
            fields: self.fields.clone(),
            name: self.name.clone(),
            context: self.context,
            status: self.status.clone(),
            folder: self.folder.clone(),
        }
    }
}

/// `{field}` placeholders replaced by a harmless word, so a query can be checked before it's filled.
fn strip_vars(q: &str) -> String {
    Regex::new(r"\{[^{}]*\}").unwrap().replace_all(q, "x").to_string()
}

/// The part names a pattern uses: `{start}{mid?}` -> start, mid.
fn parts_in(pat: &str) -> Vec<String> {
    Regex::new(r"\{([^{}?]+)\??\}")
        .unwrap()
        .captures_iter(pat)
        .map(|c| c[1].to_string())
        .collect()
}

/// One generated note, before it is written.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, Deserialize)]
pub struct Draft {
    pub generator: String,
    pub traits: Vec<String>,
    /// Empty when the name is left to the user.
    pub name: String,
    pub folder: String,
    pub from: Option<String>,
    pub fields: Fields,
    /// Fields left for the user to fill in.
    pub ask: Vec<String>,
    /// Notes about what couldn't be picked.
    pub notes: Vec<String>,
    /// Holes in the world this draft ran into (a picker's `gap` when it came up empty): lore to write.
    #[serde(default)]
    pub gaps: Vec<String>,
    /// What the map shows around the point it was made at (`here.region`, `here.kinds`...).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub here: BTreeMap<String, Vec<String>>,
}

impl Draft {
    pub fn get(&self, field: &str) -> Option<&Vec<String>> {
        self.fields.iter().find(|(k, _)| k == field).map(|(_, v)| v)
    }

    fn has(&self, field: &str) -> bool {
        self.get(field).is_some_and(|v| !v.is_empty())
    }

    pub(crate) fn put(&mut self, field: &str, values: Vec<String>) {
        if let Some(slot) = self.fields.iter_mut().find(|(k, _)| k == field) {
            slot.1 = values;
        } else {
            self.fields.push((field.to_string(), values));
        }
    }
}

/// What a generator run is given.
pub struct Request<'r> {
    pub generator: &'r str,
    pub from: Option<&'r str>,
    /// Fields given outright: these win.
    pub set: Fields,
    /// A name given outright.
    pub name: Option<String>,
    /// A folder given outright.
    pub folder: Option<String>,
    /// A point on the world map it is made at (`{here.*}` reads its surroundings).
    pub at: Option<[f64; 2]>,
}

/// Runs generators against a vault (through `Ops`, so it sees what's staged).
pub struct Generator<'g, 'w> {
    pub gens: &'g Gens,
    pub world: &'w dyn World,
    pub rng: Rng,
    /// Names taken so far in this run (so a batch never repeats itself).
    taken: BTreeSet<String>,
    gaps: Vec<String>,
    here: Option<here::Here>,
}

impl<'g, 'w> Generator<'g, 'w> {
    pub fn new(gens: &'g Gens, world: &'w dyn World, rng: Rng) -> Self {
        Generator {
            gens,
            world,
            rng,
            taken: BTreeSet::new(),
            gaps: Vec::new(),
            here: None,
        }
    }

    /// Make one draft. Writes nothing: pass it to [`write`] for that.
    pub fn draft(&mut self, req: &Request) -> Result<Draft, String> {
        let schema = self.world.schema();
        let preset = self.gens.preset(req.generator, schema)?;
        if preset.makes.is_empty() {
            return Err(format!("generator '{}' makes nothing (set `makes`)", preset.id));
        }
        self.here = req.at.and_then(|at| {
            let root = self.world.root()?;
            let files = lorewright_build::Config::load(&root).ok()?.map_files(&root)?;
            let map = lorewright_build::map::load(&files.data).ok()?;
            let img = lorewright_build::trace::open(&files.image).ok();
            Some(here::here_with(self.world, &map, img.as_ref(), at))
        });
        let mut d = Draft {
            generator: preset.id.clone(),
            traits: preset.makes.clone(),
            ..Default::default()
        };
        // 1. What the starting note passes on.
        let src = match req.from {
            Some(f) => {
                let rel = self.world.resolve(f)?;
                Some(self.world.note(&rel)?)
            }
            None => None,
        };
        if let Some(src) = &src {
            if !preset.from.is_empty() && !preset.from.keys().any(|k| src.components.contains(k)) {
                return Err(format!(
                    "'{}' can't start from {} (it starts from {})",
                    preset.id,
                    src.stem,
                    preset.from.keys().cloned().collect::<Vec<_>>().join(", ")
                ));
            }
            d.from = Some(src.stem.clone());
            for (t, map) in &preset.from {
                if !src.components.contains(t) {
                    continue;
                }
                for (field, expr) in map {
                    let v = self.expr(expr, src);
                    if !v.is_empty() {
                        d.put(field, v);
                    }
                }
            }
            if preset.context {
                let (folder, ctx) = self.world.context(&preset.makes[0], &src.stem)?;
                d.folder = folder;
                for (k, v) in ctx {
                    if !d.has(&k) {
                        d.put(&k, v);
                    }
                }
            }
        }
        if d.folder.is_empty() {
            d.folder = self.home_of(&preset.makes[0]);
        }
        // 2. Fields given outright.
        for (k, v) in &req.set {
            d.put(k, v.clone());
        }
        // 3. Pickers: the preset's, then each trait's own gen lines. Only empty fields are filled.
        let mut pickers: Vec<(String, T)> = preset
            .fields
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        if let Some(s) = schema {
            for t in &preset.makes {
                if let Some(tr) = s.traits.get(t) {
                    for (k, f) in &tr.fields {
                        if let Some(g) = &f.r#gen
                            && !pickers.iter().any(|(p, _)| p == k)
                        {
                            pickers.push((k.clone(), g.clone()));
                        }
                    }
                }
            }
        }
        let pickers = in_order(pickers);
        for (field, picker) in &pickers {
            if d.has(field) || field == "name" {
                continue;
            }
            match self.pick(picker, &d, src.as_ref(), field)? {
                Picked::Values(v) if !v.is_empty() => d.put(field, v),
                Picked::Ask => d.ask.push(field.clone()),
                _ => {}
            }
        }
        if let Some(status) = preset.status.clone().or(Some("draft".into()))
            && !d.has("status")
            && !status.is_empty()
        {
            d.put("status", vec![status]);
        }
        // 4. The name.
        if let Some(n) = &req.name {
            d.name = n.clone();
        } else {
            let picker = preset.name.clone().or_else(|| preset.fields.get("name").cloned());
            match picker {
                Some(p) => match self.pick(&p, &d, src.as_ref(), "name")? {
                    Picked::Values(v) if !v.is_empty() => d.name = v[0].clone(),
                    _ => d.ask.push("name".into()),
                },
                None => d.ask.push("name".into()),
            }
        }
        if let Some(f) = &preset.folder {
            let f = if f == "same" {
                src.as_ref()
                    .and_then(|s| s.rel.rsplit_once('/').map(|(dir, _)| dir.to_string()))
                    .unwrap_or_default()
            } else {
                self.fill_with(f, &d, src.as_ref(), true)
            };
            if !f.trim().is_empty() && !f.contains("//") && !f.ends_with('/') {
                d.folder = f;
            }
        }
        if let Some(folder) = &req.folder {
            d.folder = folder.clone();
        }
        d.gaps = std::mem::take(&mut self.gaps);
        if let Some(h) = &self.here {
            d.here = h.facts.clone();
        }
        if !d.name.is_empty() {
            self.taken.insert(d.name.to_lowercase());
        }
        Ok(d)
    }

    fn home_of(&self, trait_: &str) -> String {
        self.world.home_of(trait_)
    }

    /// `it`, `its.<field>[.<field>...]`, or text with `{its.x}` in it.
    fn expr(&self, expr: &str, src: &Note) -> Vec<String> {
        let e = expr.trim();
        if e == "it" {
            return vec![format!("[[{}]]", src.stem)];
        }
        if let Some(path) = e.strip_prefix("its.") {
            return self.follow(src, path);
        }
        let d = Draft::default();
        let filled = self.fill(e, &d, Some(src));
        if filled.is_empty() { vec![] } else { vec![filled] }
    }

    /// A field of `src`, following links: `province.continent` is the continent of its province.
    fn follow(&self, src: &Note, path: &str) -> Vec<String> {
        let mut parts = path.split('.');
        let Some(first) = parts.next() else {
            return vec![];
        };
        let mut vals = query::values(src, first)
            .into_iter()
            .map(|v| scalar(&v).to_string())
            .collect::<Vec<_>>();
        for next in parts {
            let mut out = Vec::new();
            for v in &vals {
                let target = links(v).first().cloned().unwrap_or_else(|| v.clone());
                if let Ok(rel) = self.world.resolve(&target)
                    && let Ok(n) = self.world.note(&rel)
                {
                    out.extend(
                        query::values(&n, next)
                            .into_iter()
                            .map(|v| scalar(&v).to_string()),
                    );
                }
            }
            vals = out;
        }
        vals.retain(|v| !v.trim().is_empty());
        vals
    }

    /// Fill `{field}` (from the draft) and `{its.field}` (from the starting note). With `bare`, links
    /// lose their brackets (for grammar names).
    fn fill_with(&self, text: &str, d: &Draft, src: Option<&Note>, bare: bool) -> String {
        let re = Regex::new(r"\{([^{}]+)\}").unwrap();
        re.replace_all(text, |c: &regex::Captures| {
            // `{key:last}` / `{key:first}`: the last or first word of the value (a family name).
            let (key, filter) = match c[1].trim().split_once(':') {
                Some((k, f)) => (k.trim(), Some(f.trim())),
                None => (c[1].trim(), None),
            };
            let v = if key.starts_with("here.") {
                self.here.as_ref().and_then(|h| h.get(key).into_iter().next())
            } else if let Some(path) = key.strip_prefix("its.") {
                src.map(|s| self.follow(s, path))
                    .unwrap_or_default()
                    .into_iter()
                    .next()
            } else if key == "it" {
                src.map(|s| format!("[[{}]]", s.stem))
            } else if let Some((first, rest)) = key.split_once('.') {
                self.through_draft(d, first, rest).into_iter().next()
            } else {
                d.get(key).and_then(|v| v.first().cloned())
            };
            let v = v.unwrap_or_default();
            let v = match filter {
                Some(f) => {
                    let plain = links(&v).first().cloned().unwrap_or(v);
                    let words: Vec<&str> = plain.split_whitespace().collect();
                    match f {
                        "last" if words.len() > 1 => words[words.len() - 1].to_string(),
                        "first" => words.first().map(|w| w.to_string()).unwrap_or_default(),
                        _ => String::new(),
                    }
                }
                None => v,
            };
            if bare {
                links(&v).first().cloned().unwrap_or(v)
            } else {
                v
            }
        })
        .to_string()
    }

    /// `{origin.controlled_by}`: follow a link the draft already holds, then fields of that note.
    fn through_draft(&self, d: &Draft, field: &str, rest: &str) -> Vec<String> {
        let Some(v) = d.get(field).and_then(|v| v.first()) else {
            return Vec::new();
        };
        let target = links(v).first().cloned().unwrap_or_else(|| v.clone());
        let Ok(rel) = self.world.resolve(&target) else {
            return Vec::new();
        };
        let Ok(n) = self.world.note(&rel) else {
            return Vec::new();
        };
        self.follow(&n, rest)
    }

    /// Every value `{field}` / `{its.path}` stands for (a list field gives all its items, bare).
    fn values_of(&self, on: &str, d: &Draft, src: Option<&Note>) -> Vec<String> {
        let key = on.trim().trim_start_matches('{').trim_end_matches('}').trim();
        let raw: Vec<String> = if key.starts_with("here.") && !key.contains('{') {
            self.here.as_ref().map(|h| h.get(key)).unwrap_or_default()
        } else if let Some(path) = key.strip_prefix("its.") {
            src.map(|s| self.follow(s, path)).unwrap_or_default()
        } else if key == "it" {
            src.map(|s| vec![s.stem.clone()]).unwrap_or_default()
        } else if !key.contains('{') && key.contains('.') {
            let (first, rest) = key.split_once('.').unwrap();
            self.through_draft(d, first, rest)
        } else if on.contains('{')
            && !(on.trim().starts_with('{') && on.trim().ends_with('}') && on.matches('{').count() == 1)
        {
            vec![self.fill_with(on, d, src, true)]
        } else {
            d.get(key).cloned().unwrap_or_default()
        };
        raw.into_iter()
            .map(|v| links(&v).first().cloned().unwrap_or(v))
            .filter(|v| !v.trim().is_empty())
            .collect()
    }

    fn fill(&self, text: &str, d: &Draft, src: Option<&Note>) -> String {
        self.fill_with(text, d, src, false)
    }

    fn pick(&mut self, p: &T, d: &Draft, src: Option<&Note>, field: &str) -> Result<Picked, String> {
        // A switch whose case matched has decided, even if the case picks nothing (`"<12" = "blank"`):
        // its `else` is only for values no case covers.
        if let (Some(on), Some(cases)) = (
            p.get("on").and_then(T::as_str),
            p.get("cases").and_then(T::as_table),
        ) {
            if let Some(c) = p.get("chance").and_then(num)
                && self.rng.unit() >= c
            {
                return match p.get("else") {
                    Some(e) => self.pick(e, d, src, field),
                    None => Ok(Picked::Blank),
                };
            }
            let vals = self.values_of(on, d, src);
            if let Some(c) = pick_case(cases, &vals) {
                let c = c.clone();
                return self.pick(&c, d, src, field);
            }
        }
        let got = self.pick_one(p, d, src, field)?;
        let empty = match &got {
            Picked::Values(v) => v.iter().all(|x| x.trim().is_empty()),
            Picked::Ask | Picked::Blank => true,
        };
        if empty && let Some(g) = p.get("gap").and_then(T::as_str) {
            // A gap that names something still missing is a knock-on of an earlier gap, which
            // already said so: only report holes whose every name is known.
            let whole = Regex::new(r"\{[^{}]+\}")
                .unwrap()
                .find_iter(g)
                .all(|m| !self.fill_with(m.as_str(), d, src, true).trim().is_empty());
            let g = self.fill_with(g, d, src, true);
            if whole && !self.gaps.contains(&g) {
                self.gaps.push(g);
            }
        }
        match p.get("else") {
            Some(e) if empty => self.pick(e, d, src, field),
            _ => Ok(match got {
                Picked::Values(v) => {
                    let v: Vec<String> = v.into_iter().filter(|x| !x.trim().is_empty()).collect();
                    if v.is_empty() {
                        Picked::Blank
                    } else {
                        Picked::Values(v)
                    }
                }
                o => o,
            }),
        }
    }

    fn pick_one(&mut self, p: &T, d: &Draft, src: Option<&Note>, field: &str) -> Result<Picked, String> {
        match p {
            T::String(s) => {
                return Ok(match s.as_str() {
                    "ask" => Picked::Ask,
                    "blank" | "" => Picked::Blank,
                    _ => Picked::Values(vec![self.fill(s, d, src)]),
                });
            }
            T::Array(a) => {
                let opts: Vec<(String, f64)> = a
                    .iter()
                    .filter_map(|v| v.as_str().map(|s| (s.to_string(), 1.0)))
                    .collect();
                return Ok(self.one_of(&opts, d, src));
            }
            T::Table(_) => {}
            other => return Ok(Picked::Values(vec![other.to_string()])),
        }
        if let Some(c) = p.get("chance").and_then(num)
            && self.rng.unit() >= c
        {
            return Ok(Picked::Blank);
        }
        if p.get("ask").and_then(T::as_bool) == Some(true) {
            return Ok(Picked::Ask);
        }
        if let (Some(on), Some(cases)) = (p.get("on").and_then(T::as_str), p.get("cases")) {
            let Some(cases) = cases.as_table() else {
                return Err(format!("{field}: `cases` must be a table"));
            };
            let vals = self.values_of(on, d, src);
            return match pick_case(cases, &vals) {
                Some(c) => {
                    let c = c.clone();
                    self.pick(&c, d, src, field)
                }
                None => Ok(Picked::Blank),
            };
        }
        if let Some(r) = p.get("range").and_then(T::as_array) {
            if r.len() != 2 {
                return Err(format!("{field}: `range` needs [low, high]"));
            }
            let bound = |v: &T| -> Option<i64> {
                match v {
                    T::Integer(i) => Some(*i),
                    T::Float(f) => Some(*f as i64),
                    T::String(s) => eval_int(&self.fill_with(s, d, src, true)),
                    _ => None,
                }
            };
            let (Some(lo), Some(hi)) = (bound(&r[0]), bound(&r[1])) else {
                return Ok(Picked::Blank);
            };
            let lo = p.get("min").and_then(T::as_integer).map_or(lo, |m| lo.max(m));
            let hi = p.get("max").and_then(T::as_integer).map_or(hi, |m| hi.min(m));
            if lo > hi {
                return Ok(Picked::Blank);
            }
            let n = lo + self.rng.below((hi - lo + 1) as usize) as i64;
            return Ok(Picked::Values(vec![n.to_string()]));
        }
        if p.get("blank").and_then(T::as_bool) == Some(true) {
            return Ok(Picked::Blank);
        }
        if let Some(v) = p.get("value") {
            return Ok(match v {
                T::Array(a) => Picked::Values(
                    a.iter()
                        .filter_map(T::as_str)
                        .map(|s| self.fill(s, d, src))
                        .collect(),
                ),
                T::String(s) => Picked::Values(vec![self.fill(s, d, src)]),
                o => Picked::Values(vec![o.to_string()]),
            });
        }
        if let Some(t) = p.get("table") {
            let opts = weights_of(t);
            return Ok(self.one_of(&opts, d, src));
        }
        if let Some(c) = p.get("copy").and_then(T::as_str)
            && c.starts_with("here.")
        {
            let v = self.here.as_ref().map(|h| h.get(c)).unwrap_or_default();
            let v = v.into_iter().map(|x| format!("[[{x}]]")).collect::<Vec<_>>();
            let v = if c == "here.kinds" || c == "here.x" || c == "here.y" {
                v.into_iter()
                    .map(|x| x.trim_matches(['[', ']']).to_string())
                    .collect()
            } else {
                v
            };
            return Ok(Picked::Values(v));
        }
        if let Some(c) = p.get("copy").and_then(T::as_str) {
            let v = if let Some(path) = c.strip_prefix("its.") {
                src.map(|s| self.follow(s, path)).unwrap_or_default()
            } else if let Some((first, rest)) = c.split_once('.') {
                self.through_draft(d, first, rest)
            } else {
                d.get(c).cloned().unwrap_or_default()
            };
            // `one = true`: one of them, at random.
            if p.get("one").and_then(T::as_bool) == Some(true) && !v.is_empty() {
                let i = self.rng.below(v.len());
                return Ok(Picked::Values(vec![v[i].clone()]));
            }
            return Ok(Picked::Values(v));
        }
        if let Some(q) = p.get("query").and_then(T::as_str) {
            let q = self.fill(q, d, src);
            let notes = self
                .world
                .query(&q)
                .map_err(|e| format!("{field}: query '{q}': {e}"))?;
            let mut opts: Vec<(String, f64)> = Vec::new();
            match p.get("field").and_then(T::as_str) {
                Some(f) => {
                    for n in &notes {
                        for v in query::values(n, f) {
                            let v = scalar(&v).to_string();
                            if v.trim().is_empty() {
                                continue;
                            }
                            match opts.iter_mut().find(|(o, _)| query::norm(o) == query::norm(&v)) {
                                Some(o) => o.1 += 1.0,
                                None => opts.push((v, 1.0)),
                            }
                        }
                    }
                }
                None => opts = notes.iter().map(|n| (format!("[[{}]]", n.stem), 1.0)).collect(),
            }
            let n = count(p.get("n"), &mut self.rng);
            return Ok(Picked::Values(self.several(&opts, n, &[])));
        }
        // `group = "cultures", of = ["{controlled_by}", "{continent}"]`: the first of these values
        // that is, or belongs to, one of the list's groups names the group.
        if let Some(l) = p.get("group").and_then(T::as_str) {
            let list = self
                .gens
                .lists
                .get(&l.to_lowercase())
                .ok_or_else(|| format!("no list called '{l}'"))?;
            let of: Vec<String> = match p.get("of") {
                Some(T::Array(a)) => a.iter().filter_map(T::as_str).map(str::to_string).collect(),
                Some(T::String(s)) => vec![s.clone()],
                _ => Vec::new(),
            };
            for o in of {
                for v in self.values_of(&o, d, src) {
                    if let Some(g) = list.group_of(&v) {
                        return Ok(Picked::Values(vec![g]));
                    }
                }
            }
            return Ok(Picked::Blank);
        }
        if let Some(t) = p.get("pick") {
            let opts = weights_of(t);
            let groups: Vec<Vec<String>> = p
                .get("exclude")
                .and_then(T::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(T::as_array)
                        .map(|g| g.iter().filter_map(T::as_str).map(str::to_string).collect())
                        .collect()
                })
                .unwrap_or_default();
            let n = count(p.get("n"), &mut self.rng);
            let got = self.several(&opts, n, &groups);
            return Ok(Picked::Values(got.iter().map(|v| self.fill(v, d, src)).collect()));
        }
        if let Some(l) = p.get("list").and_then(T::as_str) {
            // `customs+customs-{culture}`: several lists drawn from as one. A list named by the draft
            // that this world hasn't written is skipped.
            let mut opts: Vec<(String, f64)> = Vec::new();
            let mut groups: Vec<Vec<String>> = Vec::new();
            for one in l.split('+') {
                let name = self.fill_with(one.trim(), d, src, true).to_lowercase();
                let Some(list) = self.gens.lists.get(&name) else {
                    if one.contains('{') {
                        continue;
                    }
                    return Err(format!("{field}: no list called '{name}'"));
                };
                for (v, _) in list.entries() {
                    let w = list.weights.get(&v).copied().unwrap_or(1.0);
                    opts.push((v, w));
                }
                groups.extend(list.axes.values().cloned());
            }
            let n = count(p.get("n"), &mut self.rng);
            let got = self.several(&opts, n, &groups);
            return Ok(Picked::Values(got.iter().map(|v| self.fill(v, d, src)).collect()));
        }
        if let Some(n) = p.get("names").and_then(T::as_str) {
            let kind = p.get("kind").and_then(T::as_str).unwrap_or("person");
            let kind = self.fill_with(kind, d, src, true);
            let gender = p
                .get("gender")
                .and_then(T::as_str)
                .map(|g| self.fill_with(g, d, src, true))
                .filter(|g| !g.is_empty());
            // `parts = { family = "{its.name:last}" }`: parts given outright (a child keeps the family name).
            let fixed: BTreeMap<String, String> = p
                .get("parts")
                .and_then(T::as_table)
                .map(|t| {
                    t.iter()
                        .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), self.fill_with(s, d, src, true))))
                        .filter(|(_, v)| !v.trim().is_empty())
                        .collect()
                })
                .unwrap_or_default();
            for choice in n.split('|') {
                let id = self.fill_with(choice.trim(), d, src, true);
                if let Some((id, _)) = self.gens.grammar(&id) {
                    let id = id.to_string();
                    // A grammar that runs dry (every name it can make is taken) leaves the name to
                    // the user rather than sinking the whole run.
                    return Ok(match self.name_with(&id, &kind, gender.as_deref(), &fixed) {
                        Ok(s) => Picked::Values(vec![s]),
                        Err(e) => {
                            if !self.gaps.contains(&e) {
                                self.gaps.push(e);
                            }
                            Picked::Ask
                        }
                    });
                }
            }
            return Ok(Picked::Ask);
        }
        Ok(Picked::Blank)
    }

    /// One option by weight; options may hold `{field}` placeholders.
    fn one_of(&mut self, opts: &[(String, f64)], d: &Draft, src: Option<&Note>) -> Picked {
        let w: Vec<f64> = opts.iter().map(|o| o.1).collect();
        match self.rng.weighted(&w) {
            Some(i) => Picked::Values(vec![self.fill(&opts[i].0, d, src)]),
            None => Picked::Blank,
        }
    }

    /// `n` distinct options by weight, never two from one group.
    fn several(&mut self, opts: &[(String, f64)], n: usize, groups: &[Vec<String>]) -> Vec<String> {
        let mut left: Vec<(String, f64)> = opts.to_vec();
        let mut out = Vec::new();
        while out.len() < n {
            let w: Vec<f64> = left.iter().map(|o| o.1).collect();
            let Some(i) = self.rng.weighted(&w) else {
                break;
            };
            let chosen = left.remove(i).0;
            for g in groups.iter().filter(|g| g.contains(&chosen)) {
                left.retain(|(o, _)| !g.contains(o));
            }
            out.push(chosen);
        }
        out
    }

    /// A name from a grammar that follows its rules and doesn't echo any note in the vault.
    pub fn name(&mut self, grammar: &str, kind: &str, gender: Option<&str>) -> Result<String, String> {
        self.name_with(grammar, kind, gender, &BTreeMap::new())
    }

    /// The same, with some parts given outright.
    pub fn name_with(
        &mut self,
        grammar: &str,
        kind: &str,
        gender: Option<&str>,
        fixed: &BTreeMap<String, String>,
    ) -> Result<String, String> {
        let g = self
            .gens
            .names
            .get(&grammar.to_lowercase())
            .ok_or_else(|| format!("no name grammar called '{grammar}'"))?;
        // `kind` may list fallbacks (`trade|person`): the first kind the grammar has wins, with a
        // gendered form (`person.female`) preferred over the plain one.
        let patterns = kind
            .split('|')
            .map(str::trim)
            .filter(|k| !k.is_empty())
            .find_map(|k| {
                gender
                    .and_then(|x| g.patterns.get(&format!("{k}.{}", x.to_lowercase())))
                    .or_else(|| g.patterns.get(k))
            })
            .or_else(|| g.patterns.values().next())
            .ok_or_else(|| format!("names/{grammar}: no patterns"))?;
        if patterns.is_empty() {
            return Err(format!("names/{grammar}: no patterns for {kind}"));
        }
        let forbid: Vec<Regex> = g
            .rules
            .forbid
            .iter()
            .filter_map(|f| Regex::new(&format!("(?i){f}")).ok())
            .collect();
        let existing = self.existing_names();
        let part_re = Regex::new(r"\{([^{}?]+)(\?)?\}").unwrap();
        for _ in 0..200 {
            let pat = &patterns[self.rng.below(patterns.len())];
            let mut name = String::new();
            let mut last = 0;
            for c in part_re.captures_iter(pat) {
                let m = c.get(0).unwrap();
                name.push_str(&pat[last..m.start()]);
                last = m.end();
                if c.get(2).is_some() && !fixed.contains_key(&c[1]) && self.rng.unit() < 0.5 {
                    continue;
                }
                // A given part the lookup doesn't know (a trade with no family name of its own) falls
                // back to the grammar's own entries for it.
                let unknown = fixed.get(&c[1]).is_some_and(|v| {
                    g.lookup
                        .get(&c[1])
                        .is_some_and(|m| !m.keys().any(|k| k.eq_ignore_ascii_case(v.trim())))
                        && g.parts.contains_key(&c[1])
                });
                if let Some(v) = fixed.get(&c[1]).filter(|_| !unknown) {
                    let mapped = g.lookup.get(&c[1]).and_then(|m| {
                        m.iter()
                            .find(|(k, _)| k.eq_ignore_ascii_case(v.trim()))
                            .map(|(_, t)| weights_of(t))
                    });
                    match mapped {
                        Some(opts) if !opts.is_empty() => {
                            let w: Vec<f64> = opts.iter().map(|o| o.1).collect();
                            let i = self.rng.weighted(&w).unwrap_or(0);
                            name.push_str(&opts[i].0);
                        }
                        _ if g.lookup.contains_key(&c[1]) => name.push_str(&title_case(v)),
                        _ => name.push_str(v),
                    }
                } else if let Some(part) = g.parts.get(&c[1]) {
                    let opts = weights_of(part);
                    let w: Vec<f64> = opts.iter().map(|o| o.1).collect();
                    if let Some(i) = self.rng.weighted(&w) {
                        name.push_str(&opts[i].0);
                    }
                }
            }
            name.push_str(&pat[last..]);
            let name = tidy(&name);
            let len = name.chars().count();
            if g.rules.min.is_some_and(|m| len < m) || g.rules.max.is_some_and(|m| len > m) {
                continue;
            }
            if forbid.iter().any(|r| r.is_match(&name)) {
                continue;
            }
            // People may share a given name; a place may not start like another place.
            let first_words = kind.starts_with("place");
            if echoes_with(&name, &existing, first_words) || self.taken.contains(&name.to_lowercase()) {
                continue;
            }
            self.taken.insert(name.to_lowercase());
            return Ok(name);
        }
        Err(format!(
            "names/{grammar}: couldn't make a name that keeps its rules and echoes nothing"
        ))
    }

    fn existing_names(&self) -> Vec<String> {
        self.world.existing_names()
    }
}

fn title_case(s: &str) -> String {
    s.split_whitespace()
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Pickers in an order where each comes after the fields it reads (`{age}`, `on = "{profession}"`),
/// otherwise as written. A loop is left as it is.
fn in_order(pickers: Vec<(String, T)>) -> Vec<(String, T)> {
    // `{age}`, `{age:last}`, `{origin.continent}`: the field each reads first.
    let re = Regex::new(r"\{([A-Za-z_][A-Za-z0-9_]*)[.:}]").unwrap();
    let names: BTreeSet<String> = pickers.iter().map(|(k, _)| k.clone()).collect();
    let deps: Vec<BTreeSet<String>> = pickers
        .iter()
        .map(|(k, v)| {
            re.captures_iter(&v.to_string())
                .map(|c| c[1].to_string())
                .filter(|n| n != k && names.contains(n))
                .collect()
        })
        .collect();
    let mut done: BTreeSet<String> = BTreeSet::new();
    let mut out = Vec::new();
    let mut left: Vec<usize> = (0..pickers.len()).collect();
    while !left.is_empty() {
        let ready = left
            .iter()
            .position(|&i| deps[i].iter().all(|d| done.contains(d)))
            .unwrap_or(0);
        let i = left.remove(ready);
        done.insert(pickers[i].0.clone());
        out.push(pickers[i].clone());
    }
    out
}

/// The case a value picks: an exact match (`"miner"`, or one of `"smith|mason"`, case ignored), then
/// a number test (`">60"`, `"<16"`, `"20-30"`, `">20 <30"`, commas for any of), then `_`.
pub(crate) fn pick_case<'c>(cases: &'c toml::Table, vals: &[String]) -> Option<&'c T> {
    let norm = |s: &str| s.trim().to_lowercase();
    for (k, v) in cases {
        if k == "_" || is_number_test(k) {
            continue;
        }
        if k.split('|')
            .any(|alt| vals.iter().any(|x| glob(&norm(alt), &norm(x))))
        {
            return Some(v);
        }
    }
    for (k, v) in cases {
        if k != "_" && is_number_test(k) && vals.iter().any(|x| number_matches(k, x)) {
            return Some(v);
        }
    }
    cases.get("_")
}

/// `*` matches any run of characters; without one, the whole value must match.
fn glob(pat: &str, v: &str) -> bool {
    if !pat.contains('*') {
        return pat == v;
    }
    let re = format!(
        "^{}$",
        pat.split('*').map(regex::escape).collect::<Vec<_>>().join(".*")
    );
    Regex::new(&re).is_ok_and(|r| r.is_match(v))
}

fn is_number_test(k: &str) -> bool {
    let k = k.trim();
    k.starts_with('<')
        || k.starts_with('>')
        || Regex::new(r"^-?\d+(\.\d+)?\s*-\s*-?\d+(\.\d+)?$")
            .unwrap()
            .is_match(k)
}

/// `>60`, `>=60`, `<16`, `20-30`, `>20 <30`; commas mean any of.
pub fn number_matches(test: &str, value: &str) -> bool {
    let Ok(x) = value.trim().parse::<f64>() else {
        return false;
    };
    test.split(',').any(|alt| {
        let alt = alt.trim();
        if alt.is_empty() {
            return false;
        }
        if let Some((a, b)) = alt
            .split_once('-')
            .filter(|(a, _)| !a.trim().is_empty() && !a.contains(['<', '>']))
            && let (Ok(a), Ok(b)) = (a.trim().parse::<f64>(), b.trim().parse::<f64>())
        {
            return x >= a && x <= b;
        }
        alt.split_whitespace().all(|t| {
            let (op, n) = if let Some(n) = t.strip_prefix(">=") {
                (">=", n)
            } else if let Some(n) = t.strip_prefix("<=") {
                ("<=", n)
            } else if let Some(n) = t.strip_prefix('>') {
                (">", n)
            } else if let Some(n) = t.strip_prefix('<') {
                ("<", n)
            } else {
                ("=", t)
            };
            let Ok(n) = n.trim().parse::<f64>() else {
                return false;
            };
            match op {
                ">=" => x >= n,
                "<=" => x <= n,
                ">" => x > n,
                "<" => x < n,
                _ => x == n,
            }
        })
    })
}

/// Whole-number sums: `"52 - 16"`, `"3 + 4 - 1"`. Anything else is `None`.
pub fn eval_int(s: &str) -> Option<i64> {
    let s = s.replace(' ', "");
    if s.is_empty() {
        return None;
    }
    let mut total = 0i64;
    let mut sign = 1i64;
    let mut num = String::new();
    let mut first = true;
    for ch in s.chars() {
        match ch {
            '0'..='9' => num.push(ch),
            '+' | '-' => {
                if num.is_empty() {
                    if first && ch == '-' {
                        sign = -sign;
                        first = false;
                        continue;
                    }
                    return None;
                }
                total += sign * num.parse::<i64>().ok()?;
                num.clear();
                sign = if ch == '-' { -1 } else { 1 };
            }
            _ => return None,
        }
        first = false;
    }
    if num.is_empty() {
        return None;
    }
    Some(total + sign * num.parse::<i64>().ok()?)
}

enum Picked {
    Values(Vec<String>),
    Ask,
    Blank,
}

fn num(v: &T) -> Option<f64> {
    v.as_float().or_else(|| v.as_integer().map(|i| i as f64))
}

/// `n = 2` or `n = [2, 4]` (inclusive). Default 1.
pub(crate) fn count(v: Option<&T>, rng: &mut Rng) -> usize {
    match v {
        Some(T::Integer(i)) => (*i).max(0) as usize,
        Some(T::Array(a)) if a.len() == 2 => {
            let lo = a[0].as_integer().unwrap_or(1).max(0) as usize;
            let hi = a[1].as_integer().unwrap_or(lo as i64).max(lo as i64) as usize;
            lo + rng.below(hi - lo + 1)
        }
        _ => 1,
    }
}

/// Options from a list (`["a", "b"]`, each weight 1) or a table of weights (`{ a = 3, b = 1 }`).
fn weights_of(t: &T) -> Vec<(String, f64)> {
    match t {
        T::Array(a) => a
            .iter()
            .filter_map(|v| v.as_str().map(|s| (s.to_string(), 1.0)))
            .collect(),
        T::Table(m) => m
            .iter()
            .map(|(k, v)| (k.clone(), num(v).unwrap_or(1.0)))
            .collect(),
        T::String(s) => vec![(s.clone(), 1.0)],
        _ => vec![],
    }
}

/// Collapse spaces and capitalise the first letter.
fn tidy(name: &str) -> String {
    let s = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => s,
    }
}

fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        prev = cur;
    }
    prev[b.len()]
}

/// Too close to an existing name: the same, a small edit away, or the same start and end.
pub fn echoes(name: &str, existing: &[String]) -> bool {
    echoes_with(name, existing, true)
}

/// The same; with `first_words` off, only whole names are compared, so two people may share a given
/// name (Farid al-Hakim, Farid Sarabpour) as long as the whole names stay apart.
pub fn echoes_with(name: &str, existing: &[String], first_words: bool) -> bool {
    let n = name.to_lowercase();
    let first = n.split_whitespace().next().unwrap_or("").to_string();
    let close = |a: &str, b: &str| -> bool {
        if a.is_empty() || b.is_empty() {
            return false;
        }
        if a == b {
            return true;
        }
        let la = a.chars().count();
        let lb = b.chars().count();
        let limit = if la.min(lb) <= 5 { 1 } else { 2 };
        if la.abs_diff(lb) <= limit && edit_distance(a, b) <= limit {
            return true;
        }
        let ca: Vec<char> = a.chars().collect();
        let cb: Vec<char> = b.chars().collect();
        la >= 6 && lb >= 6 && ca[..3] == cb[..3] && ca[la - 3..] == cb[lb - 3..]
    };
    existing.iter().any(|e| {
        let efirst = e.split_whitespace().next().unwrap_or("");
        close(&n, e)
            || (first_words
                && first.chars().count() >= 4
                && efirst.chars().count() >= 4
                && close(&first, efirst))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use lorewright_core::ops::Ops;

    fn vault(name: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("lw-gen-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let w = |rel: &str, text: &str| {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        w(
            ".types/character.toml",
            r#"name = "character"
[fields]
race = { type = "link", to = ["race"] }
location = { type = "text" }
province = { type = "link", to = ["region"] }
affiliation = { type = "list<link>", to = ["faction"] }
importance = { type = "enum", values = ["minor", "notable"], gen = { table = { minor = 1, notable = 0 } } }
qualities = { type = "list<text>" }
status = { type = "text" }
"#,
        );
        w(
            ".types/settlement.toml",
            "name = \"settlement\"\n[fields]\nprovince = { type = \"link\", to = [\"region\"] }\ncontrolled_by = { type = \"link\", to = [\"faction\"] }\n",
        );
        w(".types/region.toml", "name = \"region\"\n[fields]\n");
        w(".types/race.toml", "name = \"race\"\n[fields]\n");
        w(".types/faction.toml", "name = \"faction\"\n[fields]\n");
        w("docs/Greyvale.md", "---\ncomponents: [region]\n---\n");
        w("docs/Empire.md", "---\ncomponents: [faction]\n---\n");
        w("docs/Races/Human.md", "---\ncomponents: [race]\n---\n");
        w("docs/Races/Dwarf.md", "---\ncomponents: [race]\n---\n");
        w(
            "docs/Cities/Millford.md",
            "---\ncomponents: [settlement]\nprovince: \"[[Greyvale]]\"\ncontrolled_by: \"[[Empire]]\"\n---\n",
        );
        w(
            "docs/People/Odo Vane.md",
            "---\ncomponents: [character]\nrace: \"[[Dwarf]]\"\nlocation: \"[[Millford]]\"\n---\n",
        );
        w(
            ".lorewright/generators/npc.toml",
            r#"makes = ["character"]
[from.settlement]
province = "its.province"
affiliation = "its.controlled_by"
[fields]
race = { query = 'character && location == "{location}"', field = "race" }
qualities = { list = "qualities", n = 2 }
name = { names = "{nothing}|imperial" }
"#,
        );
        w(
            ".lorewright/lists/qualities.toml",
            "[axes]\nheight = [\"tall\", \"short\"]\ntemper = [\"quiet\", \"loud\"]\n",
        );
        w(
            ".lorewright/names/imperial.toml",
            "[parts]\nstart = [\"Ar\", \"Cal\", \"Ves\"]\nend = [\"an\", \"ix\", \"orra\"]\n[patterns]\nperson = [\"{start}{end}\"]\n[rules]\nforbid = [\"^Calan$\"]\n",
        );
        root
    }

    #[test]
    fn npc_from_a_city() {
        let root = vault("npc");
        let v = lorewright_core::vault::Vault::open(&root).unwrap();
        let s = Schema::load(&root.join(".types")).unwrap();
        let g = Gens::load(&root).unwrap();
        assert!(
            g.check("npc", Some(&s)).is_empty(),
            "{:?}",
            g.check("npc", Some(&s))
        );
        let ops = Ops::new(&v, Some(&s), "t");
        let mut gen_ = Generator::new(&g, &ops, Rng::new(7));
        let req = Request {
            generator: "npc",
            from: Some("Millford"),
            set: vec![],
            name: None,
            folder: None,
            at: None,
        };
        let d = gen_.draft(&req).unwrap();
        assert_eq!(d.get("location").unwrap(), &vec!["[[Millford]]".to_string()]);
        assert_eq!(d.get("province").unwrap(), &vec!["[[Greyvale]]".to_string()]);
        assert_eq!(d.get("affiliation").unwrap(), &vec!["[[Empire]]".to_string()]);
        assert_eq!(d.get("race").unwrap(), &vec!["[[Dwarf]]".to_string()]);
        assert_eq!(d.get("importance").unwrap(), &vec!["minor".to_string()]);
        assert_eq!(d.get("status").unwrap(), &vec!["draft".to_string()]);
        let q = d.get("qualities").unwrap();
        assert_eq!(q.len(), 2);
        assert!(!(q.contains(&"tall".into()) && q.contains(&"short".into())));
        assert!(!d.name.is_empty() && d.name != "Calan");
        assert_eq!(d.folder, "People");
        // The same seed gives the same note.
        let mut again = Generator::new(&g, &ops, Rng::new(7));
        assert_eq!(again.draft(&req).unwrap().name, d.name);
        drop(gen_);
        drop(again);
        let mut ops = ops;
        let rel = pipeline::Stager::stage(&mut ops, &d, &d.name.clone()).unwrap();
        assert!(rel.starts_with("People/"));
        assert!(ops.plan().errors_after == 0);
    }

    #[test]
    fn pickers_depend_on_each_other() {
        let root = vault("deps");
        let w = |rel: &str, text: &str| {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        // Fields are read in dependency order, whatever order they're written in.
        w(
            ".lorewright/generators/elder.toml",
            r#"makes = ["character"]
context = false
[fields]
status = { on = "{_band}", cases = { old = { value = "elder" }, young = { value = "child" } } }
_band = { on = "{_age}", cases = { ">59" = { value = "old" }, "<16" = { value = "young" } }, else = { value = "adult" } }
_age = { range = [60, 80] }
qualities = { list = "qualities", n = 1, chance = 0.0, gap = "no qualities for {_band} folk" }
name = { value = "Old Ves" }
"#,
        );
        w(
            ".lorewright/pipelines/kin.toml",
            "[[stage]]\nid = \"head\"\ngenerator = \"elder\"\n[[stage]]\nid = \"heir\"\ngenerator = \"elder\"\nfrom = \"head\"\nchance = 0.0\n",
        );
        let v = lorewright_core::vault::Vault::open(&root).unwrap();
        let s = Schema::load(&root.join(".types")).unwrap();
        let g = Gens::load(&root).unwrap();
        let ops = Ops::new(&v, Some(&s), "t");
        let mut gen_ = Generator::new(&g, &ops, Rng::new(5));
        let req = Request {
            generator: "elder",
            from: None,
            set: vec![],
            name: None,
            folder: None,
            at: None,
        };
        let d = gen_.draft(&req).unwrap();
        assert_eq!(d.get("status").unwrap(), &vec!["elder".to_string()]);
        assert!(d.get("qualities").is_none_or(|q| q.is_empty()));
        assert!(
            d.gaps.iter().any(|x| x.contains("no qualities for old folk")),
            "{:?}",
            d.gaps
        );
        drop(gen_);
        // `_` fields steer the draft but are never written.
        let mut ops = ops;
        let rel = pipeline::Stager::stage(&mut ops, &d, "Old Ves").unwrap();
        let plan = ops.plan();
        let text = plan
            .edits
            .iter()
            .find(|c| c.rel == rel)
            .and_then(|c| c.after.clone())
            .unwrap_or_default();
        assert!(!text.contains("_age") && !text.contains("_band"), "{text}");
        // A stage whose chance fails is skipped.
        let reg = rules::Registry::new(Gens::load(&root).unwrap());
        let mut ops = Ops::new(&v, Some(&s), "t");
        let out = pipeline::run(
            &reg,
            &mut ops,
            &pipeline::Request {
                run: "kin".into(),
                seed: 1,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(out.drafts.len(), 1);
    }

    #[test]
    fn names_never_echo() {
        let existing = vec!["calix".to_string(), "aldric vane".to_string()];
        assert!(echoes("Calix", &existing));
        assert!(echoes("Calex", &existing));
        assert!(echoes("Aldrik Moor", &existing));
        assert!(!echoes("Vesorra", &existing));
    }

    #[test]
    fn rejects_starts_it_cant_use() {
        let root = vault("starts");
        let v = lorewright_core::vault::Vault::open(&root).unwrap();
        let s = Schema::load(&root.join(".types")).unwrap();
        let g = Gens::load(&root).unwrap();
        let ops = Ops::new(&v, Some(&s), "t");
        let mut gen_ = Generator::new(&g, &ops, Rng::new(1));
        let req = Request {
            generator: "npc",
            from: Some("Empire"),
            set: vec![],
            name: None,
            folder: None,
            at: None,
        };
        assert!(gen_.draft(&req).is_err());
        // A bare trait works with no preset, and only fills what has a rule.
        let req = Request {
            generator: "character",
            from: None,
            set: vec![],
            name: Some("Ada".into()),
            folder: None,
            at: None,
        };
        let d = gen_.draft(&req).unwrap();
        assert_eq!(d.get("importance").unwrap(), &vec!["minor".to_string()]);
        assert!(d.get("race").is_none());
    }

    #[test]
    fn a_village_pipeline_pins_rerolls_and_fixes() {
        let root = vault("pipe");
        let w = |rel: &str, text: &str| {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        w(
            ".lorewright/generators/village.toml",
            "makes = [\"settlement\"]\n[from.region]\nprovince = \"it\"\n[fields]\nname = { names = \"imperial\", kind = \"person\" }\n",
        );
        w(
            ".lorewright/pipelines/hamlet.toml",
            "[[stage]]\nid = \"village\"\ngenerator = \"village\"\n[[stage]]\nid = \"folk\"\ngenerator = \"npc\"\nfrom = \"village\"\nn = 2\noptional = true\n[[stage]]\nid = \"feud\"\nties = \"rivals\"\namong = \"folk\"\nn = 1\n",
        );
        let v = lorewright_core::vault::Vault::open(&root).unwrap();
        let s = Schema::load(&root.join(".types")).unwrap();
        let reg = rules::Registry::new(Gens::load(&root).unwrap());
        let req = pipeline::Request {
            run: "hamlet".into(),
            from: Some("Greyvale".into()),
            seed: 3,
            ..Default::default()
        };
        let go = |r: &pipeline::Request| {
            let mut ops = Ops::new(&v, Some(&s), "t");
            pipeline::run(&reg, &mut ops, r).unwrap()
        };
        let a = go(&req);
        assert_eq!(a.drafts.len(), 3);
        let village = a.drafts[0].draft.name.clone();
        assert_eq!(
            a.drafts[0].draft.get("province").unwrap(),
            &vec!["[[Greyvale]]".to_string()]
        );
        // The folk live in the new village.
        for m in &a.drafts[1..] {
            assert_eq!(m.draft.get("location").unwrap(), &vec![format!("[[{village}]]")]);
        }
        assert_eq!(go(&req), a, "same request, same drafts");
        // The ties stage made the two folk rivals, both ways.
        let (f0, f1) = (&a.drafts[1], &a.drafts[2]);
        assert_eq!(
            f0.draft.get("rivals"),
            Some(&vec![format!("[[{}]]", f1.staged_as)])
        );
        assert_eq!(
            f1.draft.get("rivals"),
            Some(&vec![format!("[[{}]]", f0.staged_as)])
        );
        // Reroll one person: the rest stay.
        let mut r = req.clone();
        let mut changed = false;
        for _ in 0..5 {
            r = pipeline::reroll(&r, "village.0/folk.1");
            let b = go(&r);
            assert_eq!(b.drafts[0], a.drafts[0]);
            // folk.0 stays itself; only its tie to the rerolled folk.1 follows the new name.
            let same = |m: &pipeline::Made| {
                let mut d = m.draft.clone();
                d.fields.retain(|(k, _)| k != "rivals");
                d
            };
            assert_eq!(same(&b.drafts[1]), same(&a.drafts[1]));
            changed |= b.drafts[2] != a.drafts[2];
        }
        assert!(changed, "a reroll changes the draft");
        // Off switches a stage off.
        let mut off = req.clone();
        off.off.push("folk".into());
        assert_eq!(go(&off).drafts.len(), 1);
        // A hand-given name that echoes the vault is a conflict; keep and reroll fix it.
        let pinned = pipeline::pin(&req, "village.0/folk.0", "name", vec!["Odo Vale".into()]);
        let c = go(&pinned);
        assert_eq!(c.drafts[1].draft.name, "Odo Vale");
        assert!(
            c.conflicts.iter().any(|x| x.id == "name-echo:village.0/folk.0"),
            "{:?}",
            c.conflicts
        );
        let kept = go(&reg.fix(&pinned, "name-echo:village.0/folk.0", "keep").unwrap());
        assert!(!kept.conflicts.iter().any(|x| x.rule == "name-echo"));
        let rerolled = go(&reg.fix(&pinned, "name-echo:village.0/folk.0", "reroll").unwrap());
        assert_ne!(rerolled.drafts[1].draft.name, "Odo Vale");
    }
}
