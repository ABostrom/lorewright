//! The `kanka` importer: a campaign as Kanka exports it to JSON, the zip or the folder it unpacks to.
//!
//! The zip has `campaign.json`, a folder for each kind of entry (`characters/edda-vey_12.json`), names
//! for the kinds in `settings/`, and the pictures in `gallery/`. An entry's file holds what its kind
//! has (a character's traits, a quest's elements) and, under `entity`, what every entry has: its text,
//! posts, attributes, relations. Two counts of ids are in use: an entity's own, for mentions,
//! relations and parents, and one within its kind, for a character's families or an entry's locations.
//!
//! What a vault's traits have a field for becomes that field. The rest is written out in the note, so
//! nothing is guessed at and nothing is lost. What Kanka keeps from its players goes under
//! "Behind the screen" at the end of the note, and an entry that is private is `publish: false`.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::LazyLock;

use lorewright_core::types::{Field, TwoWay};
use lorewright_core::vault::name_problem;
use lorewright_plugin::{ImportCx, Imported, Picture};
use lorewright_source::html::{self, Element};
use lorewright_source::{Source, is_zip};
use regex::{Captures, Regex};
use serde_json::Value;

use crate::yes;

/// The kinds of entry Kanka has, by the folder they are exported to: the word for one, and the traits
/// it may be here, best first. Their order settles who keeps a name that two entries share.
const KINDS: &[(&str, &str, &[&str])] = &[
    ("characters", "character", &["character", "person", "npc"]),
    ("locations", "location", &["location", "place"]),
    (
        "organisations",
        "organisation",
        &["organisation", "organization", "faction"],
    ),
    ("families", "family", &["house", "family", "clan"]),
    ("races", "race", &["race", "species", "ancestry"]),
    ("creatures", "creature", &["creature", "monster"]),
    ("items", "item", &["item", "object"]),
    ("events", "event", &["event"]),
    ("quests", "quest", &["quest"]),
    ("journals", "journal", &["journal"]),
    ("notes", "note", &["note"]),
    ("abilities", "ability", &["ability"]),
    ("maps", "map", &["map"]),
    ("timelines", "timeline", &["timeline"]),
    ("calendars", "calendar", &["calendar"]),
    ("tags", "tag", &["tag"]),
];

/// What a location's type says it is: words in it, and the trait for them. The first that fits wins.
const PLACES: &[(&str, &[&str])] = &[
    (
        "settlement",
        &[
            "city",
            "town",
            "village",
            "hamlet",
            "settlement",
            "capital",
            "metropolis",
        ],
    ),
    ("continent", &["continent"]),
    ("realm", &["realm", "plane", "dimension"]),
    (
        "region",
        &[
            "region", "kingdom", "province", "country", "duchy", "county", "empire", "barony",
        ],
    ),
    ("range", &["mountain", "mountains", "peak", "ridge"]),
    (
        "waterway",
        &["river", "lake", "sea", "ocean", "bay", "strait", "coast"],
    ),
    (
        "feature",
        &[
            "forest", "jungle", "desert", "swamp", "plains", "tundra", "glacier", "cavern", "reef", "volcano",
        ],
    ),
    (
        "landmark",
        &[
            "building", "tavern", "inn", "temple", "shrine", "dungeon", "ruin", "ruins", "castle", "tower",
            "fortress", "keep", "district", "shop", "landmark", "tomb",
        ],
    ),
];

/// The statuses Kanka has built in, by number: the kind they are for, and the word.
const STATUSES: &[(i64, &str, &str)] = &[
    (1, "characters", "alive"),
    (2, "characters", "missing"),
    (3, "characters", "dead"),
    (4, "creatures", "dead"),
    (5, "creatures", "extinct"),
    (6, "locations", "destroyed"),
    (7, "races", "extinct"),
    (8, "quests", "not started"),
    (9, "quests", "ongoing"),
    (10, "quests", "completed"),
    (11, "quests", "abandoned"),
    (12, "families", "extinct"),
    (13, "organisations", "defunct"),
    (14, "items", "owned"),
    (15, "items", "lost"),
    (16, "items", "destroyed"),
];

/// One entry of the campaign, and the note it is becoming.
struct Entry {
    /// The folder it came from.
    module: String,
    data: Value,
    id: i64,
    /// Its id within its kind.
    child: i64,
    /// What Kanka calls it, and its note's name.
    shown: String,
    name: String,
    private: bool,
    note: Imported,
    details: Vec<String>,
    /// Its text after the details, a section each: heading and Markdown.
    sections: Vec<(String, String)>,
    /// What only the GM may read: lines, and sections.
    secret_details: Vec<String>,
    secret_sections: Vec<(String, String)>,
}

impl Entry {
    fn entity(&self) -> &Value {
        &self.data["entity"]
    }

    fn detail(&mut self, secret: bool, line: String) {
        match secret {
            true => self.secret_details.push(line),
            false => self.details.push(line),
        }
    }

    fn section(&mut self, secret: bool, heading: &str, text: String) {
        if !text.trim().is_empty() {
            let to = match secret {
                true => &mut self.secret_sections,
                false => &mut self.sections,
            };
            to.push((heading.to_string(), text));
        }
    }

    fn field(&self, name: &str) -> Option<&Vec<String>> {
        self.note.fields.iter().find(|(f, _)| f == name).map(|(_, v)| v)
    }

    fn add(&mut self, field: &str, value: String) {
        match self.note.fields.iter_mut().find(|(f, _)| f == field) {
            Some((_, v)) if v.contains(&value) => {}
            Some((_, v)) => v.push(value),
            None => self.note.fields.push((field.to_string(), vec![value])),
        }
    }
}

struct Campaign<'a> {
    cx: &'a ImportCx<'a>,
    source: Source,
    /// The folder in the source that holds `campaign.json`, with its `/`.
    base: String,
    entries: Vec<Entry>,
    by_id: HashMap<i64, usize>,
    by_child: HashMap<(String, i64), usize>,
    /// Posts by id: whose they are, their names, and whether they are secret.
    posts: HashMap<i64, (usize, String, bool)>,
    /// Attributes by id: their value, and whether they are secret.
    attributes: HashMap<i64, (String, bool)>,
    /// The vault's own kinds: one of them as a word, by number.
    custom: HashMap<i64, (String, String)>,
    /// The statuses of those kinds.
    statuses: HashMap<i64, String>,
    two_way: Vec<TwoWay>,
    gallery: Gallery,
}

pub fn import_kanka(cx: &ImportCx) -> Result<Vec<Imported>, String> {
    let source = Source::open(cx.source)?;
    let base = base(&source)?;
    let mut c = Campaign::read(cx, source, base)?;
    c.name_notes();
    for i in 0..c.entries.len() {
        c.traits(i);
    }
    for i in 0..c.entries.len() {
        c.what_it_is(i);
        c.links(i);
        c.writing(i);
        c.kind_of_its_own(i);
        c.belongings(i);
    }
    Ok(c.notes())
}

