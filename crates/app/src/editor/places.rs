//! Getting about in the text: headings, lines, and the link under the cursor.

use gpui_kit::component::{ActiveTheme as _, h_flex};
use gpui_kit::*;

use super::preview::scroll_preview_when_laid_out;
use super::{Mode, NoteEditor};

impl NoteEditor {
    /// Ctrl+Shift+O: pick one of the note's headings and put the cursor on it.
    pub fn go_to_heading(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use gpui_kit::component::WindowExt as _;
        use gpui_kit::component::command::{Command, CommandItem, CommandState};
        let heads = crate::complete::outline(&self.text(cx));
        if self.note.is_none() || heads.is_empty() {
            return;
        }
        let state = cx.new(|cx| CommandState::new(window, cx));
        let focus = state.clone();
        let me = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog, _, _| {
            let heads = heads.clone();
            let state = state.clone();
            let me = me.clone();
            dialog
                .close_button(false)
                .p_0()
                .w(px(520.))
                .content(move |content, _, cx| {
                    let muted = cx.theme().muted_foreground;
                    let items: Vec<CommandItem> = heads
                        .iter()
                        .map(|h| {
                            let (text, level) = (h.text.clone(), h.level);
                            CommandItem::new().label(text.clone()).child(move |_, _| {
                                h_flex()
                                    .pl(px(14. * (level.saturating_sub(1)) as f32))
                                    .gap_2()
                                    .child(div().text_xs().text_color(muted).child("#".repeat(level)))
                                    .child(text.clone())
                            })
                        })
                        .collect();
                    let heads = heads.clone();
                    let me = me.clone();
                    content.child(
                        Command::new(&state)
                            .bordered(false)
                            .placeholder("Go to a heading…")
                            .items(items)
                            .max_h(px(420.))
                            .on_confirm(move |ix, window, cx| {
                                if let Some(h) = heads.get(ix.row) {
                                    let line = h.line;
                                    let _ =
                                        me.update(cx, |this, cx| this.put_cursor_on_line(line, window, cx));
                                }
                                window.close_dialog(cx);
                            }),
                    )
                })
        });
        focus.update(cx, |s, cx| s.focus(window, cx));
    }

    /// Show the Markdown (beside the preview, if that was all that showed) with the cursor on `line`.
    pub(super) fn put_cursor_on_line(&mut self, line: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.mode == Mode::Preview {
            self.set_mode(Mode::Split, window, cx);
        }
        self.editor.update(cx, |e, cx| {
            e.set_cursor_position(
                lsp_types::Position {
                    line: line as u32,
                    character: 0,
                },
                window,
                cx,
            )
        });
    }

    /// Open the note named by the link under the cursor, if there is one.
    pub(super) fn follow_at_cursor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.text(cx);
        let at = self.editor.read(cx).cursor();
        if let Some((target, heading)) = link_at(&text, at) {
            self.save_now(cx);
            if target.is_empty() {
                if let Some(h) = heading {
                    self.jump_to_heading(&h, window, cx);
                }
                return;
            }
            self.jump = heading;
            self.lore.update(cx, |l, cx| l.follow(&target, cx));
        }
    }

    /// Show a heading of the open note: the cursor on it in the Markdown, and the preview scrolled
    /// to about where it is (once the preview has been laid out).
    pub(super) fn jump_to_heading(&mut self, heading: &str, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.text(cx);
        let want = heading.trim().to_lowercase();
        let Some(h) = crate::complete::outline(&text)
            .into_iter()
            .find(|h| h.text.to_lowercase() == want || lorewright_core::mdlink::is_heading(&want, &h.text))
        else {
            return;
        };
        self.show_line(h.line, window, cx);
    }

    /// Show line `line` (0-based, frontmatter included) of the open note: the cursor on it in the
    /// Markdown, and the preview scrolled to about where it is. Used for headings and search hits.
    pub fn show_line(&mut self, line: usize, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.text(cx);
        if self.mode != Mode::Preview {
            self.put_cursor_on_line(line, window, cx);
        }
        // The preview has no line positions, so go by how far through the body's text the line
        // is (long paragraphs take more room than short lines, so bytes beat line counts).
        let body = lorewright_core::note::split_frontmatter(&text).1;
        let body_start = text.len() - body.len();
        let at: usize = text.lines().take(line).map(|l| l.len() + 1).sum();
        let fraction = at.saturating_sub(body_start) as f32 / body.len().max(1) as f32;
        scroll_preview_when_laid_out(self.preview_scroll.clone(), fraction, 20, window);
    }
}

/// The note (empty for this one) and heading of the `[[link]]` (or `[link](Note.md)`) that covers byte `at`, if any.
pub fn link_at(text: &str, at: usize) -> Option<(String, Option<String>)> {
    static LINK: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"!?\[\[([^\[\]]+)\]\]").unwrap());
    LINK.captures_iter(text)
        .find(|c| {
            let m = c.get(0).unwrap();
            m.start() <= at && at <= m.end()
        })
        .map(|c| {
            let inner = c[1].split('|').next().unwrap_or("");
            let (name, heading) = match inner.split_once('#') {
                Some((n, h)) => (n, Some(h.trim().to_string())),
                None => (inner, None),
            };
            (name.trim().to_string(), heading.filter(|h| !h.is_empty()))
        })
        .filter(|(n, h)| !n.is_empty() || h.is_some())
        .or_else(|| {
            let mut md = lorewright_core::mdlink::md_links(text).into_iter();
            let l = md.find(|l| l.range.start <= at && at <= l.range.end)?;
            Some((l.name, l.anchor))
        })
}

#[cfg(test)]
mod tests {
    #[test]
    fn link_under_cursor() {
        let t = "see [[Elder Peaks#Top|the peaks]] and more";
        assert_eq!(
            super::link_at(t, 8),
            Some(("Elder Peaks".into(), Some("Top".into())))
        );
        assert_eq!(
            super::link_at("[[#Here]]", 3),
            Some((String::new(), Some("Here".into())))
        );
        assert_eq!(super::link_at(t, 2), None);
        assert_eq!(super::link_at(t, 40), None);
    }
}
