//! Drafting one note: running a preset's pickers in order against the starting note and the map.

use std::collections::{BTreeMap, BTreeSet};

use regex::Regex;
use serde::Deserialize;
use toml::Value as T;

use lorewright_core::note::{Note, links, scalar};
use lorewright_core::ops::Fields;
use lorewright_core::query;

use crate::*;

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
    /// Fields a picker decides, in the order they are picked, those given by hand instead too. The rest
    /// were passed on by the starting note.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub picked: Vec<String>,
    /// Fields whose picker gave nothing: its `chance` failed, or there was nothing to pick from.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blank: Vec<String>,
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
    /// Fields picked again, each from a seed of its own.
    pub rolls: BTreeMap<String, u64>,
    /// What fields may be.
    pub limits: BTreeMap<String, Limit>,
    /// Surnames somebody new shouldn't have, being no relation.
    pub surnames: BTreeSet<String>,
    /// The picks are for a note there is already, so it isn't linked to `from` as a new one would be.
    pub adds: bool,
}

/// Runs generators against a vault (through `Ops`, so it sees what's staged).
pub struct Generator<'g, 'w> {
    pub gens: &'g Gens,
    pub world: &'w dyn World,
    pub rng: Rng,
    /// Names taken so far in this run (so a batch never repeats itself).
    taken: BTreeSet<String>,
    gaps: Vec<String>,
    pub(crate) here: Option<here::Here>,
    /// Where the random numbers stood before each field was picked.
    stood: BTreeMap<String, Rng>,
    /// Surnames to leave to those who have them.
    surnames: BTreeSet<String>,
}

