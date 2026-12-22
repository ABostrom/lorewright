//! `lorewright import`: notes brought in from elsewhere as one checked, undoable change. An
//! [`Importer`] only reads and returns notes as data; [`stage`] turns them into edits.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use lorewright_core::fm::{self, Value, as_link};
use lorewright_core::note::{scalar, split_frontmatter};
use lorewright_core::ops::Ops;
use lorewright_core::{Schema, Vault};
use lorewright_plugin::clap::{self, CommandFactory, Parser};
use lorewright_plugin::{
    Args, Command, CommandCx, Effect, ImportCx, Imported, Importer, Outcome, Picture, Terms, importers,
};
use lorewright_source::Source;
use serde_json::json;

/// Why [`stage`] left a note alone that the vault already has.
pub const ALREADY_HERE: &str = "the vault has a note of that name";

/// What [`stage`] did with each imported note.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Names of the notes made, in the order given.
    pub created: Vec<String>,
    /// Names of the notes the vault had, set over (`--update`).
    pub updated: Vec<String>,
    /// Notes left alone, each with why.
    pub skipped: Vec<(String, String)>,
}

impl Report {
    fn lines(&self) -> String {
        let mut out = format!(
            "{} to create, {} to update, {} skipped\n",
            self.created.len(),
            self.updated.len(),
            self.skipped.len()
        );
        for (name, why) in &self.skipped {
            let how = if why == ALREADY_HERE {
                " (--update to set it over)"
            } else {
                ""
            };
            out.push_str(&format!("  skipped {name}: {why}{how}\n"));
        }
        out
    }
}

/// Files to copy into the vault: each one's path in the source, and its path from the vault's root.
type Copies = Vec<(String, PathBuf)>;

/// Settle where the notes' pictures go in `images/`, and give those that aren't there yet. One whose
/// name another file has gets a new name, in the note as well; the same file twice is kept once.
/// Pictures that can't be read are left out, each with why.
fn pictures(
    vault: &Vault,
    source: &Source,
    items: &mut [Imported],
    skipped: &mut Vec<(String, String)>,
) -> Copies {
    let mut copies: Copies = Vec::new();
    // Names taken by this import: which file of the source has each.
    let mut taken: BTreeMap<String, String> = BTreeMap::new();
    for item in items {
        for p in std::mem::take(&mut item.pictures) {
            let Some(wanted) = file_name(&p.name) else {
                skipped.push((p.name, "not a file name for a picture".into()));
                continue;
            };
            if !source.can_read(&p.from) {
                skipped.push((p.name, format!("the source has no file '{}'", p.from)));
                continue;
            }
            let (stem, ending) = wanted.rsplit_once('.').unwrap_or((&wanted, ""));
            let mut n = 1;
            let name = loop {
                let name = match n {
                    1 => wanted.clone(),
                    n => format!("{stem} {n}.{ending}"),
                };
                n += 1;
                if let Some(from) = taken.get(&name.to_lowercase()) {
                    if *from == p.from {
                        break name;
                    }
                    continue;
                }
                let same = |at: &Path| {
                    let theirs = std::fs::read(at).ok();
                    theirs.is_some() && theirs == source.read(&p.from).ok()
                };
                match vault.attachment(&name) {
                    None => copies.push((p.from.clone(), Path::new("images").join(&name))),
                    Some(at) if same(at) => {}
                    Some(_) => continue,
                }
                taken.insert(name.to_lowercase(), p.from.clone());
                break name;
            };
            if name != p.name {
                for end in ["]]", "|", "\\|"] {
                    let shown = |name: &str| format!("[[{name}{end}");
                    item.body = item.body.replace(&shown(&p.name), &shown(&name));
                }
                let values = item.fields.iter_mut().flat_map(|(_, v)| v);
                values.filter(|v| **v == p.name).for_each(|v| *v = name.clone());
            }
            item.pictures.push(Picture::new(p.from, name));
        }
    }
    copies
}

