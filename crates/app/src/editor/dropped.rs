//! Pictures and other files pasted or dropped into the note.

use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::*;

use crate::pictures::{self, Picture};
use crate::state::drafts;
use crate::state::name_of;

use super::{Mode, NoteEditor};

/// Where a picture goes: the note's text then, the place in it, and what goes before and after.
type Place = (String, Range<usize>, (&'static str, &'static str));

impl NoteEditor {
    /// Bring pictures into the vault and put them in the note: where the cursor is, or at its end
    /// when there is no cursor to go by (in the preview, or among the note's fields). `apart` puts
    /// them below the cursor's line rather than in it: a mouse is no way to aim between two words.
    pub(super) fn add_pictures(
        &mut self,
        pictures: Vec<Picture>,
        apart: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(rel), Some(vault)) = (self.rel.clone(), self.lore.read(cx).vault.clone()) else {
            return;
        };
        self.set_status("Adding the picture…", cx);
        // Where they go, in the text as it is now: typing may go on meanwhile.
        let text = self.text(cx);
        let body = text.len() - lorewright_core::note::split_frontmatter(&text).1.len();
        let cursor = self.editor.read(cx).selected_range();
        let place = (self.mode != Mode::Preview && cursor.start >= body).then(|| {
            let (spot, round) = match apart {
                true => below_line(&text, cursor.start),
                false => (cursor, ("", "")),
            };
            (text, spot, round)
        });
        let note = name_of(&rel).to_string();
        let job = cx.background_spawn(async move {
            let mut vault = vault;
            let mut done = Vec::new();
            for p in &pictures {
                let kept = pictures::keep(&vault, &note, p);
                if let Ok(k) = &kept {
                    // So the next one can't take the same name.
                    Arc::make_mut(&mut vault).add_file(&k.path);
                }
                done.push(kept);
            }
            done
        });
        cx.spawn_in(window, async move |this, cx| {
            let done = job.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.pictures_added(&rel, place, done, window, cx)
            });
        })
        .detach();
    }

    pub(super) fn pictures_added(
        &mut self,
        rel: &str,
        place: Option<Place>,
        done: Vec<Result<pictures::Kept, String>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use gpui_kit::component::WindowExt as _;
        let mut embeds = Vec::new();
        for kept in done {
            match kept {
                Ok(k) => {
                    if k.new {
                        self.lore.update(cx, |l, _| l.file_added(&k.path));
                    }
                    embeds.push(k.embed());
                }
                Err(e) => window.push_notification(format!("Couldn't add a picture: {e}"), cx),
            }
        }
        if embeds.is_empty() {
            return self.set_status("", cx);
        }
        if self.rel.as_deref() != Some(rel) {
            // Another note was opened meanwhile: it isn't the one the picture was meant for.
            let what = format!("To show it in {}, add {}", name_of(rel), embeds.join(" "));
            return window.push_notification(format!("The picture is in the vault. {what}"), cx);
        }
        let text = self.text(cx);
        let mut new = embeds.join("\n");
        let at_end = place.is_none();
        let spot = match place {
            Some((was, spot, (before, after))) => {
                new = format!("{before}{new}{after}");
                let (cut, with) = drafts::difference(&was, &text);
                let now = |at| drafts::moved(at, &cut, with.len());
                now(spot.start)..now(spot.end)
            }
            None => {
                let body = lorewright_core::note::split_frontmatter(&text).1;
                let gap = match body {
                    b if b.trim().is_empty() && text.ends_with('\n') => "",
                    b if b.ends_with("\n\n") => "",
                    b if b.ends_with('\n') => "\n",
                    _ => "\n\n",
                };
                new = format!("{gap}{new}\n");
                text.len()..text.len()
            }
        };
        self.editor.update(cx, |e, cx| {
            let cursor = e.selected_range();
            let after = spot.start + new.len();
            e.set_selected_range(spot.clone(), cx);
            e.replace(new.clone(), window, cx);
            // On from the picture, or where the typing has got to since.
            let on = if cursor.end > spot.end {
                drafts::moved(cursor.end, &spot, new.len())
            } else {
                after
            };
            e.set_selected_range(on..on, cx);
        });
        if at_end {
            window.push_notification("Added at the end of the note.", cx);
        }
    }

    /// Files let go over the note. In Live mode and the Markdown they go where they were dropped.
    pub(super) fn drop_files(&mut self, paths: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        use gpui_kit::component::WindowExt as _;
        let (found, others) = pictures::among(paths);
        if others > 0 {
            window.push_notification("Only pictures can be dropped into a note.", cx);
        }
        if found.is_empty() {
            return;
        }
        if self.mode != Mode::Preview {
            let mouse = window.mouse_position();
            // In Live mode most of the note is drawn over the text field.
            let drawn = (self.mode == Mode::Live)
                .then(|| self.live_place(mouse, cx))
                .flatten();
            self.editor.update(cx, |e, cx| {
                let at = drawn.unwrap_or_else(|| e.index_for_mouse_position(mouse).0);
                e.set_selected_range(at..at, cx);
                e.focus(window, cx);
            });
        }
        self.add_pictures(found, true, window, cx);
    }
}

/// Below the line that `at` is in, as a paragraph of its own; in the line itself when it's empty.
fn below_line(text: &str, at: usize) -> (Range<usize>, (&'static str, &'static str)) {
    let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let end = text[at..].find('\n').map_or(text.len(), |i| at + i);
    let blank = |l: Option<&str>| l.is_none_or(|l| l.trim().is_empty());
    let before = if blank(Some(&text[start..end])) {
        ""
    } else {
        "\n\n"
    };
    let after = if blank(text[end..].split('\n').nth(1)) {
        ""
    } else {
        "\n"
    };
    (end..end, (before, after))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_dropped_picture_is_a_paragraph_of_its_own() {
        let drop = |text: &str, at| {
            let (spot, (before, after)) = super::below_line(text, at);
            format!("{}{before}P{after}{}", &text[..spot.start], &text[spot.end..])
        };
        assert_eq!(drop("one two\nthree\n", 3), "one two\n\nP\n\nthree\n");
        assert_eq!(drop("one\n\ntwo", 4), "one\nP\n\ntwo");
        assert_eq!(drop("one", 1), "one\n\nP");
        assert_eq!(drop("", 0), "P");
    }
}
