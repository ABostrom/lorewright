//! Doing things to whole notes, the way any notes app does: rename (F2), delete, and the command
//! palette (Ctrl Shift P) that lists every action with its keys. New notes come from the switcher
//! (Ctrl N, or Ctrl K when nothing matches).
//!
//! Each change goes through `Lore::run_later`, so it is one journalled transaction: the checker runs
//! first, links are kept in step, and Ctrl Alt Z undoes it.

use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::command::{Command, CommandItem, CommandState};
use gpui_kit::component::input::InputState;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex};
use gpui_kit::*;

use crate::state::{Change, Lore, Made, Stopped};
use lorewright_core::Gate;
use lorewright_core::ops::Ops;

/// Make a change to the notes in the background ([`Lore::run_later`]), then call `then` in the
/// window with how it went.
pub fn make<T: Send + 'static>(
    lore: &Entity<Lore>,
    change: Change,
    f: impl FnOnce(&mut Ops) -> Result<T, String> + Send + 'static,
    window: &mut Window,
    cx: &mut App,
    then: impl FnOnce(Result<Made<T>, Stopped>, &mut Window, &mut App) + 'static,
) {
    let job = lore.update(cx, |l, cx| l.run_later(change, f, cx));
    window
        .spawn(cx, async move |cx| {
            let result = job.await;
            let _ = cx.update(|window, cx| then(result, window, cx));
        })
        .detach();
}

/// The current note's path and name.
fn current(lore: &Entity<Lore>, cx: &App) -> Option<(String, String)> {
    let l = lore.read(cx);
    let v = l.vault.as_ref()?;
    let n = v.notes.get(l.current?)?;
    Some((n.rel.clone(), n.stem.clone()))
}

/// How many other notes link to note `i`, for the delete warning.
fn linked_from(lore: &Entity<Lore>, cx: &App) -> usize {
    let l = lore.read(cx);
    match (l.vault.as_ref(), l.current) {
        (Some(v), Some(i)) => v.backlinks(i).len(),
        _ => 0,
    }
}

/// F2: rename the current note. Every link to it is rewritten, and its places on the maps follow.
pub fn rename(lore: Entity<Lore>, window: &mut Window, cx: &mut App) {
    let Some((rel, stem)) = current(&lore, cx) else {
        return;
    };
    let input = cx.new(|cx| InputState::new(window, cx).default_value(stem.clone()));
    let go = {
        let input = input.clone();
        let busy = Rc::new(std::cell::Cell::new(false));
        move |window: &mut Window, cx: &mut App| {
            let new = input.read(cx).value().trim().to_string();
            if new.is_empty() || new == stem {
                window.close_dialog(cx);
                return;
            }
            // One rename at a time: Enter twice is still one.
            if busy.replace(true) {
                return;
            }
            let (rel, busy, open) = (rel.clone(), busy.clone(), input.downgrade());
            let change = Change::new(format!("rename {stem} to {new}"));
            make(
                &lore,
                change,
                move |ops| ops.rename(&rel, &new, false),
                window,
                cx,
                move |result, window, cx| {
                    busy.set(false);
                    match result {
                        Ok(made) => {
                            // Unless it was closed meanwhile.
                            if open.upgrade().is_some() {
                                window.close_dialog(cx);
                            }
                            window.push_notification(made.summary, cx);
                        }
                        // Keep the dialog open so the name can be fixed.
                        Err(e) => window.push_notification(format!("Not renamed: {e}"), cx),
                    }
                },
            );
        }
    };
    text_dialog(
        "Rename note",
        "Links to it everywhere are updated, and so are its places on the maps.",
        "Rename",
        input,
        Rc::new(go),
        window,
        cx,
    );
}

/// Move note `rel` to another folder. Links that name its folder are mended.
pub fn move_note(lore: Entity<Lore>, rel: String, window: &mut Window, cx: &mut App) {
    let folder = rel
        .rsplit_once('/')
        .map(|(f, _)| f.to_string())
        .unwrap_or_default();
    folder_dialog(
        crate::plugins::LoreHost::shared(lore),
        (
            "Move to folder",
            "A folder under docs/, parts split by /. A new folder is made if needed. Links don't change.",
            "Move",
        ),
        folder,
        move |ops, to| ops.move_to(&rel, to),
        window,
        cx,
    );
}

/// Rename or move a folder: every note in it goes along.
pub fn move_folder(lore: Entity<Lore>, folder: String, window: &mut Window, cx: &mut App) {
    let from = folder.clone();
    folder_dialog(
        crate::plugins::LoreHost::shared(lore),
        (
            "Rename folder",
            "Change the last part to rename it, or the path to move it. Every note inside goes along; links don't change.",
            "Rename",
        ),
        folder,
        move |ops, to| ops.move_folder(&from, to),
        window,
        cx,
    );
}

