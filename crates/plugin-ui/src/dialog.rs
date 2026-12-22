//! Small dialogs any view can open: a text box, a folder path, a note to link, an item from a
//! list. The app's own commands use the same ones, so every dialog looks and behaves alike.

use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::command::{Command, CommandItem, CommandState};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex};
use gpui_kit::*;
use lorewright_core::{Note, Vault};

use crate::HostRef;

/// What a dialog's button does.
pub type Go = Rc<dyn Fn(&mut Window, &mut App)>;

/// A small dialog with one text box: Enter or the button runs `go`.
pub fn text(
    title: &'static str,
    hint: &'static str,
    ok: &'static str,
    input: Entity<InputState>,
    go: Go,
    window: &mut Window,
    cx: &mut App,
) {
    let on_enter = go.clone();
    let sub = window.subscribe(&input, cx, move |_, ev: &InputEvent, window, cx| {
        if matches!(ev, InputEvent::PressEnter { .. }) {
            on_enter(window, cx);
        }
    });
    let focus = input.clone();
    window.open_dialog(cx, move |dialog, _, _| {
        let _keep = &sub;
        let input = input.clone();
        let go = go.clone();
        dialog
            .title(title)
            .w(px(440.))
            .content(move |content, _, cx| {
                content.gap_2().child(Input::new(&input)).child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(hint),
                )
            })
            .footer(
                h_flex().gap_2().justify_end().child(
                    Button::new("text-dialog-ok")
                        .primary()
                        .label(ok)
                        .on_click(move |_, window, cx| go(window, cx)),
                ),
            )
    });
    focus.update(cx, |s, cx| {
        s.focus(window, cx);
        s.select_all(window, cx);
    });
}

/// Ask for a folder path, then run `act(ops, path)` as one change. For "Move to folder…" and
/// "Rename folder…". Folders are paths under docs/, `/` between parts.
pub fn folder(
    host: HostRef,
    // Title, hint and button.
    (title, hint, ok): (&'static str, &'static str, &'static str),
    start: String,
    act: impl Fn(&mut lorewright_core::ops::Ops, &str) -> Result<(), String> + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let input = cx.new(|cx| InputState::new(window, cx).default_value(start.clone()));
    let act = Rc::new(act);
    let go = {
        let input = input.clone();
        move |window: &mut Window, cx: &mut App| {
            let to = input.read(cx).value().trim().trim_matches('/').to_string();
            if to == start {
                window.close_dialog(cx);
                return;
            }
            let act = act.clone();
            let result = host.run(&format!("move to {to}"), Box::new(|ops| act(ops, &to)), cx);
            match result {
                Ok(msg) => {
                    window.close_dialog(cx);
                    window.push_notification(msg, cx);
                }
                Err(e) => window.push_notification(format!("Not moved: {e}"), cx),
            }
        }
    };
    text(title, hint, ok, input, Rc::new(go), window, cx);
}

/// What happens with the chosen note's name.
pub type OnPick = Rc<dyn Fn(String, &mut Window, &mut App)>;

const LIMIT: usize = 80;

/// Notes of any of `kinds` (all notes when empty) matching `query`, best first.
pub fn candidates(vault: &Vault, kinds: &[String], query: &str) -> Vec<usize> {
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
    host: HostRef,
    kinds: Vec<String>,
    results: Vec<usize>,
}

/// Open the picker. `kinds` narrows it to notes with one of those traits.
pub fn pick_note(
    host: HostRef,
    title: &str,
    kinds: Vec<String>,
    on_pick: OnPick,
    window: &mut Window,
    cx: &mut App,
) {
    pick(host, title, kinds, |n| n.stem.clone(), on_pick, window, cx);
}

/// [`pick_note`], giving the note's path, which is right even when two notes share a name.
pub fn pick_note_path(
    host: HostRef,
    title: &str,
    kinds: Vec<String>,
    on_pick: OnPick,
    window: &mut Window,
    cx: &mut App,
) {
    pick(host, title, kinds, |n| n.rel.clone(), on_pick, window, cx);
}

fn pick(
    host: HostRef,
    title: &str,
    kinds: Vec<String>,
    gives: fn(&Note) -> String,
    on_pick: OnPick,
    window: &mut Window,
    cx: &mut App,
) {
    let state = cx.new(|cx| CommandState::new(window, cx));
    let picker = cx.new(|cx| {
        let results = host
            .vault(cx)
            .map(|v| candidates(v, &kinds, ""))
            .unwrap_or_default();
        Picker {
            host: host.clone(),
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
                let vault = p.host.vault(cx);
                let items: Vec<CommandItem> = p
                    .results
                    .iter()
                    .filter_map(|&i| vault?.notes.get(i))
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
                                p.results = p
                                    .host
                                    .vault(cx)
                                    .map(|v| candidates(v, &p.kinds, &q))
                                    .unwrap_or_default();
                                cx.notify();
                            });
                        })
                        .on_confirm(move |ix, window, cx| {
                            let name = {
                                let p = pc.read(cx);
                                p.results
                                    .get(ix.row)
                                    .and_then(|&i| p.host.vault(cx)?.notes.get(i).map(gives))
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
pub fn pick_from_list(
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
