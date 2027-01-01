//! Which note the panel shows, and its text between the file and the editor: loading, saving, and what to
//! do when the file changed meanwhile.

use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex};
use gpui_kit::*;

use crate::state::drafts::{self, Clash};
use crate::state::{Lore, name_of};
use lorewright_panel_view::callouts::Folds;

use super::{Mode, NoteEditor};

impl NoteEditor {
    /// The vault was read again. Stay on the same note with what is typed in it, unless a command
    /// went to another one.
    pub(super) fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shown = (self.rel.clone(), self.text(cx));
        self.hand_over(cx);
        let current = self.lore.read(cx).current_rel();
        if self.is_active(cx) && current.is_some() && current != self.own_path(cx) {
            self.load(current, window, cx);
        } else {
            self.find_own(window, cx);
        }
        // Say so only when what's shown changed: most reloads are other notes' writes.
        if self.rel == shown.0 && self.text(cx) != shown.1 {
            self.status = "Reloaded: changed on disk".into();
        }
    }

    /// Where this panel's note is in the vault as it is now, if it's still there.
    pub(super) fn own_path(&self, cx: &App) -> Option<String> {
        let lore = self.lore.read(cx);
        let v = lore.vault.as_ref()?;
        Some(v.notes[lore.where_now(v, self.rel.as_ref()?)?].rel.clone())
    }

    /// Find this panel's note again in a vault just read: by path, or by name if it moved. Its
    /// index may be another now, and its text too.
    pub(super) fn find_own(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let found = self.own_path(cx);
        let lore = self.lore.read(cx);
        let typed = self.rel.clone().filter(|r| lore.drafts().contains_key(r));
        match found.or(typed) {
            Some(rel) if self.rel.as_ref() == Some(&rel) => {
                self.note = lore.vault.as_ref().and_then(|v| v.index_of(&rel));
                self.follow(window, cx);
            }
            Some(rel) => {
                // Moved: the same text at another path. The timer saves by path, so set it again.
                self.note = lore.vault.as_ref().and_then(|v| v.index_of(&rel));
                self.rel = Some(rel);
                self.follow(window, cx);
                if self.dirty(cx) {
                    self.schedule_save(cx);
                }
            }
            None if self.rel.as_ref().is_some_and(|r| lore.on_its_way(r)) => {
                self.lore.update(cx, |l, _| l.read_again())
            }
            None => self.load(None, window, cx),
        }
    }

    pub(super) fn text(&self, cx: &App) -> String {
        self.editor.read(cx).value().to_string()
    }

    #[cfg(test)]
    pub fn shown_text(&self, cx: &App) -> String {
        self.text(cx)
    }

    pub(super) fn text_len(&self, cx: &App) -> usize {
        self.editor.read(cx).text().len()
    }

    /// Whether the note has typing that isn't in its file yet.
    pub(super) fn dirty(&self, cx: &App) -> bool {
        let drafts = self.lore.read(cx).drafts();
        self.rel.as_ref().is_some_and(|r| drafts.contains_key(r))
    }

    /// Give [`Lore`] what was typed since last time. False if nothing was.
    pub(super) fn hand_over(&mut self, cx: &mut Context<Self>) -> bool {
        let text = self.text(cx);
        let Some(rel) = self.rel.as_ref().filter(|_| text != self.agreed) else {
            return false;
        };
        self.lore
            .update(cx, |l, _| l.typed(rel, &self.base, text.clone()));
        self.agreed = text;
        true
    }

    /// Show the note's text as [`Lore`] has it: what is typed and not saved, else its file. The
    /// cursor keeps its place in the words round it. Typing not handed over yet always wins.
    pub(super) fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.hand_over(cx);
        // Half a character is being composed, and a new text would drop it. What this rests on
        // stays the same too, so if the file changed, the next save finds out.
        if self.editor.read(cx).is_composing() {
            return;
        }
        let Some(rel) = &self.rel else { return };
        let lore = self.lore.read(cx);
        let text = match lore.drafts().get(rel) {
            Some(d) => {
                self.base = d.base.clone();
                d.text.clone()
            }
            None => {
                // As in `load`. With nothing left to save, what's shown is what the file last said.
                let Some(text) = read_note(lore, rel) else {
                    self.base = Some(self.agreed.clone());
                    return self.lore.update(cx, |l, _| l.read_again());
                };
                self.base = Some(text.clone());
                text
            }
        };
        if text == self.agreed {
            return;
        }
        let (cut, with) = drafts::difference(&self.agreed, &text);
        let with = with.to_string();
        self.editor.update(cx, |e, cx| {
            let was = e.selected_range();
            let at = |b| drafts::moved(b, &cut, with.len());
            e.set_selected_range(cut.clone(), cx);
            e.replace(with.clone(), window, cx);
            e.set_selected_range(at(was.start)..at(was.end), cx);
        });
        self.agreed = text;
        self.decorate(cx);
        cx.notify();
    }

    pub(super) fn path_of(&self, i: usize, cx: &App) -> Option<String> {
        let v = self.lore.read(cx).vault.as_ref()?;
        v.notes.get(i).map(|n| n.rel.clone())
    }

    pub(super) fn load_current(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.lore.read(cx).current_rel();
        self.load(current, window, cx)
    }

    /// Show the note at `rel`, with whatever is typed in it and not saved.
    pub(super) fn load(&mut self, rel: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        // Leaving a note saves it first.
        self.save_now(cx);
        // Gone since the vault was read, by a rename perhaps. Shown empty, its next letter would make a new
        // note by the old name, so wait for the vault to be read again.
        let gone = rel.as_ref().is_some_and(|r| {
            let lore = self.lore.read(cx);
            !lore.drafts().contains_key(r) && read_note(lore, r).is_none()
        });
        if gone {
            return self.lore.update(cx, |l, _| l.read_again());
        }
        if rel != self.rel
            && let Some(m) = self.restore_mode.take()
        {
            self.mode = m;
        }
        let lore = self.lore.read(cx);
        self.note = rel
            .as_ref()
            .and_then(|r| lore.vault.as_ref().and_then(|v| v.index_of(r)));
        let draft = rel.as_ref().and_then(|r| lore.drafts().get(r));
        self.base = match draft {
            Some(d) => d.base.clone(),
            None => rel.as_ref().and_then(|r| read_note(lore, r)),
        };
        let text = draft.map(|d| d.text.clone()).or_else(|| self.base.clone());
        self.agreed = text.unwrap_or_default();
        if self.rel != rel {
            self.folds = Folds::default();
        }
        self.rel = rel;
        self.status = "".into();
        let text = self.agreed.clone();
        self.editor.update(cx, |e, cx| e.set_value(text, window, cx));
        if self.mode == Mode::Live {
            self.leave_fields(cx);
            self.live.scroll.set_offset(point(px(0.), px(0.)));
        }
        self.decorate(cx);
        self.preview_scroll.set_offset(point(px(0.), px(0.)));
        // Following a link in the preview drops the clicked text, and focus with it; keep the
        // keyboard (Ctrl K and the rest) working by giving it to the note.
        if window.focused(cx).is_none() {
            self.focus_handle.focus(window, cx);
        }
        if let Some(h) = self.jump.take() {
            self.jump_to_heading(&h, window, cx);
        }
        cx.notify();
    }

    pub(super) fn schedule_save(&mut self, cx: &mut Context<Self>) {
        self.status = "Editing…".into();
        self.awaiting_check = false;
        self._autosave = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(800)).await;
            let _ = this.update(cx, |this, cx| this.save_now(cx));
        }));
    }

    /// Save what is typed here without waiting for a pause ([`Lore::save`]).
    pub fn save_now(&mut self, cx: &mut Context<Self>) {
        self._autosave = None;
        self.hand_over(cx);
        if let Some(rel) = self.rel.clone() {
            self.lore.update(cx, |l, cx| l.save(&rel, cx));
        }
    }

    /// The bar over a note whose file changed while it was being typed in: nothing is saved until
    /// one side is picked.
    pub(super) fn clash_bar(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let rel = self.rel.clone()?;
        let clash = self.lore.read(cx).drafts().get(&rel)?.clash?;
        let name = name_of(&rel);
        let (what, theirs, tip) = match clash {
            Clash::Changed => (
                format!("{name} was changed outside while you were typing. Your text isn't saved yet."),
                "Take the file's",
                "Reload the file and discard your edits",
            ),
            Clash::Gone => (
                format!("{name} was deleted while you were typing. Your text isn't saved yet."),
                "Discard",
                "Leave the note deleted and discard your edits",
            ),
        };
        let settle = |mine: bool| {
            let rel = rel.clone();
            cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| {
                this.hand_over(cx);
                this.lore.update(cx, |l, cx| l.settle(&rel, mine, cx));
            })
        };
        let (mine, theirs_go) = (settle(true), settle(false));
        let theme = cx.theme();
        Some(
            h_flex()
                .px_2()
                .py_1()
                .gap_2()
                .border_b_1()
                .border_color(theme.border)
                .bg(theme.warning.opacity(0.15))
                .child(
                    Icon::new(IconName::TriangleAlert)
                        .small()
                        .text_color(theme.warning),
                )
                .child(div().flex_1().text_sm().child(what))
                .child(
                    Button::new("keep-mine")
                        .primary()
                        .xsmall()
                        .label("Keep mine")
                        .tooltip("Overwrite the file with your text")
                        .on_click(mine),
                )
                .child(
                    Button::new("take-theirs")
                        .outline()
                        .xsmall()
                        .label(theirs)
                        .tooltip(tip)
                        .on_click(theirs_go),
                ),
        )
    }
}

/// The text of the note at `rel` as it is on disk, with `\n` line ends; None if it can't be read.
pub(super) fn read_note(lore: &Lore, rel: &str) -> Option<String> {
    let path = lore.vault.as_ref()?.docs.join(rel);
    drafts::on_disk(&path).unwrap_or_else(|e| {
        log::warn!("{}: {e}", path.display());
        None
    })
}