/// The folder `campaign.json` is in. What people are likely to have instead is told by name.
fn base(source: &Source) -> Result<String, String> {
    let at = |file: &str| {
        let whole = |n: &&str| *n == file || n.ends_with(&format!("/{file}"));
        let found = source.names().filter(whole).min_by_key(|n| n.len())?;
        Some(found[..found.len() - file.len()].to_string())
    };
    if let Some(base) = at("campaign.json") {
        return Ok(base);
    }
    if at("campaign.md").is_some() {
        return Err(String::from(
            "This is Kanka's Markdown export, which leaves out what is private and how entries \
             are linked. In Kanka, export the campaign again as JSON",
        ));
    }
    let zip = source
        .names()
        .find(|n| n.ends_with(".zip") && source.read(n).is_ok_and(|b| is_zip(&b)));
    Err(match zip {
        Some(zip) => format!("No Kanka export here, but there is a zip in it: give {zip} itself"),
        None => "Not a Kanka export (no campaign.json in it)".into(),
    })
}

impl<'a> Campaign<'a> {
    fn read(cx: &'a ImportCx<'a>, source: Source, base: String) -> Result<Campaign<'a>, String> {
        let json = |name: &str| -> Result<Value, String> {
            serde_json::from_str(&source.text(name)?).map_err(|e| format!("{name}: {e}"))
        };
        let or_nothing = |name: &str| match source.has(&format!("{base}{name}")) {
            true => json(&format!("{base}{name}")),
            false => Ok(Value::Null),
        };
        let modules = or_nothing("settings/modules.json")?;
        let mut custom = HashMap::new();
        let mut statuses = HashMap::new();
        for m in list(&or_nothing("settings/custom-modules.json")?) {
            if let Some(id) = number(&m["id"]) {
                custom.insert(id, (words(&m["singular"]), words(&m["plural"])));
            }
            for s in list(&m["statuses"]) {
                let label = [words(&s["label"]), words(&s["key"]).replace('_', " ")];
                if let (Some(id), Some(l)) = (number(&s["id"]), label.into_iter().find(|l| !l.is_empty())) {
                    statuses.insert(id, l);
                }
            }
        }

        let mut entries = Vec::new();
        let mut gallery = Gallery::default();
        let names: Vec<String> = source.names().map(str::to_string).collect();
        for name in &names {
            let Some(rel) = name.strip_prefix(&base) else {
                continue;
            };
            let Some((module, file)) = rel.split_once('/') else {
                continue;
            };
            let ending = file.rsplit_once('.');
            if module == "gallery" {
                match ending {
                    Some((id, "json")) => {
                        gallery
                            .names
                            .insert(id.to_lowercase(), words(&json(name)?["name"]));
                    }
                    Some((id, _)) => {
                        gallery.files.insert(id.to_lowercase(), name.clone());
                    }
                    None => {}
                }
                continue;
            }
            if module == "settings" || file.contains('/') || ending.is_none_or(|(_, e)| e != "json") {
                continue;
            }
            let data = json(name)?;
            // A bookmark has no entry of its own, and neither has what later versions may add.
            let Some(id) = number(&data["entity"]["id"]) else {
                continue;
            };
            let entity = &data["entity"];
            let shown = [words(&entity["name"]), words(&data["name"])];
            let folder = match number(&entity["type_id"]).and_then(|t| custom.get(&t)) {
                Some((_, plural)) if !plural.is_empty() => plural.clone(),
                _ => [words(&modules[module]["name_plural"]), capital(module)]
                    .into_iter()
                    .find(|n| !n.is_empty())
                    .unwrap_or_default(),
            };
            let mut note = Imported::new("");
            if !yes(cx.options, "flat") {
                note.folder = file_name(&folder);
            }
            entries.push(Entry {
                module: module.to_string(),
                id,
                child: number(&data["id"]).unwrap_or(id),
                shown: shown.into_iter().find(|n| !n.is_empty()).unwrap_or_default(),
                name: String::new(),
                private: flag(&entity["is_private"]) || flag(&data["is_private"]),
                note,
                details: Vec::new(),
                sections: Vec::new(),
                secret_details: Vec::new(),
                secret_sections: Vec::new(),
                data,
            });
        }
        let rank = |e: &Entry| KINDS.iter().position(|k| k.0 == e.module).unwrap_or(KINDS.len());
        entries.sort_by(|a, b| (rank(a), &a.module, a.id).cmp(&(rank(b), &b.module, b.id)));

        // The campaign's own text, as a note under its name.
        let about = json(&format!("{base}campaign.json"))?;
        let text = [&about["entry"], &about["description"]];
        let text = text.into_iter().find(|t| !words(t).is_empty());
        if let Some(text) = text {
            let mut entity = serde_json::Map::new();
            entity.insert("entry".into(), text.clone());
            entries.push(Entry {
                module: "campaign".into(),
                id: -1,
                child: -1,
                shown: words(&about["name"]),
                name: String::new(),
                private: false,
                note: Imported::new(""),
                details: Vec::new(),
                sections: Vec::new(),
                secret_details: Vec::new(),
                secret_sections: Vec::new(),
                data: serde_json::json!({ "entity": entity }),
            });
        }

