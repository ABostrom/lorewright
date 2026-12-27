//! `lorewright export`: the lore written out for other tools, for one audience. The vault is only
//! read. Design: `docs/Export.md`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use lorewright_core::fm::list_items;
use lorewright_core::note::scalar;
use lorewright_core::vault::Target;
use lorewright_core::{Schema, Vault, mdlink, query, visibility};
use lorewright_plugin::clap::{self, CommandFactory, Parser};
use lorewright_plugin::{Args, Command, CommandCx, Effect, ExportCx, Exporter, OutFile, exporters};
use lorewright_site::render;
use regex::Regex;
use serde_json::{Value, json};

/// Who the export is for: the plugin host's, shared with the site and handouts. `Public` follows
/// the wiki's hiding rules (no `Story/`, no `publish: false`, no secrets); `Full` gets everything but
/// `%% comments %%`.
pub use lorewright_core::visibility::Trust;

/// The notes an export holds and how it treats everything else.
pub struct Selection<'a> {
    pub vault: &'a Vault,
    pub audience: Trust,
    /// Indices of the exported notes, sorted by name.
    pub notes: Vec<usize>,
    set: BTreeSet<usize>,
}

impl<'a> Selection<'a> {
    /// The notes the audience may see that also match `filter` (a query), if one is given.
    pub fn new(
        vault: &'a Vault,
        schema: Option<&Schema>,
        audience: Trust,
        filter: Option<&str>,
    ) -> Result<Self, String> {
        let expr = filter.map(query::parse).transpose()?;
        let mut notes: Vec<usize> = (0..vault.notes.len())
            .filter(|&i| visible(vault, audience, i))
            .filter(|&i| {
                expr.as_ref()
                    .is_none_or(|e| query::matches(e, &vault.notes[i], schema))
            })
            .collect();
        notes.sort_by(|&a, &b| {
            vault.notes[a]
                .stem
                .to_lowercase()
                .cmp(&vault.notes[b].stem.to_lowercase())
        });
        let set = notes.iter().copied().collect();
        Ok(Selection {
            vault,
            audience,
            notes,
            set,
        })
    }

    /// A selection of notes already picked (indices sorted by name).
    pub fn of(vault: &'a Vault, audience: Trust, notes: Vec<usize>) -> Self {
        let set = notes.iter().copied().collect();
        Selection {
            vault,
            audience,
            notes,
            set,
        }
    }

    pub fn contains(&self, i: usize) -> bool {
        self.set.contains(&i)
    }

    /// Text of note `i` with its Markdown links to notes written `[[Note|words]]`, so that they are kept,
    /// put in words or left out just as those are. A link that leads nowhere stays as it is.
    fn wikilinked(&self, i: usize, text: &str) -> String {
        let text = visibility::unlinked(self.vault, i, text, self.audience);
        mdlink::as_wikilinks(&text, |l| {
            let to = &self.vault.notes[self.vault.led_to(i, l)?];
            let path = mdlink::without_md(&to.rel);
            let by_name = matches!(self.vault.resolve(&to.stem), Some(Target::Note(j)) if self.vault.notes[j].rel == to.rel);
            Some(if by_name { &to.stem } else { path }.to_string())
        })
    }

    /// A link target's note, and whether the audience may not see it.
    fn target(&self, name: &str) -> (Option<usize>, bool) {
        match self.vault.resolve(name) {
            Some(Target::Note(i)) => (Some(i), !visible(self.vault, self.audience, i)),
            _ => (None, false),
        }
    }
}

fn visible(v: &Vault, audience: Trust, i: usize) -> bool {
    let n = &v.notes[i];
    audience == Trust::Full || lorewright_site::is_public(&n.rel, n.field("publish"))
}

static BLANKS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n[ \t]*(\n[ \t]*)+\n").unwrap());
static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(!?)\[\[([^\[\]]+?)\]\]").unwrap());

/// A note's body with what the audience mustn't see cut out. Links are left as they are.
pub fn clean_body(md: &str, audience: Trust) -> String {
    let md = visibility::without_comments_for(md, audience);
    if audience == Trust::Full {
        return md.trim().to_string();
    }
    // What the switched-on plugins hide, as on the site, so the two never drift.
    visibility::cut(&md, audience).trim().to_string()
}

/// `Target#heading|text` split into the target and the words shown.
fn split_link(inner: &str) -> (&str, &str) {
    let (target, shown) = match inner.split_once('|') {
        Some((t, s)) => (t.trim_end_matches('\\').trim(), s.trim()),
        None => (inner.trim(), ""),
    };
    let name = target.split('#').next().unwrap_or(target).trim();
    let shown = if shown.is_empty() { name } else { shown };
    (name, shown)
}

