//! The `worldanvil` importer: a World Anvil world export (the JSON one), zipped or not. Every article is
//! a note, and so is every entry of its timelines.
//!
//! World Anvil doesn't publish the export's shape. This reads the articles as its public API gives
//! them, which is what the exporter saves, and the older shape with `sections` and `relations`. Each
//! JSON file is taken for what it says it is (`entityClass`, `templateType`), wherever it lies.
//! Nothing is dropped quietly: what has no field in the vault goes in the note's text.
//!
//! What the author alone sees there stays hidden here: a private or draft article gets
//! `publish: false`, and secrets, the scrapbook and author's notes go "Behind the screen".

mod bbcode;
mod kinds;

use std::collections::{HashMap, HashSet};

use lorewright_core::vault::{Target, name_problem};
use lorewright_core::{Schema, Vault};
use lorewright_plugin::{ImportCx, Imported};
use lorewright_source::Source;
use serde_json::{Map, Value};

use crate::yes;
use bbcode::Converter;

type Object = Map<String, Value>;

pub fn import_worldanvil(cx: &ImportCx) -> Result<Vec<Imported>, String> {
    let fallback = cx
        .options
        .get("trait")
        .map(|t| t.trim())
        .filter(|t| !t.is_empty());
    if let (Some(t), Some(s)) = (fallback, cx.schema)
        && !s.traits.contains_key(t)
    {
        return Err(format!("the vault has no trait '{t}'"));
    }
    let things = read(cx)?;
    from_things(things, cx.vault, cx.schema, fallback, yes(cx.options, "flat"))
}

/// Everything in the export's JSON files. One that lists many things gives each.
fn read(cx: &ImportCx) -> Result<Vec<Object>, String> {
    let source = Source::open(cx.source)?;
    let mut out = Vec::new();
    for name in source.names().filter(|n| n.to_lowercase().ends_with(".json")) {
        let value = serde_json::from_str(&source.text(name)?).map_err(|e| format!("{name}: {e}"))?;
        match value {
            Value::Object(o) => out.push(o),
            Value::Array(list) => out.extend(list.into_iter().filter_map(|v| match v {
                Value::Object(o) => Some(o),
                _ => None,
            })),
            _ => {}
        }
    }
    Ok(out)
}

/// What the notes' texts look things up in.
#[derive(Default)]
struct World {
    /// Id of a thing that becomes a note -> its place in `names`.
    notes: HashMap<String, usize>,
    names: Vec<String>,
    /// Id of a thing that doesn't (a timeline, a map) -> its title.
    titles: HashMap<String, String>,
    /// Picture id -> its title and web address.
    pictures: HashMap<String, (String, String)>,
    /// Secret id -> its title and text.
    secrets: HashMap<String, (String, String)>,
}

impl World {
    /// A link to the thing with this id, saying `words`; only the words when it isn't a note.
    fn link(&self, id: &str, words: &str) -> String {
        let words = words.replace(['[', ']', '|'], " ").replace('\n', " ");
        let words = words.trim();
        let id = id.trim().to_lowercase();
        match self.notes.get(&id) {
            Some(&i) if words.is_empty() || words == self.names[i] => format!("[[{}]]", self.names[i]),
            Some(&i) => format!("[[{}|{words}]]", self.names[i]),
            None if words.is_empty() => self.titles.get(&id).cloned().unwrap_or_default(),
            None => words.to_string(),
        }
    }

    /// The picture with this id, from World Anvil's own address: the export doesn't hold the files.
    fn picture(&self, id: &str) -> String {
        match self.pictures.get(id.trim()) {
            Some((title, url)) => format!("\n\n{}\n\n", shown(title, url)),
            None => String::new(),
        }
    }
}

fn shown(title: &str, url: &str) -> String {
    let title = title.replace(['[', ']', '|', '\n'], " ");
    format!("![{}]({})", title.trim(), bbcode::address(url))
}

/// One value of a field: another imported note, or words.
#[derive(Clone, PartialEq)]
enum Val {
    Note(usize),
    Words(String),
}

/// A note in the making.
struct Draft {
    title: String,
    /// What it is on World Anvil, for a name shared by two.
    what: String,
    traits: Vec<String>,
    folder: String,
    fields: Vec<(String, Vec<Val>)>,
    /// Short facts with no field of their own: a label, and words or links.
    details: Vec<(String, Vec<Val>)>,
    aliases: Vec<String>,
    from: Object,
}

