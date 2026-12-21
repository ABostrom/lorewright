//! Completion in the editor. `[[` offers note names (with their traits) and `[[Note#` its headings.
//! In the frontmatter it knows the note's traits: a new line offers the fields they define, an enum
//! field offers its values, and a link field lists notes of the kinds it takes first.

use std::cell::RefCell;
use std::rc::Rc;

use anyhow::Result;
use gpui_kit::component::input::{CompletionProvider, Rope, RopeExt as _};
use gpui_kit::{App, AppContext as _, Task, Window};
use lsp_types::{
    CompletionContext, CompletionItem, CompletionItemKind, CompletionResponse, CompletionTextEdit, Range,
    TextEdit,
};

/// (name, traits, aliases) for every note, refreshed when the vault changes.
pub type Names = Rc<RefCell<Vec<(String, String, Vec<String>)>>>;

/// Lower-case note name (and each alias) -> the note's headings, in order.
pub type Headings = Rc<RefCell<std::collections::HashMap<String, Vec<String>>>>;

/// A field a trait defines, as completion needs it.
#[derive(Clone, Debug, Default)]
pub struct FieldInfo {
    pub name: String,
    pub kind: String,
    pub to: Vec<String>,
    pub values: Vec<String>,
}

/// Trait name -> the fields it defines.
pub type Fields = Rc<RefCell<std::collections::BTreeMap<String, Vec<FieldInfo>>>>;

pub struct LinkCompletions {
    pub names: Names,
    pub headings: Headings,
    pub fields: Fields,
    /// For plugins' completers, which read the vault.
    pub lore: gpui_kit::Entity<crate::state::Lore>,
    /// Whether the plugins are being asked now.
    pub asking: crate::background::OneAtATime,
}

/// How long the list waits for the plugins' suggestions before it shows without them.
const PLUGIN_WAIT: std::time::Duration = std::time::Duration::from_millis(500);

/// Keys any note may carry.
const COMMON_KEYS: &[&str] = &["status", "aliases", "tags", "created", "updated", "publish"];

/// If `offset` is inside the frontmatter, the frontmatter text before it.
fn frontmatter_before(text: &str, offset: usize) -> Option<&str> {
    let rest = text.strip_prefix("---\n")?;
    let end = rest.find("\n---").map_or(rest.len(), |e| e + 1);
    (offset >= 4 && offset - 4 <= end).then(|| &rest[..offset - 4])
}

/// The key the cursor's line belongs to: its own `key:`, or the one above a list item.
fn current_key(fm_before: &str) -> Option<String> {
    let mut lines = fm_before.rsplit('\n');
    lines.next(); // the cursor's own line, up to the cursor
    let own = fm_before.rsplit('\n').next().unwrap_or("");
    let key_of = |l: &str| {
        (!l.starts_with([' ', '\t', '-', '#']))
            .then(|| l.split_once(':').map(|(k, _)| k.trim().to_string()))
            .flatten()
            .filter(|k| !k.is_empty())
    };
    key_of(own).or_else(|| lines.find_map(key_of))
}

/// The headings of a Markdown text, skipping frontmatter and fenced code.
pub fn headings_of(text: &str) -> Vec<String> {
    outline(text).into_iter().map(|h| h.text).collect()
}

/// One heading: its 0-based line in the text, its level (1 to 6) and its text.
#[derive(Clone, Debug, PartialEq)]
pub struct Heading {
    pub line: usize,
    pub level: usize,
    pub text: String,
}

