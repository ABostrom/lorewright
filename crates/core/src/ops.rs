//! The commands. Each one stages its edits in a [`Tx`], keeps two-way links in step, and bumps
//! `updated:` on every note it changes. Nothing is written until the caller commits the plan.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;

use crate::fm::{self, Value, as_link, list_items, same_item};
use crate::hook::{self, HookCx};
use crate::note::{Note, folded, links, scalar, split_frontmatter};
use crate::tx::{Plan, Tx};
use crate::types::Schema;
use crate::vault::{Target, Vault};

static TODAY: std::sync::RwLock<Option<String>> = std::sync::RwLock::new(None);

/// Say what day it is, for a plugin's sandbox: its host tells it.
pub fn set_today(day: Option<String>) {
    *TODAY.write().unwrap_or_else(|e| e.into_inner()) = day;
}

/// Today as `YYYY-MM-DD` (UTC).
pub fn today() -> String {
    if let Some(day) = TODAY.read().unwrap_or_else(|e| e.into_inner()).clone() {
        return day;
    }
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

/// A field just written, its number out of the quotes that would make it text.
fn as_number(text: String, field: &str, v: &str) -> String {
    match v.parse::<f64>() {
        Ok(n) if n.is_finite() => text.replacen(&format!("\n{field}: '{v}'"), &format!("\n{field}: {v}"), 1),
        _ => text,
    }
}

pub struct Ops<'a> {
    vault: &'a Vault,
    schema: Option<&'a Schema>,
    tx: Tx<'a>,
    today: String,
    /// One line per thing done, for the summary.
    pub log: Vec<String>,
    /// Notes created in this transaction: name -> path.
    created: Vec<(String, String)>,
    /// Notes renamed or moved in this transaction: old path -> new path.
    moved: Vec<(String, String)>,
}

/// A change worked out but not yet checked or written, as plain data: what a plugin in its sandbox
/// hands back ([`Ops::into_change`]) for Lorewright to stage ([`Ops::stage`]), check and write.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[non_exhaustive]
pub struct Change {
    pub label: String,
    /// Each file's text before and after: `before` is how a change that has gone stale is told.
    pub edits: Vec<crate::tx::Edit>,
    /// Notes renamed or moved: old path, new path.
    pub moved: Vec<(String, String)>,
    /// Notes made: name, path.
    pub created: Vec<(String, String)>,
    /// One line per thing done, for the summary.
    pub log: Vec<String>,
}

impl Change {
    pub fn is_empty(&self) -> bool {
        self.edits.is_empty()
    }

    /// Whether `rel` is the new name in a rename that only changes letter case. Its `before` is
    /// None though a case-insensitive disk finds the old file there.
    fn is_case_rename(&self, rel: &str) -> bool {
        self.moved
            .iter()
            .any(|(from, to)| to == rel && from != to && folded(from) == folded(to))
    }
}

/// What a change does to one file, for showing it before it is made.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Shown {
    pub rel: String,
    /// Its new path, when it is renamed or moved.
    pub to: Option<String>,
    /// It is made by the change.
    pub new: bool,
    /// It is deleted by the change.
    pub gone: bool,
    /// The lines that go (false) and come (true), in order.
    pub lines: Vec<(bool, String)>,
}

impl Change {
    /// The change file by file. A renamed one is a file with a new name, not one deleted and one made.
    pub fn shown(&self) -> Vec<Shown> {
        let edit = |rel: &str| self.edits.iter().find(|e| e.rel == rel);
        let mut out = Vec::new();
        for e in &self.edits {
            if self
                .moved
                .iter()
                .any(|(from, to)| *to == e.rel && edit(from).is_some())
            {
                continue;
            }
            let to = self
                .moved
                .iter()
                .find(|(from, _)| *from == e.rel)
                .map(|(_, to)| to);
            let after = to.and_then(|to| edit(to)).unwrap_or(e).after.as_deref();
            let before = e.before.as_deref();
            let diff = similar::TextDiff::from_lines(before.unwrap_or(""), after.unwrap_or(""));
            let lines = diff.iter_all_changes().filter_map(|c| {
                let line = c.value().trim_end_matches(['\n', '\r']).to_string();
                match c.tag() {
                    similar::ChangeTag::Equal => None,
                    tag => Some((tag == similar::ChangeTag::Insert, line)),
                }
            });
            out.push(Shown {
                rel: e.rel.clone(),
                to: to.cloned(),
                new: before.is_none(),
                gone: after.is_none(),
                lines: lines.collect(),
            });
        }
        out
    }
}

/// What [`Ops::mark`] remembers.
pub struct Mark {
    staged: std::collections::BTreeMap<String, Option<String>>,
    log: usize,
    created: usize,
    moved: usize,
}

/// Field values to set: (field, values).
pub type Fields = Vec<(String, Vec<String>)>;

