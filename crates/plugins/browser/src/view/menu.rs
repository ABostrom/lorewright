//! The results' right-click menu. It acts on every picked note (Ctrl click, Shift click, Ctrl A),
//! or on the note right-clicked when that one isn't picked. Each change is one undoable step.

use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::InputState;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex};
use gpui_kit::*;

use super::ContentBrowser;
use lorewright_plugin_ui::dialog::{folder as folder_dialog, text as text_dialog};
use lorewright_plugin_ui::{Ask, Handoff, HostRef, views};

/// The picked notes: index, path and name.
type Picked = Rc<Vec<(usize, String, String)>>;

fn plural(n: usize, one: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {one}s")
    }
}

/// Run `act` on every note as one change, and say how it went.
fn run_each(
    host: &HostRef,
    label: String,
    picked: &Picked,
    act: impl Fn(&mut lorewright_core::ops::Ops, &str, &str) -> Result<(), String>,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let notes = picked.clone();
    let result = host.run(
        &label,
        Box::new(|ops| {
            for (_, rel, stem) in notes.iter() {
                act(ops, rel, stem).map_err(|e| format!("{stem}: {e}"))?;
            }
            Ok(())
        }),
        cx,
    );
    match result {
        Ok(msg) => {
            window.push_notification(msg, cx);
            true
        }
        Err(e) => {
            window.push_notification(format!("Nothing changed: {e}"), cx);
            false
        }
    }
}

impl ContentBrowser {
    /// The results' right-click menu, for the note right-clicked last (`menu_on`). A right click
    /// between notes finds none and so opens no menu.
    pub(super) fn results_menu(
        &self,
        cx: &Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
        let browser = cx.entity().downgrade();
        let host = self.host.clone();
        let on = self.menu_on.clone();
        move |menu, _, cx| {
            let Some(i) = on.take() else { return menu };
            let Some(browser) = browser.upgrade() else {
                return menu;
            };
            let ix = browser.update(cx, |b, cx| {
                let p = b.picked_for(i, cx);
                cx.notify();
                p
            });
            let picked: Picked = {
                let Some(v) = host.vault(cx) else { return menu };
                Rc::new(
                    ix.iter()
                        .filter_map(|&k| v.notes.get(k).map(|n| (k, n.rel.clone(), n.stem.clone())))
                        .collect(),
                )
            };
            build(menu, &browser, &host, picked, cx)
        }
    }
}

