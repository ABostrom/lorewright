//! What can be done with selected text: a note made from it, and the plugins' actions.

use gpui_kit::*;

use super::{Mode, NoteEditor};

impl NoteEditor {
    /// The selected text becomes a link to a note, as other note
    /// apps do. A short selection on one line names the note: pick it or make it, and the text
    /// turns into `[[Name]]` (or `[[Name|text]]`). A longer selection moves into the new note,
    /// below its title, and leaves `[[Name]]` in its place. The editor stays on this note.
    pub fn note_from_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use gpui_kit::component::WindowExt as _;
        if self.note.is_none() {
            return;
        }
        if self.mode == Mode::Preview {
            window.push_notification("Select the text in Split or Markdown first.", cx);
            return;
        }
        let (range, text) = {
            let e = self.editor.read(cx);
            (e.selected_range(), e.selected_text().to_string())
        };
        if text.trim().is_empty() {
            window.push_notification("Select some text first: it becomes the new note's name.", cx);
            return;
        }
        let (name, body) = selection_plan(&text);
        let me = cx.entity().downgrade();
        let shown = text.trim().to_string();
        let extract = body.is_some();
        let on_pick: crate::switcher::OnPick = std::rc::Rc::new(move |picked: &str, window, cx| {
            let link = if extract || picked.eq_ignore_ascii_case(&shown) {
                format!("[[{picked}]]")
            } else {
                format!("[[{picked}|{shown}]]")
            };
            let (range, text) = (range.clone(), text.clone());
            let _ = me.update(cx, |this, cx| {
                this.editor.update(cx, |e, cx| {
                    // Only where the selection still holds the same text: it may have moved.
                    e.set_selected_range(range.clone(), cx);
                    if e.selected_text() != text.as_str() {
                        return;
                    }
                    // Keep the spaces round a short selection outside the link.
                    let lead = &text[..text.len() - text.trim_start().len()];
                    let tail = &text[text.trim_end().len()..];
                    e.replace(format!("{lead}{link}{tail}"), window, cx);
                });
                this.editor.read(cx).focus_handle(cx).focus(window, cx);
                this.save_now(cx);
            });
        });
        crate::switcher::open_for_selection(self.lore.clone(), &name, body, on_pick, window, cx);
    }

    /// The plugins' actions offered on the current selection, and the selection.
    pub(super) fn selection_actions(
        &self,
        cx: &App,
    ) -> (Vec<lorewright_core::Action>, std::ops::Range<usize>) {
        let range = self.editor.read(cx).selected_range();
        if range.is_empty() || self.mode == Mode::Preview {
            return (Vec::new(), range);
        }
        let l = self.lore.read(cx);
        let Some(v) = l.vault.as_ref() else {
            return (Vec::new(), range);
        };
        let mut acx = lorewright_core::ActionCx::new(v, l.schema.as_deref(), self.note, "");
        acx.selection = Some(range.clone());
        (lorewright_core::action::offered(&acx), range)
    }

    /// Run a plugin's action on the selected text. It is passed as offsets into the note's body.
    pub(super) fn run_on_selection(
        &mut self,
        id: &str,
        range: std::ops::Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(a), Some(rel)) = (lorewright_core::action::get(id), self.rel.clone()) else {
            return;
        };
        self.save_now(cx);
        let text = self.text(cx);
        let start = text.len() - lorewright_core::note::split_frontmatter(&text).1.len();
        let Some(words) = text.get(range.clone()).filter(|_| range.start >= start) else {
            self.set_status("Select words in the note's text, not its fields.", cx);
            return;
        };
        let on = crate::run_action::On {
            rel: Some(rel),
            selection: Some((range.start - start, words.to_string())),
        };
        crate::run_action::run(self.lore.clone(), a, on, window, cx);
    }
}

/// What a selection offers: the name to start the search with, and, for a selection that is more
/// than a name (several lines, or long), the text to move into the new note. A selection that
/// starts with a heading takes its name from it; the rest is what moves.
fn selection_plan(text: &str) -> (String, Option<String>) {
    let t = text.trim();
    if !t.contains('\n') && t.chars().count() <= 80 && !t.starts_with('#') {
        return (clean_name(t), None);
    }
    let first = t.lines().next().unwrap_or("");
    if let Some(head) = first.strip_prefix('#') {
        let rest = t[first.len()..].trim_start_matches('\n');
        return (clean_name(head.trim_start_matches('#')), Some(rest.to_string()));
    }
    (String::new(), Some(t.to_string()))
}

/// Text as a note name: no link brackets, emphasis marks, or characters a name can't hold.
/// A `:` would read as a kind in the switcher, so it goes too.
pub(super) fn clean_name(t: &str) -> String {
    let t = t.replace("[[", "").replace("]]", "");
    let t = t.split('|').next_back().unwrap_or("");
    let kept: String = t
        .chars()
        .filter(|c| {
            !matches!(
                c,
                '*' | '_' | '`' | '#' | '^' | '[' | ']' | '|' | '/' | '\\' | ':' | '?' | '"' | '<' | '>'
            )
        })
        .collect();
    kept.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_matches(|c: char| matches!(c, '.' | ',' | ';' | '!' | '(' | ')'))
        .trim()
        .to_string()
}

#[cfg(test)]
mod selection_tests {
    // Not `super::*`: that brings gpui's own `test` attribute.
    use super::selection_plan;

    #[test]
    fn short_selection_names_the_note() {
        assert_eq!(
            selection_plan("  the **Ashen Court**, "),
            ("the Ashen Court".into(), None)
        );
        assert_eq!(selection_plan("[[Old|Vellow]]").0, "Vellow");
        assert_eq!(selection_plan("Lark's Rest: south").0, "Lark's Rest south");
    }

    #[test]
    fn long_selection_moves_into_the_note() {
        let (name, body) = selection_plan("## The Pact\nSigned in ash.\n\nKept by none.");
        assert_eq!(name, "The Pact");
        assert_eq!(body.as_deref(), Some("Signed in ash.\n\nKept by none."));
        let (name, body) = selection_plan("one\ntwo");
        assert_eq!((name.as_str(), body.as_deref()), ("", Some("one\ntwo")));
    }
}
