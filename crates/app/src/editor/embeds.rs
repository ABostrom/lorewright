//! What is live in a note: a block that a plugin's panel stands in for (a table of notes), and the
//! views its kinds of note carry, shown under its text.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gpui_kit::component::text::TextView;
use gpui_kit::component::{ActiveTheme as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_core::snapshot::Snapshot;
use lorewright_core::types::Schema;
use lorewright_core::visibility::Trust;
use lorewright_core::{render, snapshot};
use lorewright_panel_view::callouts::Live;
use lorewright_panel_view::{Inline, PanelView};

use super::NoteEditor;
use super::preview::DRAW_WAIT;
use crate::panels;

/// The panels in a note, kept from one draw to the next.
#[derive(Default)]
pub(super) struct Embeds {
    /// By the note's path, the block's language and text, and which of several alike.
    panels: HashMap<Key, Entity<PanelView>>,
    /// Those of this draw.
    drawn: HashSet<Key>,
    alike: HashMap<(String, String), usize>,
    views: Option<Views>,
    finding: Option<Task<()>>,
}

type Key = (String, String, String, usize);

/// What a note's kinds show under it, and what that was made from.
struct Views {
    note: usize,
    vault: u64,
    schema: Arc<Schema>,
    plugins: Arc<Snapshot>,
    text: String,
}

/// The blocks of the languages in `langs`: language, text, and where each starts. Those in a quote or
/// a list come without what is before their lines.
fn fences(md: &str, langs: &[&'static str]) -> Vec<(String, String, usize)> {
    let mut out = Vec::new();
    if langs.is_empty() {
        return out;
    }
    let mut lines = md.split_inclusive('\n');
    let mut at = 0;
    while let Some(line) = lines.next() {
        let start = at;
        at += line.len();
        let inside = line.trim_start_matches([' ', '\t', '>']);
        let before = &line[..line.len() - inside.len()];
        let Some(mark) = inside.chars().next().filter(|c| matches!(c, '`' | '~')) else {
            continue;
        };
        let long = inside.chars().take_while(|c| *c == mark).count();
        if long < 3 {
            continue;
        }
        let its = inside[long..].split_whitespace().next().unwrap_or("");
        let lang = langs.iter().find(|l| l.eq_ignore_ascii_case(its));
        let mut text = String::new();
        for line in lines.by_ref() {
            at += line.len();
            let own = line.strip_prefix(before);
            // An empty line of a quote may lack the space after its mark.
            let own = own.or(line.strip_prefix(before.trim_end())).unwrap_or(line);
            let end = own.trim().trim_start_matches('>').trim();
            if end.len() >= long && end.chars().all(|c| c == mark) {
                break;
            }
            text.push_str(own);
        }
        if let Some(lang) = lang {
            out.push((
                lang.to_string(),
                text.trim_end_matches('\n').into(),
                start + before.len(),
            ));
        }
    }
    out
}

impl NoteEditor {
    /// Before the note is drawn.
    pub(super) fn begin_embeds(&mut self) {
        self.embeds.drawn.clear();
        self.embeds.alike.clear();
    }

    /// After it: panels whose blocks are gone go too.
    pub(super) fn end_embeds(&mut self) {
        let drawn = std::mem::take(&mut self.embeds.drawn);
        self.embeds.panels.retain(|k, _| drawn.contains(k));
    }

    /// The panels for the live blocks in `md`, made if they are new.
    pub(super) fn live_in(&mut self, md: &str, window: &mut Window, cx: &mut Context<Self>) -> Vec<Live> {
        let langs: Vec<&'static str> = render::live_blocks().iter().map(|b| b.lang).collect();
        let Some(host) = cx.try_global::<panels::HostForNotes>().map(|h| h.0.clone()) else {
            return Vec::new();
        };
        let note = self.rel.clone().unwrap_or_default();
        let mut out = Vec::new();
        for (lang, text, at) in fences(md, &langs) {
            let Some(offer) = panels::all().iter().find(|o| o.spec.block == lang) else {
                continue;
            };
            let n = self.embeds.alike.entry((lang.clone(), text.clone())).or_default();
            let key = (note.clone(), lang.clone(), text.clone(), *n);
            *n += 1;
            let panel = match self.embeds.panels.get(&key) {
                Some(p) => p.clone(),
                None => {
                    let mut env = panels::env(offer, &host);
                    env.keeps = None;
                    env.inline = Some(Inline {
                        text: text.clone(),
                        note: note.clone(),
                    });
                    cx.new(|cx| PanelView::new(offer.spec.clone(), env, window, cx))
                }
            };
            self.embeds.drawn.insert(key.clone());
            self.embeds.panels.insert(key, panel.clone());
            out.push(Live {
                lang,
                text,
                at,
                panel,
            });
        }
        out
    }

    /// What the note's kinds show under it: worked out away from the window once per change, with the
    /// last answer standing in until then.
    fn views_text(&mut self, cx: &mut Context<Self>) -> Option<String> {
        let lore = self.lore.read(cx);
        let (note, vault, schema) = (self.note?, lore.vault.clone()?, lore.schema.clone()?);
        if schema.views(&vault.notes.get(note)?.traits).is_empty() {
            self.embeds.views = None;
            return None;
        }
        let plugins = snapshot::current();
        let now = |v: &Views| {
            v.note == note
                && v.vault == vault.stamp()
                && Arc::ptr_eq(&v.schema, &schema)
                && Arc::ptr_eq(&v.plugins, &plugins)
        };
        if self.embeds.finding.is_none() && !self.embeds.views.as_ref().is_some_and(now) {
            let (tx, rx) = std::sync::mpsc::channel();
            let job = cx.background_spawn(async move {
                let text = snapshot::with(plugins.clone(), || {
                    let reader = lorewright_dataview::Reader::new(&vault, Trust::Full).leaves_live();
                    render::prepare(&reader.views(&schema, note))
                });
                let _ = tx.send(Views {
                    note,
                    vault: vault.stamp(),
                    schema,
                    plugins,
                    text,
                });
            });
            match rx.recv_timeout(DRAW_WAIT) {
                Ok(v) => self.embeds.views = Some(v),
                Err(_) => {
                    self.embeds.finding = Some(cx.spawn(async move |this, cx| {
                        job.await;
                        let _ = this.update(cx, |this, cx| {
                            this.embeds.finding = None;
                            this.embeds.views = rx.try_recv().ok().or(this.embeds.views.take());
                            cx.notify();
                        });
                    }));
                }
            }
        }
        let views = self.embeds.views.as_ref().filter(|v| v.note == note)?;
        Some(views.text.clone()).filter(|t| !t.trim().is_empty())
    }

    /// The views the note's kinds carry, under a line that says they aren't written in it.
    pub(super) fn type_views(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let text = self.views_text(cx)?;
        let scroll = self.preview_scroll.clone();
        let shown = self.shown_in(&text, &scroll, window, cx);
        let live = self.live_in(&shown.text, window, cx);
        let text: SharedString = shown.text.into();
        let id = ("type-views", self.note.unwrap_or(usize::MAX));
        let view = TextView::markdown(id, text.clone()).selectable(true);
        let view = self.dress(view, &shown.callouts, live, text, cx);

        let lore = self.lore.read(cx);
        let (vault, schema) = (lore.vault.as_ref()?, lore.schema.as_ref()?);
        let mut kinds: Vec<&str> = Vec::new();
        for (kind, _) in schema.views(&vault.notes[self.note?].traits) {
            if !kinds.contains(&kind) {
                kinds.push(kind);
            }
        }
        let names: Vec<String> = kinds.iter().map(|k| lorewright_core::browse::label(k)).collect();
        let files = kinds
            .iter()
            .map(|k| vault.root.join(".types").join(format!("{k}.toml")));
        // One that a plugin brings has no file in the vault.
        let file = files.into_iter().find(|f| f.is_file());
        let theme = cx.theme();
        let head = h_flex()
            .gap_3()
            .pt_6()
            .pb_3()
            .text_xs()
            .text_color(theme.muted_foreground)
            .child(format!("Shown on every {}", names.join(" and ")))
            .child(div().flex_1().h(px(1.)).bg(theme.border))
            .when_some(file, |d, file| {
                let tip = format!("They are in {}, under [[views]]", file.display());
                d.child(
                    div()
                        .id("change-views")
                        .cursor_pointer()
                        .hover(|s| s.text_color(theme.foreground))
                        .child("Change these views")
                        .tooltip(move |window, cx| {
                            gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| cx.open_with_system(&file)),
                )
            });
        // In Live mode a click on text is where one types, and none of this is the note's text.
        let body = div()
            .id("type-views")
            .cursor_default()
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .child(head)
            .child(view);
        Some(body.into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn live_blocks_are_found_wherever_they_are() {
        let md = "a\n```rust\n```table\n```\n~~~Table x\nfrom: a\n~~~\n> ```table\n> from: b\n>\n> sort: c\n> ```\n````table\n```\n````\n";
        let got = fences(md, &["table"]);
        let texts: Vec<&str> = got.iter().map(|(_, t, _)| t.as_str()).collect();
        assert_eq!(texts, ["from: a", "from: b\n\nsort: c", "```"]);
        assert!(md[got[0].2..].starts_with("~~~Table"));
        assert!(md[got[1].2..].starts_with("```table"));
        assert!(fences(md, &[]).is_empty());
    }
}