/// The note's headings in order, with where they are. Frontmatter and fenced code are skipped.
pub fn outline(text: &str) -> Vec<Heading> {
    let mut out = Vec::new();
    let mut fence = false;
    // Lines of frontmatter, so line numbers still count from the top of the text.
    let skip = text
        .strip_prefix("---\n")
        .and_then(|r| r.find("\n---").map(|i| r[..i].lines().count() + 2))
        .unwrap_or(0);
    for (n, line) in text.lines().enumerate().skip(skip) {
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = !fence;
            continue;
        }
        if fence {
            continue;
        }
        let hashes = t.chars().take_while(|&c| c == '#').count();
        if (1..=6).contains(&hashes) && t[hashes..].starts_with(' ') {
            let h = t[hashes..].trim().trim_end_matches('#').trim();
            // Obsidian links to a heading by its text, so `## [[Ember Peaks]]` is `Ember Peaks`.
            let h = h
                .replace("[[", "")
                .replace("]]", "")
                .split('|')
                .next_back()
                .unwrap_or("")
                .trim()
                .to_string();
            if !h.is_empty() {
                out.push(Heading {
                    line: n,
                    level: hashes,
                    text: h,
                });
            }
        }
    }
    out
}

/// If the cursor is inside an unfinished `[[...`, where the text after `[[` starts.
fn link_start(line: &str) -> Option<usize> {
    let open = line.rfind("[[")?;
    let after = &line[open + 2..];
    (!after.contains("]]") && !after.contains('|')).then_some(open + 2)
}

impl CompletionProvider for LinkCompletions {
    fn completions(
        &self,
        rope: &Rope,
        offset: usize,
        _: CompletionContext,
        _: &mut Window,
        cx: &mut App,
    ) -> Task<Result<CompletionResponse>> {
        let line_start = rope
            .slice(..offset)
            .to_string()
            .rfind('\n')
            .map(|i| i + 1)
            .unwrap_or(0);
        let line = rope.slice(line_start..offset).to_string();
        let full = rope.to_string();
        let fm = frontmatter_before(&full, offset);
        let traits = if fm.is_some() {
            lorewright_core::note::Note::parse(String::new(), &full).components
        } else {
            Vec::new()
        };
        let field = |key: &str| -> Option<FieldInfo> {
            let fields = self.fields.borrow();
            traits
                .iter()
                .find_map(|t| fields.get(t)?.iter().find(|f| f.name == key).cloned())
        };
        let Some(rel_start) = link_start(&line) else {
            let mut items = match fm {
                Some(fm) => self.frontmatter_items(rope, offset, &line, fm, &traits, &field),
                None => Vec::new(),
            };
            let Some(asked) = self.ask_plugins(&line, fm.is_some(), cx) else {
                return Task::ready(Ok(CompletionResponse::Array(items)));
            };
            let rope = rope.clone();
            let limit = cx.background_executor().timer(PLUGIN_WAIT);
            return cx.spawn(async move |_| {
                if let Some(found) = crate::background::within(asked, limit).await {
                    items.extend(plugin_items(&rope, offset, &line, found));
                }
                Ok(CompletionResponse::Array(items))
            });
        };
        // In a link field, notes of the kinds it takes come first.
        let wanted: Vec<String> = fm
            .and_then(current_key)
            .and_then(|k| field(&k))
            .map(|f| f.to)
            .unwrap_or_default();
        let typed = &line[rel_start..];
        let close = rope.slice(offset..(offset + 2).min(rope.len())) == "]]";
        if let Some((note, part)) = typed.split_once('#') {
            // `[[Note#` offers that note's headings; `[[#` offers this note's own.
            let list = if note.trim().is_empty() {
                headings_of(&rope.to_string())
            } else {
                let base = note.trim().rsplit('/').next().unwrap_or("").to_lowercase();
                self.headings.borrow().get(&base).cloned().unwrap_or_default()
            };
            let start = line_start + rel_start + note.len() + 1;
            let range = Range {
                start: rope.offset_to_position(start),
                end: rope.offset_to_position(offset),
            };
            let q = part.to_lowercase();
            let items = list
                .into_iter()
                .filter(|h| q.is_empty() || h.to_lowercase().contains(&q))
                .take(60)
                .map(|h| CompletionItem {
                    label: h.clone(),
                    filter_text: Some(part.to_string()),
                    kind: Some(CompletionItemKind::REFERENCE),
                    detail: Some("heading".into()),
                    text_edit: Some(CompletionTextEdit::Edit(TextEdit {
                        range,
                        new_text: if close { h } else { format!("{h}]]") },
                    })),
                    ..Default::default()
                })
                .collect();
            return Task::ready(Ok(CompletionResponse::Array(items)));
        }
        let start = line_start + rel_start;
        let range = Range {
            start: rope.offset_to_position(start),
            end: rope.offset_to_position(offset),
        };
        let q = typed.to_lowercase();
        let mut hits: Vec<(u8, &String, &String, Option<&String>)> = Vec::new();
        let names = self.names.borrow();
        for (name, traits, aliases) in names.iter() {
            let n = name.to_lowercase();
            let off_kind = if wanted.is_empty() || traits.split(", ").any(|t| wanted.iter().any(|w| w == t)) {
                0
            } else {
                3
            };
            if n.starts_with(&q) {
                hits.push((off_kind, name, traits, None));
            } else if n.contains(&q) {
                hits.push((1 + off_kind, name, traits, None));
            } else if let Some(a) = aliases.iter().find(|a| a.to_lowercase().starts_with(&q)) {
                hits.push((2 + off_kind, name, traits, Some(a)));
            }
        }
        hits.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.len().cmp(&b.1.len())).then(a.1.cmp(b.1)));
        let items = hits
            .into_iter()
            .take(40)
            .map(|(_, name, traits, alias)| {
                let text = match alias {
                    Some(a) => format!("{name}|{a}"),
                    None => name.clone(),
                };
                CompletionItem {
                    label: alias
                        .map(|a| format!("{a} → {name}"))
                        .unwrap_or_else(|| name.clone()),
                    filter_text: Some(typed.to_string()),
                    kind: Some(CompletionItemKind::REFERENCE),
                    detail: Some(traits.clone()),
                    text_edit: Some(CompletionTextEdit::Edit(TextEdit {
                        range,
                        new_text: if close { text } else { format!("{text}]]") },
                    })),
                    ..Default::default()
                }
            })
            .collect();
        Task::ready(Ok(CompletionResponse::Array(items)))
    }

    fn is_completion_trigger(&self, _: usize, _: &str, _: &mut App) -> bool {
        true
    }
}

