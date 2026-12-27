//! The vault's generator files: presets, lists, name grammars, and loading and checking them.

use std::collections::BTreeMap;
use std::path::Path;

use regex::Regex;
use serde::Deserialize;
use toml::Value as T;

use lorewright_core::note::links;
use lorewright_core::query;
use lorewright_core::types::Schema;

use crate::*;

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
    /// filled from the draft (`Realms/Overworld/Geography/{continent}/Locations`). Default: the
    /// built-in context's folder, else where most notes of the trait live.
    #[serde(default)]
    pub folder: Option<String>,
}

pub(crate) fn yes() -> bool {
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
    /// Named groups of notes or values, for the `group` picker (`Lowland = ["Fernbrook Empire"]`).
    #[serde(default)]
    pub groups: BTreeMap<String, Vec<String>>,
    /// What each value costs, by value or by a group it is in: what `costs` and `cost` go by.
    #[serde(default)]
    pub costs: BTreeMap<String, i64>,
}

impl List {
    /// Whether `value` is in one of the groups in `any` (`"forest|swamp"`).
    pub(crate) fn within(&self, value: &str, any: &str) -> bool {
        let named = |g: &str| any.split('|').any(|a| a.trim().eq_ignore_ascii_case(g));
        let mut groups = self.groups.iter().filter(|(g, _)| named(g));
        groups.any(|(_, members)| members.iter().any(|m| m == value))
    }

    /// What `value` costs: its own entry in `[costs]`, or that of the first group it is in that has one.
    pub fn cost(&self, value: &str) -> Option<i64> {
        self.costs.get(value).copied().or_else(|| {
            let mut priced = (self.costs.iter()).filter_map(|(g, c)| Some((self.groups.get(g)?, c)));
            priced
                .find(|(members, _)| members.iter().any(|m| m == value))
                .map(|(_, c)| *c)
        })
    }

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
    pub(crate) fn entries(&self) -> Vec<(String, Option<String>)> {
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
    /// (`for = ["Thornish Magocracy", "Southreach of Zelford"]`).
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
    /// Kinds of loose thread.
    pub threads: BTreeMap<String, threads::Thread>,
    /// Options kept by name.
    pub saved: BTreeMap<String, Saved>,
}

/// One file under `.lorewright/<dir>/`.
#[derive(Debug, Clone, serde::Serialize, Deserialize)]
pub struct ConfigFile {
    pub dir: String,
    pub id: String,
    pub text: String,
}

/// The folders generators read.
pub const CONFIG_DIRS: [&str; 6] = ["generators", "lists", "names", "pipelines", "presets", "threads"];

/// Every generator file in the vault (no folder is fine).
pub fn config_files(root: &Path) -> Result<Vec<ConfigFile>, String> {
    let mut out = Vec::new();
    for dir in CONFIG_DIRS {
        let folder = root.join(".lorewright").join(dir);
        for path in toml_files(&folder).map_err(|e| format!("{}: {e}", folder.display()))? {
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

pub(crate) fn toml_files(dir: &Path) -> std::io::Result<Vec<std::path::PathBuf>> {
    lorewright_core::walk::files(dir, |p, folder| {
        folder || p.extension().is_some_and(|x| x == "toml")
    })
}

pub(crate) fn id_of(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default()
}

impl Gens {
    /// Read `.lorewright/{generators,lists,names,pipelines,presets,threads}` under the vault root. Missing folders are fine.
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
                "threads" => {
                    g.threads
                        .insert(f.id.clone(), toml::from_str(&f.text).map_err(at)?);
                }
                "presets" => {
                    g.saved.insert(f.id.clone(), toml::from_str(&f.text).map_err(at)?);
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
            for l in ["group", "cost"]
                .iter()
                .filter_map(|p| v.get(p).and_then(T::as_str))
            {
                if !self.lists.contains_key(&l.to_lowercase()) {
                    out.push(format!("{k}: no list called '{l}'"));
                }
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
pub(crate) fn strip_vars(q: &str) -> String {
    Regex::new(r"\{[^{}]*\}").unwrap().replace_all(q, "x").to_string()
}

/// The part names a pattern uses: `{start}{mid?}` -> start, mid.
pub(crate) fn parts_in(pat: &str) -> Vec<String> {
    Regex::new(r"\{([^{}?]+)\??\}")
        .unwrap()
        .captures_iter(pat)
        .map(|c| c[1].to_string())
        .collect()
}