/// Rewrite every wikilink: `keep(note index, shown)` gives the text for a link to an exported note;
/// any other link becomes its words, and embeds go.
fn rewrite_links(md: &str, i: usize, sel: &Selection, keep: &dyn Fn(usize, &str, &str) -> String) -> String {
    let md = &sel.wikilinked(i, md);
    let out = LINK.replace_all(md, |c: &regex::Captures| {
        if !c[1].is_empty() {
            return String::new();
        }
        let (name, shown) = split_link(&c[2]);
        match sel.target(name) {
            (Some(i), _) if sel.contains(i) => keep(i, name, shown),
            _ => shown.to_string(),
        }
    });
    // Cut embeds and comments can leave runs of blank lines.
    BLANKS.replace_all(out.trim(), "\n\n").into_owned()
}

/// One field as JSON (a string, or an array for a list) plus the exported notes it links to.
/// Items linking to a note the audience can't see are dropped.
fn field_value(raw: &str, i: usize, sel: &Selection) -> Option<(Value, Vec<String>)> {
    let raw = raw.trim();
    let items: Vec<String> = if lorewright_core::fm::is_list(raw) {
        list_items(raw)
    } else {
        vec![scalar(raw).to_string()]
    };
    let mut links = Vec::new();
    let mut out = Vec::new();
    for item in items {
        let item = sel.wikilinked(i, &item);
        let Some(c) = LINK.captures(&item) else {
            out.push(item);
            continue;
        };
        let (name, _) = split_link(&c[2]);
        match sel.target(name) {
            (_, true) => continue,
            (Some(i), _) if sel.contains(i) => {
                let stem = sel.vault.notes[i].stem.clone();
                links.push(stem.clone());
                out.push(stem);
            }
            _ => out.push(name.to_string()),
        }
    }
    if lorewright_core::fm::is_list(raw) {
        Some((json!(out), links))
    } else if out.is_empty() {
        // A single link to a hidden note: leave the field out entirely.
        None
    } else {
        Some((json!(out[0]), links))
    }
}

/// Everything about one note, shared by the formats.
fn fields(sel: &Selection, i: usize) -> (serde_json::Map<String, Value>, serde_json::Map<String, Value>) {
    let mut fields = serde_json::Map::new();
    let mut links = serde_json::Map::new();
    for (k, raw) in visibility::fields(sel.vault, i, sel.audience) {
        if k == "components" || (sel.audience == Trust::Public && k == "publish") {
            continue;
        }
        if let Some((v, l)) = field_value(&raw, i, sel) {
            fields.insert(k.clone(), v);
            if !l.is_empty() {
                links.insert(k.clone(), json!(l));
            }
        }
    }
    (fields, links)
}

/// The `json` format: one document a game engine or script can load. A picture in a text is there in words.
pub fn to_json(sel: &Selection) -> Value {
    let mut out = document(sel);
    for n in out["notes"].as_array_mut().into_iter().flatten() {
        in_words(n);
    }
    out
}

fn in_words(note: &mut Value) {
    if let Some(text) = note["text"].as_str() {
        note["text"] = json!(lorewright_drawing::in_words(text));
    }
}

fn document(sel: &Selection) -> Value {
    let mut traits = BTreeSet::new();
    let queries = lorewright_dataview::Reader::new(sel.vault, sel.audience);
    let notes: Vec<Value> = sel
        .notes
        .iter()
        .map(|&i| {
            let n = &sel.vault.notes[i];
            traits.extend(n.traits.iter().cloned());
            let (fields, links) = fields(sel, i);
            let text = rewrite_links(
                &queries.draw(&clean_body(&n.body, sel.audience), Some(i)),
                i,
                sel,
                &|_, name, shown| {
                    if name == shown {
                        format!("[[{name}]]")
                    } else {
                        format!("[[{name}|{shown}]]")
                    }
                },
            );
            json!({
                "name": n.stem,
                "path": n.rel,
                "traits": n.traits,
                "fields": fields,
                "links": links,
                "text": text,
            })
        })
        .collect();
    json!({
        "format": "lorewright-export",
        "version": 1,
        "audience": match sel.audience { Trust::Public => "public", Trust::Shared => "players", Trust::Full => "gm" },
        "traits": traits,
        "notes": notes,
    })
}

/// The export bundle every exporter is handed: [`to_json`]'s document, and each note's text as
/// HTML too (a link to another exported note is `<a class="wl" href="#/n/<Name>">`).
pub fn bundle(sel: &Selection) -> Value {
    struct Exported;
    impl render::Resolver for Exported {
        fn note(&self, target: &str) -> Option<String> {
            Some(target.to_string())
        }
        fn file(&self, _: &str) -> Option<String> {
            None
        }
    }
    let mut b = document(sel);
    if let Some(notes) = b["notes"].as_array_mut() {
        for n in notes {
            let html = render::to_html(n["text"].as_str().unwrap_or(""), &Exported);
            n["html"] = json!(html);
            in_words(n);
        }
    }
    b
}

