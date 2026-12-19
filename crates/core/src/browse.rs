//! The content browser's engine: a filter state that clicks build, and everything the browser
//! shows for it (results, columns, chips, the sentence, options, more like this).
//!
//! Nothing here names a world concept. Field kinds come from the trait schema when there is one,
//! else from the values themselves, and a vault can tune the wording and columns in
//! `.lorewright/browse.toml`:
//!
//! ```toml
//! [trait.character]
//! columns = ["role", "affiliation", "location", "living_status", "age"]
//! chips = ["affiliation", "location", "living_status"]
//! order = "importance"          # default sort, most first for enums and numbers
//! before = ["living_status"]    # fields read as words before the noun: "deceased characters"
//! [trait.character.phrases]
//! affiliation = "of {}"
//! location = "in {}"
//! age = "aged {}"
//! ```

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::fm::list_items;
use crate::note::{Note, links, scalar};
use crate::query::{norm, values};
use crate::types::Schema;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Grid,
    Table,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sort {
    pub field: String,
    #[serde(default)]
    pub desc: bool,
}

/// One field narrowed. For a number field `values` holds one range text (`>25`, `20-30`, `<20, >60`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Filter {
    pub field: String,
    pub values: Vec<String>,
}

/// Everything the browser's controls set. It is saved as a view and converts to a query.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct State {
    /// Ways in: the traits every result has.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub traits: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub filters: Vec<Filter>,
    /// Name search (names and aliases).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub search: String,
    /// An extra query typed by hand, ANDed with the rest.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub query: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<Sort>,
    #[serde(default)]
    pub mode: Mode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Link,
    Enum,
    Number,
    Text,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct TraitConfig {
    #[serde(default)]
    pub columns: Vec<String>,
    #[serde(default)]
    pub chips: Vec<String>,
    #[serde(default)]
    pub order: Option<String>,
    #[serde(default)]
    pub before: Vec<String>,
    #[serde(default)]
    pub phrases: BTreeMap<String, String>,
}

/// `.lorewright/browse.toml`.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Config {
    #[serde(default, rename = "trait")]
    pub traits: BTreeMap<String, TraitConfig>,
}