impl LinkCompletions {
    /// Ask the switched-on plugins what they suggest here, off the window's thread: an
    /// extension's completer may be slow. None when there is nobody to ask, or the last asking is
    /// still under way.
    fn ask_plugins(
        &self,
        line: &str,
        frontmatter: bool,
        cx: &App,
    ) -> Option<Task<Vec<lorewright_core::complete::Completion>>> {
        if !lorewright_core::complete::any() {
            return None;
        }
        let turn = self.asking.take()?;
        let lore = self.lore.read(cx);
        let (vault, schema) = (lore.vault.clone(), lore.schema.clone());
        let note = lore
            .current
            .and_then(|i| vault.as_ref().map(|v| v.notes[i].stem.clone()));
        let line = line.to_string();
        let plugins = lorewright_core::snapshot::current();
        Some(cx.background_spawn(async move {
            let _turn = turn;
            let cx = lorewright_core::complete::CompleteCx {
                plugin: "",
                vault: vault.as_deref(),
                schema: schema.as_deref(),
                note: note.as_deref(),
                line: &line,
                frontmatter,
            };
            lorewright_core::snapshot::with(plugins, || lorewright_core::complete::complete(&cx))
        }))
    }

    /// Field names on a new frontmatter line, and an enum field's values after `key: `.
    fn frontmatter_items(
        &self,
        rope: &Rope,
        offset: usize,
        line: &str,
        fm: &str,
        traits: &[String],
        field: &dyn Fn(&str) -> Option<FieldInfo>,
    ) -> Vec<CompletionItem> {
        let item =
            |label: String, detail: String, from: usize, new_text: String, typed: &str| CompletionItem {
                label,
                filter_text: Some(typed.to_string()),
                kind: Some(CompletionItemKind::FIELD),
                detail: Some(detail),
                text_edit: Some(CompletionTextEdit::Edit(TextEdit {
                    range: Range {
                        start: rope.offset_to_position(from),
                        end: rope.offset_to_position(offset),
                    },
                    new_text,
                })),
                ..Default::default()
            };
        // `key: par|` on an enum field: its values.
        if let Some((key, rest)) = line.split_once(':')
            && !line.starts_with([' ', '\t', '-'])
            && !rest.contains('[')
            && let Some(f) = field(key.trim())
            && f.kind == "enum"
        {
            let typed = rest.trim_start();
            let q = typed.to_lowercase();
            let from = offset - typed.len();
            return f
                .values
                .iter()
                .filter(|v| v.to_lowercase().starts_with(&q) && v.as_str() != typed)
                .map(|v| item(v.clone(), format!("{} value", f.name), from, v.clone(), typed))
                .collect();
        }
        // A new key: the fields of the note's traits it doesn't have yet.
        let typed = line;
        if typed.is_empty()
            || typed.contains(':')
            || !typed
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            || traits.is_empty()
        {
            return Vec::new();
        }
        let have: Vec<String> = fm
            .lines()
            .filter_map(|l| {
                (!l.starts_with([' ', '\t', '-']))
                    .then(|| l.split_once(':').map(|(k, _)| k.trim().to_string()))
                    .flatten()
            })
            .collect();
        let q = typed.to_lowercase();
        let fields = self.fields.borrow();
        let mut out = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        let ours = traits.iter().flat_map(|t| {
            fields
                .get(t)
                .into_iter()
                .flatten()
                .map(move |f| (f.name.clone(), format!("{t} · {}", f.kind)))
        });
        let common = COMMON_KEYS
            .iter()
            .map(|k| (k.to_string(), "any note".to_string()));
        for (name, detail) in ours.chain(common) {
            if name.starts_with(&q) && !have.contains(&name) && seen.insert(name.clone()) {
                let from = offset - typed.len();
                out.push(item(name.clone(), detail, from, format!("{name}: "), typed));
            }
        }
        out
    }
}