// The display part keeps a `\` before its `|`: `[[Name\|shown]]` is a link inside a table row.
static LINK_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(!?)\[\[([^\[\]|#^\\]*)([#^][^\[\]|\\]*)?(\\?\|[^\[\]]*)?\]\]").unwrap());

/// A wikilink as it is written: `![[target#anchor|shown]]`.
pub(crate) struct Wikilink<'t> {
    /// Where it starts in the text.
    pub at: usize,
    pub whole: &'t str,
    pub bang: &'t str,
    pub target: &'t str,
    /// With its `#` or `^`.
    pub anchor: &'t str,
    /// With its `|`, and the `\` before that in a table.
    pub shown: &'t str,
}

/// `text` with each wikilink outside code as `with` gives it. Code in what a link shows is no more than
/// that: ``[[Mill#Wheel|`wheel`]]`` is a link.
pub(crate) fn each_link(text: &str, with: impl Fn(&Wikilink) -> String) -> String {
    let body = text.len() - crate::note::split_frontmatter(text).1.len();
    // The same text, byte for byte, but for the code: what is found there is found here.
    let seen = text[..body].to_string() + &crate::note::blank_code(&text[body..]);
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    for c in LINK_RE.captures_iter(&seen) {
        let part = |n: usize| c.get(n).map_or("", |m| &text[m.range()]);
        out.push_str(&text[done..c.get_match().start()]);
        out.push_str(&with(&Wikilink {
            at: c.get_match().start(),
            whole: part(0),
            bang: part(1),
            target: part(2).trim(),
            anchor: part(3),
            shown: part(4),
        }));
        done = c.get_match().end();
    }
    out + &text[done..]
}

impl<'a> Ops<'a> {
    pub fn new(vault: &'a Vault, schema: Option<&'a Schema>, label: impl Into<String>) -> Self {
        Ops {
            vault,
            schema,
            tx: Tx::new(vault, label),
            today: today(),
            log: Vec::new(),
            created: Vec::new(),
            moved: Vec::new(),
        }
    }

    pub fn vault(&self) -> &'a Vault {
        self.vault
    }

    pub fn schema(&self) -> Option<&'a Schema> {
        self.schema
    }

    /// The vault with what is staged so far, for a step that must see the ones before it.
    pub fn so_far(&self) -> std::borrow::Cow<'a, Vault> {
        let staged = self.tx.staged();
        if staged.is_empty() {
            return std::borrow::Cow::Borrowed(self.vault);
        }
        let mut next = self.vault.clone();
        next.put_many(staged.iter().map(|(rel, t)| (rel.as_str(), t.as_deref())));
        next.plan_files(staged.iter().map(|(rel, t)| (rel.as_str(), t.as_deref())));
        std::borrow::Cow::Owned(next)
    }

    /// The transaction underneath, for steps that write whole files (the build's map steps).
    pub fn tx_mut(&mut self) -> &mut Tx<'a> {
        &mut self.tx
    }

    /// Notes created in this transaction: (name, path).
    pub fn created(&self) -> &[(String, String)] {
        &self.created
    }

    /// Where a path ends up after the renames and moves staged so far.
    pub fn follow(&self, rel: &str) -> String {
        let mut rel = rel.to_string();
        while let Some((_, to)) = self.moved.iter().find(|(from, _)| *from == rel) {
            rel = to.clone();
        }
        rel
    }

    /// A point to come back to with [`Ops::back_to`]: what is staged and logged so far.
    pub fn mark(&self) -> Mark {
        Mark {
            staged: self.tx.staged(),
            log: self.log.len(),
            created: self.created.len(),
            moved: self.moved.len(),
        }
    }

    /// Take back everything done since `mark` (a hook that failed half-way).
    pub fn back_to(&mut self, mark: Mark) {
        self.tx.restore(mark.staged);
        self.log.truncate(mark.log);
        self.created.truncate(mark.created);
        self.moved.truncate(mark.moved);
    }

    /// Finish without checking or writing: the change as data, for whoever will (see [`Change`]).
    pub fn into_change(self) -> Change {
        let label = self.tx.label().to_string();
        let plan = self.tx.plan(None);
        Change {
            label,
            edits: plan.edits,
            moved: self.moved,
            created: self.created,
            log: self.log,
        }
    }

    /// Stage a change worked out elsewhere, against this vault. Refused, staging nothing, when a
    /// file it touches isn't as it was then.
    pub fn stage(&mut self, change: Change) -> Result<(), String> {
        if let Some(e) = change
            .edits
            .iter()
            .find(|e| self.tx.read(&e.rel) != e.before && !change.is_case_rename(&e.rel))
        {
            return Err(crate::tx::TxError::Conflict(e.rel.clone()).to_string());
        }
        for e in change.edits {
            match e.after {
                Some(text) => self.tx.write(&e.rel, text),
                None => self.tx.delete(&e.rel),
            }
        }
        self.moved.extend(change.moved);
        self.created.extend(change.created);
        self.log.extend(change.log);
        Ok(())
    }

    /// Finish: the edits, their diff and the checker's verdict. Commit it or drop it.
    pub fn plan(self) -> Plan {
        let mut plan = self.tx.plan(self.schema);
        plan.moved = self.moved;
        plan
    }

    /// A note by name, alias-free link target, or vault path. Follows renames made in this transaction.
    pub fn resolve(&self, name: &str) -> Result<String, String> {
        let name = scalar(name.trim());
        let target = links(name).first().cloned().unwrap_or_else(|| name.to_string());
        let mut rel =
            if let Some((_, rel)) = self.created.iter().find(|(n, _)| n.eq_ignore_ascii_case(&target)) {
                rel.clone()
            } else if target.ends_with(".md")
                && (self.created.iter().any(|(_, r)| *r == target) || self.vault.index_of(&target).is_some())
            {
                target.clone()
            } else {
                match self.vault.resolve(&target) {
                    Some(Target::Note(i)) => self.vault.notes[i].rel.clone(),
                    _ => {
                        return Err(match self.vault.suggest(&target) {
                            Some(s) => format!("no note called '{target}' (did you mean '{s}'?)"),
                            None => format!("no note called '{target}'"),
                        });
                    }
                }
            };
        while let Some((_, to)) = self.moved.iter().find(|(from, _)| *from == rel) {
            rel = to.clone();
        }
        Ok(rel)
    }

    pub fn text(&self, rel: &str) -> Result<String, String> {
        self.tx.read(rel).ok_or_else(|| format!("{rel} doesn't exist"))
    }

    pub fn note(&self, rel: &str) -> Result<Note, String> {
        Ok(Note::parse(
            rel.to_string(),
            &self.text(rel)?.replace("\r\n", "\n"),
        ))
    }

    pub(crate) fn stem(rel: &str) -> String {
        crate::note::stem_of(rel).to_string()
    }

    /// Stage new text for a note, bumping `updated:` if it changed and holds a day.
    pub(crate) fn put(&mut self, rel: &str, text: String) -> Result<(), String> {
        let old = self.text(rel).ok();
        if old.as_deref() == Some(text.as_str()) {
            return Ok(());
        }
        let text = if fm::get(&text, "updated").is_some_and(|v| fm::takes_day(&v)) {
            fm::set(&text, "updated", &Value::Scalar(self.today.clone()))
        } else {
            text
        };
        self.tx.write(rel, text);
        Ok(())
    }

    /// A field's type: from the note's traits, else from the fields every note may have
    /// (`_common.toml`), so `set <note> tags x` writes a list as the schema says.
    fn field_kind(&self, note: &Note, field: &str) -> String {
        self.schema
            .and_then(|s| {
                (s.field_or_common(&note.traits, field))
                    .or_else(|| s.field_or_common(&note.traits, &field.to_lowercase()))
            })
            .map(|f| f.kind.clone())
            .unwrap_or_default()
    }

    /// The field as the note spells it (`Owner` for `owner`), once sure that writing it loses nothing:
    /// not one with fields inside it, unless to clear it, nor a new one by a name that can't be read back.
    fn writable(&self, note: &Note, field: &str, clears: bool) -> Result<String, String> {
        let field = field.trim();
        let named = |same: &dyn Fn(&str) -> bool| note.meta.iter().find(|(k, _)| same(k));
        let own = named(&|k| k == field).or_else(|| named(&|k| k.eq_ignore_ascii_case(field)));
        if let Some((k, raw)) = own {
            if !clears && fm::is_structured(raw) {
                return Err(format!(
                    "{}'s {k} has fields or lists inside it, which this would lose: change it in the note's text",
                    note.stem
                ));
            }
            return Ok(k.clone());
        }
        let raw = self.text(&note.rel)?;
        if fm::get(&raw, field).is_some() || crate::note::key_line(&format!("{field}:")).is_some() {
            return Ok(field.to_string());
        }
        Err(match field.split_once('.') {
            Some((outer, _)) if note.field(outer).is_some_and(fm::is_structured) => {
                format!("{field} is inside {outer}: change it in the note's text")
            }
            _ => format!(
                "a field can't be called '{field}': letters, digits, spaces, - and _ only, a letter first"
            ),
        })
    }

    /// Text over several lines (`|`) is no list's item.
    fn listable(note: &Note, field: &str) -> Result<(), String> {
        let raw = note.field(field).unwrap_or("").trim();
        match raw.starts_with(['|', '>']) && raw.contains('\n') {
            true => Err(format!(
                "{}'s {field} is a text of several lines, not a list",
                note.stem
            )),
            false => Ok(()),
        }
    }

    /// Set a field. Lists take several values; link fields get `[[...]]` added. Keeps two-way
    /// links in step: the old parent loses this note from its list, the new one gains it.
    pub fn set(
        &mut self,
        name: &str,
        field: &str,
        values: impl IntoIterator<Item: AsRef<str>>,
    ) -> Result<(), String> {
        let values: Vec<String> = values.into_iter().map(|v| v.as_ref().to_string()).collect();
        self.set_inner(name, field, &values, true)
    }

    /// Empty a field.
    pub fn clear(&mut self, name: &str, field: &str) -> Result<(), String> {
        self.set_inner(name, field, &[], true)
    }

    fn set_inner(&mut self, name: &str, field: &str, values: &[String], cascade: bool) -> Result<(), String> {
        let rel = self.resolve(name)?;
        let note = self.note(&rel)?;
        let clears = values.iter().all(|v| v.trim().is_empty());
        let field = &self.writable(&note, field, clears)?;
        let kind = self.field_kind(&note, field);
        let is_link = kind.contains("link");
        let is_list = kind.starts_with("list")
            || (kind.is_empty()
                && note.field(field).is_some_and(|v| {
                    list_items(v).len() > 1
                        || v.trim_start().starts_with('[') && !v.trim_start().starts_with("[[")
                }))
            || values.len() > 1;
        let items: Vec<String> = values
            .iter()
            .map(|v| v.trim())
            .filter(|v| !v.is_empty())
            .map(|v| {
                if is_link {
                    as_link(v)
                } else {
                    scalar(v).to_string()
                }
            })
            .collect();
        if let Some(allowed) = self
            .schema
            .and_then(|s| s.field(&note.traits, field))
            .map(|f| &f.values)
            && !allowed.is_empty()
            && let Some(bad) = items
                .iter()
                .find(|v| !allowed.iter().any(|a| a.eq_ignore_ascii_case(v)))
        {
            return Err(format!(
                "{field} can't be '{bad}'; it is one of: {}",
                allowed.join(", ")
            ));
        }
        if is_link && cascade {
            for v in &items {
                self.resolve(v).map_err(|e| format!("{field}: {e}"))?;
            }
        }
        let old: Vec<String> = note.field(field).map(list_items).unwrap_or_default();
        let value = if is_list {
            Value::List(items.clone())
        } else {
            Value::Scalar(items.first().cloned().unwrap_or_default())
        };
        let mut text = fm::set(&self.text(&rel)?, field, &value);
        if let Value::Scalar(v) = &value
            && matches!(kind.as_str(), "number" | "int" | "integer" | "float")
        {
            text = as_number(text, field, v);
        }
        self.put(&rel, text)?;
        self.log.push(format!("set {}.{field}", note.stem));
        if cascade && is_link {
            let removed: Vec<&String> = old
                .iter()
                .filter(|o| !items.iter().any(|n| same_item(o, n)))
                .collect();
            let added: Vec<&String> = items
                .iter()
                .filter(|n| !old.iter().any(|o| same_item(o, n)))
                .collect();
            for r in removed {
                self.unlink_inverse(&note, field, r)?;
            }
            for a in added {
                self.link_inverse(&note, field, a)?;
            }
        }
        Ok(())
    }

    /// The other side of `note.field -> target`, for each two-way rule that covers it.
    fn inverses(&self, note: &Note, field: &str, target: &Note) -> Vec<String> {
        let Some(schema) = self.schema else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for r in schema.two_way() {
            if note.traits.contains(&r.child) && r.child_field == field && target.traits.contains(&r.parent) {
                out.push(r.parent_field.clone());
            } else if note.traits.contains(&r.parent)
                && r.parent_field == field
                && target.traits.contains(&r.child)
            {
                out.push(r.child_field.clone());
            }
        }
        out.sort();
        out.dedup();
        out
    }

    pub(crate) fn link_inverse(&mut self, note: &Note, field: &str, target: &str) -> Result<(), String> {
        let Ok(trel) = self.resolve(target) else {
            return Ok(());
        };
        let tnote = self.note(&trel)?;
        let me = format!("[[{}]]", note.stem);
        for inv in self.inverses(note, field, &tnote) {
            let kind = self.field_kind(&tnote, &inv);
            let inv = self.writable(&tnote, &inv, false)?;
            if kind.starts_with("list") {
                if let Some(t) = fm::add_item(&self.text(&trel)?, &inv, &me) {
                    self.put(&trel, t)?;
                    self.log
                        .push(format!("  + {}.{inv} += {}", tnote.stem, note.stem));
                }
            } else {
                // A single link: point it here, and take the target out of its old parent's list.
                let current = tnote.field(&inv).map(list_items).unwrap_or_default();
                if current.iter().any(|c| same_item(c, &me)) {
                    continue;
                }
                self.set_inner(&trel, &inv, std::slice::from_ref(&me), false)?;
                for old in current {
                    if let Ok(orel) = self.resolve(&old) {
                        let onote = self.note(&orel)?;
                        // The old parent may be of another kind, whose list has another name.
                        for list in self.inverses(&tnote, &inv, &onote) {
                            let gone =
                                fm::remove_item(&self.text(&orel)?, &list, &format!("[[{}]]", tnote.stem));
                            if let Some(t) = gone {
                                self.put(&orel, t)?;
                                self.log
                                    .push(format!("  - {}.{list} -= {}", onote.stem, tnote.stem));
                            }
                        }
                    }
                }
                self.log.push(format!("  ~ {}.{inv} = {}", tnote.stem, note.stem));
            }
        }
        Ok(())
    }

    fn unlink_inverse(&mut self, note: &Note, field: &str, target: &str) -> Result<(), String> {
        let Ok(trel) = self.resolve(target) else {
            return Ok(());
        };
        let tnote = self.note(&trel)?;
        let me = format!("[[{}]]", note.stem);
        for inv in self.inverses(note, field, &tnote) {
            let kind = self.field_kind(&tnote, &inv);
            let inv = self.writable(&tnote, &inv, false)?;
            if kind.starts_with("list") {
                if let Some(t) = fm::remove_item(&self.text(&trel)?, &inv, &me) {
                    self.put(&trel, t)?;
                    self.log
                        .push(format!("  - {}.{inv} -= {}", tnote.stem, note.stem));
                }
            } else if tnote
                .field(&inv)
                .map(list_items)
                .unwrap_or_default()
                .iter()
                .any(|c| same_item(c, &me))
            {
                self.set_inner(&trel, &inv, &[], false)?;
                self.log.push(format!("  ~ {}.{inv} cleared", tnote.stem));
            }
        }
        Ok(())
    }

    /// Set a field to a bare number (`year: 450`, not `'450'`), the way plugins that read numbers
    /// want it.
    pub fn set_number(&mut self, name: &str, field: &str, value: f64) -> Result<(), String> {
        let rel = self.resolve(name)?;
        let note = self.note(&rel)?;
        let field = &self.writable(&note, field, false)?;
        let v = if (value - value.round()).abs() < 1e-9 {
            format!("{}", value.round() as i64)
        } else {
            format!("{value}")
        };
        let text = fm::set(&self.text(&rel)?, field, &Value::Scalar(v.clone()));
        let text = as_number(text, field, &v);
        self.put(&rel, text)?;
        self.log.push(format!("set {}.{field}", note.stem));
        Ok(())
    }

    /// Add items to a list field (two-way kept).
    pub fn add(&mut self, name: &str, field: &str, items: &[String]) -> Result<(), String> {
        let rel = self.resolve(name)?;
        let note = self.note(&rel)?;
        let field = &self.writable(&note, field, false)?;
        Self::listable(&note, field)?;
        let mut cur = note.field(field).map(list_items).unwrap_or_default();
        let is_link = self.field_kind(&note, field).contains("link");
        for i in items {
            let i = if is_link { as_link(i) } else { i.clone() };
            if !cur.iter().any(|c| same_item(c, &i)) {
                cur.push(i);
            }
        }
        if !self.field_kind(&note, field).starts_with("list") && cur.len() == 1 {
            // Still a list on disk, even with one item.
            let text = fm::set(&self.text(&rel)?, field, &Value::List(Vec::new()));
            self.put(&rel, text)?;
        }
        self.set_list(name, field, cur)
    }

    /// Remove items from a list field (two-way kept).
    pub fn remove(&mut self, name: &str, field: &str, items: &[String]) -> Result<(), String> {
        if items.is_empty() {
            return self.clear(name, field);
        }
        let rel = self.resolve(name)?;
        let note = self.note(&rel)?;
        let field = &self.writable(&note, field, false)?;
        Self::listable(&note, field)?;
        if note.field(field).is_none() {
            return Ok(());
        }
        let cur: Vec<String> = note
            .field(field)
            .map(list_items)
            .unwrap_or_default()
            .into_iter()
            .filter(|c| !items.iter().any(|i| same_item(c, i)))
            .collect();
        if note.values(field).len() == cur.len() {
            return Ok(());
        }
        self.set_list(name, field, cur)
    }

    pub(crate) fn set_list(&mut self, name: &str, field: &str, items: Vec<String>) -> Result<(), String> {
        let rel = self.resolve(name)?;
        let note = self.note(&rel)?;
        let old: Vec<String> = note.field(field).map(list_items).unwrap_or_default();
        let text = fm::set(&self.text(&rel)?, field, &Value::List(items.clone()));
        self.put(&rel, text)?;
        self.log.push(format!("set {}.{field}", note.stem));
        if self.field_kind(&note, field).contains("link")
            || items.iter().chain(&old).any(|i| i.contains("[["))
        {
            for r in old.iter().filter(|o| !items.iter().any(|n| same_item(o, n))) {
                self.unlink_inverse(&note, field, r)?;
            }
            for a in items.iter().filter(|n| !old.iter().any(|o| same_item(o, n))) {
                self.link_inverse(&note, field, a)?;
            }
        }
        Ok(())
    }

    /// Every note path, with this transaction's creations and moves applied.
    fn all_rels(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .vault
            .notes
            .iter()
            .map(|n| {
                let mut r = n.rel.clone();
                while let Some((_, to)) = self.moved.iter().find(|(f, _)| *f == r) {
                    r = to.clone();
                }
                r
            })
            .collect();
        out.extend(self.created.iter().map(|(_, r)| r.clone()));
        out.sort();
        out.dedup();
        out
    }

    /// Rename a note and rewrite every link to it, Markdown ones too (display text is kept). The old name can stay as an
    /// alias. Fires [`hook::NOTE_RENAMED`], whose edits join this transaction.
    pub fn rename(&mut self, name: &str, new_name: &str, keep_alias: bool) -> Result<(), String> {
        let rel = self.resolve(name)?;
        let old_stem = Self::stem(&rel);
        let new_name = new_name.trim();
        let new_name = new_name.strip_suffix(".md").unwrap_or(new_name);
        if let Some(why) = crate::vault::name_problem(new_name) {
            return Err(why);
        }
        if self
            .vault
            .resolve(new_name)
            .is_some_and(|t| t != Target::Note(self.vault.index_of(&rel).unwrap_or(usize::MAX)))
        {
            return Err(format!("a note called '{new_name}' already exists"));
        }
        let new_rel = match rel.rsplit_once('/') {
            Some((dir, _)) => format!("{dir}/{new_name}.md"),
            None => format!("{new_name}.md"),
        };
        // Rewrite links everywhere, this note included. One that leads to another note of the same name
        // stays, and so does one in code, which is an example.
        let me = self.vault.index_of(&rel);
        let elsewhere = |to: Option<usize>| me.is_some() && to.is_some() && to != me;
        // In any case, and in any alphabet, as links are read.
        let old = folded(&old_stem);
        let called = |name: &str| folded(name) == old;
        let mut touched = 0;
        for r in self.all_rels() {
            let Ok(text) = self.text(&r) else { continue };
            let from = self.vault.index_of(&r);
            let relink = |l: &Wikilink| {
                let target = l.target;
                let base = target.rsplit('/').next().unwrap_or(target);
                let named = [base, base.trim_end_matches(".md")];
                // Folders above the notes' own (`docs/Y/Bell`) are no part of their paths.
                let ends = target.match_indices(['/', '\\']).map(|(i, _)| &target[i + 1..]);
                let to = [target]
                    .into_iter()
                    .chain(ends)
                    .find_map(|t| match self.vault.resolve(t) {
                        Some(Target::Note(i)) => Some(i),
                        _ => None,
                    });
                // `[[Bell]]` and `[[../Hills/Bell]]` hang on the folder of the note they are in.
                let near =
                    target.starts_with("./") || target.starts_with("../") || !target.contains(['/', '\\']);
                let ours = match from.filter(|_| near && me.is_some()) {
                    Some(i) => self.vault.resolve_from(i, target) == me.map(Target::Note),
                    None => !elsewhere(to),
                };
                if ours && named.iter().any(|n| called(n)) {
                    format!("{}[[{new_name}{}{}]]", l.bang, l.anchor, l.shown)
                } else {
                    l.whole.to_string()
                }
            };
            let out = each_link(&text, relink);
            // One whose path leads nowhere never led here.
            let ours = |l: &crate::mdlink::MdLink| {
                called(&l.name) && from.is_none_or(|i| me.is_none() || self.vault.led_to(i, l) == me)
            };
            let out = crate::mdlink::relinked(&out, new_name, ours).unwrap_or(out);
            if out != text {
                touched += 1;
                self.put(&r, out)?;
            }
        }
        let mut text = self.text(&rel)?;
        if keep_alias {
            let field = self.writable(&self.note(&rel)?, "aliases", false)?;
            text = fm::add_item(&text, &field, &old_stem).unwrap_or(text);
        }
        if let Some(h) = text.lines().find(|l| l.trim() == format!("# {old_stem}")) {
            text = text.replacen(h, &format!("# {new_name}"), 1);
        }
        self.tx.delete(&rel);
        self.tx.write(&new_rel, text);
        self.moved.push((rel.clone(), new_rel.clone()));
        self.log.push(format!(
            "renamed {old_stem} -> {new_name} ({touched} notes relinked)"
        ));
        // Plugins carry the new name into what they keep by note name, as part of this change.
        self.tell(hook::NOTE_RENAMED, &[(rel, new_rel)]);
        Ok(())
    }

    /// Tell the plugins that listen at `point` of notes with a new path, as part of this change.
    fn tell(&mut self, point: &str, went: &[(String, String)]) {
        if !hook::listening(point) {
            return;
        }
        let vault = self.vault;
        let files: Vec<String> = went
            .iter()
            .flat_map(|(old, new)| [old.clone(), new.clone()])
            .collect();
        let cx = HookCx {
            root: Some(&vault.root),
            vault: Some(vault),
            schema: self.schema,
            files: &files,
            ..HookCx::new(point)
        };
        hook::event(&cx, self);
    }

    /// Refuse a field the note's traits don't have (or every note has, from `_common.toml`), unless
    /// the note has it already: a typo like
    /// `provnce` would otherwise quietly add a new field. Says which field was probably meant.
    pub fn check_field(&self, name: &str, field: &str) -> Result<(), String> {
        let rel = self.resolve(name)?;
        let note = self.note(&rel)?;
        if self.schema.is_none_or(|s| s.common.contains_key(field))
            || note.field(field).is_some()
            || field.starts_with('_')
            || matches!(
                field,
                "components"
                    | "status"
                    | "tags"
                    | "aliases"
                    | "created"
                    | "updated"
                    | "publish"
                    | crate::visibility::HIDDEN_FIELDS
            )
        {
            return Ok(());
        }
        let skeleton = self.skeleton(&note.traits, "x").unwrap_or_default();
        let known: Vec<String> = split_frontmatter(&skeleton)
            .0
            .unwrap_or("")
            .lines()
            .filter(|l| !l.starts_with([' ', '-', '#']))
            .filter_map(|l| l.split_once(':').map(|(k, _)| k.trim().to_string()))
            .collect();
        if known.iter().any(|k| k == field) {
            return Ok(());
        }
        let hint = crate::vault::closest(field, known.iter().map(String::as_str))
            .map(|k| format!(" Did you mean '{k}'?"))
            .unwrap_or_default();
        let whose = match note.traits.as_slice() {
            [] => format!("{} has no traits, so no field '{field}'.", note.stem),
            traits => format!(
                "{}'s traits ({}) have no field '{field}'.",
                note.stem,
                traits.join(", ")
            ),
        };
        Err(format!("{whose}{hint} (--force adds it anyway)"))
    }

    /// Turn a plain-text mention into a link: on `line` (1-based) of `in_note`, the first unlinked
    /// `said` becomes `[[target]]` (or `[[target|said]]`).
    pub fn link_mention(
        &mut self,
        in_note: &str,
        line: usize,
        said: &str,
        target: &str,
    ) -> Result<(), String> {
        let rel = self.resolve(in_note)?;
        let text = self.text(&rel)?;
        let mut lines: Vec<&str> = text.split_inclusive('\n').collect();
        let k = line
            .checked_sub(1)
            .filter(|&k| k < lines.len())
            .ok_or("that line isn't there any more")?;
        let longer = match self.vault.resolve(target) {
            Some(Target::Note(i)) => crate::search::longer_names(self.vault, i),
            _ => Vec::new(),
        };
        // A name may be broken over this line and the next.
        let two = lines[k..].iter().take(2).copied().collect::<String>();
        let linked = |written: &str| {
            let body = written.trim_end_matches(['\n', '\r']);
            let fixed = crate::search::link_in_line_except(body, said, target, &longer)?;
            Some(fixed + &written[body.len()..])
        };
        let (new, taken) = (linked(lines[k]).map(|l| (l, 1)))
            .or_else(|| linked(&two).map(|l| (l, 2)))
            .ok_or_else(|| format!("'{said}' isn't on that line any more"))?;
        lines.splice(k..lines.len().min(k + taken), [new.as_str()]);
        let out: String = lines.concat();
        self.log
            .push(format!("linked {said} to [[{target}]] in {}", Self::stem(&rel)));
        self.put(&rel, out)
    }

    /// Delete a note. Links to it stay as they are and show as unwritten; `undo` brings it back.
    pub fn delete(&mut self, name: &str) -> Result<(), String> {
        let rel = self.resolve(name)?;
        self.tx.delete(&rel);
        self.log.push(format!("deleted {}", Self::stem(&rel)));
        Ok(())
    }

    /// Mend the links that would lead elsewhere, or nowhere, once these notes (old path, new path) have
    /// moved: those with folders in them, and a bare name that two notes share. Gives how many notes
    /// changed.
    fn relink_moved(&mut self, moves: &[(String, String)]) -> Result<usize, String> {
        let mut was = self.vault.clone();
        let staged = self.tx.staged();
        was.put_many(staged.iter().map(|(rel, text)| (rel.as_str(), text.as_deref())));
        let mut texts = Vec::new();
        for (old, new) in moves {
            texts.push((old.as_str(), None));
            texts.push((new.as_str(), Some(self.text(old)?)));
        }
        let mut will = was.clone();
        will.put_many(texts.iter().map(|(rel, text)| (*rel, text.as_deref())));
        let moved: HashMap<&str, &str> = moves.iter().map(|(old, new)| (&**old, &**new)).collect();
        let moved = |rel: &str| moved.get(rel).map(|new| new.to_string());
        let stems: HashSet<String> = moves.iter().map(|(old, _)| folded(&Self::stem(old))).collect();

        let mut touched = 0;
        for i in 0..was.notes.len() {
            let from = was.notes[i].rel.clone();
            let from_new = moved(&from);
            let from_will = from_new.clone().unwrap_or_else(|| from.clone());
            let Some(k) = will.index_of(&from_will) else {
                continue;
            };
            let text = self.text(&from)?;
            let wiki = |l: &Wikilink| {
                let same = || l.whole.to_string();
                let target = l.target;
                let named = target.rsplit(['/', '\\']).next().unwrap_or(target);
                let named = folded(named);
                // What a moved note's own bare links mean can change with its folder.
                if from_new.is_none()
                    && !stems.contains(&named)
                    && !stems.contains(named.trim_end_matches(".md"))
                {
                    return same();
                }
                let Some(Target::Note(j)) = was.resolve_from(i, target) else {
                    return same();
                };
                let to = &was.notes[j].rel;
                let to = moved(to).unwrap_or_else(|| to.clone());
                if matches!(will.resolve_from(k, target), Some(Target::Note(n)) if will.notes[n].rel == to) {
                    return same();
                }
                let path = match target.ends_with(".md") {
                    true => to.as_str(),
                    false => to.strip_suffix(".md").unwrap_or(&to),
                };
                format!("{}[[{path}{}{}]]", l.bang, l.anchor, l.shown)
            };
            let out = each_link(&text, wiki);
            let path = |l: &crate::mdlink::MdLink| {
                if from_new.is_none() && !stems.contains(&folded(&l.name)) {
                    return None;
                }
                let to = &was.notes[was.led_to(i, l)?].rel;
                let to_will = moved(to).unwrap_or_else(|| to.clone());
                // As it was written, with its `.md` or without.
                let bare = crate::mdlink::without_md(&l.path).len() == l.path.len();
                let as_was = |path: String| match bare {
                    true => crate::mdlink::without_md(&path).to_string(),
                    false => path,
                };
                // From the note's own folder, as Markdown has it, or from the notes' folder.
                let beside = as_was(crate::mdlink::between(&from, to));
                if l.path.starts_with('.') || folded(&beside) == folded(&l.path) {
                    return Some(as_was(crate::mdlink::between(&from_will, &to_will)));
                }
                let finds = will.led_to(k, l).is_some_and(|n| will.notes[n].rel == to_will);
                (!finds || (l.path.contains('/') && moved(to).is_some())).then(|| as_was(to_will))
            };
            let out = crate::mdlink::repathed(&out, path).unwrap_or(out);
            let is_file = |rel: &str| self.vault.docs.join(rel).is_file();
            let kept = from_new.as_ref();
            let kept = kept.and_then(|to| crate::mdlink::files_kept(&out, &from, to, is_file));
            let out = kept.unwrap_or(out);
            if out != text {
                touched += 1;
                self.put(&from, out)?;
            }
        }
        Ok(touched)
    }

    /// Move a note to another folder (under docs/). Links to it that name its folder are mended, and so
    /// are its own Markdown links.
    pub fn move_to(&mut self, name: &str, folder: &str) -> Result<(), String> {
        self.move_all([name], folder)
    }

    /// Whether a note is at this path already, but for the ones on their way out. Paths that differ only
    /// in case, or in how an accent is written, are one file on Windows and on a Mac.
    fn twin(&self, rel: &str, leaving: impl Fn(&str) -> bool) -> bool {
        let mut named = self.vault.named(crate::note::stem_of(rel));
        named.any(|n| folded(&n.rel) == folded(rel) && !leaving(&n.rel))
    }

    /// [`move_to`](Self::move_to) for many notes at once, much quicker than one by one.
    pub fn move_all(
        &mut self,
        names: impl IntoIterator<Item: AsRef<str>>,
        folder: &str,
    ) -> Result<(), String> {
        let folder = folder_arg(folder)?;
        let mut moves: Vec<(String, String)> = Vec::new();
        let (mut going, mut taken) = (HashSet::new(), HashSet::new());
        for name in names {
            let rel = self.resolve(name.as_ref())?;
            let new_rel = match folder.as_str() {
                "" => format!("{}.md", Self::stem(&rel)),
                folder => format!("{folder}/{}.md", Self::stem(&rel)),
            };
            if new_rel == rel || !going.insert(rel.clone()) {
                continue;
            }
            let clash = self.twin(&new_rel, |n| n == rel);
            if self.text(&new_rel).is_ok() || clash || !taken.insert(folded(&new_rel)) {
                return Err(format!("{new_rel} is there already"));
            }
            moves.push((rel, new_rel));
        }
        if moves.is_empty() {
            return Ok(());
        }
        let relinked = self.relink_moved(&moves)?;
        for (rel, new_rel) in &moves {
            let text = self.text(rel)?;
            self.tx.delete(rel);
            self.tx.write(new_rel, text);
            self.log.push(format!("moved {rel} -> {new_rel}"));
            self.moved.push((rel.clone(), new_rel.clone()));
        }
        self.say_relinked(relinked);
        self.tell(hook::NOTE_MOVED, &moves);
        Ok(())
    }

    /// Rename or move a folder (under docs/): every note in it, and in its subfolders, moves along.
    /// Links are mended as [`move_to`](Self::move_to) does. Other files in the folder stay where they are.
    pub fn move_folder(&mut self, from: &str, to: &str) -> Result<(), String> {
        let (from, to) = (folder_arg(from)?, folder_arg(to)?);
        if from.is_empty() {
            return Err("name the folder to move".into());
        }
        if from == to {
            return Ok(());
        }
        if to == from || to.starts_with(&format!("{from}/")) {
            return Err(format!("can't move {from} inside itself"));
        }
        let inside: Vec<String> = self
            .vault
            .notes
            .iter()
            .map(|n| n.rel.clone())
            .filter(|r| r.starts_with(&format!("{from}/")))
            .collect();
        if inside.is_empty() {
            return Err(format!("no notes in a folder called '{from}'"));
        }
        let mut moves = Vec::new();
        for rel in &inside {
            let rest = &rel[from.len() + 1..];
            let new_rel = if to.is_empty() {
                rest.to_string()
            } else {
                format!("{to}/{rest}")
            };
            if self.twin(&new_rel, |n| inside.iter().any(|r| r == n)) {
                return Err(format!("{new_rel} is there already"));
            }
            moves.push((rel.clone(), new_rel));
        }
        let relinked = self.relink_moved(&moves)?;
        for (rel, new_rel) in &moves {
            let text = self.text(rel)?;
            self.tx.delete(rel);
            self.tx.write(new_rel, text);
            self.moved.push((rel.clone(), new_rel.clone()));
        }
        self.log
            .push(format!("moved {from} -> {to} ({} notes)", inside.len()));
        self.say_relinked(relinked);
        self.tell(hook::NOTE_MOVED, &moves);
        Ok(())
    }

    fn say_relinked(&mut self, notes: usize) {
        if notes > 0 {
            self.log.push(format!("  {notes} notes relinked"));
        }
    }

    /// The empty frontmatter and body for a trait, from its template (keys in template order). With
    /// no trait it is a plain note, which any folder can have, whether or not it has `.types/`.
    fn skeleton(&self, traits: &[String], title: &str) -> Result<String, String> {
        if traits.is_empty() {
            return Ok(format!("# {title}\n"));
        }
        let schema = self
            .schema
            .ok_or("this vault has no traits yet: `lorewright init` adds a few to start with")?;
        // A trait with statuses of its own starts at the first of them.
        let statuses = schema.field(traits, "status").map(|f| f.values.as_slice());
        let first = match statuses {
            Some([first, ..]) if !statuses.is_some_and(|s| s.iter().any(|v| v == "stub")) => first,
            _ => "stub",
        };
        let mut keys: Vec<(String, bool)> = Vec::new();
        let mut body: Vec<String> = Vec::new();
        for t in traits {
            let tr = schema
                .traits
                .get(t)
                .ok_or_else(|| format!("unknown trait '{t}'"))?;
            let tpl = tr
                .template
                .as_ref()
                .and_then(|p| std::fs::read_to_string(self.vault.root.join(p)).ok())
                .unwrap_or_default();
            let (fm_text, _) = split_frontmatter(&tpl);
            for line in fm_text.unwrap_or("").lines() {
                if let Some((k, v)) = line.split_once(':')
                    && !line.starts_with([' ', '-', '#'])
                {
                    let k = k.trim().to_string();
                    let v = v.split(" #").next().unwrap_or("").trim();
                    if !keys.iter().any(|(x, _)| *x == k) {
                        keys.push((k, v.starts_with('[')));
                    }
                }
            }
            for (k, f) in &tr.fields {
                if !keys.iter().any(|(x, _)| x == k) {
                    keys.push((k.clone(), f.kind.starts_with("list")));
                }
            }
            for h in &tr.body {
                if !body.contains(h) {
                    body.push(h.clone());
                }
            }
        }
        let mut fm_lines = Vec::new();
        for (k, is_list) in keys {
            let v = match k.as_str() {
                "components" => format!("[{}]", traits.join(", ")),
                "status" => fm::quote(first),
                "created" | "updated" => format!("'{}'", self.today),
                _ if is_list => "[]".to_string(),
                _ => "''".to_string(),
            };
            fm_lines.push(format!("{k}: {v}"));
        }
        if !fm_lines.iter().any(|l| l.starts_with("components:")) {
            fm_lines.insert(0, format!("components: [{}]", traits.join(", ")));
        }
        let mut out = format!("---\n{}\n---\n# {title}\n", fm_lines.join("\n"));
        for h in body {
            out.push_str(&format!("\n## {h}\n"));
        }
        Ok(out)
    }

    /// Create a note from its traits' templates in `folder`, then set fields (two-way kept).
    pub fn create(
        &mut self,
        traits: &[String],
        name: &str,
        folder: &str,
        fields: &[(String, Vec<String>)],
    ) -> Result<String, String> {
        let name = name.trim();
        if let Some(why) = crate::vault::name_problem(name) {
            return Err(why);
        }
        if self.vault.resolve(name).is_some()
            || self.created.iter().any(|(n, _)| n.eq_ignore_ascii_case(name))
        {
            return Err(format!("a note called '{name}' already exists"));
        }
        let folder = folder_arg(folder)?;
        let rel = if folder.is_empty() {
            format!("{name}.md")
        } else {
            format!("{folder}/{name}.md")
        };
        let text = self.skeleton(traits, name)?;
        self.tx.write(&rel, text);
        self.created.push((name.to_string(), rel.clone()));
        self.log.push(format!("created {rel}"));
        for (k, v) in fields {
            self.set(name, k, v)?;
        }
        Ok(rel)
    }

    /// Take out the fields a new note came with and nobody gave a value, but for `keep`. Only those its
    /// traits define go: they can be filled in later all the same. One only its template has stays.
    pub fn drop_unset(&mut self, name: &str, keep: &[&str]) -> Result<(), String> {
        let rel = self.resolve(name)?;
        let note = self.note(&rel)?;
        let mut text = self.text(&rel)?;
        for (field, value) in &note.meta {
            let known = self
                .schema
                .is_some_and(|s| s.field_or_common(&note.traits, field).is_some());
            if known && list_items(value).iter().all(String::is_empty) && !keep.contains(&field.as_str()) {
                text = fm::unset(&text, field);
            }
        }
        self.put(&rel, text)
    }

    /// Replace a note's body (everything after the frontmatter); the frontmatter stays as it is.
    pub fn set_body(&mut self, name: &str, body: &str) -> Result<(), String> {
        let rel = self.resolve(name)?;
        let text = self.text(&rel)?;
        let new = match split_frontmatter(&text).0 {
            // A note's body as read starts with the newline that ends the `---` line; one given
            // that way keeps it, one without gets it, so neither adds a blank line.
            Some(fm) if body.starts_with('\n') => format!("---\n{fm}\n---{body}"),
            Some(fm) => format!("---\n{fm}\n---\n{body}"),
            None => body.to_string(),
        };
        self.put(&rel, new)?;
        self.log.push(format!("{}: new text", Self::stem(&rel)));
        Ok(())
    }

    /// Write part of a note's text: the section under `heading` (everything to the next heading of
    /// the same or a higher level, sub-sections included), or the whole body with `None`.
    /// `Replace` swaps that part for `text`, `Append` adds `text` at its end. A heading the note
    /// lacks is added at the end of the body, one level below the note's first heading (`##`).
    pub fn write_text(
        &mut self,
        name: &str,
        heading: Option<&str>,
        text: &str,
        mode: Write,
    ) -> Result<(), String> {
        let rel = self.resolve(name)?;
        let note = self.note(&rel)?;
        let body = section_edit(&note.body, heading, text, mode);
        self.set_body(&rel, &body)?;
        if let Some(h) = heading {
            self.log.pop();
            let h = h.trim().trim_start_matches('#').trim();
            let called = |t: &str| t.eq_ignore_ascii_case(h);
            let found = headings(&note.body).iter().filter(|x| called(&x.1)).count();
            let verb = match mode {
                _ if found == 0 => "no such section, so added at the end:",
                Write::Append => "added to",
                Write::Replace => "wrote",
            };
            let which = match found {
                0 | 1 => String::new(),
                n => format!(" (the first of {n} by that name)"),
            };
            self.log.push(format!("{}: {verb} {h}{which}", Self::stem(&rel)));
        }
        Ok(())
    }

    /// Add or drop a trait. Adding brings the trait's empty fields; dropping keeps the values.
    pub fn retype(&mut self, name: &str, add: &[String], drop: &[String]) -> Result<(), String> {
        let rel = self.resolve(name)?;
        let note = self.note(&rel)?;
        let mut comps = note.traits.clone();
        for a in add {
            if !comps.contains(a) {
                comps.push(a.clone());
            }
        }
        comps.retain(|c| !drop.contains(c));
        let mut text = fm::set(&self.text(&rel)?, "components", &Value::Scalar(String::new()));
        text = text.replacen(
            "components: ''",
            &format!("components: [{}]", comps.join(", ")),
            1,
        );
        if !add.is_empty() {
            let skel = self.skeleton(add, &note.stem)?;
            for line in split_frontmatter(&skel).0.unwrap_or("").lines() {
                if let Some((k, v)) = line.split_once(": ")
                    && fm::get(&text, k).is_none()
                {
                    let value = if v == "[]" {
                        Value::List(vec![])
                    } else {
                        Value::Scalar(String::new())
                    };
                    text = fm::set(&text, k, &value);
                }
            }
        }
        self.put(&rel, text)?;
        self.log
            .push(format!("{}: traits now [{}]", note.stem, comps.join(", ")));
        Ok(())
    }

    /// `create`, in the context of another note (see [`Ops::context`]). Fields given win; an empty
    /// folder means "where this kind lives nearest `from`".
    pub fn create_from(
        &mut self,
        traits: &[String],
        name: &str,
        folder: &str,
        mut fields: Vec<(String, Vec<String>)>,
        from: Option<&str>,
    ) -> Result<String, String> {
        let mut folder = folder.to_string();
        if let (Some(src), Some(first)) = (from, traits.first()) {
            let (dir, ctx) = self.context(first, src)?;
            if folder.is_empty() {
                folder = dir;
            }
            for (k, v) in ctx {
                if !fields.iter().any(|(f, _)| *f == k) {
                    fields.push((k, v));
                }
            }
        }
        self.create(traits, name, &folder, &fields)
    }

    /// Where notes whose first trait is `trait_` mostly live (by [`Ops::kind_folder`]); empty when
    /// the vault has none yet.
    pub fn usual_folder(&self, trait_: &str) -> String {
        let mut counts: std::collections::BTreeMap<String, usize> = Default::default();
        for n in self
            .vault
            .notes
            .iter()
            .filter(|n| n.traits.first().is_some_and(|c| c == trait_))
        {
            *counts.entry(self.kind_folder(&n.rel)).or_default() += 1;
        }
        counts
            .into_iter()
            .max_by_key(|(_, c)| *c)
            .map(|(d, _)| d)
            .unwrap_or_default()
    }

    /// The folder a note's kind lives in: its own folder, or one up for a folder note (`Cities/X/X.md`).
    pub fn kind_folder(&self, rel: &str) -> String {
        let Some((d, file)) = rel.rsplit_once('/') else {
            return String::new();
        };
        let last = d.rsplit('/').next().unwrap_or("");
        if crate::note::stem_of(file) == last {
            d.rsplit_once('/').map(|(p, _)| p).unwrap_or("").to_string()
        } else {
            d.to_string()
        }
    }

    /// What a new `trait_` note made from `from` should start with: the folder its kind usually
    /// lives in nearest `from`, and fields pointing back at `from` or copied from it. A character
    /// made from a house gets `house` and `affiliation`; a settlement made from a region gets
    /// `province` and the region's `continent`.
    pub fn context(&self, trait_: &str, from: &str) -> Result<(String, Fields), String> {
        let rel = self.resolve(from)?;
        let src = self.note(&rel)?;
        let link = format!("[[{}]]", src.stem);
        let mut fields: Vec<(String, Vec<String>)> = Vec::new();
        if let Some((schema, t)) = self.schema.and_then(|s| Some((s, s.traits.get(trait_)?))) {
            let from_place = schema.is_place(&src.traits);
            for (name, f) in &t.fields {
                let points_here = f.kind.contains("link") && f.to.iter().any(|k| src.traits.contains(k));
                let named_after = !f.kind.contains("link") && src.traits.iter().any(|c| c == name);
                let place = f.place && from_place && !f.kind.contains("link");
                if points_here || named_after || place {
                    fields.push((name.clone(), vec![link.clone()]));
                    continue;
                }
                // Fields marked `inherit = true`: where it sits, what it belongs to.
                if f.inherit
                    && let Some(v) = src.field(name)
                {
                    let items = list_items(v);
                    if !items.is_empty() {
                        fields.push((name.clone(), items));
                    }
                }
            }
        }
        // The folder: where its siblings (notes of this kind already linked to the source) live;
        // else where notes of this kind live nearest the source note.
        let src_dir = rel.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
        let dir_of = |r: &str| r.rsplit_once('/').map(|(d, _)| d.to_string()).unwrap_or_default();
        let kind: Vec<&Note> = self
            .vault
            .notes
            .iter()
            .filter(|n| n.traits.first().is_some_and(|c| c == trait_))
            .collect();
        let stem = src.stem.to_lowercase();
        let mut counts: std::collections::BTreeMap<String, usize> = Default::default();
        for n in &kind {
            let linked = n
                .meta
                .iter()
                .any(|(_, v)| links(v).iter().any(|t| t.to_lowercase() == stem));
            if linked {
                *counts.entry(self.kind_folder(&n.rel)).or_default() += 1;
            }
        }
        let common = |a: &str, b: &str| a.split('/').zip(b.split('/')).take_while(|(x, y)| x == y).count();
        let folder = counts
            .into_iter()
            .max_by_key(|(_, c)| *c)
            .map(|(d, _)| d)
            .or_else(|| {
                kind.iter()
                    .map(|n| self.kind_folder(&n.rel))
                    .max_by_key(|d| (common(d, src_dir), std::cmp::Reverse(d.len())))
            })
            .unwrap_or_else(|| dir_of(&rel));
        Ok((folder, fields))
    }

    /// Notes (by path) that a query matches, in the staged state.
    pub fn query(&self, q: &str) -> Result<Vec<Note>, String> {
        let mut e = crate::query::parse(q)?;
        if crate::query::needs_plan(&e) {
            e = crate::query::plan(e, &self.so_far(), self.schema).expr;
        }
        let mut out = Vec::new();
        for r in self.all_rels() {
            if let Ok(n) = self.note(&r)
                && crate::query::matches(&e, &n, self.schema)
            {
                out.push(n);
            }
        }
        Ok(out)
    }
}

