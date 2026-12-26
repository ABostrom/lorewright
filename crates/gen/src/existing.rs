//! Notes the vault already has, in a run: one that fills a stage's place instead of a new draft, those
//! already there that a stage would only repeat, and what the run changes in any of them.

use lorewright_core::Vault;
use lorewright_core::note::{Note, scalar};
use lorewright_core::ops::Fields;
use lorewright_core::query::norm;
use serde::{Deserialize, Serialize};

use crate::pipeline::{Conflict, Made, Pipeline, Request, Stage};
use crate::rules::backs;
use crate::{Draft, Generator, Gens, Preset, Rng, World, links};

/// What a stage found already there, for one of the notes it starts from.
#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq)]
pub struct Found {
    pub stage: String,
    /// The note they belong to: the village, the parent.
    pub of: String,
    /// Their names.
    pub notes: Vec<String>,
}

/// One field of a note the vault already has, before and after the run.
#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq)]
pub struct Change {
    pub note: String,
    pub field: String,
    pub was: Vec<String>,
    pub now: Vec<String>,
}

/// The rule for an existing note that already links elsewhere where the run would link it.
pub const ELSEWHERE: &str = "elsewhere";
/// Its fixer: link it here instead.
pub const CHANGE: &str = "change";
/// The same for a field that says where it is, which takes a household along.
pub const MOVE: &str = "move";
/// A field given as this on an existing note is the note its stage started from, whatever that is called.
pub(crate) const HERE: &str = "it";

/// Fill the place `key` with a note the vault has. What was given by hand for the draft that was there
/// goes: it was never meant for this note.
pub fn use_note(req: &Request, key: &str, note: &str) -> Request {
    let mut r = make_new(req, key);
    r.existing.insert(key.to_string(), note.to_string());
    r
}

/// Draft a new note at `key` again.
pub fn make_new(req: &Request, key: &str) -> Request {
    let mut r = req.clone();
    r.existing.remove(key);
    r.pins.remove(key);
    r.rolls.remove(key);
    r
}

/// Point the field at the note this one's stage started from.
pub(crate) fn change(req: &Request, which: &str) -> Result<Request, String> {
    let (key, field) = which
        .rsplit_once('.')
        .ok_or_else(|| format!("'{which}' isn't a field of a draft"))?;
    Ok(crate::pipeline::pin(req, key, field, vec![HERE.into()]))
}

impl Pipeline {
    /// The one stage that starts from the run's own note, when only one does. A note of the kind it makes
    /// can then stand for what it would make, and the other stages add to that.
    pub(crate) fn first(&self) -> Option<&Stage> {
        let mut all = (self.stage.iter()).filter(|s| {
            !s.generator.is_empty() && s.to.is_none() && s.from.as_deref().is_none_or(|f| f == "start")
        });
        all.next().filter(|_| all.next().is_none())
    }
}

/// Whether the note a run starts from is itself what its first stage makes: a village for `village`,
/// which starts from a region.
pub(crate) fn stands_for(gens: &Gens, world: &dyn World, run: &str, st: &Stage, start: &str) -> bool {
    let first = gens.pipelines.get(run).and_then(Pipeline::first);
    if first.is_none_or(|f| f.id != st.id) {
        return false;
    }
    let (Ok(preset), Ok(note)) = (gens.preset(&st.generator, world.schema()), note_at(world, start)) else {
        return false;
    };
    let starts = preset.from.is_empty() || preset.from.keys().any(|t| note.is_a(t));
    !starts && preset.makes.first().is_some_and(|t| note.is_a(t))
}

fn note_at(world: &dyn World, name: &str) -> Result<Note, String> {
    world.note(&world.resolve(name)?)
}

fn linked(note: &Note, field: &str) -> Vec<String> {
    note.values(field).iter().flat_map(|v| links(v)).collect()
}

/// The fields a note says something in.
pub(crate) fn said(note: &Note) -> Fields {
    let mut out = Fields::new();
    for (field, _) in &note.meta {
        let values = note.values(field);
        if values.iter().any(|v| !scalar(v).trim().is_empty()) {
            out.push((field.clone(), values));
        }
    }
    out
}

fn is_list(world: &dyn World, note: &Note, field: &str) -> bool {
    let known = world.schema().and_then(|s| s.field(&note.traits, field));
    known.is_some_and(|f| f.kind.starts_with("list"))
}

/// The fields in which what `preset` makes from `parent` links back to it.
fn to_parent<'p>(preset: &'p Preset, parent: &'p Note) -> impl Iterator<Item = &'p String> {
    let from = preset.from.iter().filter(|(t, _)| parent.is_a(t));
    let fields = from.flat_map(|(_, map)| map.iter());
    fields.filter(|(_, expr)| expr.trim() == HERE).map(|(f, _)| f)
}