fn build(
    mut menu: PopupMenu,
    browser: &Entity<ContentBrowser>,
    host: &HostRef,
    picked: Picked,
    cx: &App,
) -> PopupMenu {
    let n = picked.len();
    let Some(&(first, ref first_rel, ref first_stem)) = picked.first() else {
        return menu;
    };
    let (first_rel, first_stem) = (first_rel.clone(), first_stem.clone());

    // ---- opening ----
    if n == 1 {
        let h = host.clone();
        menu = menu.item(PopupMenuItem::new("Open").on_click(move |_, _, cx| h.show_note(first, cx)));
        let h = host.clone();
        menu = menu
            .item(PopupMenuItem::new("Open in new tab").on_click(move |_, _, cx| h.open_in_tab(first, cx)));
    } else {
        let (h, p) = (host.clone(), picked.clone());
        menu = menu.item(
            PopupMenuItem::new(format!("Open {n} in tabs")).on_click(move |_, _, cx| {
                for (k, _, _) in p.iter() {
                    h.open_in_tab(*k, cx);
                }
            }),
        );
    }
    let p = picked.clone();
    menu = menu.item(
        PopupMenuItem::new(if n == 1 {
            "Copy link".to_string()
        } else {
            format!("Copy {n} links")
        })
        .on_click(move |_, _, cx| {
            let links: Vec<String> = p.iter().map(|(_, _, s)| format!("[[{s}]]")).collect();
            cx.write_to_clipboard(ClipboardItem::new_string(links.join("\n")));
        }),
    );

    // ---- seeing them elsewhere ----
    menu = menu.separator();
    let (h, p) = (host.clone(), picked.clone());
    menu = menu.item(
        PopupMenuItem::new(if n == 1 {
            "Show on timeline".to_string()
        } else {
            format!("Show {n} on timeline")
        })
        .on_click(move |_, _, cx| {
            let q = p
                .iter()
                .map(|(_, _, s)| format!("name == \"{}\"", s.replace('"', "\\\"")))
                .collect::<Vec<_>>()
                .join(" || ");
            h.hand(views::TIMELINE, Handoff::Query(q), cx);
        }),
    );
    let kinds = {
        host.vault(cx)
            .and_then(|v| v.notes.get(first))
            .map(|n| n.components.clone())
            .unwrap_or_default()
    };
    if n == 1
        && let Some(kind) = kinds.first().cloned()
    {
        let b = browser.clone();
        let label = lorewright_core::browse::label(&kind);
        menu = menu.item(
            PopupMenuItem::new(format!("Show only {label} notes")).on_click(move |_, _, cx| {
                b.update(cx, |b, cx| {
                    b.state.traits = vec![kind.clone()];
                    b.state.filters.clear();
                    b.refresh(cx);
                    cx.notify();
                })
            }),
        );
    }

    // ---- changing them ----
    menu = menu.separator();
    if n == 1 {
        let h = host.clone();
        menu = menu.item(
            PopupMenuItem::new("Rename…")
                .on_click(move |_, window, cx| h.ask(Ask::Rename(first), window, cx)),
        );
    }
    let (h, p) = (host.clone(), picked.clone());
    let folder = first_rel
        .rsplit_once('/')
        .map(|(f, _)| f.to_string())
        .unwrap_or_default();
    menu = menu.item(
        PopupMenuItem::new(if n == 1 { "Move to folder…".to_string() } else { format!("Move {n} to folder…") })
            .on_click(move |_, window, cx| {
                let p = p.clone();
                folder_dialog(
                    h.clone(),
                    (
                        "Move to folder",
                        "A folder under docs/, parts split by /. A new folder is made if needed. Links don't change.",
                        "Move",
                    ),
                    folder.clone(),
                    move |ops, to| {
                        for (_, rel, stem) in p.iter() {
                            ops.move_to(rel, to).map_err(|e| format!("{stem}: {e}"))?;
                        }
                        Ok(())
                    },
                    window,
                    cx,
                );
            }),
    );
    let (h, p) = (host.clone(), picked.clone());
    menu = menu.item(
        PopupMenuItem::new(if n == 1 {
            "Set a field…".to_string()
        } else {
            format!("Set a field on {n}…")
        })
        .on_click(move |_, window, cx| set_field(h.clone(), p.clone(), window, cx)),
    );
    let (h, p) = (host.clone(), picked.clone());
    menu = menu.item(
        PopupMenuItem::new(if n == 1 {
            "Add a trait…".to_string()
        } else {
            format!("Add a trait to {n}…")
        })
        .on_click(move |_, window, cx| add_trait(h.clone(), p.clone(), window, cx)),
    );

    // ---- deleting ----
    menu = menu.separator();
    let (h, p) = (host.clone(), picked.clone());
    let _ = first_stem;
    menu.item(
        PopupMenuItem::new(if n == 1 {
            "Delete…".to_string()
        } else {
            format!("Delete {n}…")
        })
        .on_click(move |_, window, cx| delete(h.clone(), p.iter().map(|(k, _, _)| *k).collect(), window, cx)),
    )
}

/// "field: value" on every picked note. Commas give a list; an empty value clears the field.
fn set_field(host: HostRef, picked: Picked, window: &mut Window, cx: &mut App) {
    let input = cx.new(|cx| InputState::new(window, cx).placeholder("status: canon"));
    let go = {
        let input = input.clone();
        move |window: &mut Window, cx: &mut App| {
            let text = input.read(cx).value().to_string();
            let Some((field, value)) = text.split_once(':') else {
                window.push_notification("Write it as field: value, e.g. status: canon", cx);
                return;
            };
            let field = field.trim().to_string();
            let values: Vec<String> = value
                .split(',')
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
                .collect();
            let label = format!("set {field} on {}", plural(picked.len(), "note"));
            if run_each(
                &host,
                label,
                &picked,
                |ops, rel, _| ops.set(rel, &field, &values),
                window,
                cx,
            ) {
                window.close_dialog(cx);
            }
        }
    };
    text_dialog(
        "Set a field",
        "field: value. Commas make a list (allies: [[A]], [[B]]); nothing after the colon clears it. Undo last change (Ctrl Alt Z) puts it back.",
        "Set",
        input,
        Rc::new(go),
        window,
        cx,
    );
}

