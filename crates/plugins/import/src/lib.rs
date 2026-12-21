//! Import: notes brought in from elsewhere (a folder of Markdown such as an Obsidian vault, or a
//! `lorewright export json` file) as one checked, undoable change. Each source is an
//! [`Importer`]: it only reads and returns notes as data; [`stage`] turns them into edits.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use lorewright_core::fm::{self, Value, as_link};
use lorewright_core::note::{scalar, split_frontmatter};
use lorewright_core::ops::Ops;
use lorewright_core::{Gate, Journal};
use lorewright_plugin::{Command, CommandCx, Effect, ImportCx, Imported, Importer, Info, Kind, Plugin};
use serde_json::json;

mod json;
mod markdown;

pub use json::import_json;
pub use markdown::import_markdown;

pub struct Import;
pub static IMPORT: Import = Import;

impl Plugin for Import {
    fn info(&self) -> Info {
        Info {
            id: "import",
            name: "Import",
            about: "Bring notes in from elsewhere (a folder of Markdown, a JSON export) as one undoable change",
            kind: Kind::Tool,
            on_by_default: true,
            experimental: false,
        }
    }

    fn commands(&self) -> Vec<Command> {
        vec![Command {
            name: "import",
            about: "<importer> <source> [--opt key=value] [--update]: bring notes in from a folder or file (markdown, json, or an importer an extension adds)",
            help: concat!(
                "Arguments:\n",
                "  <importer>          markdown, json, or one an extension adds (`lorewright plugins` lists them)\n",
                "  <source>            the file or folder to read from\n",
                "Options:\n",
                "  --opt key=value     a setting for the importer (repeatable)\n",
                "  --update            set the fields and replace the text of notes the vault already has (otherwise they are skipped)\n",
                "  --dry-run           show the change as a diff and write nothing\n",
                "  --force             write even if the import adds checker errors\n",
                "Settings: markdown takes trait=<trait> (the trait for notes with no components:) and flat=yes (put notes where their trait usually lives, not in the source's folders); json takes flat=yes.\n",
                "Everything goes in as one change: checked first, refused if it adds checker errors, and `lorewright undo` takes it back.\n",
                "Examples:\n",
                "  lorewright import markdown ../old-notes --opt trait=character --dry-run\n",
                "  lorewright import json out/json/lore.json\n",
                "  lorewright import json out/json --update"
            ),
            effect: Effect::Writes,
            group: "",
            args: None,
            run: cmd_import,
        }]
    }

    fn importers(&self) -> Vec<Importer> {
        vec![
            Importer {
                name: "markdown",
                about: "a folder of .md files (an Obsidian vault, a notes folder): each file a note, keeping its frontmatter",
                run: import_markdown,
            },
            Importer {
                name: "json",
                about: "lore.json as `lorewright export json` writes it, so an export comes back in",
                run: import_json,
            },
        ]
    }
}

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
            out.push_str(&format!("  skipped {name}: {why}\n"));
        }
        out
    }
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
                    traits: n.components.clone(),
                    item,
                    raw: false,
                    before: ops.text(&n.rel).ok(),
                });
                report.updated.push(n.stem.clone());
            } else {
                report.skipped.push((
                    name.to_string(),
                    "the vault has a note of that name (--update to set it over)".into(),
                ));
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

/// The importers on offer: the switched-on plugins', or the built-in ones before any are
/// installed.
fn available() -> Vec<Importer> {
    let list = lorewright_plugin::importers();
    if list.is_empty() { IMPORT.importers() } else { list }
}

/// Run an importer over a source.
pub fn read(
    importer: &Importer,
    vault: &lorewright_core::Vault,
    schema: Option<&lorewright_core::Schema>,
    source: &Path,
    options: &BTreeMap<String, String>,
) -> Result<Vec<Imported>, String> {
    let cx = ImportCx {
        vault,
        schema,
        source,
        options,
        importer: importer.name,
    };
    importer.call(&cx)
}

/// Is an option set to yes (`flat=yes`, `flat=true`, `flat`)?
pub(crate) fn yes(options: &BTreeMap<String, String>, key: &str) -> bool {
    options
        .get(key)
        .is_some_and(|v| matches!(v.to_lowercase().as_str(), "yes" | "true" | "1" | "on"))
}

fn cmd_import(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let usage = || {
        let mut u = "usage: lorewright import <importer> <source> [--opt key=value] [--update] [--dry-run]\nimporters:".to_string();
        for i in available() {
            u.push_str(&format!("\n  {:<10} {}", i.name, i.about));
        }
        u
    };
    let mut words: Vec<String> = Vec::new();
    let mut options = BTreeMap::new();
    let (mut update, mut dry_run, mut force) = (false, cx.dry_run, cx.force);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--opt" => {
                let kv = it
                    .next()
                    .ok_or_else(|| format!("--opt needs key=value\n{}", usage()))?;
                let (k, v) = kv.split_once('=').unwrap_or((kv.as_str(), "true"));
                options.insert(k.trim().to_string(), v.trim().to_string());
            }
            "--update" => update = true,
            "--dry-run" => dry_run = true,
            "--force" => force = true,
            "--help" | "-h" => return Ok(usage()),
            w if !w.starts_with('-') || w == "-" => words.push(w.to_string()),
            other => return Err(format!("unknown option {other}\n{}", usage())),
        }
    }
    let [name, source] = words.as_slice() else {
        return Err(usage());
    };
    let importer = available().into_iter().find(|i| i.name == name).ok_or_else(|| {
        let names: Vec<_> = available().iter().map(|i| i.name).collect();
        format!("unknown importer '{name}' ({})", names.join(", "))
    })?;
    let source = Path::new(source);
    if !source.exists() {
        return Err(format!("{}: no such file or folder", source.display()));
    }
    let items = read(&importer, cx.vault, cx.schema, source, &options)?;

    let mut ops = Ops::new(cx.vault, cx.schema, format!("import {name}"));
    let report = stage(&mut ops, &items, update);
    let plan = ops.plan();
    let files: Vec<String> = plan.edits.iter().map(|e| e.rel.clone()).collect();
    let (before, after) = (plan.errors_before, plan.errors_after);
    let skipped: Vec<_> = report
        .skipped
        .iter()
        .map(|(n, why)| json!({"name": n, "why": why}))
        .collect();
    let out = |status: &str, diff: Option<String>| {
        if cx.json {
            let mut o = json!({"status": status, "importer": name, "created": report.created,
                "updated": report.updated, "skipped": skipped, "files": files,
                "errors_before": before, "errors_after": after});
            if let Some(d) = diff {
                o["diff"] = json!(d);
            }
            return o.to_string();
        }
        let delta = if after != before {
            format!(", errors {before} -> {after}")
        } else {
            String::new()
        };
        format!(
            "{}{}{status}: {} file(s){delta}",
            diff.unwrap_or_default(),
            report.lines(),
            files.len()
        )
    };
    if plan.is_empty() {
        return Ok(out("unchanged", None));
    }
    if dry_run {
        let diff = plan.diff();
        return Ok(out("dry-run", Some(diff)));
    }
    let journal = Journal::for_vault(cx.root).map_err(|e| e.to_string())?;
    let gate = if force { Gate::Warn } else { Gate::Block };
    match plan.commit(gate, Some(&journal)) {
        Ok(_) => Ok(out("written", None)),
        Err(e) => Err(format!("{e}\n{}", out("refused", None))),
    }
}

#[cfg(test)]
mod tests;