        let mut c = Campaign {
            two_way: cx.schema.map(|s| s.two_way()).unwrap_or_default(),
            by_id: entries.iter().enumerate().map(|(i, e)| (e.id, i)).collect(),
            by_child: entries
                .iter()
                .enumerate()
                .map(|(i, e)| ((e.module.clone(), e.child), i))
                .collect(),
            posts: HashMap::new(),
            attributes: HashMap::new(),
            cx,
            source,
            base,
            entries,
            custom,
            statuses,
            gallery,
        };
        for (i, e) in c.entries.iter().enumerate() {
            for p in list(&e.entity()["posts"]) {
                if let Some(id) = number(&p["id"]) {
                    c.posts.insert(id, (i, words(&p["name"]), hidden(p)));
                }
            }
            let all = flag(&e.entity()["is_attributes_private"]);
            for a in list(&e.entity()["entityAttributes"]) {
                if let Some(id) = number(&a["id"]) {
                    let secret = all || e.private || hidden(a) || flag(&a["is_hidden"]);
                    c.attributes.insert(id, (words(&a["value"]), secret));
                }
            }
        }
        Ok(c)
    }

    /// The word for one entry of this kind: `family`, or what the campaign calls its own kinds.
    fn kind(&self, i: usize) -> String {
        let e = &self.entries[i];
        if let Some((_, one, _)) = KINDS.iter().find(|k| k.0 == e.module) {
            return one.to_string();
        }
        let own = number(&e.entity()["type_id"]).and_then(|t| self.custom.get(&t));
        own.map(|(one, _)| one.to_lowercase())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| e.module.replace('_', " "))
    }

    /// Give every entry a name a note can have, and no other entry has.
    fn name_notes(&mut self) {
        let mut taken = HashSet::new();
        for i in 0..self.entries.len() {
            let e = &self.entries[i];
            let mut plain = file_name(&e.shown);
            if name_problem(&plain).is_some() {
                plain = format!("{} {}", capital(&self.kind(i)), e.id);
            }
            let kind = capital(&file_name(&self.kind(i)));
            let mut name = plain.clone();
            let mut n = 1;
            while !taken.insert(name.to_lowercase()) {
                name = match n {
                    1 => format!("{plain} ({kind})"),
                    n => format!("{plain} ({kind} {n})"),
                };
                n += 1;
            }
            let e = &mut self.entries[i];
            if plain != e.shown && !e.shown.is_empty() {
                e.add("aliases", e.shown.clone());
            }
            e.note.name = name.clone();
            e.name = name;
        }
    }

    /// Settle what each note is: what the user said (`--opt item=artifact`), or the first of the
    /// likely traits that the vault has. With none of them it is a plain note.
    fn traits(&mut self, i: usize) {
        let kind = self.kind(i);
        let e = &self.entries[i];
        let known = |t: &str| self.cx.schema.is_none_or(|s| s.traits.contains_key(t));
        let said = self
            .cx
            .options
            .get(&kind)
            .or_else(|| self.cx.options.get(&e.module));
        let slug = kind.replace(' ', "-");
        let mut likely: Vec<&str> = Vec::new();
        if e.module == "locations" {
            let type_ = words(&e.entity()["type"]).to_lowercase();
            let of: Vec<&str> = type_.split(|c: char| !c.is_alphanumeric()).collect();
            likely.extend(
                PLACES
                    .iter()
                    .filter(|(_, w)| w.iter().any(|w| of.contains(w)))
                    .map(|p| p.0),
            );
        }
        match KINDS.iter().find(|k| k.0 == e.module) {
            Some((_, _, traits)) => likely.extend(*traits),
            None => likely.push(&slug),
        }
        let trait_ = match said {
            Some(t) => Some(t.as_str()).filter(|t| !t.is_empty()),
            None => likely.into_iter().find(|t| known(t)),
        };
        let traits = trait_.map(str::to_string).into_iter().collect();
        self.entries[i].note.traits = traits;
    }

    fn field_of(&self, i: usize, field: &str) -> Option<&Field> {
        let traits = &self.entries[i].note.traits;
        self.cx.schema?.field_or_common(traits, field)
    }

    /// Put `value` in the first of these fields the note has and can hold it in, one of a list of words
    /// where the field wants that. False when none can.
    fn put(&mut self, i: usize, fields: &[&str], value: &str) -> bool {
        let fits = |f: &&&str| {
            let Some(field) = self.field_of(i, f) else {
                return false;
            };
            self.entries[i].field(f).is_none()
                && match field.kind.as_str() {
                    "enum" => field.values.iter().any(|v| v == value),
                    "text" => true,
                    _ => false,
                }
        };
        let Some(field) = fields.iter().find(fits) else {
            return false;
        };
        let field = field.to_string();
        self.entries[i].add(&field, value.to_string());
        true
    }

    /// Link entry `i` to entry `to`: in the first of these fields that takes such a note, on both sides
    /// where the vault keeps the two in step, or else as a line of the details. What either side is
    /// keeping secret is a line behind the screen.
    fn link(&mut self, i: usize, to: usize, fields: &[&str], label: &str, secret: bool) {
        let secret = secret || (self.entries[to].private && !self.entries[i].private);
        if !secret
            && i != to
            && let Some(field) = fields.iter().find(|f| self.takes(i, f, to))
        {
            let there = format!("[[{}]]", self.entries[to].name);
            let here = format!("[[{}]]", self.entries[i].name);
            for back in self.backs(i, field, to) {
                self.entries[to].add(&back, here.clone());
            }
            self.entries[i].add(field, there);
            return;
        }
        let line = format!("**{label}:** {}", self.wikilink(to, None));
        self.entries[i].detail(secret, line);
    }

    /// The fields of `to` that must name `i` when `i`'s `field` names `to`.
    fn backs(&self, i: usize, field: &str, to: usize) -> Vec<String> {
        let (here, there) = (&self.entries[i].note.traits, &self.entries[to].note.traits);
        let mut out = Vec::new();
        for r in &self.two_way {
            if r.child_field == field && here.contains(&r.child) && there.contains(&r.parent) {
                out.push(r.parent_field.clone());
            }
            if r.parent_field == field && here.contains(&r.parent) && there.contains(&r.child) {
                out.push(r.child_field.clone());
            }
        }
        out
    }

    fn takes(&self, i: usize, field: &str, to: usize) -> bool {
        let Some(f) = self.field_of(i, field) else {
            return false;
        };
        // A public note mustn't name a private one, as its half of the link would.
        if self.entries[i].private != self.entries[to].private && !self.backs(i, field, to).is_empty() {
            return false;
        }
        let is = |t: &String| self.entries[to].note.traits.contains(t);
        let right_kind = f.kind.contains("link") && (f.to.is_empty() || f.to.iter().any(is));
        right_kind
            && self.can_hold(i, field, to)
            && self.backs(i, field, to).iter().all(|b| self.can_hold(to, b, i))
    }

    /// Whether `i`'s `field` has room for a link to `to`. A note the vault has already may be left as it
    /// is, so where the link is kept on both sides, that note must have its half.
    fn can_hold(&self, i: usize, field: &str, to: usize) -> bool {
        let vault = self.cx.vault;
        let e = &self.entries[i];
        let two_sided = !self.backs(i, field, to).is_empty();
        if two_sided
            && let Some(n) = vault
                .notes
                .iter()
                .position(|n| n.stem.eq_ignore_ascii_case(&e.name))
        {
            let to = &self.entries[to].name;
            let linked = vault.linked(n, field);
            return linked
                .iter()
                .any(|&l| vault.notes[l].stem.eq_ignore_ascii_case(to));
        }
        let many = self
            .field_of(i, field)
            .is_some_and(|f| f.kind.starts_with("list"));
        let same = |v: &Vec<String>| v.contains(&format!("[[{}]]", self.entries[to].name));
        many || e.field(field).is_none_or(same)
    }

    /// Its type, status, dates and whatever single words its kind has.
    fn what_it_is(&mut self, i: usize) {
        let e = &self.entries[i];
        let (module, private) = (e.module.clone(), e.private);
        let (data, entity) = (e.data.clone(), e.entity().clone());

        let type_ = words(&entity["type"]);
        if !type_.is_empty() {
            let lower = type_.to_lowercase();
            let is_trait = self.entries[i].note.traits.contains(&lower);
            // `Large Port City` is a city; only a type that is one word says all of it.
            let part = lower
                .split(|c: char| !c.is_alphanumeric())
                .find(|w| self.put(i, &["size", "kind"], w));
            if !is_trait && part.is_none_or(|p| p != lower) {
                self.detail(i, "Type", &type_);
            }
        }

        if let Some(status) = self.status(&module, &data) {
            let ours: &[&str] = match status.as_str() {
                "alive" => &["living", "alive"],
                "dead" => &["deceased", "dead"],
                s => &[s],
            };
            let fields = ["living_status", "life", "state"];
            if !ours.iter().any(|s| self.put(i, &fields, s)) && status != "alive" {
                self.detail(i, "Status", &capital(&status));
            }
        }

        for (key, label, fields) in [
            ("title", "Title", &[][..]),
            ("age", "Age", &["age"]),
            ("sex", "Gender", &["gender", "sex"]),
            ("pronouns", "Pronouns", &["pronouns"]),
            (
                "date",
                if module == "calendars" { "Today" } else { "Date" },
                &["date"],
            ),
            ("price", "Price", &["price", "value"]),
            ("size", "Size", &[]),
            ("weight", "Weight", &["weight"]),
            ("charges", "Charges", &["charges"]),
        ] {
            let text = words(&data[key]);
            if !text.is_empty() && !self.put(i, fields, &text) {
                self.detail(i, label, &text);
            }
        }
        let tooltip = self.html(i, &entity["tooltip"], 2, false).replace("\n\n", " ");
        if !tooltip.is_empty() {
            let line = format!(
                "**In short:** {}",
                tooltip.replace("  \n", " ").replace('\n', " ")
            );
            self.entries[i].detail(false, line);
        }

        for (key, field) in [("created_at", "created"), ("updated_at", "updated")] {
            let day: String = words(&entity[key]).chars().take(10).collect();
            let is_day = day.len() == 10 && day.bytes().filter(|b| *b == b'-').count() == 2;
            if is_day && self.field_of(i, field).is_some_and(|f| f.kind == "date") {
                self.entries[i].add(field, day);
            }
        }
        if private || yes(self.cx.options, "unpublished") {
            self.entries[i].add("publish", "false".into());
        }
    }

    fn detail(&mut self, i: usize, label: &str, text: &str) {
        let line = format!("**{label}:** {}", one_line(&html::plain(text)));
        self.entries[i].detail(false, line);
    }

    /// Its status as a word: by number in newer exports, as a yes or no in older ones.
    fn status(&self, module: &str, data: &Value) -> Option<String> {
        if let Some(id) = number(&data["entity"]["status_id"]) {
            let own = self.statuses.get(&id).cloned();
            let built_in = STATUSES.iter().find(|s| s.0 == id && s.1 == module);
            return own.or(built_in.map(|s| s.2.to_string()));
        }
        // Each kind had numbers of its own before they were shared.
        let old: &[&str] = match module {
            "characters" => &["alive", "dead", "missing"],
            "quests" => &["not started", "ongoing", "completed", "abandoned"],
            _ => &[],
        };
        if let Some(s) = number(&data["status_id"]).and_then(|s| old.get(usize::try_from(s).ok()?)) {
            return Some(s.to_string());
        }
        let was = [
            ("is_dead", "dead"),
            ("is_completed", "completed"),
            ("is_extinct", "extinct"),
            ("is_destroyed", "destroyed"),
            ("is_defunct", "defunct"),
        ];
        let yes = was.iter().find(|(key, _)| flag(&data[*key]));
        yes.map(|(_, word)| word.to_string())
    }

    /// The entry with this id within its kind.
    fn child(&self, module: &str, id: &Value) -> Option<usize> {
        self.by_child.get(&(module.to_string(), number(id)?)).copied()
    }

    fn entity(&self, id: &Value) -> Option<usize> {
        self.by_id.get(&number(id)?).copied()
    }

    /// What it is part of, where it is, who it belongs to, its tags and its relations.
    fn links(&mut self, i: usize) {
        let (module, data) = (self.entries[i].module.clone(), self.entries[i].data.clone());
        let entity = &data["entity"];

        // Older exports name the parent by its id within the kind: a location's is `location_id`.
        let own_kind = format!("{}_id", self.kind(i));
        let parent = self
            .entity(&entity["parent_id"])
            .or_else(|| self.child(&module, &data[own_kind.as_str()]));
        if let Some(p) = parent {
            let fields: &[&str] = match module.as_str() {
                "locations" => &[
                    "province",
                    "continent",
                    "inside",
                    "part_of",
                    "parent_realm",
                    "location",
                ],
                "organisations" => &["parent_faction", "part_of", "parent"],
                "families" => &["parent_house", "part_of", "parent"],
                _ => &["part_of", "parent"],
            };
            self.link(i, p, fields, "Part of", false);
        }

        let mut places: Vec<&Value> = list(&entity["entityLocations"]).iter().collect();
        places.extend(list(&data["pivotLocations"]));
        let single = &data["location_id"];
        let mut seen = HashSet::new();
        let ids = places.iter().map(|p| (&p["location_id"], hidden(p)));
        let ids: Vec<_> = match module == "locations" {
            true => ids.collect(),
            false => ids.chain([(single, false)]).collect(),
        };
        for (id, secret) in ids {
            if let Some(at) = self.child("locations", id).filter(|at| seen.insert(*at)) {
                self.link(i, at, &["location", "locations", "province"], "Location", secret);
            }
        }

        for (key, single, module, fields, label) in [
            (
                "characterFamilies",
                "family_id",
                "families",
                &["house", "family", "affiliation"][..],
                "Family",
            ),
            (
                "characterRaces",
                "race_id",
                "races",
                &["race", "species", "ancestry"],
                "Race",
            ),
        ] {
            if self.entries[i].module != "characters" {
                break;
            }
            let mut seen = HashSet::new();
            let ids = list(&data[key]).iter().map(|p| (&p[single], hidden(p)));
            for (id, secret) in ids.chain([(&data[single], false)]) {
                if let Some(to) = self.child(module, id).filter(|to| seen.insert(*to)) {
                    self.link(i, to, fields, label, secret);
                }
            }
        }

        for m in list(&data["organisationMemberships"]) {
            let Some(to) = self.child("organisations", &m["organisation_id"]) else {
                continue;
            };
            let role = words(&m["role"]);
            // 0 is a member now, 1 no longer one, 2 nobody knows.
            let standing = match number(&m["status_id"]) {
                Some(1) => "Former member",
                Some(2) => "Perhaps a member",
                _ => "Member",
            };
            let secret = hidden(m);
            if role.is_empty() && standing == "Member" {
                self.link(
                    i,
                    to,
                    &["affiliation", "affiliations", "organisation"],
                    "Member of",
                    secret,
                );
                continue;
            }
            if standing == "Member" && !secret {
                // The role is a line of its own; the membership is a field where there is one.
                let fields = ["affiliation", "affiliations", "organisation"];
                if fields.iter().any(|f| self.takes(i, f, to)) {
                    self.link(i, to, &fields, "Member of", false);
                }
            }
            let role = match (role.is_empty(), standing) {
                (true, _) => standing.to_string(),
                (false, "Member") => one_line(&html::plain(&role)),
                (false, s) => format!("{} ({})", one_line(&html::plain(&role)), s.to_lowercase()),
            };
            let secret = secret || self.entries[to].private && !self.entries[i].private;
            let line = format!("**{role}:** {}", self.wikilink(to, None));
            self.entries[i].detail(secret, line);
        }

        let creators = list(&data["itemCreators"]).iter().map(|c| &c["creator_id"]);
        let creators: Vec<&Value> = creators.chain([&data["creator_id"]]).collect();
        let mut seen = HashSet::new();
        for id in creators {
            if let Some(to) = self.entity(id).filter(|to| seen.insert(*to)) {
                self.link(i, to, &["creator", "made_by"], "Made by", false);
            }
        }
        for (key, fields, label) in [
            ("author_id", &["author"][..], "Author"),
            ("instigator_id", &["instigator", "patron"], "Instigator"),
        ] {
            if let Some(to) = self.entity(&data[key]) {
                self.link(i, to, fields, label, false);
            }
        }
        for p in list(&data["participants"]) {
            let Some(to) = self.entity(&p["entity_id"]) else {
                continue;
            };
            let role = one_line(&html::plain(&words(&p["role"])));
            match role.is_empty() {
                true => self.link(i, to, &["participants"], "Took part", hidden(p)),
                false => {
                    if self.takes(i, "participants", to) && !self.entries[to].private {
                        self.link(i, to, &["participants"], "Took part", false);
                    }
                    let line = format!("**{role}:** {}", self.wikilink(to, None));
                    let secret = self.entries[to].private && !self.entries[i].private;
                    self.entries[i].detail(secret, line);
                }
            }
        }

        for t in list(&entity["entityTags"]) {
            let Some(to) = self.child("tags", &t["tag_id"]) else {
                continue;
            };
            let tag = &self.entries[to];
            if tag.private && !self.entries[i].private {
                let line = format!("**Tag:** {}", one_line(&html::plain(&tag.shown)));
                self.entries[i].detail(true, line);
                continue;
            }
            let word: String = tag
                .shown
                .chars()
                .map(|c| if c.is_alphanumeric() || c == '_' { c } else { '-' })
                .collect();
            let word: Vec<&str> = word.split('-').filter(|w| !w.is_empty()).collect();
            if !word.is_empty() {
                self.entries[i].add("tags", word.join("-").to_lowercase());
            }
        }

        let (mut open, mut secret) = (Vec::new(), Vec::new());
        for r in list(&entity["relationships"]) {
            let Some(to) = self.entity(&r["target_id"]) else {
                continue;
            };
            let mut name = one_line(&html::plain(&words(&r["relation"])));
            if name.is_empty() {
                name = "Connected to".into();
            }
            let mut line = format!("- **{name}:** {}", self.wikilink(to, None));
            if let Some(a) = number(&r["attitude"]).filter(|a| *a != 0) {
                line.push_str(&format!(" (attitude {a})"));
            }
            match hidden(r) || self.entries[to].private && !self.entries[i].private {
                true => secret.push(line),
                false => open.push(line),
            }
        }
        self.entries[i].section(false, "Connections", open.join("\n"));
        self.entries[i].section(true, "Connections", secret.join("\n"));
    }

    /// Its picture, its text and its posts.
    fn writing(&mut self, i: usize) {
        let data = self.entries[i].data.clone();
        let entity = &data["entity"];

        let picture = ["image", "header"].iter().find_map(|which| {
            let kept = self.gallery.file(&words(&entity[format!("{which}_uuid")]));
            let path = [format!("{which}_path"), format!("{which}_image")]
                .iter()
                .map(|key| words(&entity[key.as_str()]))
                .find_map(|p| self.in_source(&p));
            kept.or(path)
        });
        let mut text = Vec::new();
        if let Some(from) = picture {
            let name = self.entries[i].name.clone();
            text.extend(self.picture(i, from, &name));
        }
        // Older exports have the text in the entry's own part.
        let entry = [&entity["entry"], &data["entry"]];
        let entry = entry.into_iter().find(|t| !words(t).is_empty());
        text.push(entry.map(|t| self.html(i, t, 2, false)).unwrap_or_default());
        text.retain(|t| !t.is_empty());
        self.entries[i].note.body = text.join("\n\n");

        // In a character's file: how they look (1) and what they are like (2).
        let seen = data.get("is_personality_visible").is_none_or(flag);
        for (section, heading, all_secret) in [(1, "Appearance", false), (2, "Personality", !seen)] {
            for secret in [false, true] {
                let mut lines = Vec::new();
                for t in by_order(&data["characterTraits"], "default_order") {
                    if number(&t["section_id"]) != Some(section) || (all_secret || hidden(t)) != secret {
                        continue;
                    }
                    let name = one_line(&html::plain(&words(&t["name"])));
                    lines.push(item(&name, &self.text(i, &t["entry"], secret)));
                }
                self.entries[i].section(secret, heading, lines.join("\n"));
            }
        }

        for p in by_order(&entity["posts"], "position") {
            let secret = hidden(p);
            let text = self.html(i, &p["entry"], if secret { 4 } else { 3 }, secret);
            let name = heading(&words(&p["name"]));
            self.entries[i].section(secret, &name, text);
        }
    }

    /// What only this kind of entry has.
    fn kind_of_its_own(&mut self, i: usize) {
        let (module, data) = (self.entries[i].module.clone(), self.entries[i].data.clone());
        match module.as_str() {
            "quests" => {
                self.parts(i, "Elements", &data["elements"], |e| words(&e["role"]));
            }
            "maps" => {
                self.parts(i, "On this map", &data["markers"], |_| String::new());
                let mut shown = Vec::new();
                for l in by_order(&data["layers"], "position") {
                    let from = self.gallery.file(&words(&l["image_uuid"]));
                    let from = from.or_else(|| self.in_source(&words(&l["image_path"])));
                    if let Some(from) = from.filter(|_| !hidden(l)) {
                        let name = words(&l["name"]);
                        shown.extend(self.picture(i, from, &name));
                    }
                }
                self.entries[i].section(false, "Layers", shown.join("\n\n"));
            }
            "timelines" => {
                let eras = by_order(&data["eras"], "position");
                for era in &eras {
                    let mut name = words(&era["name"]);
                    let years = [words(&era["start_year"]), words(&era["end_year"])];
                    match years.each_ref().map(|y| y.is_empty()) {
                        [false, false] => name.push_str(&format!(" ({} to {})", years[0], years[1])),
                        [false, true] => name.push_str(&format!(" (from {})", years[0])),
                        [true, false] => name.push_str(&format!(" (to {})", years[1])),
                        _ => {}
                    }
                    // Newer exports have the elements beside the eras, older ones in them.
                    let inside = Value::Array(
                        list(&data["elements"])
                            .iter()
                            .filter(|e| number(&e["era_id"]) == number(&era["id"]))
                            .chain(list(&era["elements"]))
                            .cloned()
                            .collect(),
                    );
                    let about = self.html(i, &era["entry"], 3, false);
                    let before = self.entries[i].sections.len();
                    self.parts(i, &heading(&name), &inside, |e| words(&e["date"]));
                    let sections = &mut self.entries[i].sections;
                    match sections.get_mut(before) {
                        Some((_, text)) if !about.is_empty() => *text = format!("{about}\n\n{text}"),
                        None if !about.is_empty() => sections.push((heading(&name), about)),
                        _ => {}
                    }
                }
            }
            "calendars" => {
                let decoded = |key: &str| decoded(&data[key]);
                let mut lines = Vec::new();
                for m in list(&decoded("months")) {
                    let days = words(&m["length"]);
                    lines.push(format!(
                        "1. {}: {days} days",
                        one_line(&html::plain(&words(&m["name"])))
                    ));
                }
                self.entries[i].section(false, "Months", lines.join("\n"));
                let names = |v: &Value| match v {
                    Value::Array(a) => a.iter().map(words).collect(),
                    Value::Object(o) => o.values().map(words).collect::<Vec<_>>(),
                    _ => Vec::new(),
                };
                let week = names(&decoded("weekdays")).join(", ");
                self.entries[i].section(false, "Week", one_line(&html::plain(&week)));
                let named = |key: &str, more: &dyn Fn(&Value) -> String| {
                    let all = decoded(key);
                    let lines = list(&all).iter().map(|v| {
                        let name = one_line(&html::plain(&words(&v["name"])));
                        format!("- {name}{}", more(v))
                    });
                    lines.collect::<Vec<_>>().join("\n")
                };
                let on = |v: &Value| format!(": month {}, day {}", words(&v["month"]), words(&v["day"]));
                let seasons = named("seasons", &on);
                let moons = named("moons", &|v| {
                    format!(": full every {} days", words(&v["fullmoon"]))
                });
                self.entries[i].section(false, "Seasons", seasons);
                self.entries[i].section(false, "Moons", moons);
            }
            _ => {}
        }
    }

    /// The parts of a quest, a map or an era, a line each: what `first` says of it, the entry it is
    /// about or its own name, and its text.
    fn parts(&mut self, i: usize, title: &str, parts: &Value, first: impl Fn(&Value) -> String) {
        let (mut open, mut secret) = (Vec::new(), Vec::new());
        for p in by_order(parts, "position") {
            let to = self.entity(&p["entity_id"]);
            let is_secret =
                hidden(p) || to.is_some_and(|t| self.entries[t].private) && !self.entries[i].private;
            let own = one_line(&html::plain(&words(&p["name"])));
            let name = match to {
                Some(to) if own.is_empty() => self.wikilink(to, None),
                Some(to) => format!("{} ({own})", self.wikilink(to, None)),
                None => own,
            };
            let first = one_line(&html::plain(&first(p)));
            let mut line = match (first.is_empty(), name.is_empty()) {
                (true, true) => String::new(),
                (true, false) => name,
                (false, true) => format!("**{first}**"),
                (false, false) => format!("**{first}:** {name}"),
            };
            let text = self.html(i, &p["entry"], 6, is_secret);
            if !text.is_empty() {
                let text = in_item(&text);
                line = match line.is_empty() {
                    true => text,
                    false => format!("{line}\n\n  {text}"),
                };
            }
            if !line.is_empty() {
                match is_secret {
                    true => secret.push(format!("- {line}")),
                    false => open.push(format!("- {line}")),
                }
            }
        }
        self.entries[i].section(false, title, open.join("\n"));
        self.entries[i].section(true, title, secret.join("\n"));
    }

    /// Its attributes, inventory, abilities, dates, files and links.
    fn belongings(&mut self, i: usize) {
        let entity = self.entries[i].entity().clone();
        let all = flag(&entity["is_attributes_private"]);
        for secret in [false, true] {
            let mut lines = Vec::new();
            for a in by_order(&entity["entityAttributes"], "default_order") {
                if (all || hidden(a) || flag(&a["is_hidden"])) != secret {
                    continue;
                }
                let name = one_line(&html::plain(&words(&a["name"])));
                // 3 is a box to tick, 4 a title over the ones after it.
                match number(&a["type_id"]) {
                    Some(4) => lines.push(format!("\n**{name}**\n")),
                    Some(3) => {
                        let on = flag(&a["value"]) || words(&a["value"]) == "on";
                        lines.push(item(&name, if on { "yes" } else { "no" }));
                    }
                    _ => lines.push(item(&name, &self.text(i, &a["value"], secret))),
                }
            }
            let text = lines.join("\n").replace("\n\n\n", "\n\n");
            self.entries[i].section(secret, "Attributes", text.trim().to_string());

            let mut lines = Vec::new();
            for t in list(&entity["inventories"]) {
                let to = self.child("items", &t["item_id"]);
                let kept = to.is_some_and(|t| self.entries[t].private) && !self.entries[i].private;
                if (hidden(t) || kept) != secret {
                    continue;
                }
                let own = one_line(&html::plain(&words(&t["name"])));
                let mut line = match to {
                    Some(to) => self.wikilink(to, None),
                    None => own,
                };
                if let Some(n) = number(&t["amount"]).filter(|n| *n > 1) {
                    line = format!("{n} × {line}");
                }
                if flag(&t["is_equipped"]) {
                    line.push_str(" (equipped)");
                }
                let place = one_line(&html::plain(&words(&t["position"])));
                if !place.is_empty() {
                    line.push_str(&format!(", {place}"));
                }
                let about = self.text(i, &t["description"], secret);
                if !about.is_empty() {
                    line.push_str(&format!(": {about}"));
                }
                lines.push(format!("- {line}"));
            }
            self.entries[i].section(secret, "Inventory", lines.join("\n"));

            let mut lines = Vec::new();
            for a in by_order(&entity["abilities"], "position") {
                let Some(to) = self.child("abilities", &a["ability_id"]) else {
                    continue;
                };
                if (hidden(a) || self.entries[to].private && !self.entries[i].private) != secret {
                    continue;
                }
                let mut line = format!("- {}", self.wikilink(to, None));
                let about = self.text(i, &a["note"], secret);
                if !about.is_empty() {
                    line.push_str(&format!(": {about}"));
                }
                lines.push(line);
            }
            self.entries[i].section(secret, "Abilities", lines.join("\n"));

            let mut lines = Vec::new();
            for r in list(&entity["reminders"]) {
                let to = self.child("calendars", &r["calendar_id"]);
                let kept = to.is_some_and(|t| self.entries[t].private) && !self.entries[i].private;
                if (hidden(r) || kept) == secret {
                    lines.push(self.reminder(r, to));
                }
            }
            self.entries[i].section(secret, "Dates", lines.join("\n"));

            let mut lines = Vec::new();
            for a in list(&entity["assets"]) {
                if hidden(a) != secret {
                    continue;
                }
                let name = words(&a["name"]);
                let about = decoded(&a["metadata"]);
                let url = words(&about["url"]);
                match number(&a["type_id"]) {
                    Some(3) if name.is_empty() => {}
                    Some(3) if secret => {
                        let line = format!("**Also known as:** {}", one_line(&html::plain(&name)));
                        self.entries[i].detail(true, line);
                    }
                    Some(3) => self.entries[i].add("aliases", name),
                    Some(2) if url.starts_with("http") => {
                        let shown = if name.is_empty() { &url } else { &name };
                        let link = format!("<a href=\"{}\">{}</a>", quoted(&url), quoted(shown));
                        lines.push(format!("- {}", html::markdown(&link, 1, &|_, _| None)));
                    }
                    _ => {
                        let from = self.gallery.file(&words(&a["image_uuid"]));
                        let from = from.or_else(|| self.in_source(&words(&about["path"])));
                        if let Some(shown) = from.and_then(|f| self.picture(i, f, &name)) {
                            lines.push(format!("- {shown}"));
                        }
                    }
                }
            }
            self.entries[i].section(secret, "Files and links", lines.join("\n"));
        }
    }

    /// A day of a calendar that an entry is marked on.
    fn reminder(&self, r: &Value, calendar: Option<usize>) -> String {
        let month = words(&r["month"]);
        let mut named = month.clone();
        if let (Some(c), Some(m)) = (calendar, number(&r["month"])) {
            let months = decoded(&self.entries[c].data["months"]);
            let at = usize::try_from(m - 1).ok();
            let name = at.and_then(|m| list(&months).get(m)).map(|m| words(&m["name"]));
            named = name.filter(|n| !n.is_empty()).unwrap_or(month);
        }
        let day = [words(&r["day"]), named, words(&r["year"])];
        let day: Vec<&str> = day.iter().map(String::as_str).filter(|p| !p.is_empty()).collect();
        let mut line = format!("- {}", one_line(&html::plain(&day.join(" "))));
        let kind = match number(&r["type_id"]) {
            Some(2) => " (birth)",
            Some(3) => " (death)",
            Some(5) => " (founded)",
            _ => "",
        };
        line.push_str(kind);
        if let Some(c) = calendar {
            line.push_str(&format!(", {}", self.wikilink(c, None)));
        }
        let comment = one_line(&html::plain(&words(&r["comment"])));
        if !comment.is_empty() {
            line.push_str(&format!(": {comment}"));
        }
        line
    }

    fn wikilink(&self, to: usize, shown: Option<&str>) -> String {
        let e = &self.entries[to];
        // A tag with nothing written about it gets no note.
        if self.is_only_a_tag(e) {
            return html::plain(shown.unwrap_or(&e.shown));
        }
        let shown = shown.unwrap_or(&e.shown).replace(['|', '[', ']', '\n'], " ");
        match shown.trim() {
            s if s.is_empty() || s == e.name => format!("[[{}]]", e.name),
            s => format!("[[{}|{s}]]", e.name),
        }
    }

    fn is_only_a_tag(&self, e: &Entry) -> bool {
        let entity = e.entity();
        let empty = |v: &Value| words(v).is_empty();
        e.module == "tags"
            && empty(&entity["entry"])
            && empty(&e.data["entry"])
            && list(&entity["posts"]).iter().all(|p| empty(&p["entry"]))
    }

    /// A short text in a line: an attribute's value, a trait.
    fn text(&mut self, i: usize, v: &Value, secret: bool) -> String {
        let text = words(v).replace('\n', "<br>");
        in_item(&self.markdown(i, &text, 6, secret))
    }

    fn html(&mut self, i: usize, v: &Value, top: usize, secret: bool) -> String {
        match v.as_str() {
            Some(text) => self.markdown(i, text, top, secret),
            None => String::new(),
        }
    }

    /// Kanka's HTML as Markdown: its links and pictures as the vault's, its mentions as links.
    fn markdown(&mut self, i: usize, text: &str, top: usize, secret: bool) -> String {
        if text.trim().is_empty() {
            return String::new();
        }
        static PAGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/entities/(\d+)").unwrap());
        static ID: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?i)[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}").unwrap());
        // Pictures are taken down here and put in when the conversion is over.
        let shown = RefCell::new(Vec::<String>::new());
        let this = &*self;
        let inline = |e: &Element, inner: &str| -> Option<String> {
            match e.tag.as_str() {
                "a" => {
                    let to = e.attribute("href")?;
                    if !to.contains("kanka.io") && !to.starts_with('/') {
                        return None;
                    }
                    let id = PAGE.captures(to)?[1].parse().ok()?;
                    let to = *this.by_id.get(&id)?;
                    let inner = inner.trim();
                    Some(this.wikilink(to, Some(inner).filter(|t| !t.is_empty())))
                }
                "img" => {
                    let src = e.attribute("src").unwrap_or("");
                    let id = e
                        .attribute("data-gallery-id")
                        .and_then(|id| this.gallery.file(id));
                    let from = id
                        .or_else(|| ID.find_iter(src).find_map(|m| this.gallery.file(m.as_str())))
                        .or_else(|| this.in_source(src))?;
                    let mut shown = shown.borrow_mut();
                    shown.push(from);
                    Some(format!("\u{1}{}\u{1}", shown.len() - 1))
                }
                "span" if e.has_class("spoiler") => Some(format!("||{inner}||")),
                _ => None,
            }
        };
        let mut out = html::markdown(text, top, &inline);
        let unnamed = RefCell::new(Vec::new());
        out = self.mentions(&out, secret || self.entries[i].private, &unnamed);
        for to in unnamed.into_inner() {
            let line = format!("**Hidden in the text:** {}", self.wikilink(to, None));
            if !self.entries[i].secret_details.contains(&line) {
                self.entries[i].detail(true, line);
            }
        }
        for (n, from) in shown.into_inner().into_iter().enumerate() {
            let picture = self.picture(i, from, "").unwrap_or_default();
            out = out.replace(&format!("\u{1}{n}\u{1}"), &picture);
        }
        out
    }

    /// `[character:12|the smith]` as `[[Edda Vey|the smith]]`, and `{attribute:4}` as its value.
    /// Private entries that a text for everybody mentions aren't named there, but put in `unnamed`.
    fn mentions(&self, text: &str, secret: bool, unnamed: &RefCell<Vec<usize>>) -> String {
        static MENTION: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?i)\\?\[([0-9_-]*[a-z][a-z0-9_-]*):(\d+)(\\?\|[^\]\n]*)?\]").unwrap()
        });
        static ATTRIBUTE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\{attribute:(\d+)\}").unwrap());
        let link = |m: &Captures, table: bool| {
            let mut own = None;
            let options = m.get(3).map_or("", |m| m.as_str()).replace("\\|", "|");
            for o in options.split('|').filter(|o| !o.trim().is_empty()) {
                let key = o.split_once(':').map(|(k, _)| k.trim().to_lowercase());
                let keys = [
                    "page",
                    "field",
                    "transclude",
                    "anchor",
                    "params",
                    "tooltip",
                    "alias",
                ];
                if key.is_none_or(|k| !keys.contains(&k.as_str())) {
                    own = Some(o.replace('\\', ""));
                }
            }
            let id: i64 = m[2].parse().unwrap_or(-1);
            let shown = match m[1].eq_ignore_ascii_case("post") {
                true => match self.posts.get(&id) {
                    Some((_, _, true)) if !secret => own.unwrap_or_else(|| "(hidden)".into()),
                    Some((to, post, _)) => {
                        let e = &self.entries[*to];
                        let shown = own.unwrap_or_else(|| post.clone()).replace(['|', '[', ']'], " ");
                        let there = heading(post);
                        match there == *post && !post.contains(['#', '|', '[', ']', '^', '\\']) {
                            true => format!("[[{}#{post}|{shown}]]", e.name),
                            false => format!("[[{}|{shown}]]", e.name),
                        }
                    }
                    None => own.unwrap_or_else(|| "(unknown)".into()),
                },
                false => match self.by_id.get(&id) {
                    // Kanka doesn't name a private entry to somebody who may not see it.
                    Some(&to) if self.entries[to].private && !secret => {
                        unnamed.borrow_mut().push(to);
                        own.unwrap_or_else(|| "(hidden)".into())
                    }
                    Some(&to) => self.wikilink(to, own.as_deref()),
                    None => own.unwrap_or_else(|| "(unknown)".into()),
                },
            };
            match table {
                true => shown.replace('|', "\\|"),
                false => shown,
            }
        };
        let lines = text.split('\n').map(|l| {
            let table = l.trim_start_matches(['>', ' ']).starts_with("| ");
            let l = MENTION.replace_all(l, |m: &Captures| link(m, table));
            let l = ATTRIBUTE.replace_all(&l, |m: &Captures| {
                let id: i64 = m[1].parse().unwrap_or(-1);
                match self.attributes.get(&id) {
                    Some((_, true)) if !secret => "(hidden)".to_string(),
                    Some((value, _)) => one_line(&html::plain(value)),
                    None => m[0].to_string(),
                }
            });
            l.into_owned()
        });
        lines.collect::<Vec<_>>().join("\n")
    }

    /// The file an entry's old kind of picture path names, if the export has it.
    fn in_source(&self, path: &str) -> Option<String> {
        let path = path.split('?').next().unwrap_or(path).trim_start_matches('/');
        let name = format!("{}{path}", self.base);
        (!path.is_empty() && self.source.has(&name)).then_some(name)
    }

    /// Bring a file along with note `i`, and write how the note shows it.
    fn picture(&mut self, i: usize, from: String, name: &str) -> Option<String> {
        let name = self.gallery.name(&from, name)?;
        let note = &mut self.entries[i].note;
        if !note.pictures.iter().any(|p| p.from == from) {
            note.pictures.push(Picture::new(from, name.clone()));
        }
        Some(format!("![[{name}]]"))
    }

    /// The notes, their parts put together.
    fn notes(self) -> Vec<Imported> {
        let left_out: Vec<bool> = self.entries.iter().map(|e| self.is_only_a_tag(e)).collect();
        let mut out = Vec::new();
        for (mut e, left_out) in self.entries.into_iter().zip(left_out) {
            if left_out {
                continue;
            }
            let details = |lines: &[String]| {
                let lines: Vec<String> = lines.iter().map(|l| format!("- {l}")).collect();
                lines.join("\n")
            };
            let mut text = vec![std::mem::take(&mut e.note.body)];
            if !e.details.is_empty() {
                text.push(format!("## Details\n\n{}", details(&e.details)));
            }
            text.extend(e.sections.iter().map(|(h, t)| format!("## {h}\n\n{t}")));
            if !e.secret_details.is_empty() || !e.secret_sections.is_empty() {
                text.push("## Behind the screen".into());
                text.push(details(&e.secret_details));
                text.extend(e.secret_sections.iter().map(|(h, t)| format!("### {h}\n\n{t}")));
            }
            text.retain(|t| !t.is_empty());
            e.note.body = text.join("\n\n");
            if !e.note.body.is_empty() {
                e.note.body.push('\n');
            }
            out.push(e.note);
        }
        out
    }
}

