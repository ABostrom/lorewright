//! Pick a note for a link field: a searchable list of the notes the field may point at (a
//! `province` lists regions, a `house` lists houses), best matches first.

use std::rc::Rc;

use gpui_kit::component::command::{Command, CommandItem, CommandState};
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex};
use gpui_kit::*;

use crate::state::Lore;

/// What happens with the chosen note's name.
pub type OnPick = Rc<dyn Fn(String, &mut Window, &mut App)>;

const LIMIT: usize = 80;

/// Notes of any of `kinds` (all notes when empty) matching `query`, best first.
pub fn candidates(lore: &Lore, kinds: &[String], query: &str) -> Vec<usize> {
    let Some(vault) = lore.vault.as_ref() else {
        return Vec::new();
    };
    let q = query.trim().to_lowercase();
    let mut hits: Vec<(u8, usize, usize)> = vault
        .notes
        .iter()
        .enumerate()
        .filter(|(_, n)| kinds.is_empty() || n.components.iter().any(|c| kinds.contains(c)))
        .filter_map(|(i, n)| {
            let name = n.stem.to_lowercase();
            let s = if q.is_empty() || name == q {
                0
            } else if name.starts_with(&q) {
                1
            } else if name.split([' ', '-', '\'']).any(|w| w.starts_with(&q)) {
                2
            } else if name.contains(&q) {
                3
            } else {
                return None;
            };
            Some((s, n.stem.len(), i))
        })
        .collect();
    hits.sort();
    hits.into_iter().take(LIMIT).map(|(_, _, i)| i).collect()
}

struct Picker {
    lore: Entity<Lore>,
    kinds: Vec<String>,
    results: Vec<usize>,
}

/// Open the picker. `kinds` narrows it to notes with one of those traits.
pub fn open(
    lore: Entity<Lore>,
    title: &str,
    kinds: Vec<String>,
    on_pick: OnPick,
    window: &mut Window,
    cx: &mut App,
) {
    let state = cx.new(|cx| CommandState::new(window, cx));
    let picker = cx.new(|cx| {
        let results = candidates(lore.read(cx), &kinds, "");
        Picker {
            lore: lore.clone(),
            kinds,
            results,
        }
    });
    let placeholder = format!("{title}…");
    let focus_state = state.clone();
    window.open_dialog(cx, move |dialog, _, _| {
        let (state, picker, on_pick, placeholder) = (
            state.clone(),
            picker.clone(),
            on_pick.clone(),
            placeholder.clone(),
        );
        dialog
            .close_button(false)
            .p_0()
            .w(px(560.))
            .content(move |content, _, cx| {
                let p = picker.read(cx);
                let l = p.lore.read(cx);
                let items: Vec<CommandItem> = p
                    .results
                    .iter()
                    .filter_map(|&i| l.vault.as_ref()?.notes.get(i))
                    .map(|n| {
                        let (stem, traits) = (n.stem.clone(), n.components.join(", "));
                        CommandItem::new().label(stem.clone()).child(move |_, cx| {
                            h_flex()
                                .w_full()
                                .gap_3()
                                .child(div().flex_1().truncate().child(stem.clone()))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(traits.clone()),
                                )
                        })
                    })
                    .collect();
                let (pq, pc, on_pick) = (picker.clone(), picker.clone(), on_pick.clone());
                content.child(
                    Command::new(&state)
                        .bordered(false)
                        .filterable(false)
                        .placeholder(placeholder.clone())
                        .items(items)
                        .max_h(px(420.))
                        .on_query(move |q, _, cx| {
                            let q = q.to_string();
                            pq.update(cx, |p, cx| {
                                p.results = candidates(p.lore.read(cx), &p.kinds, &q);
                                cx.notify();
                            });
                        })
                        .on_confirm(move |ix, window, cx| {
                            let name = {
                                let p = pc.read(cx);
                                p.results.get(ix.row).and_then(|&i| {
                                    p.lore
                                        .read(cx)
                                        .vault
                                        .as_ref()?
                                        .notes
                                        .get(i)
                                        .map(|n| n.stem.clone())
                                })
                            };
                            window.close_dialog(cx);
                            if let Some(name) = name {
                                on_pick(name, window, cx);
                            }
                        }),
                )
            })
    });
    focus_state.update(cx, |s, cx| s.focus(window, cx));
}

/// Pick one of a fixed list (a trait to add, say): `(label, detail)` pairs, filtered as you type.
pub fn open_list(
    title: &str,
    items: Vec<(String, String)>,
    on_pick: OnPick,
    window: &mut Window,
    cx: &mut App,
) {
    let state = cx.new(|cx| CommandState::new(window, cx));
    let placeholder = format!("{title}…");
    let items = Rc::new(items);
    let focus_state = state.clone();
    window.open_dialog(cx, move |dialog, _, _| {
        let (state, items, on_pick, placeholder) =
            (state.clone(), items.clone(), on_pick.clone(), placeholder.clone());
        dialog
            .close_button(false)
            .p_0()
            .w(px(480.))
            .content(move |content, _, _| {
                let rows: Vec<CommandItem> = items
                    .iter()
                    .map(|(label, detail)| {
                        let (label, detail) = (label.clone(), detail.clone());
                        CommandItem::new().label(label.clone()).child(move |_, cx| {
                            h_flex()
                                .w_full()
                                .gap_3()
                                .child(div().flex_1().child(label.clone()))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(detail.clone()),
                                )
                        })
                    })
                    .collect();
                let (items, on_pick) = (items.clone(), on_pick.clone());
                content.child(
                    Command::new(&state)
                        .bordered(false)
                        .placeholder(placeholder.clone())
                        .items(rows)
                        .max_h(px(420.))
                        .on_confirm(move |ix, window, cx| {
                            window.close_dialog(cx);
                            if let Some((label, _)) = items.get(ix.row) {
                                on_pick(label.clone(), window, cx);
                            }
                        }),
                )
            })
    });
    focus_state.update(cx, |s, cx| s.focus(window, cx));
}