impl Config {
    pub fn load(root: &Path) -> Config {
        std::fs::read_to_string(root.join(".lorewright/browse.toml"))
            .ok()
            .and_then(|t| toml::from_str(&t).ok())
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Column {
    pub field: String,
    pub kind: Kind,
    /// The field written for people: `living_status` -> `Living status`.
    pub label: String,
}

/// A piece of the sentence. `field` is set when clicking it should open that field's options.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Part {
    pub text: String,
    pub field: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Output {
    pub results: Vec<usize>,
    pub columns: Vec<Column>,
    /// Field -> a few values worth narrowing by, most useful first. Active values are left out.
    pub chips: Vec<(String, Vec<String>)>,
    pub sentence: Vec<Part>,
    /// Problems with the typed query or a range box, by field (`query` for the query).
    pub errors: BTreeMap<String, String>,
    pub sort: Sort,
}

/// Keys that describe the file, not the thing.
const HOUSEKEEPING: &[&str] = &[
    "components",
    "created",
    "updated",
    "tags",
    "aliases",
    "cssclasses",
    "publish",
    "status",
];

pub fn label(field: &str) -> String {
    let s = field.replace(['_', '-'], " ");
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

fn plural(word: &str) -> String {
    let w = word.replace(['_', '-'], " ");
    if w.ends_with('y') && !w.ends_with("ay") && !w.ends_with("ey") && !w.ends_with("oy") {
        format!("{}ies", &w[..w.len() - 1])
    } else if w.ends_with('s') || w.ends_with("ch") || w.ends_with("sh") || w.ends_with('x') {
        format!("{w}es")
    } else {
        format!("{w}s")
    }
}

/// A value as people read it: a link's target name, else the text.
pub fn display(v: &str) -> String {
    let v = scalar(v.trim());
    match links(v).first() {
        // A link written as a path names the note by its last part.
        Some(l) => l.rsplit('/').next().unwrap_or(l).trim().to_string(),
        None => v.trim().to_string(),
    }
}

/// A field's values on a note, as display text, blanks dropped.
pub fn cell_values(note: &Note, field: &str) -> Vec<String> {
    values(note, field)
        .iter()
        .map(|v| display(v))
        .filter(|v| !v.is_empty())
        .collect()
}

pub fn cell(note: &Note, field: &str) -> String {
    if field == "name" {
        return note.stem.clone();
    }
    cell_values(note, field).join(", ")
}

fn number(v: &str) -> Option<f64> {
    display(v).replace(',', "").parse::<f64>().ok()
}

/// The field's kind: the schema's word when it has one, else what the values look like.
pub fn kind_of(notes: &[&Note], field: &str, schema: Option<&Schema>) -> Kind {
    if let Some(schema) = schema {
        for n in notes.iter().take(50) {
            if let Some(f) = schema.field(&n.components, field) {
                let k = f.kind.as_str();
                if !f.values.is_empty() || k == "enum" {
                    return Kind::Enum;
                }
                if k.contains("link") || !f.to.is_empty() {
                    return Kind::Link;
                }
                if k == "number" || k == "int" || k == "integer" {
                    return Kind::Number;
                }
                break;
            }
        }
    }
    let raw: Vec<String> = notes.iter().flat_map(|n| values(n, field)).collect();
    let filled: Vec<&String> = raw.iter().filter(|v| !display(v).is_empty()).collect();
    if filled.is_empty() {
        return Kind::Text;
    }
    if filled.iter().all(|v| number(v).is_some()) {
        return Kind::Number;
    }
    if filled.iter().filter(|v| !links(v).is_empty()).count() * 2 >= filled.len() {
        return Kind::Link;
    }
    let mut distinct: Vec<String> = filled.iter().map(|v| norm(v)).collect();
    distinct.sort();
    distinct.dedup();
    let short = filled.iter().all(|v| display(v).len() <= 30);
    if short && distinct.len() <= 12.max(filled.len() / 4) {
        Kind::Enum
    } else {
        Kind::Text
    }
}

/// One range, both ends inclusive when set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Range {
    pub lo: Option<(f64, bool)>,
    pub hi: Option<(f64, bool)>,
}

impl Range {
    fn holds(&self, x: f64) -> bool {
        self.lo
            .is_none_or(|(v, strict)| if strict { x > v } else { x >= v })
            && self
                .hi
                .is_none_or(|(v, strict)| if strict { x < v } else { x <= v })
    }
}

fn num(s: &str) -> Result<f64, String> {
    s.trim()
        .parse::<f64>()
        .map_err(|_| format!("“{}” isn’t a number", s.trim()))
}

/// `>25`, `<25`, `>=25`, `over 25`, `20-30`, `20 to 30`, `>20 <30`, `25`; commas mean any of.
pub fn parse_ranges(spec: &str) -> Result<Vec<Range>, String> {
    let mut out = Vec::new();
    for alt in spec.split(',') {
        let alt = alt.trim().to_lowercase();
        if alt.is_empty() {
            continue;
        }
        let alt = alt
            .replace(" to ", "-")
            .replace(" - ", "-")
            .replace("at least ", ">=")
            .replace("at most ", "<=")
            .replace("over ", ">")
            .replace("above ", ">")
            .replace("under ", "<")
            .replace("below ", "<")
            .replace("> ", ">")
            .replace("< ", "<");
        let alt = alt.replace(">= ", ">=").replace("<= ", "<=");
        let mut r = Range { lo: None, hi: None };
        for tok in alt.split_whitespace() {
            if let Some(v) = tok.strip_prefix(">=") {
                r.lo = Some((num(v)?, false));
            } else if let Some(v) = tok.strip_prefix("<=") {
                r.hi = Some((num(v)?, false));
            } else if let Some(v) = tok.strip_prefix('>') {
                r.lo = Some((num(v)?, true));
            } else if let Some(v) = tok.strip_prefix('<') {
                r.hi = Some((num(v)?, true));
            } else if let Some((a, b)) = tok.split_once('-').filter(|(a, _)| !a.is_empty()) {
                r.lo = Some((num(a)?, false));
                r.hi = Some((num(b)?, false));
            } else {
                let v = num(tok)?;
                r.lo = Some((v, false));
                r.hi = Some((v, false));
            }
        }
        out.push(r);
    }
    if out.is_empty() {
        return Err("type a number or a range".into());
    }
    Ok(out)
}

fn fmt_num(x: f64) -> String {
    if x.fract() == 0. {
        format!("{}", x as i64)
    } else {
        format!("{x}")
    }
}

fn range_words(r: &Range) -> String {
    match (r.lo, r.hi) {
        (Some((a, false)), Some((b, false))) if a == b => fmt_num(a),
        (Some((a, sa)), Some((b, sb))) => {
            if !sa && !sb {
                format!("{} to {}", fmt_num(a), fmt_num(b))
            } else {
                format!(
                    "{} {} and {} {}",
                    if sa { "over" } else { "at least" },
                    fmt_num(a),
                    if sb { "under" } else { "at most" },
                    fmt_num(b)
                )
            }
        }
        (Some((a, true)), None) => format!("over {}", fmt_num(a)),
        (Some((a, false)), None) => format!("{} or over", fmt_num(a)),
        (None, Some((b, true))) => format!("under {}", fmt_num(b)),
        (None, Some((b, false))) => format!("{} or under", fmt_num(b)),
        (None, None) => "any".into(),
    }
}

/// A range as a range box shows it: `25`, `20-30`, `>20`, `>=20 <30`.
fn range_text(r: &Range) -> String {
    match (r.lo, r.hi) {
        (Some((a, false)), Some((b, false))) if a == b => fmt_num(a),
        (Some((a, false)), Some((b, false))) => format!("{}-{}", fmt_num(a), fmt_num(b)),
        (lo, hi) => {
            let lo = lo.map(|(a, s)| format!("{}{}", if s { ">" } else { ">=" }, fmt_num(a)));
            let hi = hi.map(|(b, s)| format!("{}{}", if s { "<" } else { "<=" }, fmt_num(b)));
            [lo, hi].into_iter().flatten().collect::<Vec<_>>().join(" ")
        }
    }
}

/// Range box text written the one way `range_text` does.
fn tidy_ranges(spec: &str) -> String {
    match parse_ranges(spec) {
        Ok(rs) => rs.iter().map(range_text).collect::<Vec<_>>().join(", "),
        Err(_) => spec.to_string(),
    }
}

fn range_query(field: &str, r: &Range) -> String {
    let mut parts = Vec::new();
    match (r.lo, r.hi) {
        (Some((a, false)), Some((b, false))) if a == b => {
            return format!("{field} == {}", fmt_num(a));
        }
        _ => {}
    }
    if let Some((a, strict)) = r.lo {
        parts.push(format!(
            "{field} {} {}",
            if strict { ">" } else { ">=" },
            fmt_num(a)
        ));
    }
    if let Some((b, strict)) = r.hi {
        parts.push(format!(
            "{field} {} {}",
            if strict { "<" } else { "<=" },
            fmt_num(b)
        ));
    }
    parts.join(" && ")
}

/// Words joined the way people list them: "A", "A or B", "A, B or C".
fn any_of(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [a] => a.clone(),
        _ => format!(
            "{} or {}",
            items[..items.len() - 1].join(", "),
            items[items.len() - 1]
        ),
    }
}

/// Everything about the vault the browser needs, read once per run.
pub struct Ctx<'a> {
    pub notes: &'a [Note],
    pub schema: Option<&'a Schema>,
    pub config: &'a Config,
    kinds: std::cell::RefCell<HashMap<String, Kind>>,
}

impl<'a> Ctx<'a> {
    pub fn new(notes: &'a [Note], schema: Option<&'a Schema>, config: &'a Config) -> Self {
        Ctx {
            notes,
            schema,
            config,
            kinds: Default::default(),
        }
    }

    /// Kind of a field, judged over notes with the state's traits.
    pub fn kind(&self, state: &State, field: &str) -> Kind {
        if field == "name" {
            return Kind::Text;
        }
        if field == "tags" {
            return Kind::Enum;
        }
        if let Some(k) = self.kinds.borrow().get(field) {
            return *k;
        }
        let pool: Vec<&Note> = self
            .notes
            .iter()
            .filter(|n| has_traits(n, &state.traits))
            .filter(|n| n.meta.iter().any(|(k, _)| k.eq_ignore_ascii_case(field)))
            .collect();
        let k = kind_of(&pool, field, self.schema);
        self.kinds.borrow_mut().insert(field.to_string(), k);
        k
    }

