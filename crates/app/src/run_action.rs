//! Running a plugin's action: from the palette on the open note, or from the right-click menu on
//! the selected text. It works in the background, on the notes as they were when it started, and
//! shows in the bottom bar meanwhile. If a note it touches changed before it was done, nothing is
//! written and it offers to run again.

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::notification::Notification;
use gpui_kit::{App, Entity, Window};
use lorewright_core::ops::Ops;
use lorewright_core::{Action, ActionCx};
use lorewright_plugin_ui::tasks;

use crate::state::{Change, Lore, Stopped};

/// What an action runs on.
#[derive(Clone, Default)]
pub struct On {
    /// The note, by path.
    pub rel: Option<String>,
    /// The selected words, and where they start in the note's body.
    pub selection: Option<(usize, String)>,
}

impl On {
    /// Run `a` on this in an open change, and say what it did.
    fn act(&self, a: &Action, ops: &mut Ops) -> Result<String, String> {
        let vault = ops.vault();
        let note = match &self.rel {
            Some(rel) => Some(vault.index_of(rel).ok_or("the note is gone")?),
            None => None,
        };
        let mut acx = ActionCx::new(vault, ops.schema(), note, a.id);
        if let (Some(i), Some((at, words))) = (note, &self.selection) {
            let start = place(&vault.notes[i].body, *at, words)
                .ok_or("the selected words have changed; select them again")?;
            acx.selection = Some(start..start + words.len());
        }
        lorewright_core::action::run(a, &acx, ops)
    }
}

/// Where `words` are in `body` now: at `at`, or at the one other place they appear.
fn place(body: &str, at: usize, words: &str) -> Option<usize> {
    if body.get(at..).is_some_and(|b| b.starts_with(words)) {
        return Some(at);
    }
    let mut found = body.match_indices(words);
    let (only, _) = found.next()?;
    found.next().is_none().then_some(only)
}

/// Run an action as one checked, undoable change, and say how it went.
pub fn run(lore: Entity<Lore>, a: Action, on: On, window: &mut Window, cx: &mut App) {
    if !lore.update(cx, |l, _| l.running.insert(a.id)) {
        window.push_notification(format!("“{}” is still running.", a.label), cx);
        return;
    }
    let task = tasks::start(a.label.clone(), "", cx);
    let job = {
        let (a, on) = (a.clone(), on.clone());
        lore.update(cx, |l, cx| {
            l.run_later(Change::new(a.label.clone()), move |ops| on.act(&a, ops), cx)
        })
    };
    window
        .spawn(cx, async move |cx| {
            let done = job.await;
            let _ = cx.update(|window, cx| {
                lore.update(cx, |l, _| l.running.remove(a.id));
                let line = match done {
                    Ok(made) if made.said.is_empty() => Ok(made.summary),
                    Ok(made) => Ok(made.said),
                    Err(e) => {
                        if matches!(e, Stopped::Changed(_)) {
                            offer_again(lore.clone(), a.clone(), on, &e, window, cx);
                        }
                        Err(e.to_string())
                    }
                };
                let said = match &line {
                    Ok(said) => said.clone(),
                    Err(e) => format!("{}: {e}", a.label),
                };
                tasks::finish(task, line, cx);
                lore.update(cx, |l, cx| l.say(said, cx));
            });
        })
        .detach();
}

fn offer_again(lore: Entity<Lore>, a: Action, on: On, why: &Stopped, window: &mut Window, cx: &mut App) {
    let note = Notification::warning(format!("{}: {why}.", a.label)).action(move |_, _, cx| {
        let (lore, a, on) = (lore.clone(), a.clone(), on.clone());
        Button::new("run-again")
            .primary()
            .label("Run again")
            .on_click(cx.listener(move |this, _, window, cx| {
                this.dismiss(window, cx);
                run(lore.clone(), a.clone(), on.clone(), window, cx);
            }))
    });
    window.push_notification(note, cx);
}

#[cfg(test)]
mod tests {
    use super::place;

    #[test]
    fn the_selection_is_found_again() {
        assert_eq!(place("the old oak", 4, "old"), Some(4));
        // Text went in above it.
        assert_eq!(place("Now: the old oak", 4, "old"), Some(9));
        // Two of them, and neither where it was: don't guess.
        assert_eq!(place("an old, old oak", 4, "old"), None);
        assert_eq!(place("the oak", 4, "old"), None);
        // Past the end, or inside a letter.
        assert_eq!(place("é old", 1, "old"), Some(3));
    }
}
