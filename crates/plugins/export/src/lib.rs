//! Export: the lore written out for other tools, a game engine (`json`) or a virtual tabletop
//! (`foundry`), for one audience. The vault is only read. Design: `docs/Export.md`.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::LazyLock;

use lorewright_core::fm::list_items;
use lorewright_core::note::scalar;
use lorewright_core::vault::Target;
use lorewright_core::{Schema, Vault, query};
use lorewright_plugin::{Command, CommandCx, Info, Kind, Plugin};
use lorewright_site::render;
use regex::Regex;
use serde_json::{Value, json};

pub struct Export;
pub static EXPORT: Export = Export;

impl Plugin for Export {
    fn info(&self) -> Info {
        Info {
            id: "export",
            name: "Export",
            about: "Write the lore out for a game engine (JSON) or Foundry VTT, keeping secrets hidden",
            kind: Kind::Tool,
            on_by_default: true,
        }
    }

    fn commands(&self) -> Vec<Command> {
        vec![Command {
            name: "export",
            about: "<json|foundry> --out <dir> [--where <query>] [--view <name>] [--audience public|gm]",
            run: cmd_export,
        }]
    }
}

/// Who the export is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Audience {
    /// The wiki's hiding rules: no `Story/`, no `publish: false`, no secrets.
    Public,
    /// Everything but `%% comments %%`.
    Gm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Json,
    Foundry,
}

impl Format {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "json" => Some(Format::Json),
            "foundry" => Some(Format::Foundry),
            _ => None,
        }
    }
}

/// The notes an export holds and how it treats everything else.
pub struct Selection<'a> {
    pub vault: &'a Vault,
    pub audience: Audience,
    /// Indices of the exported notes, sorted by name.
    pub notes: Vec<usize>,
    set: BTreeSet<usize>,
}

impl<'a> Selection<'a> {
    /// The notes the audience may see that also match `filter` (a query), if one is given.
    pub fn new(
        vault: &'a Vault,
        schema: Option<&Schema>,
        audience: Audience,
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

    pub fn contains(&self, i: usize) -> bool {
        self.set.contains(&i)
    }

    /// A link target's note, and whether the audience may not see it.
    fn target(&self, name: &str) -> (Option<usize>, bool) {
        match self.vault.resolve(name) {
            Some(Target::Note(i)) => (Some(i), !visible(self.vault, self.audience, i)),
            _ => (None, false),
        }
    }
}

fn visible(v: &Vault, audience: Audience, i: usize) -> bool {
    let n = &v.notes[i];
    audience == Audience::Gm || render::is_public(&n.rel, n.field("publish"))
}

static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)%%.*?%%").unwrap());
static TRUTH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\s*>\s*\[!truth\]").unwrap());
static OPEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)secret::\s*(false|no)\b").unwrap());
static BLANKS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n[ \t]*(\n[ \t]*)+\n").unwrap());
static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(!?)\[\[([^\[\]]+?)\]\]").unwrap());