/// The campaign's pictures.
#[derive(Default)]
struct Gallery {
    /// By id: the file in the source, and what Kanka calls it.
    files: HashMap<String, String>,
    names: HashMap<String, String>,
    /// The name each file is kept under, once it has one.
    given: BTreeMap<String, String>,
}

impl Gallery {
    fn file(&self, id: &str) -> Option<String> {
        self.files.get(&id.to_lowercase()).cloned()
    }

    /// The file name for a picture: the one given, or what the gallery calls it, and unlike any other's.
    fn name(&mut self, from: &str, wanted: &str) -> Option<String> {
        if let Some(name) = self.given.get(from) {
            return Some(name.clone());
        }
        let file = from.rsplit('/').next().unwrap_or(from);
        let (id, ending) = file.rsplit_once('.')?;
        let theirs = self.names.get(&id.to_lowercase()).map_or("", String::as_str);
        let named = [wanted, theirs, id].map(|n| {
            let n = file_name(n);
            let ending = format!(".{}", ending.to_lowercase());
            match n.to_lowercase().strip_suffix(&ending) {
                Some(stem) if n.is_char_boundary(stem.len()) => n[..stem.len()].trim().to_string(),
                _ => n,
            }
        });
        let stem = named.into_iter().find(|n| name_problem(n).is_none())?;
        let mut name = format!("{stem}.{}", ending.to_lowercase());
        let mut n = 2;
        while self.given.values().any(|g| g.eq_ignore_ascii_case(&name)) {
            name = format!("{stem} {n}.{}", ending.to_lowercase());
            n += 1;
        }
        self.given.insert(from.to_string(), name.clone());
        Some(name)
    }
}