/// A name a picture may be kept under in `images/`: a plain file name, with an ending that isn't one
/// of a program's or a note's.
fn file_name(name: &str) -> Option<String> {
    const KINDS: &[&str] = &[
        "png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "avif", "tif", "tiff", "pdf", "mp3", "ogg", "wav",
        "m4a", "mp4", "webm",
    ];
    let (stem, ending) = name.rsplit_once('.')?;
    let fine = lorewright_core::vault::name_problem(stem).is_none()
        && !stem.starts_with('.')
        && KINDS.contains(&ending.to_ascii_lowercase().as_str());
    fine.then(|| name.to_string())
}

/// Copy `copies` out of the source. A file that is there already is never written over.
fn copy_all(root: &Path, source: &Source, copies: &Copies) -> Vec<(String, String)> {
    let mut failed = Vec::new();
    for (from, to) in copies {
        let at = root.join(to);
        let copy = || -> Result<(), String> {
            let bytes = source.read(from)?;
            let io = |e: std::io::Error| e.to_string();
            std::fs::create_dir_all(root.join("images")).map_err(io)?;
            let mut file = std::fs::File::create_new(&at).map_err(io)?;
            std::io::Write::write_all(&mut file, &bytes).map_err(io)
        };
        if let Err(why) = copy() {
            let name = to.file_name().unwrap_or_default();
            failed.push((name.to_string_lossy().into_owned(), why));
        }
    }
    failed
}

/// One note staged: where it is, its traits, and the item it came from.
struct Staged<'i> {
    rel: String,
    traits: Vec<String>,
    item: &'i Imported,
    /// Made by hand rather than from templates (no schema, or a trait it doesn't know), so
    /// [`Ops`] can't find it by name.
    raw: bool,
    /// Its text before the import, for notes the vault already had.
    before: Option<String>,
}

/// Stage `items` in `ops`: a new name is created (from its traits' templates when the vault
/// knows them), then its fields set as given and its body written. A name the vault has is
/// skipped, or with `update` has its fields set and its body replaced. Fields are written as the
/// source has them: no two-way links are added, so a source that was sound comes back sound.
pub fn stage(ops: &mut Ops, items: &[Imported], update: bool) -> Report {
    let vault = ops.vault();
    let schema = ops.schema();
    let mut report = Report::default();
    let mut seen = BTreeSet::new();
    let mut staged: Vec<Staged> = Vec::new();
    for item in items {
        let name = item.name.trim();
        if !seen.insert(name.to_lowercase()) {
            report.skipped.push((
                name.to_string(),
                "named twice in the source; the first is taken".into(),
            ));
            continue;
        }
        if let Some(n) = vault.notes.iter().find(|n| n.stem.eq_ignore_ascii_case(name)) {
            if update {
                staged.push(Staged {
                    rel: n.rel.clone(),
                    traits: n.traits.clone(),
                    item,
                    raw: false,
                    before: ops.text(&n.rel).ok(),
                });
                report.updated.push(n.stem.clone());
            } else {
                report.skipped.push((name.to_string(), ALREADY_HERE.into()));
            }
            continue;
        }
        let traits: Vec<String> = item
            .traits
            .iter()
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .collect();
        let folder = if item.folder.trim().is_empty() {
            traits.first().map(|t| ops.usual_folder(t)).unwrap_or_default()
        } else {
            item.folder.clone()
        };
        let typed = schema.is_some_and(|s| traits.iter().all(|t| s.traits.contains_key(t)));
        let made = if typed {
            ops.create(&traits, name, &folder, &[]).map(|rel| (rel, false))
        } else {
            create_raw(ops, &traits, name, &folder).map(|rel| (rel, true))
        };
        match made {
            Ok((rel, raw)) => {
                staged.push(Staged {
                    rel,
                    traits,
                    item,
                    raw,
                    before: None,
                });
                report.created.push(name.to_string());
            }
            Err(why) => report.skipped.push((name.to_string(), why)),
        }
    }
    // Fields after every note exists, so the order of the source doesn't matter.
    for s in &staged {
        for (field, values) in &s.item.fields {
            if field != "components" {
                write_field(ops, &s.rel, &s.traits, field, values);
            }
        }
        let body = s.item.body.trim_end();
        if !body.trim().is_empty() {
            let body = format!("{}\n", body.trim_start_matches('\n'));
            if s.raw {
                let text = ops.text(&s.rel).unwrap_or_default();
                let new = match split_frontmatter(&text).0 {
                    Some(fm) => format!("---\n{fm}\n---\n{body}"),
                    None => body,
                };
                ops.tx_mut().write(&s.rel, new);
            } else if let Err(e) = ops.set_body(&s.rel, &body) {
                report
                    .skipped
                    .push((s.item.name.clone(), format!("its text: {e}")));
            }
        }
        // A note set over is updated today, unless the source says when.
        if let Some(before) = &s.before {
            let text = ops.text(&s.rel).unwrap_or_default();
            let gives_date = s.item.fields.iter().any(|(k, _)| k == "updated");
            if text != *before && !gives_date && fm::get(&text, "updated").is_some() {
                let text = fm::set(&text, "updated", &Value::Scalar(lorewright_core::ops::today()));
                ops.tx_mut().write(&s.rel, text);
            }
        }
    }
    report
}