/// The plugins' suggestions as the list shows them.
fn plugin_items(
    rope: &Rope,
    offset: usize,
    line: &str,
    found: Vec<lorewright_core::complete::Completion>,
) -> Vec<CompletionItem> {
    found
        .into_iter()
        .take(40)
        .map(|c| {
            let replace = c.replace.min(line.len());
            let range = Range {
                start: rope.offset_to_position(offset - replace),
                end: rope.offset_to_position(offset),
            };
            CompletionItem {
                label: c.label,
                filter_text: Some(line.get(line.len() - replace..).unwrap_or_default().to_string()),
                kind: Some(CompletionItemKind::SNIPPET),
                detail: Some(c.detail),
                text_edit: Some(CompletionTextEdit::Edit(TextEdit {
                    range,
                    new_text: c.insert,
                })),
                ..Default::default()
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn finds_open_links() {
        assert_eq!(super::link_start("see [[Gre"), Some(6));
        assert_eq!(super::link_start("see [[Grey]] and"), None);
        assert_eq!(super::link_start("[[A|b"), None);
        assert_eq!(super::link_start("plain"), None);
    }

    #[test]
    fn frontmatter_context() {
        let text = "---\ncomponents: [settlement]\nleadership:\n  - \"[[A]]\"\n  - \"[[\n---\nbody";
        let at = text.rfind("[[").unwrap() + 2;
        let fm = super::frontmatter_before(text, at).unwrap();
        assert_eq!(super::current_key(fm).as_deref(), Some("leadership"));
        assert!(super::frontmatter_before(text, text.len()).is_none());
        assert_eq!(super::current_key("province: \"[[").as_deref(), Some("province"));
    }

    #[test]
    fn finds_headings() {
        let text = "---\ntitle: x\n# not a heading\n---\n# One\ntext\n## Two ##\n```\n# code\n```\n#tag\n### [[Ember Peaks|The Peaks]]\n";
        assert_eq!(super::headings_of(text), vec!["One", "Two", "The Peaks"]);
        let o = super::outline(text);
        assert_eq!((o[0].line, o[0].level), (4, 1));
        assert_eq!((o[1].line, o[1].level), (6, 2));
    }
}