/// Whether Kanka shows this only to some: a private one, or one whose visibility is anything but "all"
/// (1). A visibility that is there and empty counts as hidden, since showing a secret can't be undone.
fn hidden(v: &Value) -> bool {
    let by_number = v.get("visibility_id").is_some_and(|v| number(v) != Some(1));
    let by_name = v
        .get("visibility")
        .and_then(Value::as_str)
        .is_some_and(|v| v != "all");
    flag(&v["is_private"]) || by_number || by_name
}

/// `true`, `1` and `"1"` are yes.
fn flag(v: &Value) -> bool {
    v.as_bool()
        .unwrap_or_else(|| number(v).is_some_and(|n| n != 0) || v.as_str() == Some("true"))
}

fn number(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_str()?.trim().parse().ok())
}

/// A value as plain text, trimmed.
fn words(v: &Value) -> String {
    match v {
        Value::String(s) => html::entities(s).trim().to_string(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

/// A list in the order its items give, those without one last.
fn by_order<'v>(v: &'v Value, key: &str) -> Vec<&'v Value> {
    let mut all: Vec<&Value> = list(v).iter().collect();
    all.sort_by_key(|v| number(&v[key]).unwrap_or(i64::MAX));
    all
}

/// A value that some exports hold as JSON written in a string.
fn decoded(v: &Value) -> Value {
    let inner = v.as_str().and_then(|s| serde_json::from_str(s).ok());
    inner.unwrap_or_else(|| v.clone())
}

/// Text as a list item, the lines after its first under it.
fn in_item(text: &str) -> String {
    text.replace("\n\n", "\n\u{2}\n")
        .split('\n')
        .collect::<Vec<_>>()
        .join("\n  ")
        .replace("  \u{2}", "")
}

fn item(name: &str, text: &str) -> String {
    match (name.is_empty(), text.is_empty()) {
        (true, _) => format!("- {text}"),
        (_, true) => format!("- **{name}**"),
        _ => format!("- **{name}:** {text}"),
    }
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A post's name as a heading; one with no name still needs one.
fn heading(name: &str) -> String {
    match one_line(name) {
        n if n.is_empty() => "Untitled".into(),
        n => n,
    }
}

fn quoted(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}

fn capital(word: &str) -> String {
    let mut c = word.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// A name a note, a folder or a picture can have, as near to the one given as can be.
fn file_name(name: &str) -> String {
    let swapped: String = name
        .chars()
        .map(|c| match c {
            '’' | '‘' | 'ʼ' => '\'',
            '“' | '”' | '"' => '\'',
            ':' | '/' | '\\' | '|' => '-',
            '?' | '*' | '<' | '>' | '#' | '^' | '[' | ']' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    let line = one_line(&swapped);
    line.trim_matches(|c: char| c == '.' || c.is_whitespace())
        .chars()
        .take(120)
        .collect::<String>()
        .trim_end()
        .to_string()
}