/// What `st` would make from `parent` and is already there: the notes its `existing` query finds, and
/// whatever holds the one place it would fill (a spouse). Notes of this run don't count.
pub(crate) fn found(
    gens: &Gens,
    world: &dyn World,
    st: &Stage,
    parent: &str,
    made: &[Made],
) -> Result<Vec<String>, String> {
    let Ok(parent) = note_at(world, parent) else {
        return Ok(Vec::new());
    };
    let mut names: Vec<String> = Vec::new();
    if let Some(q) = &st.existing {
        let q = Generator::new(gens, world, Rng::new(0)).fill(q, &Draft::default(), Some(&parent));
        let notes = world
            .query(&q)
            .map_err(|e| format!("existing: query '{q}': {e}"))?;
        names.extend(apart(notes, &st.together));
    }
    if let (Ok(preset), Some(schema)) = (gens.preset(&st.generator, world.schema()), world.schema()) {
        for field in to_parent(&preset, &parent) {
            for back in backs(schema, &preset.makes, field, &parent) {
                if !is_list(world, &parent, &back) {
                    names.extend(linked(&parent, &back));
                }
            }
        }
    }
    names.sort();
    names.dedup();
    names.retain(|n| {
        let ours = |m: &Made| m.staged_as.eq_ignore_ascii_case(n);
        !n.eq_ignore_ascii_case(&parent.stem) && !made.iter().any(ours)
    });
    Ok(names)
}

/// The names of `notes`, but only one of any that link to each other in these fields, however far round.
fn apart(mut notes: Vec<Note>, together: &[String]) -> Vec<String> {
    notes.sort_by_key(|n| n.stem.to_lowercase());
    let to = |n: &Note| -> Vec<String> { together.iter().flat_map(|f| linked(n, f)).collect() };
    let joined = |a: &Note, b: &Note| {
        let one_way = |a: &Note, b: &Note| to(a).iter().any(|l| norm(l) == norm(&b.stem));
        one_way(a, b) || one_way(b, a)
    };
    let mut out = Vec::new();
    while !notes.is_empty() {
        let first = notes.remove(0);
        out.push(first.stem.clone());
        let mut group = vec![first];
        while let Some(n) = group.pop() {
            let (with, rest) = notes.into_iter().partition(|o| joined(&n, o));
            notes = rest;
            group.extend::<Vec<Note>>(with);
        }
    }
    out
}

/// A note of the vault's at a stage's place. The draft holds only what the run gives it: links to the
/// note its stage starts from, where it has room for them, and what was given by hand. A field that
/// already says something else is left, and reported.
pub(crate) fn cast(
    gens: &Gens,
    world: &dyn World,
    st: &Stage,
    (key, name): (&str, &str),
    parent: Option<&str>,
    req: &Request,
) -> Result<(Draft, Vec<Conflict>), String> {
    let note = note_at(world, name)?;
    let preset = gens.preset(&st.generator, world.schema())?;
    let makes = preset.makes.first().map(String::as_str).unwrap_or_default();
    if !note.is_a(makes) {
        return Err(format!(
            "{} can't be used here: it has no {makes} trait",
            note.stem
        ));
    }
    let mut d = Draft {
        generator: preset.id.clone(),
        traits: note.traits.clone(),
        name: note.stem.clone(),
        folder: (note.rel.rsplit_once('/')).map_or_else(String::new, |(dir, _)| dir.to_string()),
        ..Default::default()
    };
    let mut conflicts = Vec::new();
    let pins = req.pins.get(key);
    let given = |f: &str| pins.and_then(|p| p.get(f));
    if let Some(parent) = parent {
        let parent = note_at(world, parent)?;
        d.from = Some(parent.stem.clone());
        let link = format!("[[{}]]", parent.stem);
        for field in to_parent(&preset, &parent) {
            let now = note.values(field);
            if now.iter().any(|v| norm(v) == norm(&link)) {
                continue;
            }
            let asked = given(field).is_some_and(|v| *v == [HERE]);
            if asked || now.is_empty() || is_list(world, &note, field) {
                d.put(field, vec![link.clone()]);
            } else if given(field).is_none() {
                let place = (world.schema()).is_some_and(|s| s.place_fields().contains(field.as_str()));
                let plain = |v: &String| links(v).first().cloned().unwrap_or_else(|| scalar(v).to_string());
                conflicts.push(Conflict {
                    id: format!("{ELSEWHERE}:{key}.{field}"),
                    rule: ELSEWHERE.into(),
                    key: key.into(),
                    message: format!(
                        "{}: {field} stays {}, not {}",
                        note.stem,
                        now.iter().map(plain).collect::<Vec<_>>().join(", "),
                        parent.stem
                    ),
                    fixers: vec![(if place { MOVE } else { CHANGE }).into(), "keep".into()],
                });
            }
        }
    }
    for (field, values) in pins.into_iter().flatten() {
        if field != "name" && *values != [HERE] {
            d.put(field, values.clone());
        }
    }
    Ok((d, conflicts))
}

/// What the staged text changes in the notes the vault has, but for the day they were updated.
pub(crate) fn changes<'s>(
    vault: &Vault,
    staged: impl IntoIterator<Item = (&'s String, &'s Option<String>)>,
) -> Vec<Change> {
    let mut out = Vec::new();
    for (rel, text) in staged {
        let (Some(i), Some(text)) = (vault.index_of(rel), text) else {
            continue;
        };
        let was = &vault.notes[i];
        let now = Note::parse(rel.clone(), text);
        let mut fields: Vec<&String> = was.meta.iter().chain(&now.meta).map(|(f, _)| f).collect();
        fields.sort();
        fields.dedup();
        for f in fields.into_iter().filter(|f| *f != "updated") {
            let (a, b) = (was.values(f), now.values(f));
            if a != b {
                out.push(Change {
                    note: was.stem.clone(),
                    field: f.clone(),
                    was: a,
                    now: b,
                });
            }
        }
    }
    out
}