    fn trait_config(&self, state: &State) -> TraitConfig {
        state
            .traits
            .iter()
            .find_map(|t| self.config.traits.get(t).cloned())
            .unwrap_or_default()
    }
}

fn has_traits(n: &Note, traits: &[String]) -> bool {
    traits
        .iter()
        .all(|t| n.components.iter().any(|c| c.eq_ignore_ascii_case(t)))
}

fn search_hit(n: &Note, search: &str) -> bool {
    if search.is_empty() {
        return true;
    }
    n.stem.to_lowercase().contains(search)
        || n.field("aliases")
            .map(list_items)
            .unwrap_or_default()
            .iter()
            .any(|a| display(a).to_lowercase().contains(search))
}

fn filter_hit(ctx: &Ctx, state: &State, n: &Note, f: &Filter) -> bool {
    if f.values.is_empty() {
        return true;
    }
    match ctx.kind(state, &f.field) {
        Kind::Number => match parse_ranges(&f.values.join(", ")) {
            Ok(ranges) => values(n, &f.field)
                .iter()
                .filter_map(|v| number(v))
                .any(|x| ranges.iter().any(|r| r.holds(x))),
            Err(_) => true,
        },
        Kind::Text => {
            let have: Vec<String> = values(n, &f.field).iter().map(|v| v.to_lowercase()).collect();
            f.values
                .iter()
                .any(|w| have.iter().any(|h| h.contains(&w.to_lowercase())))
        }
        Kind::Link | Kind::Enum => {
            let have: Vec<String> = values(n, &f.field).iter().map(|v| norm(v)).collect();
            // A tag takes in its nested tags: `place` finds `place/ruin`.
            let nested = f.field == "tags";
            f.values.iter().any(|w| {
                let w = norm(w);
                have.iter().any(|h| {
                    *h == w || (nested && h.strip_prefix(w.as_str()).is_some_and(|r| r.starts_with('/')))
                })
            })
        }
    }
}

/// Notes matching the whole state, leaving out the filter on `skip` (for option lists).
fn matching(ctx: &Ctx, state: &State, skip: Option<&str>) -> (Vec<usize>, Option<String>) {
    let search = state.search.trim().to_lowercase();
    let (expr, err) = match state.query.trim() {
        "" => (None, None),
        q => match crate::query::parse(q) {
            Ok(e) => (Some(e), None),
            Err(e) => (None, Some(e)),
        },
    };
    let out = ctx
        .notes
        .iter()
        .enumerate()
        .filter(|(_, n)| has_traits(n, &state.traits))
        .filter(|(_, n)| search_hit(n, &search))
        .filter(|(_, n)| {
            expr.as_ref()
                .is_none_or(|e| crate::query::matches(e, n, ctx.schema))
        })
        .filter(|(_, n)| {
            state
                .filters
                .iter()
                .filter(|f| skip != Some(f.field.as_str()))
                .all(|f| filter_hit(ctx, state, n, f))
        })
        .map(|(i, _)| i)
        .collect();
    (out, err)
}

/// Values of `field` among notes that match every other filter, most common first. Choosing any
/// of them keeps at least one result.
pub fn options(ctx: &Ctx, state: &State, field: &str) -> Vec<String> {
    let (pool, _) = matching(ctx, state, Some(field));
    values_among(ctx, state, &pool, field)
}

/// Distinct values of `field` among `pool`, most common first (numbers in order).
fn values_among(ctx: &Ctx, state: &State, pool: &[usize], field: &str) -> Vec<String> {
    let pool = pool.iter().copied();
    let mut count: HashMap<String, (usize, String)> = HashMap::new();
    for i in pool {
        let mut seen = Vec::new();
        for v in values(&ctx.notes[i], field) {
            let shown = display(&v);
            let key = norm(&v);
            if shown.is_empty() || seen.contains(&key) {
                continue;
            }
            seen.push(key.clone());
            count.entry(key).or_insert((0, shown)).0 += 1;
        }
    }
    let mut out: Vec<(usize, String)> = count.into_values().collect();
    if ctx.kind(state, field) == Kind::Number {
        out.sort_by(|a, b| {
            number(&a.1)
                .partial_cmp(&number(&b.1))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    } else {
        out.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase()))
        });
    }
    out.into_iter().map(|(_, v)| v).collect()
}

/// The columns to show: the vault's choice for the trait, else the fields most often filled in.
pub fn columns(ctx: &Ctx, state: &State, pool: &[usize]) -> Vec<Column> {
    let cfg = ctx.trait_config(state);
    let fields: Vec<String> = if !cfg.columns.is_empty() {
        cfg.columns.clone()
    } else {
        let mut fill: HashMap<String, (usize, usize)> = HashMap::new();
        for &i in pool.iter().take(2000) {
            for (k, v) in &ctx.notes[i].meta {
                let k = k.to_lowercase();
                if HOUSEKEEPING.contains(&k.as_str()) || k.starts_with("aat-") {
                    continue;
                }
                let items = list_items(v);
                let shown: Vec<String> = items
                    .iter()
                    .map(|x| display(x))
                    .filter(|x| !x.is_empty())
                    .collect();
                if shown.is_empty() {
                    continue;
                }
                let e = fill.entry(k).or_default();
                e.0 += 1;
                e.1 += shown.iter().map(|s| s.len()).sum::<usize>();
            }
        }
        let mut f: Vec<(String, usize)> = fill
            .into_iter()
            .filter(|(_, (n, len))| *n >= 2 && len / n <= 60)
            .map(|(k, (n, _))| (k, n))
            .collect();
        f.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        f.into_iter().take(5).map(|(k, _)| k).collect()
    };
    fields
        .into_iter()
        .map(|f| Column {
            kind: ctx.kind(state, &f),
            label: label(&f),
            field: f,
        })
        .collect()
}

fn default_sort(ctx: &Ctx, state: &State) -> Sort {
    match ctx.trait_config(state).order {
        Some(field) => Sort {
            desc: matches!(ctx.kind(state, &field), Kind::Enum | Kind::Number),
            field,
        },
        None => Sort {
            field: "name".into(),
            desc: false,
        },
    }
}

fn enum_rank(ctx: &Ctx, n: &Note, field: &str, v: &str) -> Option<usize> {
    let f = ctx.schema?.field(&n.components, field)?;
    f.values.iter().position(|x| x.eq_ignore_ascii_case(v))
}