impl Draft {
    fn set(&mut self, field: &str, words: impl Into<String>) {
        self.fields.push((field.into(), vec![Val::Words(words.into())]));
    }

    fn field(&mut self, field: &str) -> &mut Vec<Val> {
        let i = match self.fields.iter().position(|(f, _)| f == field) {
            Some(i) => i,
            None => {
                self.fields.push((field.into(), Vec::new()));
                self.fields.len() - 1
            }
        };
        &mut self.fields[i].1
    }

    fn links(&self, field: &str) -> Vec<usize> {
        let of = self.fields.iter().filter(|(f, _)| f == field);
        of.flat_map(|(_, v)| v)
            .filter_map(|v| match v {
                Val::Note(i) => Some(*i),
                Val::Words(_) => None,
            })
            .collect()
    }

    fn detail(&mut self, label: String, values: Vec<Val>) {
        if !values.is_empty() {
            self.details.push((label, values));
        }
    }
}

fn from_things(
    things: Vec<Object>,
    vault: &Vault,
    schema: Option<&Schema>,
    fallback: Option<&str>,
    flat: bool,
) -> Result<Vec<Imported>, String> {
    let mut world = World::default();
    let mut drafts: Vec<Draft> = Vec::new();
    let mut folders: HashMap<String, (String, String)> = HashMap::new(); // category -> title, parent
    let mut attached: HashMap<String, Vec<String>> = HashMap::new(); // article -> its secrets
    let mut loose: Vec<(String, String, String)> = Vec::new(); // secrets of no article
    let mut seen = HashSet::new();
    let mut articles = 0;
    // A thing can be listed in one file and told in full in another: the fuller one is taken.
    let mut things = things;
    things.sort_by_key(|t| std::cmp::Reverse(t.values().filter(|v| !v.is_null()).count()));
    let mut things: Vec<Object> = things
        .into_iter()
        .filter(|t| {
            let id = id_of(t);
            id.is_empty() || seen.insert((words(t, "entityClass").to_lowercase(), id))
        })
        .collect();
    things.sort_by_cached_key(|t| (words(t, "title").to_lowercase(), id_of(t)));

    for thing in things {
        let (id, title) = (id_of(&thing), words(&thing, "title"));
        let class = words(&thing, "entityClass").to_lowercase();
        let template = first_words(&thing, &["templateType", "template"]).to_lowercase();
        let what = match class.as_str() {
            "image" => {
                let url = words(&thing, "url");
                if url.starts_with("http") {
                    world.pictures.insert(id, (title, url));
                }
                continue;
            }
            "secret" => {
                let on = thing.get("article").and_then(Value::as_object).map(id_of);
                match on.filter(|a| !a.is_empty()) {
                    Some(article) => attached.entry(article).or_default().push(id.clone()),
                    None => loose.push((id.clone(), title.clone(), words(&thing, "content"))),
                }
                world.secrets.insert(id, (title, words(&thing, "content")));
                continue;
            }
            "category" => {
                let parent = thing.get("parent").and_then(Value::as_object).map(id_of);
                folders.insert(id.clone(), (title.clone(), parent.unwrap_or_default()));
                let told = [
                    "description",
                    "custom1",
                    "custom2",
                    "custom3",
                    "custom4",
                    "custom5",
                ];
                if told.iter().all(|k| words(&thing, k).is_empty()) {
                    world.titles.insert(id, title);
                    continue;
                }
                "category"
            }
            "history" => "history",
            _ if !template.is_empty() => template.as_str(),
            _ if kinds::is_template(&class) => class.as_str(),
            // The world itself, a map, a timeline, a block...
            _ => {
                world.titles.insert(id, title);
                continue;
            }
        };
        if !matches!(what, "category" | "history") {
            articles += 1;
        }
        let kind = kinds::of(what, &type_of(&thing));
        // Where nothing in the vault fits, the note says nothing of what it is.
        let chosen = match schema {
            None => kind.traits.first().copied(),
            Some(s) => (kind.traits.iter().copied().find(|t| s.traits.contains_key(*t)))
                .or(fallback)
                .or_else(|| any_trait(s)),
        };
        let mut d = Draft {
            title: if title.is_empty() {
                format!("Untitled {what}")
            } else {
                title
            },
            what: kind.name.to_lowercase(),
            traits: chosen.map(str::to_string).into_iter().collect(),
            folder: String::new(),
            fields: Vec::new(),
            details: Vec::new(),
            aliases: Vec::new(),
            from: thing,
        };
        for (field, value) in kind.says {
            if let Some(v) = accepted(schema, &d.traits, field, value) {
                d.set(field, v);
            }
        }
        world.notes.insert(id, drafts.len());
        drafts.push(d);
    }
    if articles == 0 {
        return Err("no World Anvil articles there: give a world export in JSON, zipped or not (its HTML pages can't be read)".into());
    }

    name_all(&mut drafts, &mut world);
    // Secrets of no article that no text tells either have a note each.
    let texts: String = drafts
        .iter()
        .map(|d| Value::Object(d.from.clone()).to_string().to_lowercase())
        .collect();
    loose.retain(|(id, ..)| {
        !texts.contains(&format!("[secret:{id}")) && !texts.contains(&format!("\"{id}\""))
    });

    for i in 0..drafts.len() {
        let folder = if flat {
            String::new()
        } else {
            folder_of(&drafts[i], &folders)
        };
        drafts[i].folder = folder;
        fill(i, &mut drafts, &world, schema);
    }
    if let Some(s) = schema {
        both_ways(&mut drafts, s);
    }
    let taken: HashSet<String> = world.names.iter().map(|n| n.to_lowercase()).collect();
    let mut other_names = HashSet::new();
    let mut out = Vec::new();
    for (i, d) in drafts.iter_mut().enumerate() {
        // A second name mustn't be another note's.
        let aliases = std::mem::take(&mut d.aliases);
        let (good, bad): (Vec<_>, Vec<_>) = aliases.into_iter().partition(|a| {
            let theirs = match vault.resolve(a) {
                Some(Target::Note(n)) => !vault.notes[n].stem.eq_ignore_ascii_case(&world.names[i]),
                other => other.is_some(),
            };
            !theirs && !taken.contains(&a.to_lowercase()) && other_names.insert(a.to_lowercase())
        });
        d.detail("Also called".into(), bad.into_iter().map(Val::Words).collect());
        if !good.is_empty() {
            *d.field("aliases") = good.into_iter().map(Val::Words).collect();
        }
        let id = id_of(&d.from);
        let secrets = attached.get(&id).cloned().unwrap_or_default();
        out.push(write(i, d, &world, &secrets));
    }
    for (_, title, text) in loose {
        let mut to = Converter::new(&world);
        let body = to.text(&text, 1);
        let mut n = Imported::new(free_name(&format!("{} (secret)", clean(&title)), "", |n| {
            taken.contains(n) || out.iter().any(|o: &Imported| o.name.to_lowercase() == n)
        }));
        n.traits = match schema {
            None => vec!["essay".into()],
            Some(s) => fallback
                .or_else(|| any_trait(s))
                .map(str::to_string)
                .into_iter()
                .collect(),
        };
        n.fields = vec![("publish".into(), vec!["false".into()])];
        n.body = with_hidden(body, to.hidden);
        out.push(n);
    }
    Ok(out)
}

