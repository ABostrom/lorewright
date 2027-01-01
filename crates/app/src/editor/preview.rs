//! The preview: the note drawn by the plugins and the Dataview queries, and dressed for the screen.

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::text::TextView;
use gpui_kit::*;

use crate::state::Lore;
use crate::wikilinks;
use lorewright_panel_view::callouts;
use lorewright_panel_view::rtl;

use super::NoteEditor;

/// A note's body with the plugins' renderers and hooks applied, and what it was made from.
pub(super) struct Drawn {
    note: Option<usize>,
    body: String,
    plugins: Arc<lorewright_core::snapshot::Snapshot>,
    /// The vault its Dataview queries were answered from, by its stamp; 0 when it has none.
    vault: u64,
    text: String,
}

/// The Markdown with its queries answered. The blocks that have panels stay as written, for
/// [`NoteEditor::live_in`].
pub(super) fn as_answered(md: &str, vault: &lorewright_core::Vault, note: Option<usize>) -> String {
    let reader = lorewright_dataview::Reader::new(vault, lorewright_core::visibility::Trust::Full);
    reader.leaves_live().draw(md, note)
}

/// How long a draw of the preview waits for the plugins before it goes ahead with what it has.
/// Most answer well within it, so nothing flickers; a slow package costs this once per change.
pub(super) const DRAW_WAIT: Duration = Duration::from_millis(20);

impl NoteEditor {
    /// `body` as the plugins want it shown. They are asked once per change, in the background: the
    /// preview draws many times a second, and a package's renderer may be slow. Until they
    /// answer, the note's last drawing stands in, or its plain Markdown.
    pub(super) fn drawn_body(&mut self, body: &str, cx: &mut Context<Self>) -> String {
        use lorewright_core::{render, snapshot};
        // Its Dataview queries are answered from the vault, so a change to any note may change them.
        let vault = lorewright_dataview::draws(body)
            .then(|| self.lore.read(cx).vault.clone())
            .flatten();
        if vault.is_none() && !render::draws(body) {
            return body.to_string();
        }
        let stamp = vault.as_ref().map_or(0, |v| v.stamp());
        // Another snapshot (a plugin switched, a setting changed) may draw it another way.
        let plugins = snapshot::current();
        if let Some(d) = &self.drawn
            && d.body == body
            && d.vault == stamp
            // `this` in a query is the note it's in.
            && (vault.is_none() || d.note == self.note)
            && Arc::ptr_eq(&d.plugins, &plugins)
        {
            return d.text.clone();
        }
        // One at a time: when it ends the preview draws again, and asks for the newest text.
        if self.drawing.is_none() {
            let (note, source) = (self.note, body.to_string());
            let (tx, rx) = std::sync::mpsc::channel();
            let job = cx.background_spawn(async move {
                let asked = match &vault {
                    Some(v) => as_answered(&source, v, note),
                    None => source.clone(),
                };
                let text = snapshot::with(plugins.clone(), || render::prepare(&asked));
                let _ = tx.send(Drawn {
                    note,
                    body: source,
                    plugins,
                    vault: stamp,
                    text,
                });
            });
            if let Ok(d) = rx.recv_timeout(DRAW_WAIT) {
                return self.drawn.insert(d).text.clone();
            }
            self.drawing = Some(cx.spawn(async move |this, cx| {
                job.await;
                let _ = this.update(cx, |this, cx| {
                    this.drawn = rx.try_recv().ok();
                    this.drawing = None;
                    cx.notify();
                });
            }));
        }
        match &self.drawn {
            Some(d) if d.note == self.note => d.text.clone(),
            _ => body.to_string(),
        }
    }