/// A note with no template behind it: its traits (if any) and nothing else, yet.
fn create_raw(ops: &mut Ops, traits: &[String], name: &str, folder: &str) -> Result<String, String> {
    if let Some(why) = lorewright_core::vault::name_problem(name) {
        return Err(why);
    }
    if ops.vault().resolve(name).is_some() {
        return Err(format!("a note called '{name}' already exists"));
    }
    let folder = folder.replace('\\', "/");
    let mut parts = Vec::new();
    for part in folder.split('/').map(str::trim) {
        if part.is_empty() {
            continue;
        }
        if part.starts_with('.') || lorewright_core::vault::name_problem(part).is_some() {
            return Err(format!("'{folder}' isn't a folder notes can go in"));
        }
        parts.push(part);
    }
    parts.push(name);
    let rel = format!("{}.md", parts.join("/"));
    let text = if traits.is_empty() {
        String::new()
    } else {
        format!("---\ncomponents: [{}]\n---\n", traits.join(", "))
    };
    ops.tx_mut().write(&rel, text);
    ops.log.push(format!("created {rel}"));
    Ok(rel)
}

/// Set one field as the source gives it, shaped by its type (lists, links) where the schema
/// knows it. Two-way partners are left alone: the source's own lists say what they hold.
fn write_field(ops: &mut Ops, rel: &str, traits: &[String], field: &str, values: &[String]) {
    let kind = ops
        .schema()
        .and_then(|s| s.field_or_common(traits, field))
        .map(|f| f.kind.clone())
        .unwrap_or_default();
    let is_link = kind.contains("link");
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
    let value = if kind.starts_with("list") || items.len() > 1 {
        Value::List(items)
    } else {
        Value::Scalar(items.into_iter().next().unwrap_or_default())
    };
    let Ok(text) = ops.text(rel) else {
        return;
    };
    let new = fm::set(&text, field, &value);
    if new != text {
        ops.tx_mut().write(rel, new);
    }
}

/// Whether `name` is one of the files to copy.
fn copied(copies: &Copies, name: &str) -> bool {
    copies.iter().any(|(_, to)| to.ends_with(name))
}

/// Run an importer over a source.
pub fn read(
    importer: &Importer,
    vault: &Vault,
    schema: Option<&Schema>,
    source: &Path,
    options: &BTreeMap<String, String>,
) -> Result<Vec<Imported>, String> {
    let cx = ImportCx::new(vault, schema, source, options, importer.name);
    importer.call(&cx)
}

/// What to bring in, and how.
#[derive(Clone)]
pub struct Ask {
    pub importer: Importer,
    /// The file or folder to read.
    pub source: PathBuf,
    /// The importer's settings.
    pub options: BTreeMap<String, String>,
    /// Set over the notes the vault already has, instead of leaving them alone.
    pub update: bool,
}

/// Notes read from a source and not yet in the vault: look them over, [`Incoming::stage`] them as
/// one change, and once that is written [`Incoming::copy_pictures`].
#[derive(Clone, Debug)]
pub struct Incoming {
    pub items: Vec<Imported>,
    /// Pictures that can't come along, each with why.
    pub left_out: Vec<(String, String)>,
    source: PathBuf,
    update: bool,
    copies: Copies,
}