/// A folder under docs/ as given by a person or a script: `/` or `\\` between parts, an optional
/// `docs/` in front. Refused if it would leave docs/ (`..`), name a hidden folder (`.git`,
/// `.lorewright`), or hold characters no file name can.
fn folder_arg(folder: &str) -> Result<String, String> {
    let f = folder.trim().replace('\\', "/");
    let f = f.trim_matches('/');
    let f = f.strip_prefix("docs/").unwrap_or(f);
    let mut parts = Vec::new();
    for part in f.split('/').map(str::trim).filter(|p| !p.is_empty()) {
        if part.starts_with('.') {
            return Err(format!(
                "'{folder}' isn't a folder notes can go in (it leaves docs/ or is hidden)"
            ));
        }
        if let Some(why) = crate::vault::name_problem(part) {
            return Err(format!(
                "folder '{part}': {}",
                why.replace("a note name", "a folder name")
            ));
        }
        parts.push(part);
    }
    Ok(parts.join("/"))
}

/// How [`Ops::write_text`] treats what is already there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Write {
    Replace,
    Append,
}

/// A body's headings: (level, text, first line, line count of the section).
pub fn headings(body: &str) -> Vec<(usize, String, usize, usize)> {
    let all = crate::note::headings(body).into_iter();
    let mut out: Vec<_> = all.map(|h| (h.level, h.title(), h.line, 0)).collect();
    let lines = body.lines().count();
    for k in 0..out.len() {
        let end = out[k + 1..]
            .iter()
            .find(|h| h.0 <= out[k].0)
            .map(|h| h.2)
            .unwrap_or(lines);
        out[k].3 = end - out[k].2;
    }
    out
}