/// Delete the current note, after asking. Links to it stay and show as unwritten; undo brings it back.
pub fn delete(lore: Entity<Lore>, window: &mut Window, cx: &mut App) {
    let Some((rel, stem)) = current(&lore, cx) else {
        return;
    };
    let links = linked_from(&lore, cx);
    let detail = match links {
        0 => "Nothing links to it.".to_string(),
        1 => "1 note links to it. The link stays, and shows as a note still to write.".to_string(),
        n => format!("{n} notes link to it. The links stay, and show as notes still to write."),
    };
    let title = format!("Delete “{stem}”?");
    let go = Rc::new(move |window: &mut Window, cx: &mut App| {
        window.close_dialog(cx);
        let rel = rel.clone();
        let change = Change {
            gate: Gate::Warn,
            ..Change::new(format!("delete {stem}"))
        };
        make(
            &lore,
            change,
            move |ops| ops.delete(&rel),
            window,
            cx,
            |result, window, cx| {
                let msg = match result {
                    Ok(made) => format!("{}. {}", made.summary, undo_hint()),
                    Err(e) => format!("Not deleted: {e}"),
                };
                window.push_notification(msg, cx);
            },
        );
    });
    window.open_dialog(cx, move |dialog, _, _| {
        let go = go.clone();
        let detail = detail.clone();
        dialog
            .title(title.clone())
            .w(px(440.))
            .content(move |content, _, cx| {
                content.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!("{detail} {}", undo_hint())),
                )
            })
            .footer(
                h_flex()
                    .gap_2()
                    .justify_end()
                    .child(
                        Button::new("del-cancel")
                            .ghost()
                            .label("Keep it")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("del-ok")
                            .danger()
                            .label("Delete")
                            .on_click(move |_, window, cx| go(window, cx)),
                    ),
            )
    });
}

/// Undo refused because the step's file was edited since: offer to forget the step instead.
pub fn offer_forget(lore: Entity<Lore>, label: String, rel: String, window: &mut Window, cx: &mut App) {
    let note = rel
        .rsplit('/')
        .next()
        .unwrap_or(&rel)
        .trim_end_matches(".md")
        .to_string();
    window.open_dialog(cx, move |dialog, _, _| {
        let lore = lore.clone();
        let note = note.clone();
        dialog
            .title(format!("Can't undo “{label}”"))
            .w(px(460.))
            .content(move |content, _, cx| {
                content.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!(
                            "{note} has been changed since, outside this step (in another app, or by hand). \
                         Undoing it now would overwrite that. You can forget this step instead: \
                         nothing is written, and older steps stay undoable."
                        )),
                )
            })
            .footer(
                h_flex()
                    .gap_2()
                    .justify_end()
                    .child(
                        Button::new("undo-keep")
                            .ghost()
                            .label("Keep it")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("undo-forget")
                            .primary()
                            .label("Forget this step")
                            .on_click(move |_, window, cx| {
                                let gone = lore.update(cx, |l, _| l.forget_newest_step());
                                window.close_dialog(cx);
                                if let Some(gone) = gone {
                                    window.push_notification(format!("Forgot the undo step “{gone}”."), cx);
                                }
                            }),
                    ),
            )
    });
}

pub use lorewright_plugin_ui::dialog::Go;
use lorewright_plugin_ui::dialog::{folder as folder_dialog, text as text_dialog};

/// One entry in the command palette: its name, its keys, and what choosing it does.
pub struct PaletteEntry {
    pub label: SharedString,
    pub keys: SharedString,
    pub run: Go,
}

fn undo_hint() -> String {
    let keys = crate::commands::usual("change.undo");
    format!("Undo last change ({keys}) brings it back.")
}

/// Ctrl Shift P: every action by name, with its keys. Choosing one runs it on the workspace.
pub fn palette(entries: Vec<PaletteEntry>, window: &mut Window, cx: &mut App) {
    let state = cx.new(|cx| CommandState::new(window, cx));
    let focus_state = state.clone();
    let entries = Rc::new(entries);
    window.open_dialog(cx, move |dialog, _, _| {
        let entries = entries.clone();
        let state = state.clone();
        dialog
            .close_button(false)
            .p_0()
            .w(px(560.))
            .content(move |content, _, _| {
                let items: Vec<CommandItem> = entries
                    .iter()
                    .map(|e| {
                        let (label, keys) = (e.label.clone(), e.keys.clone());
                        CommandItem::new().label(label.clone()).child(move |_, cx| {
                            h_flex().w_full().justify_between().child(label.clone()).child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(keys.clone()),
                            )
                        })
                    })
                    .collect();
                let entries = entries.clone();
                content.child(
                    Command::new(&state)
                        .bordered(false)
                        .placeholder("Run a command…")
                        .items(items)
                        .max_h(px(420.))
                        .on_confirm(move |ix, window, cx| {
                            window.close_dialog(cx);
                            if let Some(e) = entries.get(ix.row) {
                                (e.run)(window, cx);
                            }
                        }),
                )
            })
    });
    focus_state.update(cx, |s, cx| s.focus(window, cx));
}
