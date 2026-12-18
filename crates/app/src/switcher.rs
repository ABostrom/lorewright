//! Ctrl K: jump to any note by name, alias or trait.

use gpui_kit::component::command::{Command, CommandItem, CommandState};
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex};
use gpui_kit::*;

use crate::state::Lore;

const LIMIT: usize = 60;

pub struct Switcher {
    pub state: Entity<CommandState>,
    lore: Entity<Lore>,
    pub results: Vec<usize>,
}

/// Lower is better; None means no match.
fn score(name: &str, q: &str) -> Option<u32> {
    let n = name.to_lowercase();
    if n == q {
        return Some(0);
    }
    if n.starts_with(q) {
        return Some(1);
    }
    if n.split([' ', '-', '\'', '(']).any(|w| w.starts_with(q)) {
        return Some(2);
    }
    if n.contains(q) {
        return Some(3);
    }
    // Initials and letters in order, from a word start: "lres" finds "Lion's Rest".
    let first = q.chars().next()?;
    if !n.split([' ', '-', '(']).any(|w| w.starts_with(first)) || q.len() < 3 {
        return None;
    }
    let mut it = n.chars();
    q.chars().all(|c| it.any(|x| x == c)).then_some(4)
}

pub fn rank(lore: &Lore, query: &str) -> Vec<usize> {
    let Some(vault) = lore.vault.as_ref() else {
        return Vec::new();
    };
    let mut traits = Vec::new();
    let mut words = Vec::new();
    for tok in query.split_whitespace() {
        if let Some(t) = tok.strip_prefix("trait:").or_else(|| tok.strip_suffix(':')) {
            if !t.is_empty() {
                traits.push(t.to_lowercase());
            }
        } else {
            words.push(tok.to_lowercase());
        }
    }
    let q = words.join(" ");
    let mut hits: Vec<(u32, usize, usize)> = Vec::new();
    for (i, n) in vault.notes.iter().enumerate() {
        if !traits.iter().all(|t| {
            n.components
                .iter()
                .any(|c| c.to_lowercase().starts_with(t.as_str()))
        }) {
            continue;
        }
        let best = if q.is_empty() {
            Some(5)
        } else {
            let mut best = score(&n.stem, &q);
            if let Some(aliases) = n.field("aliases") {
                for a in aliases.lines() {
                    let a = a
                        .trim()
                        .trim_start_matches("- ")
                        .trim_matches(|c| c == '"' || c == '\'');
                    if !a.is_empty()
                        && let Some(s) = score(a, &q)
                    {
                        best = Some(best.map_or(s + 1, |b| b.min(s + 1)));
                    }
                }
            }
            best
        };
        if let Some(s) = best {
            hits.push((s, n.stem.len(), i));
        }
    }
    hits.sort();
    hits.into_iter().take(LIMIT).map(|(_, _, i)| i).collect()
}

impl Switcher {
    pub fn new(lore: Entity<Lore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = cx.new(|cx| CommandState::new(window, cx));
        let results = rank(lore.read(cx), "");
        Switcher { state, lore, results }
    }

    pub fn requery(&mut self, q: &str, cx: &mut Context<Self>) {
        self.results = rank(self.lore.read(cx), q);
        cx.notify();
    }
}

/// Open the switcher over the window.
pub fn open(lore: Entity<Lore>, window: &mut Window, cx: &mut App) {
    if lore.read(cx).vault.is_none() {
        return;
    }
    let sw = cx.new(|cx| Switcher::new(lore.clone(), window, cx));
    let state = sw.read(cx).state.clone();
    let focus_state = state.clone();
    window.open_dialog(cx, move |dialog, _, _| {
        let sw = sw.clone();
        let state = state.clone();
        let lore = lore.clone();
        dialog
            .close_button(false)
            .p_0()
            .w(px(640.))
            .content(move |content, _, cx| {
                let results = sw.read(cx).results.clone();
                let l = lore.read(cx);
                let vault = l.vault.as_ref();
                let items: Vec<CommandItem> = results
                    .iter()
                    .map(|&i| {
                        let (stem, traits, folder) = vault
                            .map(|v| {
                                let n = &v.notes[i];
                                let folder = n
                                    .rel
                                    .rsplit_once('/')
                                    .map(|(d, _)| d.to_string())
                                    .unwrap_or_default();
                                (n.stem.clone(), n.components.join(", "), folder)
                            })
                            .unwrap_or_default();
                        CommandItem::new().label(stem.clone()).child(move |_, cx| {
                            h_flex()
                                .w_full()
                                .gap_3()
                                .child(div().flex_shrink_0().child(stem.clone()))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().primary)
                                        .child(traits.clone()),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .truncate()
                                        .text_right()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(folder.clone()),
                                )
                        })
                    })
                    .collect();
                let sw_q = sw.clone();
                let sw_c = sw.clone();
                let lore_c = lore.clone();
                content.child(
                    Command::new(&state)
                        .bordered(false)
                        .filterable(false)
                        .placeholder("Go to a note…  (type trait: to filter, e.g. settlement: rest)")
                        .items(items)
                        .max_h(px(460.))
                        .on_query(move |q, _, cx| {
                            let q = q.to_string();
                            sw_q.update(cx, |s, cx| s.requery(&q, cx));
                        })
                        .on_confirm(move |ix, window, cx| {
                            if let Some(&i) = sw_c.read(cx).results.get(ix.row) {
                                lore_c.update(cx, |l, cx| l.open_note(i, cx));
                            }
                            window.close_dialog(cx);
                        }),
                )
            })
    });
    focus_state.update(cx, |s, cx| s.focus(window, cx));
}