/// `body` with one section (or all of it) replaced or added to. See [`Ops::write_text`].
pub fn section_edit(body: &str, heading: Option<&str>, text: &str, mode: Write) -> String {
    let text = text.trim_matches('\n');
    let Some(h) = heading else {
        return match mode {
            Write::Replace => format!("{text}\n"),
            Write::Append => format!("{}\n\n{text}\n", body.trim_end()),
        };
    };
    let want = h.trim().trim_start_matches('#').trim();
    let lines: Vec<&str> = body.lines().collect();
    let all = headings(body);
    let Some(&(_, _, at, len)) = all.iter().find(|x| x.1.eq_ignore_ascii_case(want)) else {
        let level = all
            .iter()
            .map(|x| x.0)
            .min()
            .map_or(2, |l| if l == 1 { 2 } else { l });
        let trimmed = body.trim_end();
        let sep = if trimmed.is_empty() { "" } else { "\n\n" };
        return format!("{trimmed}{sep}{} {want}\n{text}\n", "#".repeat(level));
    };
    // Its text starts below the heading, and below the line under that when it is underlined.
    let own = crate::note::headings(body).into_iter().find(|h| h.line == at);
    let text_at = at + own.map_or(1, |h| h.lines);
    // The section's own lines, without the blank lines that close it.
    let mut end = at + len;
    while end > text_at && lines[end - 1].trim().is_empty() {
        end -= 1;
    }
    let mut out: Vec<String> = lines[..text_at].iter().map(|l| l.to_string()).collect();
    if mode == Write::Append {
        out.extend(lines[text_at..end].iter().map(|l| l.to_string()));
        // A new paragraph after a paragraph; a list item straight after the list.
        let item = |l: &str| {
            ["- ", "* ", "+ ", "| "]
                .iter()
                .any(|p| l.trim_start().starts_with(p))
        };
        if end > text_at && !(item(lines[end - 1]) && item(text)) {
            out.push(String::new());
        }
    }
    out.push(text.to_string());
    let rest = &lines[at + len..];
    if !rest.is_empty() {
        out.push(String::new());
        out.extend(rest.iter().map(|l| l.to_string()));
    }
    let mut s = out.join("\n");
    s.push('\n');
    s
}

