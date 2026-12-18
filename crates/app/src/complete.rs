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

pub struct LinkCompletions {
    pub names: Names,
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
        if typed.contains('#') {
            return empty();
        }
        let start = line_start + rel_start;
        let close = rope.slice(offset..(offset + 2).min(rope.len())).to_string() == "]]";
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
}