/// Order the results: numbers as numbers, enums in schema order, text alphabetically; blanks last
/// either way; ties by name.
pub fn sort(ctx: &Ctx, state: &State, results: &mut [usize], by: &Sort) {
    #[derive(PartialEq, PartialOrd)]
    enum Key {
        Num(f64),
        Rank(usize),
        Text(String),
    }
    let kind = ctx.kind(state, &by.field);
    let key = |i: usize| -> Option<Key> {
        let n = &ctx.notes[i];
        if by.field == "name" {
            return Some(Key::Text(n.stem.to_lowercase()));
        }
        let first = values(n, &by.field)
            .into_iter()
            .find(|v| !display(v).is_empty())?;
        match kind {
            Kind::Number => number(&first).map(Key::Num),
            Kind::Enum => Some(
                enum_rank(ctx, n, &by.field, &display(&first))
                    .map(Key::Rank)
                    .unwrap_or_else(|| Key::Text(display(&first).to_lowercase())),
            ),
            _ => Some(Key::Text(display(&first).to_lowercase())),
        }
    };
    let keys: HashMap<usize, Option<Key>> = results.iter().map(|&i| (i, key(i))).collect();
    results.sort_by(|&a, &b| {
        use std::cmp::Ordering::*;
        let ord = match (&keys[&a], &keys[&b]) {
            (None, None) => Equal,
            (None, _) => return Greater,
            (_, None) => return Less,
            (Some(x), Some(y)) => {
                let o = x.partial_cmp(y).unwrap_or(Equal);
                if by.desc { o.reverse() } else { o }
            }
        };
        ord.then_with(|| {
            ctx.notes[a]
                .stem
                .to_lowercase()
                .cmp(&ctx.notes[b].stem.to_lowercase())
        })
    });
}

/// The state read back as a sentence: "Showing deceased characters of Firebrand Empire aged over 25,
/// by importance."
pub fn sentence(ctx: &Ctx, state: &State) -> Vec<Part> {
    let cfg = ctx.trait_config(state);
    let mut parts = vec![Part {
        text: "Showing ".into(),
        field: None,
    }];
    let words = |f: &Filter| -> String {
        if ctx.kind(state, &f.field) == Kind::Number {
            match parse_ranges(&f.values.join(", ")) {
                Ok(r) => any_of(&r.iter().map(range_words).collect::<Vec<_>>()),
                Err(_) => f.values.join(", "),
            }
        } else {
            any_of(&f.values.iter().map(|v| display(v)).collect::<Vec<_>>())
        }
    };
    let active: Vec<&Filter> = state.filters.iter().filter(|f| !f.values.is_empty()).collect();
    for f in active.iter().filter(|f| cfg.before.contains(&f.field)) {
        parts.push(Part {
            text: words(f),
            field: Some(f.field.clone()),
        });
        parts.push(Part {
            text: " ".into(),
            field: None,
        });
    }
    let noun = match state.traits.as_slice() {
        [] => "notes".to_string(),
        [t] => plural(t),
        ts => format!("notes that are {}", ts.join(" and ")),
    };
    parts.push(Part {
        text: noun,
        field: Some("traits".into()),
    });
    for (after, f) in active
        .iter()
        .filter(|f| !cfg.before.contains(&f.field))
        .enumerate()
    {
        let text = match cfg.phrases.get(&f.field) {
            Some(p) => p.replace("{}", &words(f)),
            None if f.field == "tags" => format!(
                "tagged {}",
                any_of(&f.values.iter().map(|v| format!("#{v}")).collect::<Vec<_>>())
            ),
            None => match ctx.kind(state, &f.field) {
                Kind::Text => format!("with {} like {}", label(&f.field).to_lowercase(), words(f)),
                _ => format!("with {} {}", label(&f.field).to_lowercase(), words(f)),
            },
        };
        parts.push(Part {
            text: if after == 0 { " ".into() } else { ", ".into() },
            field: None,
        });
        parts.push(Part {
            text,
            field: Some(f.field.clone()),
        });
    }
    if !state.search.trim().is_empty() {
        parts.push(Part {
            text: format!(", named like “{}”", state.search.trim()),
            field: Some("search".into()),
        });
    }
    if !state.query.trim().is_empty() {
        parts.push(Part {
            text: ", matching a custom query".into(),
            field: Some("query".into()),
        });
    }
    let by = state.sort.clone().unwrap_or_else(|| default_sort(ctx, state));
    if by.field != "name" || by.desc {
        let most = matches!(ctx.kind(state, &by.field), Kind::Enum | Kind::Number);
        parts.push(Part {
            text: match (most, by.desc) {
                (true, true) => format!(", by {}, highest first", label(&by.field).to_lowercase()),
                (true, false) => format!(", by {}, lowest first", label(&by.field).to_lowercase()),
                (false, d) => format!(
                    ", by {}{}",
                    label(&by.field).to_lowercase(),
                    if d { ", Z to A" } else { "" }
                ),
            },
            field: None,
        });
    }
    parts.push(Part {
        text: ".".into(),
        field: None,
    });
    parts
}