/// A generator ready to pick: what is known before the first picker runs.
pub(crate) struct Start {
    pub draft: Draft,
    pub src: Option<Note>,
    pub preset: Preset,
    /// Each field's picker, in the order they run.
    pub pickers: Vec<(String, T)>,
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
            stood: BTreeMap::new(),
            surnames: BTreeSet::new(),
        }
    }

    /// Make one draft. Writes nothing: pass it to [`write`] for that.
    pub fn draft(&mut self, req: &Request) -> Result<Draft, String> {
        self.look_round(req);
        // A field given by hand isn't picked, one picked again draws its own numbers, and one with a limit
        // may draw more. None may change what the fields after it draw, so those start from where they
        // stand in a draft without any.
        if !req.set.is_empty() || !req.rolls.is_empty() || !req.limits.is_empty() {
            let mut plain = Generator::new(self.gens, self.world, self.rng.clone());
            (plain.here, plain.taken) = (self.here.clone(), self.taken.clone());
            let untouched = Request {
                set: Vec::new(),
                rolls: BTreeMap::new(),
                limits: BTreeMap::new(),
                surnames: BTreeSet::new(),
                name: None,
                folder: None,
                ..*req
            };
            if plain.drafted(&untouched).is_ok() {
                self.stood = plain.stood;
            }
        }
        self.drafted(req)
    }

    /// Read the map at the point it is made at.
    pub(crate) fn look_round(&mut self, req: &Request) {
        self.here = req.at.and_then(|at| {
            let map = self.world.world_map()?;
            let img = (self.world.root()).and_then(|r| image::open(r.join(&map.image)).ok());
            let img = img.map(|i| i.to_rgb8());
            Some(here::here_with(
                self.world,
                &here::features(&map),
                img.as_ref(),
                at,
            ))
        });
    }

    /// Before `field` is picked: put the random numbers where they belong for it.
    fn stand_at(&mut self, field: &str, req: &Request) {
        if let Some(rng) = self.stood.get(field) {
            self.rng = rng.clone();
        }
        self.stood.insert(field.to_string(), self.rng.clone());
        if let Some(seed) = req.rolls.get(field) {
            self.rng = Rng::new(*seed);
        }
    }

    /// What a draft starts with: what its starting note passes on, what is given outright, and the
    /// pickers for the rest.
    pub(crate) fn start(&self, req: &Request) -> Result<Start, String> {
        let schema = self.world.schema();
        let preset = self.gens.preset(req.generator, schema)?;
        if preset.makes.is_empty() {
            return Err(format!("generator '{}' makes nothing (set `makes`)", preset.id));
        }
        let mut d = Draft {
            generator: preset.id.clone(),
            traits: preset.makes.clone(),
            // Known already, a query must not pick the note itself.
            name: req.name.clone().unwrap_or_default(),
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
            if !preset.from.is_empty() && !preset.from.keys().any(|k| src.traits.contains(k)) {
                return Err(format!(
                    "'{}' can't start from {} (it starts from {})",
                    preset.id,
                    src.stem,
                    preset.from.keys().cloned().collect::<Vec<_>>().join(", ")
                ));
            }
            d.from = Some(src.stem.clone());
            for (t, map) in &preset.from {
                if !src.traits.contains(t) {
                    continue;
                }
                for (field, expr) in map {
                    let v = self.expr(expr, src);
                    if !v.is_empty() {
                        d.put(field, v);
                    }
                }
            }
            if preset.context && !req.adds {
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
        let passed_on: Vec<String> = d.fields.iter().map(|(k, _)| k.clone()).collect();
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
        let mine = |f: &&String| *f != "name" && !passed_on.contains(f);
        d.picked = pickers.iter().map(|(f, _)| f).filter(mine).cloned().collect();
        Ok(Start {
            draft: d,
            src,
            preset,
            pickers,
        })
    }

    fn drafted(&mut self, req: &Request) -> Result<Draft, String> {
        let Start {
            draft: mut d,
            src,
            preset,
            pickers,
        } = self.start(req)?;
        for (field, picker) in &pickers {
            if d.has(field) || field == "name" {
                continue;
            }
            self.stand_at(field, req);
            let got = match req.limits.get(field) {
                Some(limit) => self.pick_within(limit, picker, (&d, src.as_ref()), field)?,
                None => self.pick(picker, &d, src.as_ref(), field)?,
            };
            match got {
                Picked::Values(v) if !v.is_empty() => d.put(field, v),
                Picked::Ask => d.ask.push(field.clone()),
                _ => d.blank.push(field.clone()),
            }
        }
        // One given by hand stands where its picker would have put it.
        let picked = std::mem::take(&mut d.picked);
        (d.fields).sort_by_key(|(f, _)| picked.iter().position(|p| p == f).map_or(0, |at| at + 1));
        d.picked = picked;
        if let Some(status) = preset.status.clone().or(Some("draft".into()))
            && !d.has("status")
            && !status.is_empty()
        {
            d.put("status", vec![status]);
        }
        // 4. The name.
        if req.name.is_none() {
            self.stand_at("name", req);
            if options::names_people(&preset) {
                self.surnames = req.surnames.clone();
            }
            match name_picker(&preset) {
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
    pub(crate) fn follow(&self, src: &Note, path: &str) -> Vec<String> {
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
    pub(crate) fn fill_with(&self, text: &str, d: &Draft, src: Option<&Note>, bare: bool) -> String {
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
    pub(crate) fn through_draft(&self, d: &Draft, field: &str, rest: &str) -> Vec<String> {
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
    pub(crate) fn values_of(&self, on: &str, d: &Draft, src: Option<&Note>) -> Vec<String> {
        let key = on.trim().trim_start_matches('{').trim_end_matches('}').trim();
        // More than one placeholder, or text beside it: filled in as a whole (`{its.kind}/{size}`).
        let joined = on.contains('{')
            && !(on.trim().starts_with('{') && on.trim().ends_with('}') && on.matches('{').count() == 1);
        let raw: Vec<String> = if joined {
            vec![self.fill_with(on, d, src, true)]
        } else if key.starts_with("here.") && !key.contains('{') {
            self.here.as_ref().map(|h| h.get(key)).unwrap_or_default()
        } else if let Some(path) = key.strip_prefix("its.") {
            src.map(|s| self.follow(s, path)).unwrap_or_default()
        } else if key == "it" {
            src.map(|s| vec![s.stem.clone()]).unwrap_or_default()
        } else if !key.contains('{') && key.contains('.') {
            let (first, rest) = key.split_once('.').unwrap();
            self.through_draft(d, first, rest)
        } else {
            d.get(key).cloned().unwrap_or_default()
        };
        raw.into_iter()
            .map(|v| links(&v).first().cloned().unwrap_or(v))
            .filter(|v| !v.trim().is_empty())
            .collect()
    }

    pub(crate) fn fill(&self, text: &str, d: &Draft, src: Option<&Note>) -> String {
        self.fill_with(text, d, src, false)
    }

    pub(crate) fn pick(
        &mut self,
        p: &T,
        d: &Draft,
        src: Option<&Note>,
        field: &str,
    ) -> Result<Picked, String> {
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

    pub(crate) fn pick_one(
        &mut self,
        p: &T,
        d: &Draft,
        src: Option<&Note>,
        field: &str,
    ) -> Result<Picked, String> {
        match p {
            T::String(s) => {
                return Ok(match s.as_str() {
                    "ask" => Picked::Ask,
                    "blank" | "" => Picked::Blank,
                    _ => Picked::Values(vec![self.written(s, 1.0, d, src)]),
                });
            }
            T::Array(_) => return Ok(self.one_of(&weights_of(p), 1.0, d, src)),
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
        if p.get("range").is_some() {
            return Ok(match self.bounds(p, d, src, field)? {
                Some((lo, hi)) => {
                    let n = lo + self.rng.below((hi - lo + 1) as usize) as i64;
                    Picked::Values(vec![n.to_string()])
                }
                None => Picked::Blank,
            });
        }
        if p.get("blank").and_then(T::as_bool) == Some(true) {
            return Ok(Picked::Blank);
        }
        let times = self.times(p, d, src);
        if let Some(v) = p.get("value") {
            return Ok(match v {
                T::Array(a) => Picked::Values(
                    a.iter()
                        .filter_map(T::as_str)
                        .map(|s| self.written(s, times, d, src))
                        .collect(),
                ),
                T::String(s) => Picked::Values(vec![self.written(s, times, d, src)]),
                o => Picked::Values(vec![o.to_string()]),
            });
        }
        if let Some(t) = p.get("table") {
            let opts = self.allowed(p, weights_of(t), d, src);
            return Ok(self.one_of(&opts, times, d, src));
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
            let opts = self.found(p, q, d, src, field)?;
            let n = count(p.get("n"), &mut self.rng);
            return Ok(Picked::Values(several(&mut self.rng, &opts, n, &[])));
        }
        // `group = "cultures", of = ["{controlled_by}", "{continent}"]`: the first of these values
        // that is, or belongs to, one of the list's groups names the group.
        if let Some(l) = p.get("group").and_then(T::as_str) {
            let list = self
                .gens
                .lists
                .get(&l.to_lowercase())
                .ok_or_else(|| format!("no list called '{l}'"))?;
            for o in texts(p.get("of")) {
                for v in self.values_of(o, d, src) {
                    if let Some(g) = list.group_of(&v) {
                        return Ok(Picked::Values(vec![g]));
                    }
                }
            }
            return Ok(Picked::Blank);
        }
        // `cost = "goods", of = "{ware}"`: what the list says that value costs.
        if let Some(l) = p.get("cost").and_then(T::as_str) {
            let list =
                (self.gens.lists.get(&l.to_lowercase())).ok_or_else(|| format!("no list called '{l}'"))?;
            let mut of = (texts(p.get("of")).into_iter()).flat_map(|o| self.values_of(o, d, src));
            let cost = of.find_map(|v| list.cost(&v)).map(|c| c.to_string());
            return Ok(Picked::Values(cost.into_iter().collect()));
        }
        if let Some(t) = p.get("pick") {
            let opts = self.allowed(p, weights_of(t), d, src);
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
            let got = several(&mut self.rng, &opts, n, &groups);
            let got = got.iter().map(|v| self.written(v, times, d, src));
            return Ok(Picked::Values(got.collect()));
        }
        if let Some(l) = p.get("list").and_then(T::as_str) {
            let (opts, groups) = self.listed(p, l, d, src, field)?;
            let opts = self.allowed(p, opts, d, src);
            let n = count(p.get("n"), &mut self.rng);
            let got = several(&mut self.rng, &opts, n, &groups);
            let got = got.iter().map(|v| self.written(v, times, d, src));
            return Ok(Picked::Values(got.collect()));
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

    /// `[low, high]`, each a number or a sum of fields. None when either is blank.
    fn between(&self, two: &T, d: &Draft, src: Option<&Note>) -> Option<(i64, i64)> {
        let bound = |v: &T| -> Option<i64> {
            match v {
                T::Integer(i) => Some(*i),
                T::Float(f) => Some(*f as i64),
                T::String(s) => eval_int(&self.fill_with(s, d, src, true)),
                _ => None,
            }
        };
        match two.as_array()?.as_slice() {
            [lo, hi] => Some((bound(lo)?, bound(hi)?)),
            _ => None,
        }
    }

    /// The lowest and highest number of a `range` picker; None when there are none between.
    pub(crate) fn bounds(
        &self,
        p: &T,
        d: &Draft,
        src: Option<&Note>,
        field: &str,
    ) -> Result<Option<(i64, i64)>, String> {
        let Some(r) = p.get("range").and_then(T::as_array).filter(|r| r.len() == 2) else {
            return Err(format!("{field}: `range` needs [low, high]"));
        };
        let Some((lo, hi)) = self.between(&T::Array(r.clone()), d, src) else {
            return Ok(None);
        };
        let lo = p.get("min").and_then(T::as_integer).map_or(lo, |m| lo.max(m));
        let hi = p.get("max").and_then(T::as_integer).map_or(hi, |m| hi.min(m));
        Ok((lo <= hi).then_some((lo, hi)))
    }

    /// What a `query` picker picks from, by weight: the notes it finds, or the values of their `field`.
    pub(crate) fn found(
        &self,
        p: &T,
        q: &str,
        d: &Draft,
        src: Option<&Note>,
        field: &str,
    ) -> Result<Vec<(String, f64)>, String> {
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
            None => {
                // Never the draft itself.
                let own = query::norm(&d.name);
                opts = notes
                    .iter()
                    .filter(|n| query::norm(&n.stem) != own)
                    .map(|n| (format!("[[{}]]", n.stem), 1.0))
                    .collect()
            }
        }
        Ok(self.allowed(p, opts, d, src))
    }

    /// The options a picker's `not` leaves: `not = ["{spouse}", "{friends}"]` for a rival who isn't
    /// already a friend or a wife, `not = ["{_have}"]` for a kind of shop the town hasn't got.
    pub(crate) fn allowed(
        &self,
        p: &T,
        mut opts: Vec<(String, f64)>,
        d: &Draft,
        src: Option<&Note>,
    ) -> Vec<(String, f64)> {
        let nots = texts(p.get("not"));
        if nots.is_empty() {
            return opts;
        }
        // A name (`"[[Millford]]"`) as well as a field.
        let of = |not: &str| {
            let mut all = self.values_of(not, d, src);
            all.extend((!not.contains('{')).then(|| not.to_string()));
            all
        };
        let skip: Vec<String> = nots.into_iter().flat_map(of).map(|v| query::norm(&v)).collect();
        opts.retain(|(o, _)| !skip.contains(&query::norm(o)));
        opts
    }

    /// What a picker multiplies the numbers marked `*` in its entries by: `times = "{_rate}"`, or a
    /// number. 1 where that is blank.
    pub(crate) fn times(&self, p: &T, d: &Draft, src: Option<&Note>) -> f64 {
        let times = match p.get("times") {
            Some(T::String(s)) => self.fill_with(s, d, src, true).trim().parse().ok(),
            other => other.and_then(num),
        };
        times.filter(|x: &f64| x.is_finite() && *x >= 0.0).unwrap_or(1.0)
    }

    /// An entry as it goes in the note: its numbers rolled, then its placeholders filled.
    fn written(&mut self, entry: &str, times: f64, d: &Draft, src: Option<&Note>) -> String {
        let rolled = rolled(entry, times, &mut self.rng);
        self.fill(&rolled, d, src)
    }

    /// What a `list` picker picks from, by weight, and the groups it takes one of at most: the entries in
    /// every group of `within`, at a price between the two `costs`.
    pub(crate) fn listed(
        &self,
        p: &T,
        l: &str,
        d: &Draft,
        src: Option<&Note>,
        field: &str,
    ) -> Result<Weighted, String> {
        // `customs+customs-{culture}`: several lists drawn from as one. A list named by the draft
        // that this world hasn't written is skipped.
        let mut opts: Vec<(String, f64)> = Vec::new();
        let mut groups: Vec<Vec<String>> = Vec::new();
        let within: Vec<String> = (texts(p.get("within")).into_iter())
            .map(|g| self.fill_with(g, d, src, true))
            .filter(|g| !g.trim().is_empty())
            .collect();
        let costs = match p.get("costs") {
            Some(c) => match self.between(c, d, src) {
                Some(both) => Some(both),
                None => return Ok((opts, groups)),
            },
            None => None,
        };
        for one in l.split('+') {
            let name = self.fill_with(one.trim(), d, src, true).to_lowercase();
            let Some(list) = self.gens.lists.get(&name) else {
                if one.contains('{') {
                    continue;
                }
                return Err(format!("{field}: no list called '{name}'"));
            };
            for (v, _) in list.entries() {
                if !within.iter().all(|g| list.within(&v, g))
                    || costs.is_some_and(|(lo, hi)| !list.cost(&v).is_some_and(|c| (lo..=hi).contains(&c)))
                {
                    continue;
                }
                let w = list.weights.get(&v).copied().unwrap_or(1.0);
                opts.push((v, w));
            }
            groups.extend(list.axes.values().cloned());
        }
        Ok((opts, groups))
    }

    /// One option by weight; options may hold `{field}` placeholders.
    fn one_of(&mut self, opts: &[(String, f64)], times: f64, d: &Draft, src: Option<&Note>) -> Picked {
        let w: Vec<f64> = opts.iter().map(|o| o.1).collect();
        match self.rng.weighted(&w) {
            Some(i) => Picked::Values(vec![self.written(&opts[i].0, times, d, src)]),
            None => Picked::Blank,
        }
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
        // One who has a family name already is related to whoever has it.
        let related = fixed.contains_key("family");
        for tried in 0..200 {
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
            // Few names to choose from is no reason for none.
            let theirs = |n: &str| self.surnames.contains(&n.to_lowercase());
            if tried < 100 && !related && options::surname(&name).is_some_and(theirs) {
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

/// `n` distinct options by weight, never two from one group.
pub(crate) fn several(
    rng: &mut Rng,
    opts: &[(String, f64)],
    n: usize,
    groups: &[Vec<String>],
) -> Vec<String> {
    let mut left: Vec<(String, f64)> = opts.to_vec();
    let mut out = Vec::new();
    while out.len() < n {
        let w: Vec<f64> = left.iter().map(|o| o.1).collect();
        let Some(i) = rng.weighted(&w) else {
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

/// `"{a}"` or `["{a}", "{b}"]`.
fn texts(v: Option<&T>) -> Vec<&str> {
    match v {
        Some(T::Array(a)) => a.iter().filter_map(T::as_str).collect(),
        Some(T::String(s)) => vec![s],
        _ => Vec::new(),
    }
}

/// Options by weight, and groups of which one at most is picked.
pub(crate) type Weighted = (Vec<(String, f64)>, Vec<Vec<String>>);

/// How a note is named.
pub(crate) fn name_picker(preset: &Preset) -> Option<T> {
    preset.name.clone().or_else(|| preset.fields.get("name").cloned())
}

pub(crate) enum Picked {
    Values(Vec<String>),
    Ask,
    Blank,
}