impl Incoming {
    /// Read the source, and settle where its pictures go. Nothing is written.
    pub fn read(ask: &Ask, vault: &Vault, schema: Option<&Schema>) -> Result<Incoming, String> {
        if !ask.source.exists() {
            return Err(format!("{}: no such file or folder", ask.source.display()));
        }
        let mut items = read(&ask.importer, vault, schema, &ask.source, &ask.options)?;
        // The vault keeps the notes it has, so the pictures of those stay where they are too.
        if !ask.update {
            let known = |i: &Imported| {
                let mut notes = vault.notes.iter();
                notes.any(|n| n.stem.eq_ignore_ascii_case(i.name.trim()))
            };
            items
                .iter_mut()
                .filter(|i| known(i))
                .for_each(|i| i.pictures.clear());
        }
        let mut left_out = Vec::new();
        let copies = pictures(vault, &Source::open(&ask.source)?, &mut items, &mut left_out);
        Ok(Incoming {
            items,
            left_out,
            source: ask.source.clone(),
            update: ask.update,
            copies,
        })
    }

    /// How many pictures there are to copy.
    pub fn pictures(&self) -> usize {
        self.copies.len()
    }

    /// The folders of notes the source gives no trait, `/` separated, and how many each has.
    pub fn untyped(&self) -> BTreeMap<String, usize> {
        let mut folders = BTreeMap::new();
        for i in self.items.iter().filter(|i| i.traits.is_empty()) {
            *folders.entry(i.folder.clone()).or_default() += 1;
        }
        folders
    }

    /// Give each note without a trait the one its folder has in `chosen`, or else the nearest folder
    /// around it does; the empty name is every folder.
    pub fn give_traits(&mut self, chosen: &BTreeMap<String, String>) {
        for i in self.items.iter_mut().filter(|i| i.traits.is_empty()) {
            i.traits.extend(trait_of(chosen, &i.folder).cloned());
        }
    }

    /// Stage the notes in `ops`, as [`stage`] does.
    pub fn stage(&self, ops: &mut Ops) -> Report {
        stage(ops, &self.items, self.update)
    }

    /// Copy the pictures into the vault at `root`, never over a file that is there. Gives those that
    /// couldn't be, each with why.
    pub fn copy_pictures(&self, root: &Path) -> Vec<(String, String)> {
        if self.copies.is_empty() {
            return Vec::new();
        }
        match Source::open(&self.source) {
            Ok(source) => copy_all(root, &source, &self.copies),
            Err(why) => vec![("pictures".into(), why)],
        }
    }
}

/// The trait chosen for `folder`, or for the nearest folder around it.
pub fn trait_of<'c>(chosen: &'c BTreeMap<String, String>, folder: &str) -> Option<&'c String> {
    let mut at = folder;
    loop {
        if let Some(t) = chosen.get(at) {
            return Some(t);
        }
        if at.is_empty() {
            return None;
        }
        at = at.rsplit_once('/').map_or("", |(up, _)| up);
    }
}

pub(crate) fn command() -> Command {
    Command::new("import", "<importer> <source> [--opt key=value] [--update]: bring notes in from a folder or file (markdown, json, kanka, worldanvil, notion, legendkeeper, word, or an importer a plugin adds)", &run_import).effect(Effect::Writes).args(Args::new(&ImportArgs::command))
}

