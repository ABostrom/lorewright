//! `[[` in the editor offers note names (with their traits), and `[[Note#` offers its headings.

use std::cell::RefCell;
use std::rc::Rc;

use anyhow::Result;
use gpui_kit::component::input::{CompletionProvider, Rope, RopeExt as _};
use gpui_kit::{App, Task, Window};
use lsp_types::{
    CompletionContext, CompletionItem, CompletionItemKind, CompletionResponse, CompletionTextEdit, Range,
    TextEdit,
};

/// (name, traits, aliases) for every note, refreshed when the vault changes.
pub type Names = Rc<RefCell<Vec<(String, String, Vec<String>)>>>;

/// Lower-case note name (and each alias) -> the note's headings, in order.
pub type Headings = Rc<RefCell<std::collections::HashMap<String, Vec<String>>>>;

pub struct LinkCompletions {
    pub names: Names,
    pub headings: Headings,
}

/// The headings of a Markdown text, skipping frontmatter and fenced code.
pub fn headings_of(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut fence = false;
    let body = text
        .strip_prefix("---\n")
        .and_then(|r| r.find("\n---").map(|i| &r[i + 4..]))
        .unwrap_or(text);
    for line in body.lines() {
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
                out.push(h);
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
        _: &mut App,
    ) -> Task<Result<CompletionResponse>> {
        let empty = || Task::ready(Ok(CompletionResponse::Array(vec![])));
        let line_start = rope
            .slice(..offset)
            .to_string()
            .rfind('\n')
            .map(|i| i + 1)
            .unwrap_or(0);
        let line = rope.slice(line_start..offset).to_string();
        let Some(rel_start) = link_start(&line) else {
            return empty();
        };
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
            if n.starts_with(&q) {
                hits.push((0, name, traits, None));
            } else if n.contains(&q) {
                hits.push((1, name, traits, None));
            } else if let Some(a) = aliases.iter().find(|a| a.to_lowercase().starts_with(&q)) {
                hits.push((2, name, traits, Some(a)));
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
    fn finds_headings() {
        let text = "---\ntitle: x\n# not a heading\n---\n# One\ntext\n## Two ##\n```\n# code\n```\n#tag\n### [[Ember Peaks|The Peaks]]\n";
        assert_eq!(super::headings_of(text), vec!["One", "Two", "The Peaks"]);
    }
}