/// The state as a query in the core query language.
pub fn to_query(ctx: &Ctx, state: &State) -> String {
    use crate::query::quote_value;
    // A trait reads capitalised, as typed: `Character`.
    let mut parts: Vec<String> = state
        .traits
        .iter()
        .map(|t| {
            let mut c = t.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect())
                .unwrap_or_default()
        })
        .collect();
    for f in state.filters.iter().filter(|f| !f.values.is_empty()) {
        let one = match ctx.kind(state, &f.field) {
            Kind::Number => match parse_ranges(&f.values.join(", ")) {
                Ok(rs) => {
                    let alts: Vec<String> = rs.iter().map(|r| range_query(&f.field, r)).collect();
                    if alts.len() == 1 && !alts[0].contains("&&") {
                        alts[0].clone()
                    } else {
                        format!(
                            "({})",
                            alts.iter()
                                .map(|a| if a.contains("&&") && alts.len() > 1 {
                                    format!("({a})")
                                } else {
                                    a.clone()
                                })
                                .collect::<Vec<_>>()
                                .join(" || ")
                        )
                    }
                }
                Err(_) => continue,
            },
            Kind::Text => {
                let alts: Vec<String> = f
                    .values
                    .iter()
                    .map(|v| format!("{} contains {}", f.field, quote_value(v)))
                    .collect();
                if alts.len() == 1 {
                    alts[0].clone()
                } else {
                    format!("({})", alts.join(" || "))
                }
            }
            Kind::Link => {
                let vs: Vec<String> = f.values.iter().map(|v| format!("[[{}]]", display(v))).collect();
                if vs.len() == 1 {
                    format!("{} == {}", f.field, vs[0])
                } else {
                    // Spaced, so the list's bracket doesn't run into the links' own.
                    format!("{} in [ {} ]", f.field, vs.join(", "))
                }
            }
            Kind::Enum => {
                let vs: Vec<String> = f.values.iter().map(|v| quote_value(&display(v))).collect();
                if vs.len() == 1 {
                    format!("{} == {}", f.field, vs[0])
                } else {
                    format!("{} in [{}]", f.field, vs.join(", "))
                }
            }
        };
        parts.push(one);
    }
    if !state.search.trim().is_empty() {
        parts.push(format!("name contains {}", quote_value(state.search.trim())));
    }
    if !state.query.trim().is_empty() {
        // Brackets only where an `||` at the top would otherwise swallow the rest.
        let q = state.query.trim();
        parts.push(match crate::query::parse(q) {
            Ok(e @ crate::query::Expr::Or(..)) if !parts.is_empty() => {
                format!("({})", crate::query::to_text(&e))
            }
            Ok(e) => crate::query::to_text(&e),
            Err(_) => format!("({q})"),
        });
    }
    parts.join(" && ")
}

/// A typed query read back into the browser's controls, as far as they can hold it: a trait test
/// is a way in, `field == v` and `field in [..]` pick values, `field contains v` fills a text box,
/// number comparisons make a range and `name contains v` is the name search. The rest stays as the
/// query, so nothing typed is lost. `sort` and `mode` are kept from `base`.
pub fn from_query(ctx: &Ctx, base: &State, text: &str) -> Result<State, String> {
    use crate::query::{Expr, Op, alternatives, conjuncts, parse, to_text};
    let mut state = State {
        sort: base.sort.clone(),
        mode: base.mode,
        ..State::default()
    };
    if text.trim().is_empty() {
        return Ok(state);
    }
    let known: std::collections::BTreeSet<String> = ctx
        .notes
        .iter()
        .flat_map(|n| n.components.iter().map(|c| c.to_lowercase()))
        .collect();
    let tests = conjuncts(parse(text)?);
    // Ways in first: the other tests' kinds are judged among those traits' notes.
    let mut rest = Vec::new();
    for t in tests {
        match &t {
            Expr::Trait(name) if !state.traits.contains(name) => state.traits.push(name.clone()),
            Expr::Has { field, trait_: None } if known.contains(field) => {
                if !state.traits.contains(field) {
                    state.traits.push(field.clone());
                }
            }
            _ => rest.push(t),
        }
    }
    // A number test: one end of a range, as `parse_ranges` reads it.
    let bound = |op: Op, v: &str| -> Option<String> {
        let v = v.trim();
        v.parse::<f64>().ok()?;
        Some(match op {
            Op::Eq => v.to_string(),
            Op::Gt => format!(">{v}"),
            Op::Ge => format!(">={v}"),
            Op::Lt => format!("<{v}"),
            Op::Le => format!("<={v}"),
            _ => return None,
        })
    };
    // `age > 20 && age < 30`, `age == 25`: one range of a number field.
    let range_of = |e: &Expr| -> Option<(String, String)> {
        let mut field: Option<String> = None;
        let mut parts = Vec::new();
        for c in conjuncts(e.clone()) {
            let Expr::Cmp {
                field: f,
                trait_: None,
                op,
                value,
            } = c
            else {
                return None;
            };
            if field.as_ref().is_some_and(|x| *x != f) || value.len() != 1 {
                return None;
            }
            parts.push(bound(op, &value[0])?);
            field = Some(f);
        }
        Some((field?, parts.join(" ")))
    };
    let mut leftover = Vec::new();
    // Number fields given one range so far, which a further test on them may close.
    let mut one_range = std::collections::HashSet::new();
    for t in rest {
        let alts = alternatives(&t);
        let taken = match alts.as_slice() {
            [
                Expr::Cmp {
                    field,
                    trait_: None,
                    op: Op::Contains,
                    value,
                },
            ] if field == "name" && state.search.is_empty() => {
                state.search = value[0].clone();
                true
            }
            [
                Expr::Cmp {
                    field,
                    trait_: None,
                    op: Op::Eq | Op::In,
                    value,
                },
            ] if field != "name"
                && matches!(ctx.kind(&state, field), Kind::Link | Kind::Enum)
                && state.values(field).is_empty() =>
            {
                for v in value {
                    state.add(field, &display(v));
                }
                true
            }
            // `province == A || province == B`: the same as `province in [A, B]`.
            alts if alts.len() > 1
                && alts.iter().all(|a| {
                    matches!(
                        a,
                        Expr::Cmp {
                            trait_: None,
                            op: Op::Eq,
                            ..
                        }
                    )
                })
                && alts.windows(2).all(|w| match (w[0], w[1]) {
                    (Expr::Cmp { field: a, .. }, Expr::Cmp { field: b, .. }) => a == b,
                    _ => false,
                })
                && match alts[0] {
                    Expr::Cmp { field, .. } => {
                        field != "name"
                            && matches!(ctx.kind(&state, field), Kind::Link | Kind::Enum)
                            && state.values(field).is_empty()
                    }
                    _ => false,
                } =>
            {
                for a in alts {
                    if let Expr::Cmp { field, value, .. } = a {
                        state.add(field, &display(&value[0]));
                    }
                }
                true
            }
            _ => {
                // Any of: `field contains a || field contains b`, or number ranges on one field.
                let texts: Option<(String, Vec<String>)> =
                    alts.iter()
                        .try_fold((String::new(), Vec::new()), |(f0, mut vs), a| match a {
                            Expr::Cmp {
                                field,
                                trait_: None,
                                op: Op::Contains,
                                value,
                            } if field != "name" && (f0.is_empty() || f0 == *field) => {
                                vs.push(value[0].clone());
                                Some((field.clone(), vs))
                            }
                            _ => None,
                        });
                let ranges: Option<(String, Vec<String>)> =
                    alts.iter()
                        .try_fold((String::new(), Vec::new()), |(f0, mut vs), a| {
                            let (f, r) = range_of(a)?;
                            (f0.is_empty() || f0 == f).then(|| {
                                vs.push(r);
                                (f, vs)
                            })
                        });
                match (texts, ranges) {
                    (Some((f, vs)), _)
                        if ctx.kind(&state, &f) == Kind::Text && state.values(&f).is_empty() =>
                    {
                        for v in vs {
                            state.add(&f, &v);
                        }
                        true
                    }
                    (_, Some((f, rs))) if ctx.kind(&state, &f) == Kind::Number => {
                        if state.values(&f).is_empty() {
                            if rs.len() == 1 {
                                one_range.insert(f.clone());
                            }
                            state.set(&f, &tidy_ranges(&rs.join(", ")));
                            true
                        } else if rs.len() == 1 && one_range.contains(&f) {
                            // `age > 20 && age < 30`: both ends of one range.
                            let joined = format!("{} {}", state.values(&f).join(" "), rs[0]);
                            state.set(&f, &tidy_ranges(&joined));
                            true
                        } else {
                            false
                        }
                    }
                    _ => false,
                }
            }
        };
        if !taken {
            leftover.push(t);
        }
    }
    state.query = leftover
        .iter()
        .map(|e| match e {
            Expr::Or(..) => format!("({})", to_text(e)),
            _ => to_text(e),
        })
        .collect::<Vec<_>>()
        .join(" && ");
    Ok(state)
}