/// A note's body with what the audience mustn't see cut out. Links are left as they are.
pub fn clean_body(md: &str, audience: Audience) -> String {
    let md = COMMENT.replace_all(md, "");
    if audience == Audience::Gm {
        return md.trim().to_string();
    }
    let md = render::strip_secrets(&md);
    // `[!truth]` callouts are secrets unless they say `secret:: false`.
    let lines: Vec<&str> = md.split('\n').collect();
    let mut out = Vec::with_capacity(lines.len());
    let mut i = 0;
    while i < lines.len() {
        if TRUTH.is_match(lines[i]) {
            let mut j = i + 1;
            while j < lines.len() && lines[j].trim_start().starts_with('>') {
                j += 1;
            }
            if lines[i..j].iter().any(|l| OPEN.is_match(l)) {
                // Kept, without the marker line that kept it.
                out.extend(lines[i..j].iter().filter(|l| {
                    !l.trim_start()
                        .trim_start_matches('>')
                        .trim_start()
                        .starts_with("secret::")
                }));
            }
            i = j;
            continue;
        }
        out.push(lines[i]);
        i += 1;
    }
    out.join("\n").trim().to_string()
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
fn rewrite_links(md: &str, sel: &Selection, keep: &dyn Fn(usize, &str, &str) -> String) -> String {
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
fn field_value(raw: &str, sel: &Selection) -> Option<(Value, Vec<String>)> {
    let raw = raw.trim();
    let is_list =
        (raw.starts_with('[') && !raw.starts_with("[[")) || raw.starts_with('-') || raw.contains('\n');
    let items: Vec<String> = if is_list {
        list_items(raw)
    } else {
        vec![scalar(raw).to_string()]
    };
    let mut links = Vec::new();
    let mut out = Vec::new();
    for item in items {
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
    if is_list {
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
    let n = &sel.vault.notes[i];
    let mut fields = serde_json::Map::new();
    let mut links = serde_json::Map::new();
    for (k, raw) in &n.meta {
        if k == "components" || (sel.audience == Audience::Public && k == "publish") {
            continue;
        }
        if let Some((v, l)) = field_value(raw, sel) {
            fields.insert(k.clone(), v);
            if !l.is_empty() {
                links.insert(k.clone(), json!(l));
            }
        }
    }
    (fields, links)
}

/// The `json` format: one document a game engine or script can load.
pub fn to_json(sel: &Selection) -> Value {
    let mut traits = BTreeSet::new();
    let notes: Vec<Value> = sel
        .notes
        .iter()
        .map(|&i| {
            let n = &sel.vault.notes[i];
            traits.extend(n.components.iter().cloned());
            let (fields, links) = fields(sel, i);
            let text = rewrite_links(&clean_body(&n.body, sel.audience), sel, &|_, name, shown| {
                if name == shown {
                    format!("[[{name}]]")
                } else {
                    format!("[[{name}|{shown}]]")
                }
            });
            json!({
                "name": n.stem,
                "path": n.rel,
                "traits": n.components,
                "fields": fields,
                "links": links,
                "text": text,
            })
        })
        .collect();
    json!({
        "format": "lorewright-export",
        "version": 1,
        "audience": match sel.audience { Audience::Public => "public", Audience::Gm => "gm" },
        "traits": traits,
        "notes": notes,
    })
}

/// A Foundry document id: 16 letters and digits, fixed for a name so re-imports replace.
pub fn foundry_id(name: &str) -> String {
    const ABC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    let mut out = String::with_capacity(16);
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in name.to_lowercase().bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
    }
    for _ in 0..16 {
        // splitmix64 step, so each character draws on the whole hash.
        h = h.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = h;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        out.push(ABC[(z % ABC.len() as u64) as usize] as char);
    }
    out
}

/// Fields about the file rather than the world, left off a journal page.
const HOUSEKEEPING: &[&str] = &[
    "created",
    "updated",
    "status",
    "aliases",
    "tags",
    "timelines",
    "publish",
];

struct NoLinks;
impl render::Resolver for NoLinks {
    fn note(&self, _: &str) -> Option<String> {
        None
    }
    fn file(&self, _: &str) -> Option<String> {
        None
    }
}

/// The `foundry` format: one JournalEntry per note, as Foundry's own JSON.
pub fn to_foundry(sel: &Selection) -> Vec<(String, Value)> {
    sel.notes
        .iter()
        .map(|&i| {
            let n = &sel.vault.notes[i];
            let id = foundry_id(&n.stem);
            let md = rewrite_links(&clean_body(&n.body, sel.audience), sel, &|t, _, shown| {
                format!(
                    "@UUID[JournalEntry.{}]{{{}}}",
                    foundry_id(&sel.vault.notes[t].stem),
                    shown
                )
            });
            let (fields, _) = fields(sel, i);
            let mut facts = String::new();
            for (k, v) in &fields {
                let shown = match v {
                    Value::Array(a) => a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", "),
                    Value::String(s) => s.clone(),
                    other => other.to_string(),
                };
                if shown.trim().is_empty() || HOUSEKEEPING.contains(&k.as_str()) || k.starts_with("aat-") {
                    continue;
                }
                facts.push_str(&format!(
                    "<li><strong>{}</strong>: {}</li>",
                    render::escape(&lorewright_core::browse::label(k)),
                    render::escape(&shown)
                ));
            }
            let mut html = String::new();
            if !facts.is_empty() {
                html.push_str(&format!("<ul class=\"lore-facts\">{facts}</ul>"));
            }
            html.push_str(&render::to_html(&md, &NoLinks));
            let folder = n
                .components
                .first()
                .map(|c| lorewright_core::browse::label(c))
                .unwrap_or_else(|| "Other".into());
            let doc = json!({
                "_id": id,
                "name": n.stem,
                "pages": [{
                    "_id": foundry_id(&format!("{}#page", n.stem)),
                    "name": n.stem,
                    "type": "text",
                    "text": { "content": html, "format": 1 },
                }],
                "flags": { "lorewright": { "path": n.rel, "traits": n.components, "folder": folder } },
            });
            (n.stem.clone(), doc)
        })
        .collect()
}

/// The macro that brings a `foundry` export into a world.
pub const FOUNDRY_IMPORT: &str = include_str!("import.js");

/// A safe file name for a note.
fn file_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if "<>:\"/\\|?*".contains(c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect()
}

/// Write an export into `out`. Returns how many notes went in.
pub fn write(sel: &Selection, format: Format, out: &Path) -> Result<usize, String> {
    let err = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    std::fs::create_dir_all(out).map_err(|e| err(out, e))?;
    match format {
        Format::Json => {
            let p = out.join("lore.json");
            let text = serde_json::to_string_pretty(&to_json(sel)).map_err(|e| e.to_string())?;
            std::fs::write(&p, text + "\n").map_err(|e| err(&p, e))?;
        }
        Format::Foundry => {
            let dir = out.join("foundry");
            std::fs::create_dir_all(&dir).map_err(|e| err(&dir, e))?;
            let mut index = Vec::new();
            for (name, doc) in to_foundry(sel) {
                let f = format!("{}.json", file_name(&name));
                let p = dir.join(&f);
                let text = serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?;
                std::fs::write(&p, text).map_err(|e| err(&p, e))?;
                index.push(f);
            }
            let p = dir.join("index.json");
            std::fs::write(
                &p,
                serde_json::to_string_pretty(&index).map_err(|e| e.to_string())?,
            )
            .map_err(|e| err(&p, e))?;
            let p = out.join("import.js");
            std::fs::write(&p, FOUNDRY_IMPORT).map_err(|e| err(&p, e))?;
        }
    }
    Ok(sel.notes.len())
}

fn cmd_export(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    const USAGE: &str = "usage: lorewright export <json|foundry> --out <dir> [--where <query>] [--view <name>] [--audience public|gm]";
    let mut format = None;
    let mut out = None;
    let mut filter: Option<String> = None;
    let mut audience = Audience::Public;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{a} needs a value\n{USAGE}"))
        };
        match a.as_str() {
            "--out" | "-o" => out = Some(val()?),
            "--where" => filter = Some(val()?),
            "--view" => {
                let name = val()?;
                let views = lorewright_core::views::load(cx.root);
                let v = views
                    .iter()
                    .find(|v| v.name.eq_ignore_ascii_case(&name))
                    .ok_or_else(|| format!("no saved view called '{name}'"))?;
                filter = Some(v.query.clone());
            }
            "--audience" => {
                audience = match val()?.as_str() {
                    "public" => Audience::Public,
                    "gm" => Audience::Gm,
                    other => return Err(format!("unknown audience '{other}' (public or gm)")),
                }
            }
            f if format.is_none() && !f.starts_with('-') => {
                format =
                    Some(Format::parse(f).ok_or_else(|| format!("unknown format '{f}' (json or foundry)"))?)
            }
            other => return Err(format!("unexpected '{other}'\n{USAGE}")),
        }
    }
    let (Some(format), Some(out)) = (format, out) else {
        return Err(USAGE.into());
    };
    let filter = filter.filter(|f| !f.trim().is_empty());
    let sel = Selection::new(cx.vault, cx.schema, audience, filter.as_deref())?;
    let out = std::path::PathBuf::from(out);
    let n = write(&sel, format, &out)?;
    if cx.json {
        Ok(json!({"notes": n, "out": out.display().to_string()}).to_string())
    } else {
        Ok(format!("Exported {n} note(s) to {}", out.display()))
    }
}

#[cfg(test)]
mod tests;