#[cfg(test)]
mod change_tests {
    use super::*;

    fn vault(name: &str) -> (std::path::PathBuf, Vault) {
        let root = std::env::temp_dir().join(format!("lw-change-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(root.join("docs/Edda.md"), "---\nrace: dwarf\n---\nSmith.\n").unwrap();
        std::fs::write(root.join("docs/Kin.md"), "Of [[Edda]].\n").unwrap();
        let v = Vault::open(&root).unwrap();
        (root, v)
    }

    #[test]
    fn a_change_carried_as_data_is_the_same_change() {
        let (root, v) = vault("same");
        let make = || {
            let mut ops = Ops::new(&v, None, "rename");
            ops.set("Edda", "race", &["human"]).unwrap();
            ops.rename("Edda", "Edda Vey", false).unwrap();
            ops
        };
        let json = serde_json::to_string(&make().into_change()).unwrap();
        let change: Change = serde_json::from_str(&json).unwrap();
        assert_eq!(change.moved.len(), 1);
        let mut ops = Ops::new(&v, None, change.label.clone());
        ops.stage(change).unwrap();
        let (there, here) = (ops.plan(), make().plan());
        assert_eq!(there.edits, here.edits);
        assert_eq!(there.moved, here.moved);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_note_with_windows_line_ends_keeps_its_one_frontmatter() {
        let (root, v) = vault("crlf");
        let path = root.join("docs/Edda.md");
        std::fs::write(&path, "---\r\nrace: dwarf\r\n---\r\n# Edda\r\nSmith.\r\n").unwrap();
        let mut ops = Ops::new(&v, None, "edit");
        ops.set("Edda", "race", &["human"]).unwrap();
        ops.add("Edda", "kin", &["[[Kin]]".into()]).unwrap();
        ops.set_body("Edda", "# Edda\nBaker.\n").unwrap();
        let after = ops.plan().edits[0].after.clone().unwrap();
        assert_eq!(
            after,
            "---\r\nrace: human\r\nkin:\r\n  - \"[[Kin]]\"\r\n---\r\n# Edda\r\nBaker.\r\n"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_rename_carries_markdown_links() {
        let (root, _) = vault("mdlinks");
        std::fs::write(root.join("docs/Kin.md"), "Of [her](Edda.md#smith), [[Edda]].\n").unwrap();
        let v = Vault::open(&root).unwrap();
        assert_eq!(v.backlinks(v.index_of("Edda.md").unwrap()).len(), 1);
        let mut ops = Ops::new(&v, None, "rename");
        ops.rename("Edda", "Edda Vey", false).unwrap();
        let plan = ops.plan();
        let kin = plan.edits.iter().find(|e| e.rel == "Kin.md").unwrap();
        assert_eq!(
            kin.after.as_deref(),
            Some("Of [her](Edda%20Vey.md#smith), [[Edda Vey]].\n")
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_change_gone_stale_is_refused_whole() {
        let (root, v) = vault("stale");
        let mut ops = Ops::new(&v, None, "set");
        ops.set("Edda", "race", &["human"]).unwrap();
        ops.set("Kin", "of", &["Edda"]).unwrap();
        let change = ops.into_change();
        std::fs::write(root.join("docs/Edda.md"), "typed since\n").unwrap();
        let mut ops = Ops::new(&v, None, "set");
        let why = ops.stage(change).unwrap_err();
        assert!(why.contains("Edda.md changed"), "{why}");
        assert!(ops.plan().is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::{Write, section_edit};

    #[test]
    fn sections_written() {
        let body = "# Kester\n\n## Title\n- Overseer\n\n## Description\nOld words.\n\n### Youth\nYoung.\n\n## Notes\nEnd.\n";
        let r = section_edit(body, Some("Description"), "New words.", Write::Replace);
        assert_eq!(
            r,
            "# Kester\n\n## Title\n- Overseer\n\n## Description\nNew words.\n\n## Notes\nEnd.\n"
        );
        let a = section_edit(body, Some("title"), "- Reeve\n", Write::Append);
        assert!(
            a.contains("## Title\n- Overseer\n- Reeve\n\n## Description"),
            "{a}"
        );
        let p = section_edit(body, Some("## Notes"), "More.", Write::Append);
        assert!(p.ends_with("## Notes\nEnd.\n\nMore.\n"), "{p}");
        let n = section_edit(body, Some("Allies"), "None yet.", Write::Replace);
        assert!(n.ends_with("End.\n\n## Allies\nNone yet.\n"), "{n}");
        assert_eq!(
            section_edit("", Some("Allies"), "x", Write::Replace),
            "## Allies\nx\n"
        );
        assert_eq!(section_edit(body, None, "All new.", Write::Replace), "All new.\n");
        // An underlined heading keeps its line.
        let u = "Trade\n-----\nWool.\n\nLand\n----\nHills.\n";
        assert_eq!(
            section_edit(u, Some("trade"), "Salt.", Write::Replace),
            "Trade\n-----\nSalt.\n\nLand\n----\nHills.\n"
        );
        assert!(
            section_edit(u, Some("Trade"), "Salt.", Write::Append)
                .starts_with("Trade\n-----\nWool.\n\nSalt.\n\nLand")
        );
        // A heading inside a code fence is not a section.
        let f = "## A\n```\n## B\n```\n";
        assert!(section_edit(f, Some("B"), "x", Write::Replace).ends_with("```\n\n## B\nx\n"));
    }

    /// Writing a note's own body back changes nothing: no blank line creeps in under the fields.
    #[test]
    fn set_body_round_trips() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests-fixture");
        let vault = crate::Vault::open(&root).unwrap();
        let mut ops = super::Ops::new(&vault, None, "t");
        let n = vault.notes.iter().find(|n| n.stem == "Greyvale").unwrap();
        let before = ops.text(&n.rel).unwrap();
        ops.set_body("Greyvale", &n.body).unwrap();
        assert_eq!(ops.text(&n.rel).unwrap(), before);
        ops.set_body("Greyvale", "New.\n").unwrap();
        assert!(ops.text(&n.rel).unwrap().ends_with("\n---\nNew.\n"));
    }

    #[test]
    fn new_from_context_links_back() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests-fixture");
        let vault = crate::Vault::open(&root).unwrap();
        let schema = crate::Schema::load(&root.join(".types")).unwrap();
        let mut ops = super::Ops::new(&vault, Some(&schema), "t");
        let rel = ops
            .create_from(&["settlement".into()], "Ashwick", "", vec![], Some("Greyvale"))
            .unwrap();
        let n = ops.note(&rel).unwrap();
        assert_eq!(crate::note::scalar(n.field("province").unwrap()), "[[Greyvale]]");
        assert_eq!(
            crate::note::scalar(n.field("continent").unwrap()),
            "[[Northreach]]"
        );
        let region = ops.text("Greyvale.md").unwrap();
        assert!(region.contains("[[Ashwick]]"), "{region}");
    }

    use super::*;
    use crate::tx::Gate;

    /// What is copied, and what counts as a place, is the types' to say, whatever they're called.
    #[test]
    fn context_follows_the_types_marks() {
        let root = std::env::temp_dir().join(format!("lw-ops-marks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(
            root.join("docs/Lab.md"),
            "---\ncomponents: [room]\nsite: \"[[Leeds]]\"\nowner: \"[[Mo]]\"\n---\n",
        )
        .unwrap();
        let vault = Vault::open(&root).unwrap();
        let types = |place: &str, inherit: &str, at: &str| {
            let room = format!("name = \"room\"\n{place}\n[fields]\nsite = {{ type = \"link\" }}\n");
            let machine = format!(
                "name = \"machine\"\n[fields]\nsite = {{ type = \"link\"{inherit} }}\n\
                 owner = {{ type = \"link\" }}\nbench = {{ type = \"text\"{at} }}\n"
            );
            Schema::from_texts([room.as_str(), machine.as_str()]).unwrap()
        };
        let context = |s: &Schema| {
            Ops::new(&vault, Some(s), "t")
                .context("machine", "Lab")
                .unwrap()
                .1
        };
        assert_eq!(
            context(&types("place = true", ", inherit = true", ", place = true")),
            vec![
                ("bench".to_string(), vec!["[[Lab]]".to_string()]),
                ("site".to_string(), vec!["[[Leeds]]".to_string()]),
            ]
        );
        assert!(context(&types("place = true", "", "")).is_empty());
        assert!(context(&types("", "", ", place = true")).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn common_fields_keep_their_shape() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests-fixture");
        let vault = crate::Vault::open(&root).unwrap();
        let mut schema = crate::Schema::load(&root.join(".types")).unwrap();
        let common: crate::types::Field = toml::from_str("type = \"list<text>\"").unwrap();
        schema.common.insert("covers".into(), common);
        let mut ops = super::Ops::new(&vault, Some(&schema), "t");
        // A common field is known to every note, so it needs no --force; a typo still does.
        ops.check_field("Greyvale", "covers").unwrap();
        assert!(ops.check_field("Greyvale", "cvers").is_err());
        ops.set("Greyvale", "covers", &["src/**"]).unwrap();
        let text = ops.text("Greyvale.md").unwrap();
        assert!(text.contains("covers:\n  - src/**\n"), "{text}");
    }

    fn fixture(name: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("lw-ops-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let copy = |from: &std::path::Path, to: &std::path::Path| {
            for e in walkdir::WalkDir::new(from) {
                let e = e.unwrap();
                let dest = to.join(e.path().strip_prefix(from).unwrap());
                if e.file_type().is_dir() {
                    std::fs::create_dir_all(&dest).unwrap();
                } else {
                    std::fs::copy(e.path(), &dest).unwrap();
                }
            }
        };
        copy(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests-fixture"),
            &root,
        );
        root
    }

    fn read(root: &std::path::Path, rel: &str) -> String {
        std::fs::read_to_string(root.join("docs").join(rel)).unwrap()
    }

    #[test]
    fn set_keeps_two_way_links_in_step() {
        let root = fixture("set");
        let vault = Vault::open(&root).unwrap();
        let schema = Schema::load(&root.join(".types")).unwrap();
        let errors_before = crate::check(&vault, &schema);
        let mut ops = Ops::new(&vault, Some(&schema), "test");
        ops.create(
            &["region".into()],
            "Southmarch",
            "",
            &[("continent".into(), vec!["Northreach".into()])],
        )
        .unwrap();
        ops.set("Millford", "province", &["Southmarch"]).unwrap();
        let plan = ops.plan();
        assert!(plan.errors_after <= plan.errors_before, "{}", plan.diff());
        plan.commit(Gate::Block, None).unwrap();
        let m = read(&root, "Millford.md");
        assert!(m.contains("province: \"[[Southmarch]]\""), "{m}");
        let s = read(&root, "Southmarch.md");
        assert!(s.contains("settlements:\n  - \"[[Millford]]\""), "{s}");
        let g = read(&root, "Greyvale.md");
        assert!(!g.contains("[[Millford]]"), "{g}");
        let vault = Vault::open(&root).unwrap();
        let after = crate::check(&vault, &schema);
        assert_eq!(after.get("one-way link"), errors_before.get("one-way link"));
    }

    #[test]
    fn a_link_to_notes_of_two_kinds_is_kept_in_step_on_both() {
        let dir = tempfile::tempdir().unwrap();
        let put = |rel: &str, text: &str| {
            let p = dir.path().join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        put(
            ".types/town.toml",
            "name = \"town\"\n[fields]\nrulings = { type = \"list<link>\" }\n",
        );
        put(
            ".types/region.toml",
            "name = \"region\"\n[fields]\nlaws = { type = \"list<link>\" }\n",
        );
        put(
            ".types/ruling.toml",
            "name = \"ruling\"\n[fields]\naffects = { type = \"list<link>\", to = [\"town\", \"region\"] }\nseat = { type = \"link\" }\n\
             [relations]\naffects = { inverse = [\"town.rulings\", \"region.laws\"] }\n",
        );
        put("docs/Millford.md", "---\ncomponents: [town]\n---\n");
        put("docs/Greyvale.md", "---\ncomponents: [region]\n---\n");
        put("docs/Toll.md", "---\ncomponents: [ruling]\n---\n");
        let schema = Schema::load(&dir.path().join(".types")).unwrap();
        let change = |edit: &dyn Fn(&mut Ops)| {
            let vault = Vault::open(dir.path()).unwrap();
            let mut ops = Ops::new(&vault, Some(&schema), "test");
            edit(&mut ops);
            ops.plan().commit(Gate::Block, None).unwrap();
            let vault = Vault::open(dir.path()).unwrap();
            assert!(schema.one_sided(&vault).is_empty());
            ["Millford", "Greyvale", "Toll"].map(|n| read(dir.path(), &format!("{n}.md")))
        };
        let [town, region, _] = change(&|o| o.set("Toll", "affects", &["Millford", "Greyvale"]).unwrap());
        assert!(town.contains("rulings:\n  - \"[[Toll]]\""), "{town}");
        assert!(region.contains("laws:\n  - \"[[Toll]]\""), "{region}");
        // From the other side, and back.
        let [_, _, toll] = change(&|o| o.remove("Greyvale", "laws", &["Toll".into()]).unwrap());
        assert!(
            toll.contains("[[Millford]]") && !toll.contains("[[Greyvale]]"),
            "{toll}"
        );
        put("docs/Millford.md", "---\ncomponents: [town]\n---\n");
        assert_eq!(schema.one_sided(&Vault::open(dir.path()).unwrap()).len(), 1);
    }

    #[test]
    fn a_child_leaves_an_old_parent_of_another_kind() {
        let dir = tempfile::tempdir().unwrap();
        let put = |rel: &str, text: &str| {
            let p = dir.path().join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        put(
            ".types/town.toml",
            "name = \"town\"\n[fields]\ninns = { type = \"list<link>\" }\n",
        );
        put(
            ".types/region.toml",
            "name = \"region\"\n[fields]\nhouses = { type = \"list<link>\" }\n",
        );
        put(
            ".types/inn.toml",
            "name = \"inn\"\n[fields]\nwhere = { type = \"link\" }\n[relations]\nwhere = { inverse = [\"town.inns\", \"region.houses\"] }\n",
        );
        put(
            "docs/Millford.md",
            "---\ncomponents: [town]\ninns:\n  - \"[[Swan]]\"\n---\n",
        );
        put("docs/Greyvale.md", "---\ncomponents: [region]\n---\n");
        put(
            "docs/Swan.md",
            "---\ncomponents: [inn]\nwhere: \"[[Millford]]\"\n---\n",
        );
        let vault = Vault::open(dir.path()).unwrap();
        let schema = Schema::load(&dir.path().join(".types")).unwrap();
        let mut ops = Ops::new(&vault, Some(&schema), "test");
        ops.add("Greyvale", "houses", &["Swan".into()]).unwrap();
        ops.plan().commit(Gate::Block, None).unwrap();
        assert!(read(dir.path(), "Swan.md").contains("where: \"[[Greyvale]]\""));
        let town = read(dir.path(), "Millford.md");
        assert!(!town.contains("[[Swan]]"), "{town}");
    }

    #[test]
    fn set_body_keeps_frontmatter() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests-fixture");
        let vault = crate::Vault::open(&root).unwrap();
        let mut ops = super::Ops::new(&vault, None, "t");
        ops.set_body("Greyvale", "# Greyvale\n\nNew words.\n").unwrap();
        let rel = ops.resolve("Greyvale").unwrap();
        let text = ops.text(&rel).unwrap();
        let old = &vault.notes[vault.index_of(&rel).unwrap()];
        assert!(text.ends_with("---\n# Greyvale\n\nNew words.\n"), "{text}");
        assert_eq!(crate::Note::parse(rel.clone(), &text).traits, old.traits);
    }

    #[test]
    fn rename_relinks_everything() {
        let root = fixture("rename");
        let north = root.join("docs/Northreach.md");
        let mut text = std::fs::read_to_string(&north).unwrap();
        text.push_str("\n| x | [[Greyvale\\|the vale]] | ![[Greyvale#Borders]] |\n");
        std::fs::write(&north, text).unwrap();
        let vault = Vault::open(&root).unwrap();
        let schema = Schema::load(&root.join(".types")).unwrap();
        let mut ops = Ops::new(&vault, Some(&schema), "rename");
        ops.rename("Greyvale", "Grey Vale", true).unwrap();
        ops.plan().commit(Gate::Block, None).unwrap();
        assert!(!root.join("docs/Greyvale.md").exists());
        let g = read(&root, "Grey Vale.md");
        assert!(
            g.contains("aliases:\n  - Greyvale") || g.contains("Greyvale"),
            "{g}"
        );
        let m = read(&root, "Millford.md");
        assert!(m.contains("[[Grey Vale]]") && !m.contains("[[Greyvale"), "{m}");
        let n = read(&root, "Northreach.md");
        assert!(
            n.contains("| [[Grey Vale\\|the vale]] | ![[Grey Vale#Borders]] |"),
            "{n}"
        );
    }

    #[test]
    fn a_link_that_shows_code_or_another_case_is_carried_along() {
        let root = fixture("shows-code");
        let note = "Its [[Мельница#Wheel|`wheel`]] and [[мельница]], ![[Мельница|a `b`]], [m](МЕЛЬНИЦА.md).\n\
                    `[[Мельница]]` and `` [[Мельница|`x`]] `` are examples.\n| [[Мельница\\|`mill`]] |\n";
        std::fs::write(root.join("docs/Мельница.md"), "").unwrap();
        std::fs::write(root.join("docs/Inn.md"), note).unwrap();
        let vault = Vault::open(&root).unwrap();
        let mut ops = Ops::new(&vault, None, "rename");
        ops.rename("Мельница", "Mill", false).unwrap();
        assert_eq!(
            ops.text("Inn.md").unwrap(),
            "Its [[Mill#Wheel|`wheel`]] and [[Mill]], ![[Mill|a `b`]], [m](Mill.md).\n\
             `[[Мельница]]` and `` [[Мельница|`x`]] `` are examples.\n| [[Mill\\|`mill`]] |\n"
        );
    }

    #[test]
    fn only_a_plain_day_is_brought_up_to_date() {
        let root = fixture("stamped");
        for (name, was) in [
            ("Inn", "2024-01-05"),
            ("Mill", "2024-01-05T17:47"),
            ("Ford", "Friday, Jan 5"),
        ] {
            let text = format!("---\nupdated: {was}\n---\nBy [[Greyvale]].\n");
            std::fs::write(root.join(format!("docs/{name}.md")), text).unwrap();
        }
        let vault = Vault::open(&root).unwrap();
        let mut ops = Ops::new(&vault, None, "rename");
        ops.rename("Greyvale", "Vale", false).unwrap();
        ops.plan().commit(Gate::Warn, None).unwrap();
        let today = super::today();
        for (name, now) in [
            ("Inn", &*today),
            ("Mill", "2024-01-05T17:47"),
            ("Ford", "Friday, Jan 5"),
        ] {
            let text = read(&root, &format!("{name}.md"));
            assert_eq!(text, format!("---\nupdated: {now}\n---\nBy [[Vale]].\n"));
        }
    }

    #[test]
    fn a_write_never_loses_what_is_inside_a_field() {
        let root = fixture("structured");
        let text = "---\naddress:\n  city: Leeds\npeople:\n  - name: Al\n    age: 3\nOwner: Zed\n---\n";
        std::fs::write(root.join("docs/Inn.md"), text).unwrap();
        let vault = Vault::open(&root).unwrap();
        let mut ops = Ops::new(&vault, None, "set");
        let x = ["X".to_string()];
        assert!(ops.set("Inn", "address", ["X"]).is_err());
        assert!(ops.add("Inn", "address", &x).is_err());
        assert!(ops.add("Inn", "people", &x).is_err());
        assert!(ops.remove("Inn", "people", &x).is_err());
        assert!(
            ops.set("Inn", "address.city", ["X"])
                .unwrap_err()
                .contains("inside address")
        );
        assert!(ops.set("Inn", "a.b", ["X"]).is_err());
        ops.remove("Inn", "nowhere", &x).unwrap();
        ops.set("Inn", "owner", ["Kim"]).unwrap();
        ops.remove("Inn", "address", &[]).unwrap();
        ops.plan().commit(Gate::Warn, None).unwrap();
        let got = read(&root, "Inn.md");
        assert!(
            got.contains("Owner: Kim") && !got.contains("owner") && !got.contains("Leeds"),
            "{got}"
        );
        assert!(
            got.contains("  - name: Al\n    age: 3\n") && !got.contains("nowhere"),
            "{got}"
        );
    }

    #[test]
    fn rename_leaves_code_and_other_notes_of_the_name() {
        let root = fixture("rename-twins");
        let docs = root.join("docs");
        for d in ["a", "b"] {
            std::fs::create_dir_all(docs.join(d)).unwrap();
            std::fs::write(docs.join(d).join("Index.md"), "[here](Index.md)\n").unwrap();
        }
        let links = "[[a/Index]] [[b/Index]] [[docs/b/Index]] [x](a/Index.md) [y](b/Index.md) [z](../docs/b/Index.md) `[[a/Index]]`\n\n```\n[[a/Index]]\n```\n";
        std::fs::write(docs.join("Links.md"), links).unwrap();
        let vault = Vault::open(&root).unwrap();
        let mut ops = Ops::new(&vault, None, "rename");
        ops.rename("a/Index", "Home", false).unwrap();
        ops.plan().commit(Gate::Warn, None).unwrap();
        let want = links
            .replacen("[[a/Index]]", "[[Home]]", 1)
            .replace("(a/Index.md)", "(a/Home.md)");
        assert_eq!(read(&root, "Links.md"), want);
        assert_eq!(read(&root, "a/Home.md"), "[here](Home.md)\n");
        assert_eq!(read(&root, "b/Index.md"), "[here](Index.md)\n");
    }

    #[test]
    fn folders_stay_inside_docs() {
        assert_eq!(folder_arg("docs\\Places\\Towns/").unwrap(), "Places/Towns");
        assert_eq!(folder_arg("  ").unwrap(), "");
        for bad in [
            "../outside",
            "Places/../..",
            crate::vault::OTHER_APP,
            "a/.git",
            "Time: Lost",
        ] {
            assert!(folder_arg(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_move_never_makes_twins() {
        let mut vault = Vault::empty();
        vault.put_many([
            ("Old/So\u{308}nke.md", Some("")),
            ("New/S\u{f6}nke.md", Some("")),
            ("Low/oak.md", Some("")),
            ("New/Oak.md", Some("")),
        ]);
        let mut ops = Ops::new(&vault, None, "move");
        for (note, from) in [("Old/S\u{f6}nke", "Old"), ("Low/oak", "Low")] {
            assert!(
                ops.move_to(note, "New")
                    .unwrap_err()
                    .ends_with("is there already")
            );
            assert!(
                ops.move_folder(from, "New")
                    .unwrap_err()
                    .ends_with("is there already")
            );
        }
    }

    #[test]
    fn a_move_never_replaces_a_note() {
        let root = fixture("move-onto");
        let docs = root.join("docs");
        std::fs::create_dir_all(docs.join("Old")).unwrap();
        std::fs::write(docs.join("Old/Millford.md"), "Another Millford.\n").unwrap();
        let vault = Vault::open(&root).unwrap();
        let mut ops = Ops::new(&vault, None, "move");
        let e = ops.move_to("Old/Millford", "").unwrap_err();
        assert_eq!(e, "Millford.md is there already");
        assert!(ops.plan().is_empty());
    }

    #[test]
    fn a_move_mends_the_links_with_folders() {
        let root = fixture("move-links");
        let write = |rel: &str, text: &str| {
            let p = root.join("docs").join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        write("X/img/a b.png", "");
        write("../art/c.png", "");
        write(
            "X/Pic.md",
            "![](img/a%20b.png) ![](../../art/c.png) [w](https://a.b/c.png) ![](no.png)\n",
        );
        write("X/Bell.md", "[o](Other.md) [[X/Other]] [l](../L.md)\n");
        write("X/Other.md", "[b](./Bell.md#a)\n");
        write("Y/Bell.md", "y\n");
        let l = "[v](X/Bell.md) [[X/Bell]] [[X/Bell#a|q]] [[Bell]] [[Other]] [y](Y/Bell.md) [[Y/Bell]] `[[X/Bell]]`\n";
        write("L.md", l);
        let run = |f: &dyn Fn(&mut Ops) -> Result<(), String>| {
            let vault = Vault::open(&root).unwrap();
            let mut ops = Ops::new(&vault, None, "move");
            f(&mut ops).unwrap();
            ops.plan().commit(Gate::Warn, None).unwrap();
        };
        run(&|ops| ops.move_to("X/Bell", "Z z"));
        assert_eq!(
            read(&root, "L.md"),
            "[v](Z%20z/Bell.md) [[Z z/Bell]] [[Z z/Bell#a|q]] [[Z z/Bell]] [[Other]] [y](Y/Bell.md) [[Y/Bell]] `[[X/Bell]]`\n"
        );
        assert_eq!(
            read(&root, "Z z/Bell.md"),
            "[o](../X/Other.md) [[X/Other]] [l](../L.md)\n"
        );
        assert_eq!(read(&root, "X/Other.md"), "[b](../Z%20z/Bell.md#a)\n");
        run(&|ops| ops.move_folder("X", "W/In"));
        assert_eq!(
            read(&root, "Z z/Bell.md"),
            "[o](../W/In/Other.md) [[W/In/Other]] [l](../L.md)\n"
        );
        assert_eq!(read(&root, "W/In/Other.md"), "[b](../../Z%20z/Bell.md#a)\n");
        assert_eq!(
            read(&root, "W/In/Pic.md"),
            "![](../../X/img/a%20b.png) ![](../../../art/c.png) [w](https://a.b/c.png) ![](no.png)\n"
        );
        run(&|ops| {
            ops.move_folder("W/In", "X")?;
            ops.move_to("Z z/Bell", "X")
        });
        assert_eq!(
            read(&root, "X/Bell.md"),
            "[o](Other.md) [[X/Other]] [l](../L.md)\n"
        );
        assert_eq!(read(&root, "X/Other.md"), "[b](Bell.md#a)\n");
    }

    #[test]
    fn move_folder_takes_every_note() {
        let root = fixture("move-folder");
        let docs = root.join("docs");
        std::fs::create_dir_all(docs.join("Places/Towns")).unwrap();
        std::fs::rename(docs.join("Millford.md"), docs.join("Places/Towns/Millford.md")).unwrap();
        std::fs::rename(docs.join("Greyvale.md"), docs.join("Places/Greyvale.md")).unwrap();
        let vault = Vault::open(&root).unwrap();
        let mut ops = Ops::new(&vault, None, "move folder");
        assert!(ops.move_folder("Places", "Places/Inner").is_err());
        assert!(ops.move_folder("Nowhere", "Else").is_err());
        ops.move_folder("Places", "World/Places").unwrap();
        ops.plan().commit(Gate::Warn, None).unwrap();
        assert!(docs.join("World/Places/Greyvale.md").exists());
        assert!(docs.join("World/Places/Towns/Millford.md").exists());
        assert!(!docs.join("Places").exists(), "the emptied folder goes too");
        assert!(docs.join("Northreach.md").exists());
    }
}