/// Run the browser for a state.
pub fn run(ctx: &Ctx, state: &State) -> Output {
    let mut errors = BTreeMap::new();
    let (mut results, qerr) = matching(ctx, state, None);
    if let Some(e) = qerr {
        errors.insert("query".to_string(), e);
    }
    for f in &state.filters {
        if ctx.kind(state, &f.field) == Kind::Number
            && !f.values.is_empty()
            && let Err(e) = parse_ranges(&f.values.join(", "))
        {
            errors.insert(f.field.clone(), e);
        }
    }
    let by = state.sort.clone().unwrap_or_else(|| default_sort(ctx, state));
    sort(ctx, state, &mut results, &by);
    let base: Vec<usize> = if state.traits.is_empty() {
        results.clone()
    } else {
        ctx.notes
            .iter()
            .enumerate()
            .filter(|(_, n)| has_traits(n, &state.traits))
            .map(|(i, _)| i)
            .collect()
    };
    let columns = columns(ctx, state, &base);
    let cfg = ctx.trait_config(state);
    let chip_fields: Vec<String> = if !cfg.chips.is_empty() {
        cfg.chips.clone()
    } else {
        columns
            .iter()
            .filter(|c| matches!(c.kind, Kind::Link | Kind::Enum))
            .map(|c| c.field.clone())
            .take(3)
            .collect()
    };
    let chips = chip_fields
        .iter()
        .enumerate()
        .map(|(k, field)| {
            let active: Vec<String> = state
                .filters
                .iter()
                .filter(|f| &f.field == field)
                .flat_map(|f| f.values.iter().map(|v| norm(v)))
                .collect();
            // Chips narrow: values found among the results that aren't already chosen, and that
            // wouldn't keep every result (those narrow nothing).
            let opts: Vec<String> = values_among(ctx, state, &results, field)
                .into_iter()
                .filter(|v| !active.contains(&norm(v)))
                .filter(|v| {
                    results.len() < 2
                        || results
                            .iter()
                            .any(|&i| !values(&ctx.notes[i], field).iter().any(|x| norm(x) == norm(v)))
                })
                .take(if k == 0 { 6 } else { 3 })
                .collect();
            (field.clone(), opts)
        })
        .filter(|(_, o)| !o.is_empty())
        .collect();
    Output {
        results,
        columns,
        chips,
        sentence: sentence(ctx, state),
        errors,
        sort: by,
    }
}

impl State {
    /// Add a value to a field's filter (any of), or set a number field's range.
    pub fn add(&mut self, field: &str, value: &str) {
        match self.filters.iter_mut().find(|f| f.field == field) {
            Some(f) => {
                if !f.values.iter().any(|v| norm(v) == norm(value)) {
                    f.values.push(value.to_string());
                }
            }
            None => self.filters.push(Filter {
                field: field.into(),
                values: vec![value.into()],
            }),
        }
    }

    /// Toggle one value of a field's filter.
    pub fn toggle(&mut self, field: &str, value: &str) {
        let on = self
            .filters
            .iter()
            .any(|f| f.field == field && f.values.iter().any(|v| norm(v) == norm(value)));
        if on {
            self.remove(field, Some(value));
        } else {
            self.add(field, value);
        }
    }

    /// Set a field's filter to exactly this text (range boxes and contains boxes). Empty clears it.
    pub fn set(&mut self, field: &str, text: &str) {
        self.filters.retain(|f| f.field != field);
        if !text.trim().is_empty() {
            self.filters.push(Filter {
                field: field.into(),
                values: vec![text.trim().to_string()],
            });
        }
    }

    /// Remove one value, or the whole field when `value` is None.
    pub fn remove(&mut self, field: &str, value: Option<&str>) {
        for f in self.filters.iter_mut().filter(|f| f.field == field) {
            match value {
                Some(v) => f.values.retain(|x| norm(x) != norm(v)),
                None => f.values.clear(),
            }
        }
        self.filters.retain(|f| !f.values.is_empty());
    }

    pub fn values(&self, field: &str) -> Vec<String> {
        self.filters
            .iter()
            .filter(|f| f.field == field)
            .flat_map(|f| f.values.clone())
            .collect()
    }

    /// Click a column header: sort by it, or reverse when it already sorts.
    pub fn sort_by(&mut self, field: &str, current: &Sort) {
        self.sort = Some(if current.field == field {
            Sort {
                field: field.into(),
                desc: !current.desc,
            }
        } else {
            Sort {
                field: field.into(),
                desc: false,
            }
        });
    }
}