/// Give every picked note another trait (its template's fields come with it).
fn add_trait(host: HostRef, picked: Picked, window: &mut Window, cx: &mut App) {
    let input = cx.new(|cx| InputState::new(window, cx).placeholder("feature"));
    let go = {
        let input = input.clone();
        move |window: &mut Window, cx: &mut App| {
            let t = input.read(cx).value().trim().to_lowercase();
            if t.is_empty() {
                window.close_dialog(cx);
                return;
            }
            let label = format!("add {t} to {}", plural(picked.len(), "note"));
            let add = [t.clone()];
            if run_each(
                &host,
                label,
                &picked,
                |ops, rel, _| ops.retype(rel, &add, &[]),
                window,
                cx,
            ) {
                window.close_dialog(cx);
            }
        }
    };
    text_dialog(
        "Add a trait",
        "A trait such as region, feature or faction. Notes that have it already are left as they are.",
        "Add",
        input,
        Rc::new(go),
        window,
        cx,
    );
}

/// Delete notes `ix`, after asking. Links to them stay and show as unwritten; undo brings them back.
pub(super) fn delete(host: HostRef, ix: Vec<usize>, window: &mut Window, cx: &mut App) {
    let (notes, links): (Vec<(String, String)>, usize) = {
        let Some(v) = host.vault(cx) else { return };
        let notes: Vec<(String, String)> = ix
            .iter()
            .filter_map(|&k| v.notes.get(k))
            .map(|n| (n.rel.clone(), n.stem.clone()))
            .collect();
        let gone: std::collections::HashSet<usize> = ix.iter().copied().collect();
        // Links from notes that stay.
        let links = ix
            .iter()
            .flat_map(|&k| v.backlinks(k))
            .filter(|b| !gone.contains(b))
            .collect::<std::collections::HashSet<_>>()
            .len();
        (notes, links)
    };
    if notes.is_empty() {
        return;
    }
    let n = notes.len();
    let title = if n == 1 {
        format!("Delete “{}”?", notes[0].1)
    } else {
        format!("Delete {n} notes?")
    };
    let detail = match links {
        0 => "Nothing else links to them.".to_string(),
        1 => "1 other note links to them. Its links stay, and show as notes still to write.".to_string(),
        k => format!("{k} other notes link to them. Their links stay, and show as notes still to write."),
    };
    let names = notes
        .iter()
        .map(|(_, s)| s.clone())
        .take(8)
        .collect::<Vec<_>>()
        .join(", ")
        + if n > 8 { ", …" } else { "" };
    let go = Rc::new(move |window: &mut Window, cx: &mut App| {
        let label = if n == 1 {
            format!("delete {}", notes[0].1)
        } else {
            format!("delete {n} notes")
        };
        let notes = notes.clone();
        let result = host.run_warned(
            &label,
            Box::new(|ops| {
                for (rel, _) in &notes {
                    ops.delete(rel)?;
                }
                Ok(())
            }),
            cx,
        );
        window.close_dialog(cx);
        let msg = match result {
            Ok(msg) => format!("{msg}. Undo last change (Ctrl Alt Z) brings them back."),
            Err(e) => format!("Not deleted: {e}"),
        };
        window.push_notification(msg, cx);
    });
    window.open_dialog(cx, move |dialog, _, _| {
        let go = go.clone();
        let (detail, names) = (detail.clone(), names.clone());
        dialog
            .title(title.clone())
            .w(px(440.))
            .content(move |content, _, cx| {
                content.gap_1().child(div().text_sm().child(names.clone())).child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!(
                            "{detail} Undo last change (Ctrl Alt Z) brings them back."
                        )),
                )
            })
            .footer(
                h_flex()
                    .gap_2()
                    .justify_end()
                    .child(
                        Button::new("bdel-cancel")
                            .ghost()
                            .label("Keep them")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("bdel-ok")
                            .danger()
                            .label("Delete")
                            .on_click(move |_, window, cx| go(window, cx)),
                    ),
            )
    });
}