    /// Make the smaller copy of a picture for the preview, away from the window.
    pub(super) fn shrink(&mut self, picture: PathBuf, cx: &mut Context<Self>) {
        let from = picture.clone();
        let copy = cx.background_spawn(async move { lorewright_pictures::for_screen(&from) });
        cx.spawn(async move |this, cx| {
            let shown = copy.await.map(|(copy, _)| copy).unwrap_or_else(|why| {
                log::warn!("no smaller copy of a picture: {why}");
                picture.clone()
            });
            let _ = this.update(cx, |this, cx| {
                this.screen.insert(picture, Some(shown));
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn preview(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text = self.text(cx);
        let body = self.drawn_body(lorewright_core::note::split_frontmatter(&text).1, cx);
        let scroll = self.preview_scroll.clone();
        let shown = self.shown_in(&body, &scroll, window, cx);
        self.begin_embeds();
        let live = self.live_in(&shown.text, window, cx);
        let text: SharedString = shown.text.into();
        let view =
            TextView::markdown(("preview", self.note.unwrap_or(usize::MAX)), text.clone()).selectable(true);
        let view = self
            .dress(view, &shown.callouts, live, text, cx)
            // A footnote's number, or its way back, was clicked: bring its line into the upper part.
            .on_reveal(move |line, window, _| {
                let seen = scroll.bounds();
                let to = scroll.offset().y - (line.top() - seen.top()) + seen.size.height * 0.25;
                scroll.set_offset(point(px(0.), to.clamp(-scroll.max_offset().y, px(0.))));
                window.refresh();
            });
        let views = self.type_views(window, cx);
        self.end_embeds();
        div()
            .id("preview-scroll")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.preview_scroll)
            .child(div().px_6().py_4().max_w(px(860.)).child(view).children(views))
    }

    /// [`shown`](Self::shown) for the view that `scroll` scrolls: text that runs from right to left has
    /// its rows made to that view's width.
    pub(super) fn shown_in(
        &mut self,
        body: &str,
        scroll: &ScrollHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> wikilinks::Shown {
        let mut shown = self.shown(body, cx);
        if !rtl::any(&shown.text) {
            return shown;
        }
        let wide = scroll.bounds().size.width;
        let measure = rtl::measure(window, cx);
        // Not laid out yet, it is given narrow rows for a moment.
        let room = f32::from(wide.min(px(860.)) - px(48.)).max(200.);
        shown.text = rtl::rows(&shown.text, room, &measure);
        // The width is of the last time it was drawn: look again once this time is over.
        let (scroll, me) = (scroll.clone(), cx.entity().downgrade());
        window.on_next_frame(move |_, cx| {
            if scroll.bounds().size.width != wide {
                let _ = me.update(cx, |_, cx| cx.notify());
            }
        });
        shown
    }

    /// Markdown as notes are written, made into Markdown a `TextView` can draw: links to notes,
    /// embeds, callouts.
    pub(super) fn shown(&mut self, body: &str, cx: &mut Context<Self>) -> wikilinks::Shown {
        let screen = RefCell::new(std::mem::take(&mut self.screen));
        let large = RefCell::new(Vec::new());
        let (note, lore_r) = (self.note, self.lore.read(cx));
        let shown = wikilinks::shown(
            body,
            &self.folds,
            &|t| {
                lore_r.vault.as_ref()?.attachment(t).and_then(|p| {
                    let mut screen = screen.borrow_mut();
                    let shown = screen.entry(p.to_path_buf()).or_insert_with(|| {
                        let fits = !lorewright_pictures::too_large(p);
                        if !fits {
                            large.borrow_mut().push(p.to_path_buf());
                        }
                        fits.then(|| p.to_path_buf())
                    });
                    Some(shown.as_ref()?.to_string_lossy().into_owned())
                })
            },
            &|t| {
                let v = lore_r.vault.as_ref()?;
                match Lore::led_from(note, v, t)? {
                    lorewright_core::vault::Target::Note(i) => {
                        Some((v.notes[i].stem.clone(), v.notes[i].body.clone()))
                    }
                    _ => None,
                }
            },
            &|t| {
                lore_r
                    .vault
                    .as_ref()
                    .is_none_or(|v| Lore::led_from(note, v, t).is_some())
            },
        );
        self.screen = screen.into_inner();
        for picture in large.into_inner() {
            self.shrink(picture, cx);
        }
        shown
    }

    /// Pictures from the vault, links that open notes and show what they reach, and the boxes of
    /// `callouts`. `whole` has the words of the footnotes.
    pub(super) fn dress(
        &self,
        view: TextView,
        callouts: &[callouts::Callout],
        live: Vec<callouts::Live>,
        whole: SharedString,
        cx: &mut Context<Self>,
    ) -> TextView {
        let lore = self.lore.clone();
        let me = cx.entity().downgrade();
        let turn = {
            let me = me.clone();
            move |key: &str, _: &mut Window, cx: &mut App| {
                let _ = me.update(cx, |e, cx| {
                    e.folds.turn(key);
                    cx.notify();
                });
            }
        };
        // Go where a link in the text leads, or a box in a drawing.
        let open: callouts::Open = {
            let (lore, me) = (lore.clone(), me.clone());
            Arc::new(move |url, tab, window, cx| {
                // Ctrl click (Cmd on a Mac): open the note in a new tab.
                if tab
                    && let Some(target) = wikilinks::target_of(url)
                    && !target.starts_with('#')
                    && lore.update(cx, |l, cx| l.follow_in_tab(&target, cx))
                {
                    return;
                }
                if let Some(target) = wikilinks::target_of(url) {
                    // The clicked text goes away with the note; keep the keyboard here.
                    let _ = me.update(cx, |e, cx| e.focus_handle.focus(window, cx));
                    if let Some((name, h)) = target.split_once('#') {
                        // `[[#Heading]]` is in this note; `[[Note#Heading]]` once it opens.
                        let here = name.trim().is_empty();
                        let _ = me.update(cx, |e, cx| {
                            if here {
                                e.jump_to_heading(h, window, cx)
                            } else {
                                e.jump = Some(h.to_string())
                            }
                        });
                    }
                    let found = lore.update(cx, |l, cx| l.follow(&target, cx));
                    // A note not written yet: offer to create it.
                    if !found && !target.starts_with('#') {
                        let name = target.split(['#', '^', '|']).next().unwrap_or("");
                        let name = name.rsplit('/').next().unwrap_or(name).trim();
                        crate::switcher::open_new_named(lore.clone(), name, window, cx);
                    }
                } else {
                    cx.open_url(url);
                }
            })
        };
        let (fold, follow) = (turn.clone(), open.clone());
        // The text's links and pictures, which a callout's title has too.
        let links = move |view: TextView| {
            let (lore, me, fold, whole) = (lore.clone(), me.clone(), fold.clone(), whole.clone());
            let follow = follow.clone();
            view.image_source(|uri| match wikilinks::image_path(uri.as_ref()) {
                Some(p) => ImageSource::from(p),
                None => ImageSource::from(uri.to_string()),
            })
            .link_tooltip({
                let lore = lore.clone();
                move |url, _, cx| {
                    let peek = crate::hover::Peek::in_note(&whole, url)
                        .or_else(|| {
                            wikilinks::target_of(url).and_then(|t| crate::hover::Peek::of(lore.read(cx), &t))
                        })
                        .unwrap_or_else(|| crate::hover::Peek {
                            title: url.to_string(),
                            about: "Opens in your browser".into(),
                            excerpt: String::new(),
                        });
                    crate::hover::PeekCard::view(peek, cx)
                }
            })
            .on_link_click(move |url, ev, window, cx| {
                // A link in a callout's title doesn't fold it as well.
                cx.stop_propagation();
                if let Some(key) = wikilinks::fold_of(url) {
                    return fold(&key, window, cx);
                }
                // Drawn whole, a note goes to its footnotes itself. A piece of it asks here.
                if let Some(n) = url.strip_prefix("#fn-").and_then(|n| n.parse().ok()) {
                    let _ = me.update(cx, |e, cx| e.live_footnote(n, window, cx));
                    return;
                }
                follow(url, ev.modifiers().secondary(cx), window, cx);
            })
        };
        let how = callouts::Dress {
            title: Arc::new(links.clone()),
            turn: Arc::new(turn),
            open,
            other: crate::look::colour("callout"),
            live: live.into(),
        };
        callouts::dress(links(view), callouts, how)
    }
}

/// Scroll the preview to `fraction` of its height once it has a height (waiting up to `tries`
/// frames for the new note's layout).
pub(super) fn scroll_preview_when_laid_out(
    scroll: ScrollHandle,
    fraction: f32,
    tries: u8,
    window: &mut Window,
) {
    window.on_next_frame(move |window, _| {
        let max = scroll.max_offset().y;
        if max > px(0.) {
            // The whole height is what can be scrolled plus what shows.
            let content = max + scroll.bounds().size.height;
            scroll.set_offset(point(px(0.), -(content * fraction).min(max)));
            window.refresh();
        } else if tries > 0 {
            scroll_preview_when_laid_out(scroll, fraction, tries - 1, window);
            window.refresh();
        }
    });
}

#[cfg(test)]
mod preview_tests {
    // Rust's own, not the one `gpui_kit::*` brings in.
    use core::prelude::v1::test;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use gpui_kit::{AppContext as _, TestAppContext};
    use lorewright_core::render::Renderer;
    use lorewright_core::snapshot::{self, Snapshot};

    static ASKED: AtomicUsize = AtomicUsize::new(0);

    fn shout(_: &str, code: &str) -> Result<String, String> {
        ASKED.fetch_add(1, Ordering::Relaxed);
        Ok(code.to_uppercase())
    }

    /// The preview draws many times a second; a plugin's renderer is asked once per change, away
    /// from the window, and what it last drew stands in meanwhile.
    #[gpui_kit::test]
    fn renderers_are_asked_once_per_change(cx: &mut TestAppContext) {
        cx.update(gpui_kit::component::init);
        let renderer = Renderer::new("previewtest", "", &shout);
        let installed = Snapshot {
            renderers: vec![("t", renderer)],
            ..Default::default()
        };
        let _pinned = snapshot::pin(installed.settled());
        let window = cx.add_empty_window();
        let editor = window.update(|window, cx| {
            let lore = cx.new(|_| crate::state::Lore::new());
            cx.new(|cx| super::NoteEditor::new(lore, window, cx))
        });
        let mut draw = |body: &str| {
            let now = editor.update(window, |e, cx| e.drawn_body(body, cx));
            window.run_until_parked();
            now
        };
        let (one, two) = ("```previewtest\nhi\n```", "```previewtest\nbye\n```");
        assert_eq!(draw("plain"), "plain");
        // The test's background runs only when the window is idle, like a slow plugin.
        assert_eq!(draw(one), one);
        assert_eq!(draw(one), "HI");
        assert_eq!(draw(one), "HI");
        assert_eq!(ASKED.load(Ordering::Relaxed), 1);
        assert_eq!(draw(two), "HI", "the last drawing stands in");
        assert_eq!(draw(two), "BYE");
        assert_eq!(ASKED.load(Ordering::Relaxed), 2);
        // A setting changed: ask again, though the text is the same.
        snapshot::update(|_| {});
        draw(two);
        assert_eq!(ASKED.load(Ordering::Relaxed), 3);
    }

    /// A Dataview query shows its answer, and another note's change shows without touching this one.
    #[gpui_kit::test]
    fn dataview_queries_follow_the_vault(cx: &mut TestAppContext) {
        use lorewright_core::{Note, Vault};
        use std::sync::Arc;
        cx.update(gpui_kit::component::init);
        let vault = |age: &str| {
            let text = format!("---\nage: {age}\n---\n");
            let notes = vec![Note::parse("Edda.md".into(), &text)];
            Some(Arc::new(Vault::assemble("/v".into(), "/v".into(), notes, vec![])))
        };
        let window = cx.add_empty_window();
        let (lore, editor) = window.update(|window, cx| {
            let lore = cx.new(|_| crate::state::Lore::new());
            lore.update(cx, |l, _| l.vault = vault("16"));
            let editor = cx.new(|cx| super::NoteEditor::new(lore.clone(), window, cx));
            (lore, editor)
        });
        let query = "```dataview\nLIST age\n```";
        for age in ["16", "17"] {
            lore.update(window, |l, _| l.vault = vault(age));
            editor.update(window, |e, cx| e.drawn_body(query, cx));
            window.run_until_parked();
            let now = editor.update(window, |e, cx| e.drawn_body(query, cx));
            assert_eq!(now.trim(), format!("- [[Edda]]: {age}"));
        }
    }
}