/// Write an exporter's files under `out`, refusing any path that would land outside it.
pub fn save(files: &[OutFile], out: &Path) -> Result<(), String> {
    let err = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    for f in files {
        let rel = Path::new(&f.path);
        let safe = !f.path.is_empty()
            && rel
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)));
        if !safe {
            return Err(format!(
                "the exporter asked to write '{}', outside the export folder",
                f.path
            ));
        }
        let p = out.join(rel);
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d).map_err(|e| err(d, e))?;
        }
        std::fs::write(&p, &f.contents).map_err(|e| err(&p, e))?;
    }
    Ok(())
}

/// Run one exporter over a selection and write its files into `out`. Returns how many files.
pub fn run(
    exporter: &Exporter,
    sel: &Selection,
    schema: Option<&Schema>,
    options: &std::collections::BTreeMap<String, String>,
    out: &Path,
) -> Result<usize, String> {
    let bundle = serde_json::to_string(&bundle(sel)).map_err(|e| e.to_string())?;
    let cx = ExportCx::new(
        sel.vault,
        schema,
        &sel.notes,
        sel.audience,
        &bundle,
        exporter.name,
        options,
    );
    let files = exporter.call(&cx)?;
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    save(&files, out)?;
    Ok(files.len())
}

pub(crate) fn command() -> Command {
    Command::new("export", "<format> --out <dir> [--where <query>] [--view <name>] [--audience public|gm] [--opt key=value]: write the notes for another tool (json, foundry, or a format a plugin adds)", &run_export).effect(Effect::Files).args(Args::new(&ExportArgs::command))
}

/// Write the notes for another tool. Files go outside docs/ and nothing in the vault changes. The
/// shapes are in docs/Export.md.
#[derive(Parser)]
#[command(
    name = "export",
    after_help = "Examples:\n  lorewright export json --out out/json\n  lorewright export foundry --out out/foundry --audience gm --where \"character\""
)]
struct ExportArgs {
    /// json, foundry, or one a plugin adds. Leave it out to list them.
    format: Option<String>,
    /// Folder to write into (required).
    #[arg(long, short, value_name = "dir")]
    out: Option<PathBuf>,
    /// Only notes this query matches.
    #[arg(long = "where", value_name = "query", overrides_with = "view")]
    where_: Option<String>,
    /// Only notes a saved view finds.
    #[arg(long, value_name = "name")]
    view: Option<String>,
    /// `public` keeps the wiki's hiding rules; `gm` exports everything.
    #[arg(long, value_name = "public|gm", value_parser = ["public", "gm"], default_value = "public")]
    audience: String,
    /// Export for the public even though a switched-off plugin's secrets would show.
    #[arg(long)]
    allow_unhidden: bool,
    /// A setting for the exporter (repeatable).
    #[arg(long, value_name = "key=value")]
    opt: Vec<String>,
}

fn run_export(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let a: ExportArgs = cx.parse(args)?;
    let on_offer = exporters();
    let (Some(format), Some(out)) = (a.format, a.out) else {
        let formats: Vec<_> = on_offer.iter().map(|e| (e.name, e.about)).collect();
        return Err(format!(
            "usage: lorewright export <format> --out <dir> [--where <query>] [--view <name>] [--audience public|gm] [--opt key=value]\nformats:{}",
            crate::listed(&formats, "export")
        ));
    };
    let filter = match a.view {
        Some(name) => {
            let views = lorewright_core::views::load(cx.root);
            let view = views.into_iter().find(|v| v.name.eq_ignore_ascii_case(&name));
            Some(
                view.ok_or_else(|| format!("no saved view called '{name}'"))?
                    .query,
            )
        }
        None => a.where_,
    };
    let filter = filter.filter(|f| !f.trim().is_empty());
    let audience = if a.audience == "gm" {
        Trust::Full
    } else {
        Trust::Public
    };
    let exporter = on_offer.iter().find(|e| e.name == format).ok_or_else(|| {
        let names: Vec<_> = on_offer.iter().map(|e| e.name).collect();
        format!("unknown format '{format}' ({})", names.join(", "))
    })?;
    let sel = Selection::new(cx.vault, cx.schema, audience, filter.as_deref())?;
    if audience != Trust::Full && !a.allow_unhidden {
        let notes = sel.notes.iter().map(|&i| {
            let n = &cx.vault.notes[i];
            (n.stem.as_str(), n.body.as_str())
        });
        lorewright_core::visibility::refuse_unkept(notes, audience, "a public export", "--allow-unhidden")?;
    }
    let files = run(exporter, &sel, cx.schema, &crate::options(&a.opt), &out)?;
    let n = sel.notes.len();
    if cx.json {
        Ok(
            json!({"notes": n, "files": files, "format": format, "out": out.display().to_string()})
                .to_string(),
        )
    } else {
        Ok(format!(
            "Exported {n} note(s) as {format} to {} ({files} file(s))",
            out.display()
        ))
    }
}

#[cfg(test)]
#[path = "export_tests.rs"]
mod tests;
