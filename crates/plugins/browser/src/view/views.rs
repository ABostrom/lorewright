//! Saved views: save in one click, load, update, rename, clone, delete and undo. The views
//! themselves live with the app (`Host::saved_views`), so the Outliner sees the same ones.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_core::browse::{self, State};
use lorewright_core::views::View;

use super::{ContentBrowser, Naming};

impl ContentBrowser {
    pub(super) fn query_text(&self, cx: &App) -> String {
        let (host, config) = (self.host.clone(), &self.config);
        host.vault(cx)
            .map(|v| {
                let ctx = browse::Ctx::new(&v.notes, host.schema(cx), config);
                browse::to_query(&ctx, &self.state)
            })
            .unwrap_or_default()
    }

    /// A name for the current view, read off the sentence: "Deceased characters of the Firebrand
    /// Empire".
    pub(super) fn suggested_name(&self) -> String {
        // The order isn't part of the name: "…, by importance, highest first" is left off.
        let s: String = self
            .out
            .as_ref()
            .map(|o| {
                o.sentence
                    .iter()
                    .filter(|p| !p.text.starts_with(", by "))
                    .map(|p| p.text.as_str())
                    .collect()
            })
            .unwrap_or_default();
        let s = s.trim().trim_start_matches("Showing ").trim_end_matches('.');
        let mut c = s.chars();
        c.next()
            .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "My view".into())
    }

    /// One click: the current view goes into Saved views, named from its sentence. Rename after.
    pub(super) fn save_view(&mut self, cx: &mut Context<Self>) {
        let view = View {
            name: self.suggested_name(),
            query: self.query_text(cx),
            state: Some(self.saved_state()),
        };
        self.host.edit_views(Box::new(|s| s.add(view)), cx);
        cx.notify();
    }

    /// The state as it is kept in a view: which note is selected or which dropdown is open don't
    /// belong to it.
    pub(super) fn saved_state(&self) -> State {
        self.state.clone()
    }

    /// Whether the browser has moved away from the view it loaded.
    pub(super) fn view_changed(&self, cx: &App) -> bool {
        self.host
            .saved_views(cx)
            .and_then(|s| s.list.get(s.loaded()?))
            .is_some_and(|v| match &v.state {
                Some(s) => s != &self.state,
                None => v.query != self.state.query,
            })
    }

    pub(super) fn start_rename(&mut self, k: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = self
            .host
            .saved_views(cx)
            .and_then(|s| s.list.get(k))
            .map(|v| v.name.clone())
        else {
            return;
        };
        self.name.update(cx, |i, cx| i.set_value(text, window, cx));
        self.name.update(cx, |i, cx| i.focus(window, cx));
        self.naming = Some(Naming::Rename(k));
        cx.notify();
    }

    pub(super) fn finish_naming(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(Naming::Rename(k)) = self.naming.take() else {
            return;
        };
        let name = self.name.read(cx).value().to_string();
        self.host.edit_views(Box::new(|s| s.rename(k, &name)), cx);
        cx.notify();
    }

    pub(super) fn load_view(&mut self, k: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(v) = self.host.saved_views(cx).and_then(|s| s.list.get(k)).cloned() else {
            return;
        };
        let name = v.name.clone();
        self.host.edit_views(Box::new(|s| s.loaded = Some(name)), cx);
        self.boxes.clear();
        self.open = None;
        self.naming = None;
        let state = v.state.unwrap_or_else(|| self.read_query(&v.query, cx));
        self.set_state(state, window, cx);
    }

    pub(super) fn update_view(&mut self, k: usize, cx: &mut Context<Self>) {
        let query = self.query_text(cx);
        let state = self.saved_state();
        self.host.edit_views(Box::new(|s| s.update(k, query, state)), cx);
        cx.notify();
    }

    pub(super) fn clone_view(&mut self, k: usize, cx: &mut Context<Self>) {
        self.host.edit_views(Box::new(|s| s.duplicate(k)), cx);
        cx.notify();
    }

    pub(super) fn delete_view(&mut self, k: usize, cx: &mut Context<Self>) {
        self.naming = None;
        self.host.edit_views(Box::new(|s| s.delete(k)), cx);
        cx.notify();
    }

    pub(super) fn undo_delete(&mut self, cx: &mut Context<Self>) {
        self.host.edit_views(Box::new(|s| s.undo_delete()), cx);
        cx.notify();
    }

    /// The left column: ways in (one per trait) and the saved views.
    pub(super) fn render_left(&mut self, cx: &mut Context<Self>) -> Div {
        let changed = self.view_changed(cx);
        let host = self.host.clone();
        let views = host.saved_views(cx).cloned().unwrap_or_default();
        let loaded = views.loaded();
        let vault = host.vault(cx).expect("render checks for a vault");
        let theme = cx.theme().clone();
        // Every trait with how many notes have it: a note counts under each of its traits.
        let mut traits: std::collections::BTreeMap<String, usize> = Default::default();
        for n in &vault.notes {
            for c in &n.components {
                *traits.entry(c.clone()).or_default() += 1;
            }
        }
        let all = vault.notes.len();
        let way = |id: ElementId, text: String, on: bool| {
            div()
                .id(id)
                .px_2()
                .py_0p5()
                .rounded_sm()
                .text_sm()
                .truncate()
                .cursor_pointer()
                .when(on, |d| d.bg(theme.accent).text_color(theme.accent_foreground))
                .hover(|d| d.bg(theme.secondary_hover))
                .child(text)
        };
        let counted = |id: ElementId, text: String, n: usize, on: bool| {
            div()
                .id(id)
                .flex()
                .gap_1()
                .px_2()
                .py_0p5()
                .rounded_sm()
                .text_sm()
                .cursor_pointer()
                .when(on, |d| d.bg(theme.accent).text_color(theme.accent_foreground))
                .hover(|d| d.bg(theme.secondary_hover))
                .child(div().flex_1().min_w_0().truncate().child(text))
                .child(
                    div()
                        .text_xs()
                        .when(!on, |d| d.text_color(theme.muted_foreground))
                        .child(n.to_string()),
                )
        };
        // Section headings fold their section away on a click: the tag list can run to hundreds.
        let folded = self.folded.clone();
        let heading = |t: &'static str| {
            let open = !folded.contains(t);
            div()
                .id(ElementId::from(SharedString::from(format!("fold-{t}"))))
                .px_2()
                .pt_2()
                .pb_0p5()
                .text_xs()
                .text_color(theme.muted_foreground)
                .cursor_pointer()
                .hover(|d| d.text_color(theme.foreground))
                .child(format!("{} {t}", if open { "▾" } else { "▸" }))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.folded.remove(t) {
                        this.folded.insert(t);
                    }
                    cx.notify();
                }))
        };
        let mut left = v_flex().gap_0p5().child(heading("TRAITS"));
        let mut ways = v_flex().gap_0p5().child(
            counted(
                ElementId::from(SharedString::from("way-all")),
                "All notes".into(),
                all,
                self.state.traits.is_empty(),
            )
            .on_click(cx.listener(|this, _, window, cx| this.pick_trait(None, window, cx))),
        );
        for (t, n) in traits {
            let on = self.state.traits.len() == 1 && self.state.traits[0].eq_ignore_ascii_case(&t);
            let key = t.clone();
            ways = ways.child(
                counted(
                    ElementId::from(SharedString::from(format!("way-{t}"))),
                    browse::label(&t),
                    n,
                    on,
                )
                .on_click(
                    cx.listener(move |this, _, window, cx| this.pick_trait(Some(key.clone()), window, cx)),
                ),
            );
        }
        if !folded.contains("TRAITS") {
            left = left.child(ways);
        }
        left = left.child(heading("SAVED VIEWS"));
        let mut saved = v_flex().gap_0p5();
        if views.list.is_empty() {
            saved = saved.child(
                div()
                    .px_2()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child("None yet. Narrow, then Save view."),
            );
        }
        for (k, v) in views.list.iter().enumerate() {
            let on = loaded == Some(k);
            // A loaded view the browser has moved away from reads "Name •", and Update lights up.
            let shown = if on && changed {
                format!("{} •", v.name)
            } else {
                v.name.clone()
            };
            let mut row = v_flex().child(
                way(ElementId::from(("view", k)), shown, on)
                    .on_click(cx.listener(move |this, _, window, cx| this.load_view(k, window, cx))),
            );
            if on {
                let act = |id: &'static str, label: &'static str| {
                    Button::new((id, k)).ghost().xsmall().label(label)
                };
                let upd = Button::new(("v-upd", k)).xsmall().label("Update");
                let upd = if changed { upd.primary() } else { upd.ghost() };
                row = row.child(
                    h_flex()
                        .pl_2()
                        .gap_0p5()
                        .flex_wrap()
                        .child(
                            upd.tooltip("Write the current view over this one")
                                .on_click(cx.listener(move |this, _, _, cx| this.update_view(k, cx))),
                        )
                        .child(act("v-ren", "Rename").on_click(
                            cx.listener(move |this, _, window, cx| this.start_rename(k, window, cx)),
                        ))
                        .child(
                            act("v-cln", "Clone")
                                .on_click(cx.listener(move |this, _, _, cx| this.clone_view(k, cx))),
                        )
                        .child(
                            act("v-del", "Delete")
                                .on_click(cx.listener(move |this, _, _, cx| this.delete_view(k, cx))),
                        ),
                );
            }
            saved = saved.child(row);
        }
        if let Some((_, v)) = &views.deleted {
            saved = saved.child(
                Button::new("undo-delete")
                    .ghost()
                    .xsmall()
                    .label(format!("Undo delete of “{}”", v.name))
                    .on_click(cx.listener(|this, _, _, cx| this.undo_delete(cx))),
            );
        }
        if !folded.contains("SAVED VIEWS") {
            left = left.child(saved);
        }
        // Tags, like Obsidian's tag pane: every tag among what the other filters leave, and a
        // click narrows to it (several are "any of"). Nested tags read in full: `place/ruin`.
        if !self.tags.is_empty() {
            left = left.child(heading("TAGS"));
            let active = self.state.values("tags");
            let shown: Vec<String> = if folded.contains("TAGS") {
                // Folded, the tags in use stay in reach.
                self.tags
                    .iter()
                    .filter(|t| active.iter().any(|a| a.eq_ignore_ascii_case(t)))
                    .cloned()
                    .collect()
            } else {
                self.tags.clone()
            };
            for t in shown {
                let on = active.iter().any(|a| a.eq_ignore_ascii_case(&t));
                let key = t.clone();
                left = left.child(
                    way(
                        ElementId::from(SharedString::from(format!("tag-{t}"))),
                        format!("#{t}"),
                        on,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.toggle("tags", &key);
                        this.refresh(cx);
                    })),
                );
            }
        }

        left
    }
}
