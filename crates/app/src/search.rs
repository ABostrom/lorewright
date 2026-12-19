//! Ctrl Shift F: search inside every note, and jump to one. Each hit shows its note and the line.

use gpui_kit::component::command::{Command, CommandItem, CommandState};
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::*;
use lorewright_core::search::{Hit, search};

use crate::state::Lore;

const LIMIT: usize = 200;

struct Search {
    hits: Vec<Hit>,
    /// The last query, to say when it found nothing.
    query: String,
}

pub fn open(lore: Entity<Lore>, window: &mut Window, cx: &mut App) {
    if lore.read(cx).vault.is_none() {
        return;
    }
    let state = cx.new(|cx| CommandState::new(window, cx));
    let found = cx.new(|_| Search {
        hits: Vec::new(),
        query: String::new(),
    });
    let focus_state = state.clone();
    window.open_dialog(cx, move |dialog, _, _| {
        let state = state.clone();
        let found = found.clone();
        let lore = lore.clone();
        dialog
            .close_button(false)
            .p_0()
            .w(px(760.))
            .content(move |content, _, cx| {
                let f = found.read(cx);
                let l = lore.read(cx);
                let items: Vec<CommandItem> = f
                    .hits
                    .iter()
                    .filter_map(|h| {
                        let n = l.vault.as_ref()?.notes.get(h.note)?;
                        let (stem, line, text) =
                            (n.stem.clone(), h.line, lorewright_core::search::readable(&h.text));
                        let marks = marks(&text, &f.query);
                        Some(
                            CommandItem::new()
                                .label(format!("{stem} {text}"))
                                .child(move |_, cx| {
                                    v_flex()
                                        .w_full()
                                        .child(
                                            h_flex()
                                                .gap_2()
                                                .child(div().text_sm().child(stem.clone()))
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(format!("line {line}")),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .w_full()
                                                .truncate()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(StyledText::new(text.clone()).with_highlights(
                                                    marks.iter().map(|r| {
                                                        (
                                                            r.clone(),
                                                            HighlightStyle {
                                                                color: Some(cx.theme().foreground),
                                                                font_weight: Some(FontWeight::BOLD),
                                                                ..Default::default()
                                                            },
                                                        )
                                                    }),
                                                )),
                                        )
                                }),
                        )
                    })
                    .collect();
                let count = f.hits.len();
                let query = f.query.clone();
                let found_q = found.clone();
                let found_c = found.clone();
                let lore_q = lore.clone();
                let lore_c = lore.clone();
                content.child(
                    Command::new(&state)
                        .bordered(false)
                        .filterable(false)
                        .placeholder(
                            "Search inside notes…  (all words must be on one line; \"quote\" a phrase)",
                        )
                        .items(items)
                        .max_h(px(520.))
                        .empty(move |_, _, cx| {
                            div()
                                .p_3()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(if query.trim().is_empty() {
                                    "Type to search every note's text and fields.".to_string()
                                } else {
                                    format!("Nothing has “{}”.", query.trim())
                                })
                        })
                        .footer(move |_, _, cx| {
                            div()
                                .px_3()
                                .py_1()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(match count {
                                    0 => String::new(),
                                    n if n >= LIMIT => {
                                        format!("First {LIMIT} lines found; add a word to narrow it.")
                                    }
                                    1 => "1 line".to_string(),
                                    n => format!("{n} lines"),
                                })
                        })
                        .on_query(move |q, _, cx| {
                            let q = q.to_string();
                            let hits = lore_q
                                .read(cx)
                                .vault
                                .as_ref()
                                .map(|v| search(v, &q, LIMIT))
                                .unwrap_or_default();
                            found_q.update(cx, |s, cx| {
                                s.hits = hits;
                                s.query = q;
                                cx.notify();
                            });
                        })
                        .on_confirm(move |ix, window, cx| {
                            let hit = found_c.read(cx).hits.get(ix.row).cloned();
                            window.close_dialog(cx);
                            if let Some(h) = hit {
                                lore_c
                                    .update(cx, |l, cx| l.show_note_at(h.note, h.line.saturating_sub(1), cx));
                            }
                        }),
                )
            })
    });
    focus_state.update(cx, |s, cx| s.focus(window, cx));
}

/// Where the query's words fall in a hit's text (byte ranges), to show them in bold.
fn marks(text: &str, query: &str) -> Vec<std::ops::Range<usize>> {
    let hay = text.to_ascii_lowercase();
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    for w in query.split_whitespace() {
        let w = w
            .trim_matches(|c: char| c == '"' || c == '\'')
            .to_ascii_lowercase();
        if w.is_empty() {
            continue;
        }
        let mut from = 0;
        while let Some(i) = hay[from..].find(&w) {
            let r = from + i..from + i + w.len();
            if text.is_char_boundary(r.start) && text.is_char_boundary(r.end) {
                out.push(r.clone());
            }
            from = r.end;
        }
    }
    out.sort_by_key(|r| r.start);
    // Overlapping words merge, as highlights must not overlap.
    let mut merged: Vec<std::ops::Range<usize>> = Vec::new();
    for r in out {
        match merged.last_mut() {
            Some(m) if r.start <= m.end => m.end = m.end.max(r.end),
            _ => merged.push(r),
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    #[test]
    fn marks_find_words_any_case() {
        assert_eq!(
            super::marks("The Imperator and imperial", "imper"),
            vec![4..9, 18..23]
        );
        assert_eq!(super::marks("abc", "ab bc"), vec![0..3]);
        assert!(super::marks("abc", "").is_empty());
    }
}