/// Bring notes in from a folder or file. Everything goes in as one change: checked first, refused if
/// it adds checker errors (unless --force), and `lorewright undo` takes it back.
#[derive(Parser)]
#[command(
    name = "import",
    after_help = "Examples:\n  lorewright import markdown ../old-notes --opt trait=character --dry-run\n  lorewright import json out/json/lore.json\n  lorewright import json out/json --update\n  lorewright import kanka my-campaign.zip --dry-run\n  lorewright import worldanvil my-world.zip --dry-run\n  lorewright import notion Export.zip --opt trait.People=character --dry-run\n  lorewright import word \"World bible.docx\" --opt split=2 --opt trait=settlement"
)]
struct ImportArgs {
    /// markdown, json, kanka, worldanvil, notion, legendkeeper, word, or one a plugin adds. Leave it
    /// out to list them.
    importer: Option<String>,
    /// The file or folder to read from.
    source: Option<PathBuf>,
    /// A setting for the importer (repeatable): `trait=character` for markdown's notes with no
    /// `components:`, or for World Anvil articles the vault has no trait for; `flat=yes` to file
    /// notes where their trait usually lives, not in the source's folders; `wikilinks=yes` to write
    /// markdown's `[text](Note.md)` links as `[[Note|text]]`; `item=artifact` to choose the trait for
    /// a kind of Kanka entry; `unpublished=yes` to keep all of a Kanka campaign off the public site;
    /// `trait.Characters=character` for the notes in a Notion, LegendKeeper or Word folder of that
    /// name; `split=2` to make each heading of a Word document down to that level a note.
    #[arg(long, value_name = "key=value")]
    opt: Vec<String>,
    /// Set the fields and replace the text of notes the vault already has (otherwise they are
    /// skipped).
    #[arg(long)]
    update: bool,
}

fn run_import(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let a: ImportArgs = cx.parse(args)?;
    let on_offer = importers();
    let (Some(name), Some(source)) = (a.importer, a.source) else {
        let formats: Vec<_> = on_offer.iter().map(|i| (i.name, i.about)).collect();
        return Err(format!(
            "usage: lorewright import <importer> <source> [--opt key=value] [--update] [--dry-run]\nimporters:{}",
            crate::listed(&formats, "import")
        ));
    };
    let importer = on_offer.iter().find(|i| i.name == name).ok_or_else(|| {
        let names: Vec<_> = on_offer.iter().map(|i| i.name).collect();
        format!("unknown importer '{name}' ({})", names.join(", "))
    })?;
    let ask = Ask {
        importer: *importer,
        source,
        options: crate::options(&a.opt),
        update: a.update,
    };
    let incoming = Incoming::read(&ask, cx.vault, cx.schema)?;
    let mut left_out = incoming.left_out.clone();

    let mut ops = Ops::new(cx.vault, cx.schema, format!("import {name}"));
    let mut report = incoming.stage(&mut ops);
    let terms = Terms::new(cx.dry_run, cx.force);
    let done = cx.writer.apply(cx.vault, cx.schema, ops.into_change(), terms)?;
    if !matches!(done.outcome, Outcome::Refused | Outcome::Shown) {
        left_out.extend(incoming.copy_pictures(cx.root));
    }
    let copies = &incoming.copies;
    let pictures = copies.len() - left_out.iter().filter(|(n, _)| copied(copies, n)).count();
    report.skipped.extend(left_out);
    let files = &done.files;
    let (before, after) = (done.errors_before, done.errors_after);
    let skipped: Vec<_> = report
        .skipped
        .iter()
        .map(|(n, why)| json!({"name": n, "why": why}))
        .collect();
    let status = done.outcome.word();
    let out = if cx.json {
        let mut o = json!({"status": status, "importer": name, "created": report.created,
            "updated": report.updated, "skipped": skipped, "files": files, "pictures": pictures,
            "errors_before": before, "errors_after": after});
        if done.outcome == Outcome::Shown {
            o["diff"] = json!(done.diff);
        }
        o.to_string()
    } else {
        let delta = if after != before {
            format!(", errors {before} -> {after}")
        } else {
            String::new()
        };
        let with = match pictures {
            0 => String::new(),
            n => format!(", {n} picture(s) for images/"),
        };
        format!(
            "{}{}{status}: {} file(s){with}{delta}",
            done.diff,
            report.lines(),
            files.len()
        )
    };
    match done.outcome {
        Outcome::Refused => {
            // What most stops a first import: notes the source doesn't say the kind of.
            let untyped: usize = incoming.untyped().values().sum();
            let hint = match untyped {
                0 => String::new(),
                n => format!(
                    "\n{n} note(s) have no traits: give them one with --opt trait=<trait>, or bring them in as they are with --force"
                ),
            };
            Err(format!("{}\n{out}{hint}", done.why))
        }
        _ => Ok(out),
    }
}

#[cfg(test)]
#[path = "import_tests.rs"]
mod tests;