/// The vault's trait for a note that is only a text.
fn any_trait(s: &Schema) -> Option<&'static str> {
    ["essay", "page", "note"]
        .into_iter()
        .find(|t| s.traits.contains_key(*t))
}

fn id_of(o: &Object) -> String {
    match o.get("id") {
        Some(Value::String(s)) => s.trim().to_lowercase(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

/// A key's text, trimmed; empty when it has none.
fn words(o: &Object, key: &str) -> String {
    match o.get(key) {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

fn first_words(o: &Object, keys: &[&str]) -> String {
    keys.iter()
        .map(|k| words(o, k))
        .find(|w| !w.is_empty())
        .unwrap_or_default()
}

/// What the article says it is a kind of: a village, a forest, a guild.
fn type_of(o: &Object) -> String {
    match o.get("type") {
        Some(Value::Object(t)) => words(t, "title"),
        _ => words(o, "type"),
    }
}

/// A title as a note can be named.
fn clean(title: &str) -> String {
    let mut out = String::new();
    for c in title.chars() {
        match c {
            '’' | '‘' | 'ʼ' | '“' | '”' | '"' => out.push('\''),
            ':' => out.push_str(" - "),
            '/' | '\\' | '|' => out.push('-'),
            '*' | '?' | '<' | '>' | '#' | '^' => {}
            '[' => out.push('('),
            ']' => out.push(')'),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    let words = out.split_whitespace().collect::<Vec<_>>().join(" ");
    // File systems hold 255 bytes of name; a note that long isn't a name either.
    let mut end = words.len().min(150);
    while !words.is_char_boundary(end) {
        end -= 1;
    }
    let name = words[..end].trim_matches(|c: char| c == '.' || c.is_whitespace());
    let name = if name.is_empty() { "Untitled" } else { name };
    match name_problem(name) {
        None => name.to_string(),
        Some(_) => format!("The {name}"),
    }
}

/// `name`, or with what it is, or with a number, so that no other note has it.
fn free_name(name: &str, what: &str, taken: impl Fn(&str) -> bool) -> String {
    let with_what = (!what.is_empty()).then(|| format!("{name} ({what})"));
    let numbered = (2..).map(|n| format!("{name} ({n})"));
    std::iter::once(name.to_string())
        .chain(with_what)
        .chain(numbered)
        .find(|n| !taken(&n.to_lowercase()))
        .unwrap_or_default()
}

/// Name every note: its title, made fit for a file and unlike any other's. Articles choose first.
fn name_all(drafts: &mut [Draft], world: &mut World) {
    world.names = vec![String::new(); drafts.len()];
    let mut taken = HashSet::new();
    let mut order: Vec<usize> = (0..drafts.len()).collect();
    order.sort_by_key(|&i| matches!(drafts[i].what.as_str(), "timeline event" | "category"));
    for i in order {
        let d = &mut drafts[i];
        let name = free_name(&clean(&d.title), &d.what, |n| taken.contains(n));
        taken.insert(name.to_lowercase());
        // The title as written still finds it, unless only its quote marks changed.
        let straight = d.title.replace(['’', '‘', 'ʼ'], "'");
        if name != straight && clean(&d.title) == name && !d.title.contains(['[', ']', '|']) {
            d.aliases.push(d.title.clone());
        }
        world.names[i] = name;
    }
}

/// The folder a note goes in: its category, inside that one's own.
fn folder_of(d: &Draft, folders: &HashMap<String, (String, String)>) -> String {
    // A category's own note goes in the folder it is.
    let of = match d.what.as_str() {
        "category" => Some(&d.from),
        _ => d.from.get("category").and_then(Value::as_object),
    };
    let Some(category) = of else { return String::new() };
    let mut path = Vec::new();
    let (mut id, mut title) = (id_of(category), words(category, "title"));
    let mut seen = HashSet::new();
    while seen.insert(id.clone()) && path.len() < 12 {
        let known = folders.get(&id);
        if let Some((t, _)) = known {
            title = t.clone();
        }
        if !title.is_empty() {
            path.push(clean(&title));
        }
        match known {
            Some((_, up)) if !up.is_empty() => (id, title) = (up.clone(), String::new()),
            _ => break,
        }
    }
    path.reverse();
    path.join("/")
}

/// `value` as `field` takes it on a note with these traits: `None` if there is no such field, or it
/// has a list of values without this one.
fn accepted(schema: Option<&Schema>, traits: &[String], field: &str, value: &str) -> Option<String> {
    let f = schema?.field_or_common(traits, field)?;
    if f.kind.contains("link") {
        return None;
    }
    if f.values.is_empty() {
        return Some(value.to_string());
    }
    f.values
        .iter()
        .find(|v| v.eq_ignore_ascii_case(value.trim()))
        .cloned()
}

/// The things a value names: articles by their place, others by title.
fn values(v: &Value, world: &World) -> Vec<Val> {
    match v {
        Value::Array(list) => {
            let mut out: Vec<Val> = Vec::new();
            for v in list.iter().flat_map(|v| values(v, world)) {
                if !out.contains(&v) {
                    out.push(v);
                }
            }
            out
        }
        Value::Object(o) => match world.notes.get(&id_of(o)) {
            Some(&i) if !id_of(o).is_empty() => vec![Val::Note(i)],
            _ => Some(words(o, "title"))
                .filter(|t| !t.is_empty())
                .map(Val::Words)
                .into_iter()
                .collect(),
        },
        Value::String(s) if !s.trim().is_empty() => vec![Val::Words(s.trim().to_string())],
        Value::Number(n) => vec![Val::Words(n.to_string())],
        _ => Vec::new(),
    }
}

/// Fill a note's fields from the article's, as far as the vault has fields for them. What finds no
/// field is kept in its details; long texts are left to [`write`].
fn fill(i: usize, drafts: &mut [Draft], world: &World, schema: Option<&Schema>) {
    let from = flattened(&drafts[i].from);
    let kinds: Vec<Vec<String>> = drafts.iter().map(|d| d.traits.clone()).collect();
    let d = &mut drafts[i];

    let has = |k: &str| schema.is_none_or(|s| s.field_or_common(&d.traits, k).is_some());
    let mut own: Vec<(String, Vec<Val>)> = Vec::new();
    let mut say = |k: &str, v: Vec<String>| own.push((k.into(), v.into_iter().map(Val::Words).collect()));
    let state = words(&from, "state").to_lowercase();
    let article = !matches!(d.what.as_str(), "timeline event" | "category");
    let groups = from
        .get("subscribergroups")
        .and_then(Value::as_array)
        .is_some_and(|g| !g.is_empty());
    let draft = from.get("isDraft") == Some(&Value::Bool(true));
    // An article that doesn't say it is public may not be.
    if (article && state != "public") || state == "private" || groups || draft {
        say("publish", vec!["false".into()]);
    }
    let tags = tags(&words(&from, "tags"));
    if !tags.is_empty() {
        say("tags", tags);
    }
    if has("status") {
        say("status", vec!["draft".into()]);
    }
    // `updated` is the day of the import, as for any change here.
    if let Some(day) = from.get("creationDate").and_then(day).filter(|_| has("created")) {
        say("created", vec![day]);
    }
    d.fields.append(&mut own);

    let mut dated = Vec::new();
    for (key, value) in &from {
        let shelf = d.what == "category" && matches!(key.as_str(), "parent" | "children");
        if shelf || kinds::skipped(key) || kinds::hidden(key) {
            continue;
        }
        if matches!(
            key.as_str(),
            "alternativename" | "alternativeNames" | "alternativeTitle" | "nickname"
        ) {
            let names = words(&from, key);
            let fit = |n: &&str| !n.is_empty() && n.len() < 80 && !n.contains(['[', ']', '|', '\n']);
            let names = names.split([',', ';']).map(str::trim).filter(fit);
            let names: Vec<String> = names.map(str::to_string).collect();
            d.aliases.extend(names);
            continue;
        }
        let long = value.as_str().is_some_and(|s| !kinds::short(s));
        if long || picture_of(value).is_some() {
            continue; // `write` puts it in the text
        }
        if key == "isExtinct" {
            if value == &Value::Bool(true) {
                d.detail("Extinct".into(), vec![Val::Words("yes".into())]);
            }
            continue;
        }
        let what = match value {
            // A real day, beside the one written in the world's own dating.
            Value::Object(o) if o.contains_key("date") => {
                dated.push((key.clone(), day(value)));
                continue;
            }
            v => values(v, world),
        };
        let mut left: Vec<Val> = what.into_iter().filter(|v| *v != Val::Note(i)).collect();
        if let Some(s) = schema {
            for field in kinds::fields(key) {
                left = place(d, s, &kinds, field, left);
            }
        }
        d.detail(kinds::label(key), left);
    }
    for (key, day) in dated {
        if let Some(day) = day.filter(|_| key.starts_with("dateOf")) {
            d.detail(kinds::label(&key["dateOf".len()..]), vec![Val::Words(day)]);
        }
    }
    if d.what == "timeline event" {
        when(d, &from, schema);
    }
}

/// Put what `field` can take in it, and give back the rest.
fn place(d: &mut Draft, s: &Schema, kinds: &[Vec<String>], field: &str, left: Vec<Val>) -> Vec<Val> {
    if left.is_empty() {
        return left;
    }
    let Some(f) = s.field(&d.traits, field) else {
        return left;
    };
    let list = f.kind.starts_with("list");
    if !list && (left.len() > 1 || !d.field(field).is_empty()) {
        return left;
    }
    let every = s.link_targets();
    let mut rest = Vec::new();
    for v in left {
        let fits = match &v {
            // The checker goes by every trait's say on a field of this name.
            Val::Note(j) => {
                let is = |t: &String| kinds[*j].contains(t);
                f.to.is_empty() || (f.to.iter().any(is) && every.get(field).is_none_or(|e| e.iter().any(is)))
            }
            Val::Words(w) => !f.kind.contains("link") && accepted(Some(s), &d.traits, field, w).is_some(),
        };
        if !fits {
            rest.push(v);
            continue;
        }
        let v = match v {
            Val::Words(w) => Val::Words(accepted(Some(s), &d.traits, field, &w).unwrap_or(w)),
            v => v,
        };
        let there = d.field(field);
        if !there.contains(&v) {
            there.push(v);
        }
    }
    rest
}

/// A timeline entry's date: its year in `date`, its end in `end`, and the month and day in words,
/// since only a calendar could name them.
fn when(d: &mut Draft, from: &Object, schema: Option<&Schema>) {
    for (field, label, keys) in [
        ("date", "Began", ["year", "month", "day"]),
        ("end", "Ended", ["endingYear", "endingMonth", "endingDay"]),
    ] {
        let [year, month, day] = keys.map(|k| words(from, k));
        let has = schema.is_none_or(|s| s.field(&d.traits, field).is_some());
        if !year.is_empty() && has {
            d.set(field, year.clone());
        }
        let finer = [("year", &year), ("month", &month), ("day", &day)];
        if !month.is_empty() || !day.is_empty() || (!year.is_empty() && !has) {
            let said: Vec<String> = finer
                .iter()
                .filter(|(_, v)| !v.is_empty())
                .map(|(k, v)| format!("{k} {v}"))
                .collect();
            d.detail(label.into(), vec![Val::Words(said.join(", "))]);
        }
    }
}

/// The article with the older export's `sections` and `relations` among its own keys.
fn flattened(from: &Object) -> Object {
    let mut out = from.clone();
    for (group, inside) in [("sections", "content"), ("relations", "items")] {
        let Some(Value::Object(parts)) = out.remove(group) else {
            continue;
        };
        for (key, part) in parts {
            if let Some(v) = part.get(inside).filter(|v| !v.is_null()) {
                out.entry(key).or_insert_with(|| v.clone());
            }
        }
    }
    out
}

/// `2026-01-10` of `{"date": "2026-01-10 08:15:00.000000", ...}`.
fn day(v: &Value) -> Option<String> {
    let date = v.get("date")?.as_str()?.get(..10)?;
    let fits = date.bytes().enumerate().all(|(i, b)| {
        if matches!(i, 4 | 7) {
            b == b'-'
        } else {
            b.is_ascii_digit()
        }
    });
    fits.then(|| date.to_string())
}

fn tags(raw: &str) -> Vec<String> {
    let parts: Vec<&str> = if raw.contains(',') {
        raw.split(',').collect()
    } else {
        raw.split('#').collect()
    };
    let mut out: Vec<String> = Vec::new();
    for t in parts {
        let t = t.split_whitespace().collect::<Vec<_>>().join("-");
        let t: String = t
            .chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '/'))
            .collect();
        if !t.is_empty() && !out.contains(&t) {
            out.push(t);
        }
    }
    out
}

/// The title and address of a picture held in the article itself (its cover, its portrait).
fn picture_of(v: &Value) -> Option<(String, String)> {
    let o = v.as_object()?;
    let url = words(o, "url");
    let picture = words(o, "entityClass").eq_ignore_ascii_case("image");
    picture.then_some((words(o, "title"), url))
}

/// Links the vault keeps on both sides, on both sides. World Anvil gives most of them on one. A
/// link the other side has no room for moves to the note's details.
fn both_ways(drafts: &mut [Draft], schema: &Schema) {
    let relations = schema.two_way();
    let single = |t: &str, f: &str| {
        let f = schema.traits.get(t).and_then(|t| t.fields.get(f));
        !f.is_some_and(|f| f.kind.starts_with("list"))
    };
    // Each round can only add what a round before made needed, so a few settle it.
    for _ in 0..8 {
        let mut changed = false;
        for r in &relations {
            let ends = [
                (&r.child, &r.child_field, &r.parent, &r.parent_field),
                (&r.parent, &r.parent_field, &r.child, &r.child_field),
            ];
            for (here, field, there, back) in ends {
                for i in 0..drafts.len() {
                    if !drafts[i].traits.contains(here) {
                        continue;
                    }
                    for j in drafts[i].links(field) {
                        if !drafts[j].traits.contains(there) || drafts[j].links(back).contains(&i) {
                            continue;
                        }
                        changed = true;
                        if single(there, back) && !drafts[j].field(back).is_empty() {
                            drafts[i].field(field).retain(|v| *v != Val::Note(j));
                            let label = kinds::label(field);
                            drafts[i].detail(label, vec![Val::Note(j)]);
                        } else {
                            drafts[j].field(back).push(Val::Note(i));
                        }
                    }
                }
            }
        }
        if !changed {
            return;
        }
    }
}

/// Whether the article's own text shows this picture.
fn told_in(texts: &str, picture: &str) -> bool {
    !picture.is_empty()
        && [']', '|']
            .iter()
            .any(|end| texts.contains(&format!("[img:{picture}{end}")))
}

/// The finished note: its fields, and its text put together.
fn write(i: usize, d: &Draft, world: &World, secrets: &[String]) -> Imported {
    let from = flattened(&d.from);
    let mut to = Converter::new(world);
    let mut parts: Vec<String> = Vec::new();

    let texts = Value::Object(from.clone()).to_string();
    let mut urls = HashSet::new();
    for key in ["cover", "portrait", "flag"] {
        if let Some((title, url)) = from.get(key).and_then(picture_of)
            && url.starts_with("http")
            && urls.insert(url.clone())
            && !told_in(&texts, &id_of(from[key].as_object().unwrap_or(&Object::new())))
        {
            parts.push(shown(&title, &url));
        }
    }
    let excerpt = to.text(&first_words(&from, &["subheading", "excerpt"]), 1);
    if !excerpt.is_empty() {
        parts.push(format!("*{}*", excerpt.replace('*', "").replace('\n', " ")));
    }
    for key in ["content", "fullcontent", "description"] {
        parts.push(to.text(&words(&from, key), 1));
    }
    for (key, value) in &from {
        let Some(text) = value.as_str() else { continue };
        let opening = matches!(
            key.as_str(),
            "content" | "fullcontent" | "description" | "excerpt" | "subheading"
        );
        if opening || kinds::short(text) || kinds::skipped(key) || kinds::hidden(key) {
            continue;
        }
        let md = to.text(text, 2);
        if !md.is_empty() {
            parts.push(format!("## {}\n\n{md}", kinds::label(key)));
        }
    }
    let details: Vec<String> = d
        .details
        .iter()
        .map(|(label, values)| {
            let said = values.iter().map(|v| match v {
                Val::Note(j) => format!("[[{}]]", world.names[*j]),
                Val::Words(w) => to.text(w, 2).replace('\n', " "),
            });
            format!("- **{label}:** {}", said.collect::<Vec<_>>().join(", "))
        })
        .collect();
    if !details.is_empty() {
        parts.push(format!("## Details\n\n{}", details.join("\n")));
    }
    for (key, value) in from.iter().filter(|(k, _)| kinds::hidden(k) && *k != "secrets") {
        let text = value
            .as_str()
            .map(str::to_string)
            .or_else(|| value.as_number().map(|n| n.to_string()));
        if let Some(text) = text {
            to.hide(&kinds::label(key), &text);
        }
    }
    let listed = from
        .get("secrets")
        .and_then(Value::as_array)
        .into_iter()
        .flatten();
    let listed: Vec<String> = listed.filter_map(Value::as_object).map(id_of).collect();
    for id in listed.iter().chain(secrets) {
        to.secret(id);
    }

    parts.retain(|p| !p.is_empty());
    let mut out = Imported::new(&world.names[i]);
    out.traits = d.traits.clone();
    out.folder = d.folder.clone();
    let value = |v: &Val| match v {
        Val::Note(j) => format!("[[{}]]", world.names[*j]),
        Val::Words(w) => w.clone(),
    };
    let filled = d.fields.iter().filter(|(_, v)| !v.is_empty());
    out.fields = filled
        .map(|(k, v)| (k.clone(), v.iter().map(value).collect()))
        .collect();
    out.body = with_hidden(parts.join("\n\n"), to.hidden);
    if out.body.is_empty() {
        out.fields.retain(|(k, _)| k != "status"); // a name only: a stub, as every new note is
    }
    out
}

/// The text, then what is hidden from everyone but the author, last: nothing may come after it.
fn with_hidden(body: String, hidden: Vec<String>) -> String {
    if hidden.is_empty() {
        return if body.is_empty() {
            body
        } else {
            format!("{body}\n")
        };
    }
    let gap = if body.is_empty() { "" } else { "\n\n" };
    format!("{body}{gap}## Behind the screen\n\n{}\n", hidden.join("\n\n"))
}

#[cfg(test)]
mod tests;
