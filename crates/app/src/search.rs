//! Ctrl Shift F: search inside every note, and jump to one. Each hit shows its note and the line,
//! the best matches first; after the lines with every word come the notes that only come near.

use std::sync::{Arc, OnceLock};

use gpui_kit::component::command::{Command, CommandItem, CommandState};
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::*;
use lorewright_core::Vault;
use lorewright_core::rank::{self, Index};
use lorewright_core::search::{Hit, readable};

use crate::state::Lore;

const LIMIT: usize = 200;

/// How many near matches to show, when there are few real ones.
const NEAR: usize = 10;

struct Search {
    rows: Vec<Row>,
    /// How many lines hold every word: the rows shown, or `LIMIT` of them when there are more.
    lines: usize,
    /// The query the rows answer, to say when it found nothing.
    query: String,
    /// The words of the vault with this stamp, counted by the first search to need them.
    index: (u64, Arc<OnceLock<Index>>),
    /// The search under way; a newer one takes its place.
    looking: Option<Task<()>>,
}

#[derive(Clone)]
struct Row {
    note: usize,
    stem: String,
    line: usize,
    text: String,
    /// What to show in bold.
    marks: Vec<std::ops::Range<usize>>,
    /// It only comes near what was asked.
    near: bool,
}

/// The rows for `query`, and how many of them hold every word. Reads every note's file, so it is
/// for the background.
fn look(vault: &Vault, index: &Index, query: &str) -> (Vec<Row>, usize) {
    let mut found = rank::find(vault, index, query, NEAR, &|_| true);
    found.lines.truncate(LIMIT);
    let lines = found.lines.len();
    let row = |h: Hit, near: bool| {
        let text = readable(&h.text);
        Row {
            note: h.note,
            stem: vault.notes[h.note].stem.clone(),
            line: h.line,
            marks: if near {
                index.marks(&text, query)
            } else {
                marks(&text, query)
            },
            text,
            near,
        }
    };
    let mut rows: Vec<Row> = found.lines.into_iter().map(|h| row(h, false)).collect();
    let near = found.close.into_iter().take(NEAR.saturating_sub(lines));
    rows.extend(near.map(|h| row(h, true)));
    (rows, lines)
}

pub fn open(lore: Entity<Lore>, window: &mut Window, cx: &mut App) {
    let Some(vault) = lore.read(cx).vault.clone() else {
        return;
    };
    let state = cx.new(|cx| CommandState::new(window, cx));
    let index = Arc::new(OnceLock::new());
    let found = cx.new(|_| Search {
        rows: Vec::new(),
        lines: 0,
        query: String::new(),
        index: (vault.stamp(), index.clone()),
        looking: None,
    });
    // Count the words now, so the first letters typed needn't wait for it.
    cx.background_spawn(async move {
        index.get_or_init(|| Index::new(&vault, true));
    })
    .detach();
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
                let items: Vec<CommandItem> = f
                    .rows
                    .iter()
                    .cloned()
                    .map(
                        |Row {
                             stem,
                             line,
                             text,
                             marks,
                             near,
                             ..
                         }| {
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
                                                        .child(match near {
                                                            true => format!("line {line} · near match"),
                                                            false => format!("line {line}"),
                                                        }),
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
                                })
                        },
                    )
                    .collect();
                let (count, near) = (f.lines, f.rows.len() - f.lines);
                let query = f.query.clone();
                let found_q = found.clone();
                let found_c = found.clone();
                let lore_q = lore.clone();
                let lore_c = lore.clone();
                content.child(
                    Command::new(&state)
                        .bordered(false)
                        .filterable(false)
                        .placeholder("Search inside notes…  (best matches first; \"quote\" a phrase)")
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
                                .child(counted(count, near))
                        })
                        .on_query(move |q, _, cx| {
                            let Some(vault) = lore_q.read(cx).vault.clone() else {
                                return;
                            };
                            let q = q.to_string();
                            found_q.update(cx, |s, cx| {
                                if s.index.0 != vault.stamp() {
                                    s.index = (vault.stamp(), Default::default());
                                }
                                let index = s.index.1.clone();
                                s.looking = Some(cx.spawn(async move |this, cx| {
                                    let asked = q.clone();
                                    let (rows, lines) = cx
                                        .background_spawn(async move {
                                            let index = index.get_or_init(|| Index::new(&vault, true));
                                            look(&vault, index, &asked)
                                        })
                                        .await;
                                    let _ = this.update(cx, |s, cx| {
                                        (s.rows, s.lines, s.query) = (rows, lines, q);
                                        cx.notify();
                                    });
                                }));
                            });
                        })
                        .on_confirm(move |ix, window, cx| {
                            let hit = found_c.read(cx).rows.get(ix.row).cloned();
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

/// The line under the results: how many there are, and of what kind.
fn counted(lines: usize, near: usize) -> String {
    let said = match lines {
        0 if near == 0 => return String::new(),
        0 => return "No line has all of that. These notes come nearest.".to_string(),
        n if n >= LIMIT => format!("The best {LIMIT} lines; add a word to narrow it."),
        1 => "1 line".to_string(),
        n => format!("{n} lines"),
    };
    match near {
        0 => said,
        1 => format!("{said}, then 1 near match"),
        n => format!("{said}, then {n} near matches"),
    }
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
    use super::{Index, Vault, counted, look};

    #[test]
    fn near_matches_follow_the_lines_with_every_word() {
        let root = std::env::temp_dir().join(format!("lw-app-search-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("docs")).unwrap();
        for (name, text) in [
            ("Annals", "The old gate burned.\n"),
            ("Toll", "Pay at the gates.\n"),
            ("Mill", "Flour.\n"),
        ] {
            std::fs::write(root.join(format!("docs/{name}.md")), text).unwrap();
        }
        let v = Vault::open(&root).unwrap();
        let ix = Index::new(&v, true);
        let (rows, lines) = look(&v, &ix, "old gate");
        let shown: Vec<_> = rows.iter().map(|r| (r.stem.as_str(), r.near)).collect();
        assert_eq!((lines, shown), (1, vec![("Annals", false), ("Toll", true)]));
        assert_eq!(rows[1].marks, vec![11..16]);
        assert_eq!(counted(1, 1), "1 line, then 1 near match");
        assert!(look(&v, &ix, "").0.is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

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
