//! `lorewright import`: notes brought in from elsewhere as one checked, undoable change. An
//! [`Importer`] only reads and returns notes as data; [`stage`] turns them into edits.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use lorewright_core::fm::{self, Value, as_link};
use lorewright_core::note::{scalar, split_frontmatter};
use lorewright_core::ops::Ops;
use lorewright_plugin::clap::{self, CommandFactory, Parser};
use lorewright_plugin::{
    Args, Command, CommandCx, Effect, ImportCx, Imported, Importer, Outcome, Terms, importers,
};
use serde_json::json;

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

pub(crate) fn command() -> Command {
    Command {
        name: "import",
        about: "<importer> <source> [--opt key=value] [--update]: bring notes in from a folder or file (markdown, json, or an importer a plugin adds)",
        help: "",
        effect: Effect::Writes,
        group: "",
        args: Some(Args {
            clap: &ImportArgs::command,
            effects: &[],
        }),
        run: &run_import,
    }
}

/// Bring notes in from a folder or file. Everything goes in as one change: checked first, refused if
/// it adds checker errors (unless --force), and `lorewright undo` takes it back.
#[derive(Parser)]
#[command(
    name = "import",
    after_help = "Examples:\n  lorewright import markdown ../old-notes --opt trait=character --dry-run\n  lorewright import json out/json/lore.json\n  lorewright import json out/json --update"
)]
struct ImportArgs {
    /// markdown, json, or one a plugin adds. Leave it out to list them.
    importer: Option<String>,
    /// The file or folder to read from.
    source: Option<PathBuf>,
    /// A setting for the importer (repeatable): `trait=character` for markdown's notes with no
    /// `components:`; `flat=yes` to file notes where their trait usually lives, not in the source's
    /// folders.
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
    if !source.exists() {
        return Err(format!("{}: no such file or folder", source.display()));
    }
    let items = read(importer, cx.vault, cx.schema, &source, &crate::options(&a.opt))?;

    let mut ops = Ops::new(cx.vault, cx.schema, format!("import {name}"));
    let report = stage(&mut ops, &items, a.update);
    let terms = Terms {
        dry_run: cx.dry_run,
        force: cx.force,
    };
    let done = cx.writer.apply(cx.vault, cx.schema, ops.into_change(), terms)?;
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
            "updated": report.updated, "skipped": skipped, "files": files,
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
        format!(
            "{}{}{status}: {} file(s){delta}",
            done.diff,
            report.lines(),
            files.len()
        )
    };
    match done.outcome {
        Outcome::Refused => Err(format!("{}\n{out}", done.why)),
        _ => Ok(out),
    }
}

#[cfg(test)]
#[path = "import_tests.rs"]
mod tests;