/// Up to `n` notes sharing the most with note `i`: same trait, then shared link and enum values,
/// rare ones counting for more (a value most notes share says little). Each comes with the fields
/// it shares that tell it apart, most telling first.
pub fn more_like(ctx: &Ctx, i: usize, n: usize) -> Vec<(usize, Vec<String>)> {
    let me = &ctx.notes[i];
    let Some(first) = me.components.first() else {
        return Vec::new();
    };
    let state = State {
        traits: vec![first.clone()],
        ..State::default()
    };
    let peers: Vec<usize> = (0..ctx.notes.len())
        .filter(|&j| ctx.notes[j].components.contains(first))
        .collect();
    let total = peers.len().max(1) as f64;
    let mine: Vec<(String, Vec<String>)> = me
        .meta
        .iter()
        .filter(|(k, _)| !HOUSEKEEPING.contains(&k.to_lowercase().as_str()) && !k.starts_with("aat-"))
        .filter(|(k, _)| matches!(ctx.kind(&state, k), Kind::Link | Kind::Enum))
        .map(|(k, v)| {
            let vs: Vec<String> = list_items(v)
                .iter()
                .map(|x| norm(x))
                .filter(|x| !x.is_empty())
                .collect();
            (k.clone(), vs)
        })
        .filter(|(_, v)| !v.is_empty())
        .collect();
    let shares =
        |j: usize, k: &str, vs: &[String]| values(&ctx.notes[j], k).iter().any(|v| vs.contains(&norm(v)));
    // Rarer values weigh more; a value most peers share weighs nothing.
    let weight: Vec<f64> = mine
        .iter()
        .map(|(k, vs)| {
            let have = peers.iter().filter(|&&j| shares(j, k, vs)).count() as f64;
            if have / total > 0.5 {
                0.
            } else {
                (total / have.max(1.)).ln()
            }
        })
        .collect();
    let mut scored: Vec<(usize, f64, Vec<String>)> = peers
        .iter()
        .copied()
        .filter(|&j| j != i)
        .filter_map(|j| {
            let mut shared: Vec<(f64, String)> = mine
                .iter()
                .zip(&weight)
                .filter(|((k, vs), w)| **w > 0. && shares(j, k, vs))
                .map(|((k, _), w)| (*w, k.clone()))
                .collect();
            if shared.is_empty() {
                return None;
            }
            shared.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
            let score = shared.iter().map(|(w, _)| w).sum();
            Some((j, score, shared.into_iter().map(|(_, k)| k).take(3).collect()))
        })
        .collect();
    scored.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| ctx.notes[a.0].stem.cmp(&ctx.notes[b.0].stem))
    });
    scored.into_iter().take(n).map(|(j, _, s)| (j, s)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notes() -> Vec<Note> {
        let mk =
            |name: &str, fm: &str| Note::parse(format!("P/{name}.md"), &format!("---\n{fm}\n---\nbody\n"));
        vec![
            mk(
                "Aela",
                "components: [character]\naffiliation:\n  - \"[[Firebrand Empire]]\"\nliving_status: deceased\nage: 30\nrole: [emperor]",
            ),
            mk(
                "Bran",
                "components: [character]\naffiliation:\n  - \"[[Firebrand Empire]]\"\nliving_status: living\nage: 20",
            ),
            mk(
                "Cyra",
                "components: [character]\naffiliation:\n  - \"[[House Orien]]\"\nliving_status: deceased\nage: 61",
            ),
            mk(
                "Dov",
                "components: [character]\naffiliation:\n  - \"[[House Orien]]\"\nliving_status: living",
            ),
            mk("Zahirah", "components: [settlement]\nprovince: \"[[Qeth]]\""),
        ]
    }

    #[test]
    fn ranges() {
        let r = parse_ranges(">25").unwrap();
        assert!(r[0].holds(26.) && !r[0].holds(25.));
        let r = parse_ranges("20-30").unwrap();
        assert!(r[0].holds(20.) && r[0].holds(30.) && !r[0].holds(31.));
        let r = parse_ranges(">20 <30").unwrap();
        assert!(r[0].holds(21.) && !r[0].holds(30.));
        let r = parse_ranges("20,30,40").unwrap();
        assert_eq!(r.len(), 3);
        let r = parse_ranges("<20, >60").unwrap();
        assert!(r.iter().any(|x| x.holds(61.)) && !r.iter().any(|x| x.holds(40.)));
        assert!(parse_ranges("over 25").unwrap()[0].holds(26.));
        assert!(parse_ranges("abc").is_err());
        assert_eq!(range_words(&parse_ranges(">25").unwrap()[0]), "over 25");
        assert_eq!(range_words(&parse_ranges("20-30").unwrap()[0]), "20 to 30");
        // Spaced and worded ranges read the same as the short forms.
        assert_eq!(parse_ranges("20 - 30"), parse_ranges("20-30"));
        assert_eq!(parse_ranges("20 to 30"), parse_ranges("20-30"));
        assert_eq!(parse_ranges("above 25"), parse_ranges(">25"));
        assert_eq!(parse_ranges("at least 25"), parse_ranges(">=25"));
        assert!(parse_ranges("-5").unwrap()[0].holds(-5.));
    }

    /// Issue #3's target: narrowing 1,000 notes in under 50 ms (in a release build; debug builds
    /// get ten times the room).
    #[test]
    fn narrowing_a_thousand_notes_is_quick() {
        let houses = ["Orien", "Vadalis", "Ardere", "Medani"];
        let notes: Vec<Note> = (0..1000)
            .map(|k| {
                Note::parse(
                    format!("P/Person {k}.md"),
                    &format!(
                        "---\ncomponents: [character]\naffiliation:\n  - \"[[House {}]]\"\nliving_status: {}\nage: {}\nimportance: {}\n---\nbody\n",
                        houses[k % 4],
                        if k % 3 == 0 { "deceased" } else { "living" },
                        k % 90,
                        ["minor", "notable", "major"][k % 3],
                    ),
                )
            })
            .collect();
        let config = Config::default();
        let mut s = State::default();
        s.traits.push("character".into());
        s.add("affiliation", "[[House Orien]]");
        s.add("living_status", "deceased");
        s.set("age", ">25");
        let start = std::time::Instant::now();
        let ctx = Ctx::new(&notes, None, &config);
        let out = run(&ctx, &s);
        let opts = options(&ctx, &s, "affiliation");
        let took = start.elapsed();
        assert!(!out.results.is_empty() && opts.len() == 4);
        assert!(out.results.iter().all(|&i| {
            let n = &notes[i];
            cell(n, "living_status") == "deceased" && number(&cell(n, "age")).unwrap() > 25.
        }));
        let limit = if cfg!(debug_assertions) { 500 } else { 50 };
        assert!(took.as_millis() < limit, "took {took:?}");
    }

    #[test]
    fn a_typed_query_comes_back_as_controls() {
        let ns = notes();
        let cfg = Config::default();
        let ctx = Ctx::new(&ns, None, &cfg);
        let base = State::default();
        let s = from_query(
            &ctx,
            &base,
            "Character && affiliation == Firebrand Empire && age > 20 && age <= 40 && name contains a",
        )
        .unwrap();
        assert_eq!(s.traits, vec!["character".to_string()]);
        assert_eq!(s.values("affiliation"), vec!["Firebrand Empire".to_string()]);
        assert_eq!(s.values("age"), vec![">20 <=40".to_string()]);
        assert_eq!(s.search, "a");
        assert_eq!(s.query, "");
        assert_eq!(run(&ctx, &s).results, vec![0]);
        // What the controls can't hold stays as the query.
        let s = from_query(
            &ctx,
            &base,
            "character && (living_status == deceased || age < 25)",
        )
        .unwrap();
        assert_eq!(s.traits, vec!["character".to_string()]);
        assert_eq!(s.query, "(living_status == deceased || age < 25)");
        assert_eq!(
            to_query(&ctx, &s),
            "Character && (living_status == deceased || age < 25)"
        );
        assert_eq!(run(&ctx, &s).results, vec![0, 1, 2]);
        let s = from_query(
            &ctx,
            &base,
            "Character && (affiliation == [[House Orien]] || affiliation == Firebrand Empire)",
        )
        .unwrap();
        assert_eq!(
            s.values("affiliation"),
            vec!["House Orien".to_string(), "Firebrand Empire".to_string()]
        );
        assert_eq!(s.query, "");
        // Every state the controls make reads back as itself.
        let mut made = State {
            traits: vec!["character".into()],
            ..State::default()
        };
        made.add("affiliation", "Firebrand Empire");
        made.add("affiliation", "House Orien");
        made.add("living_status", "deceased");
        made.set("age", "20-30, >60");
        made.search = "y".into();
        let back = from_query(&ctx, &base, &to_query(&ctx, &made)).unwrap();
        assert_eq!(back, made, "{}", to_query(&ctx, &made));
        assert!(from_query(&ctx, &base, "Character &&").is_err());
    }

    #[test]
    fn narrowing() {
        let ns = notes();
        let cfg = Config::default();
        let ctx = Ctx::new(&ns, None, &cfg);
        let mut s = State {
            traits: vec!["character".into()],
            ..State::default()
        };
        assert_eq!(run(&ctx, &s).results.len(), 4);
        s.add("affiliation", "Firebrand Empire");
        s.add("living_status", "deceased");
        let out = run(&ctx, &s);
        assert_eq!(out.results, vec![0]);
        let text: String = out.sentence.iter().map(|p| p.text.as_str()).collect();
        assert!(
            text.contains("characters") && text.contains("Firebrand Empire") && text.contains("deceased"),
            "{text}"
        );
        // Options for a field ignore that field's own filter but keep the others.
        let opts = options(&ctx, &s, "affiliation");
        assert_eq!(
            opts,
            vec!["Firebrand Empire".to_string(), "House Orien".to_string()]
        );
        // The query says the same thing.
        let q = to_query(&ctx, &s);
        let e = crate::query::parse(&q).unwrap();
        let via: Vec<usize> = ns
            .iter()
            .enumerate()
            .filter(|(_, n)| crate::query::matches(&e, n, None))
            .map(|(i, _)| i)
            .collect();
        assert_eq!(via, vec![0], "{q}");
    }

    /// A link written as a path with display text (`[[Races/Leonin/Leonin|Leonin]]`) is the same
    /// value as `[[Leonin]]`, in the chips and in the query they make.
    #[test]
    fn path_links_match_by_name() {
        let mk =
            |name: &str, fm: &str| Note::parse(format!("P/{name}.md"), &format!("---\n{fm}\n---\nbody\n"));
        let ns = vec![
            mk(
                "Duo",
                "components: [character]\nrace: \"[[Races/Kyojin/Leonin/Leonin|Leonin]]\"",
            ),
            mk("Ash", "components: [character]\nrace: \"[[Leonin]]\""),
            mk("Bel", "components: [character]\nrace: \"[[Solaran]]\""),
        ];
        let cfg = Config::default();
        let ctx = Ctx::new(&ns, None, &cfg);
        let mut s = State {
            traits: vec!["character".into()],
            ..State::default()
        };
        s.add("race", "Leonin");
        let mut got = run(&ctx, &s).results;
        got.sort();
        assert_eq!(got, vec![0, 1]);
        let e = crate::query::parse(&to_query(&ctx, &s)).unwrap();
        assert_eq!(
            ns.iter().filter(|n| crate::query::matches(&e, n, None)).count(),
            2
        );
    }

    #[test]
    fn numbers_and_sorting() {
        let ns = notes();
        let cfg = Config::default();
        let ctx = Ctx::new(&ns, None, &cfg);
        let mut s = State {
            traits: vec!["character".into()],
            ..State::default()
        };
        s.set("age", "<25, >60");
        let out = run(&ctx, &s);
        assert_eq!(out.results, vec![1, 2]);
        let q = to_query(&ctx, &s);
        let e = crate::query::parse(&q).unwrap();
        assert_eq!(
            ns.iter().filter(|n| crate::query::matches(&e, n, None)).count(),
            2,
            "{q}"
        );
        s.set("age", "");
        // Blanks last in both directions.
        s.sort = Some(Sort {
            field: "age".into(),
            desc: false,
        });
        assert_eq!(*run(&ctx, &s).results.last().unwrap(), 3);
        s.sort = Some(Sort {
            field: "age".into(),
            desc: true,
        });
        let r = run(&ctx, &s).results;
        assert_eq!((r[0], *r.last().unwrap()), (2, 3));
    }

    #[test]
    fn more_like_this() {
        let ns = notes();
        let cfg = Config::default();
        let ctx = Ctx::new(&ns, None, &cfg);
        let m = more_like(&ctx, 0, 8);
        assert_eq!(m[0].0, 1);
        assert!(m[0].1.contains(&"affiliation".to_string()));
    }
}
