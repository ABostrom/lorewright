//! Bottom panel: find notes by trait instead of by folder.

use std::collections::{BTreeMap, BTreeSet};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::state::{Lore, LoreEvent};

pub struct ContentBrowser {
    focus_handle: FocusHandle,
    lore: Entity<Lore>,
    search: Entity<InputState>,
    query: Entity<InputState>,
    /// The parsed query and the notes it matched, recomputed when the query or vault changes.
    matched: Result<Option<Vec<usize>>, String>,
    selected: BTreeSet<String>,
    /// Tiles with pictures instead of a list.
    tiles: bool,
    /// Note -> its first embedded picture, found when first shown.
    thumbs: std::collections::HashMap<usize, Option<std::path::PathBuf>>,
    _subs: Vec<Subscription>,
}

impl ContentBrowser {
    pub fn new(lore: Entity<Lore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search names…"));
        let query = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Query: character && house == [[House Orien]]")
        });
        let subs = vec![
            cx.subscribe_in(&lore, window, |this: &mut Self, _, ev: &LoreEvent, window, cx| {
                match ev {
                    LoreEvent::VaultOpened => {
                        this.selected.clear();
                        this.thumbs.clear();
                        this.rerun(cx);
                    }
                    LoreEvent::Reloaded => {
                        this.thumbs.clear();
                        this.rerun(cx)
                    }
                    LoreEvent::QueryChosen(q) => {
                        let q = q.clone();
                        this.query.update(cx, |s, cx| s.set_value(q, window, cx));
                        this.rerun(cx);
                    }
                    _ => {}
                }
                cx.notify();
            }),
            cx.subscribe(&query, |this: &mut Self, _, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    this.rerun(cx);
                    cx.notify();
                }
            }),
            cx.subscribe(&search, |_: &mut Self, _, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];
        ContentBrowser {
            focus_handle: cx.focus_handle(),
            lore,
            search,
            query,
            matched: Ok(None),
            selected: BTreeSet::new(),
            tiles: false,
            thumbs: Default::default(),
            _subs: subs,
        }
    }

    fn rerun(&mut self, cx: &mut Context<Self>) {
        let q = self.query.read(cx).value().trim().to_string();
        if q.is_empty() {
            self.matched = Ok(None);
            return;
        }
        let lore = self.lore.read(cx);
        let Some(vault) = lore.vault.as_ref() else {
            self.matched = Ok(None);
            return;
        };
        self.matched = lorewright_core::query::parse(&q).map(|e| {
            Some(
                vault
                    .notes
                    .iter()
                    .enumerate()
                    .filter(|(_, n)| lorewright_core::query::matches(&e, n, lore.schema.as_ref()))
                    .map(|(i, _)| i)
                    .collect(),
            )
        });
    }

    fn thumb(&mut self, i: usize, cx: &App) -> Option<std::path::PathBuf> {
        use std::sync::LazyLock;
        static EMBED: LazyLock<regex::Regex> = LazyLock::new(|| {
            regex::Regex::new(r"(?i)!\[\[([^\[\]|#]+\.(?:png|jpe?g|webp|gif))(?:\|[^\]]*)?\]\]").unwrap()
        });
        if let Some(t) = self.thumbs.get(&i) {
            return t.clone();
        }
        let lore = self.lore.read(cx);
        let found = lore.vault.as_ref().and_then(|v| {
            let c = EMBED.captures(&v.notes[i].body)?;
            v.attachment(c[1].trim()).map(|p| p.to_path_buf())
        });
        self.thumbs.insert(i, found.clone());
        found
    }

    fn save_query(&mut self, cx: &mut Context<Self>) {
        let q = self.query.read(cx).value().trim().to_string();
        if q.is_empty() || self.matched.is_err() {
            return;
        }
        self.lore.update(cx, |l, cx| {
            if !l.queries.iter().any(|(_, x)| *x == q) {
                l.queries.push((q.clone(), q));
                l.save_queries(cx);
            }
        });
    }
}

impl EventEmitter<PanelEvent> for ContentBrowser {}

impl Focusable for ContentBrowser {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BasePanel for ContentBrowser {
    fn panel_name(&self) -> &'static str {
        "ContentBrowser"
    }
    fn closable(&self, _: &App) -> bool {
        false
    }
}

impl Panel for ContentBrowser {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Content Browser"
    }
}

impl Render for ContentBrowser {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.search.read(cx).value().trim().to_lowercase();
        let lore = self.lore.read(cx);
        let theme = cx.theme();
        let Some(vault) = lore.vault.as_ref() else {
            return div().size_full().p_3().child("No vault open.");
        };

        // Notes matching the query, the chosen traits and the search.
        let by_query = self.matched.as_ref().ok().cloned().flatten();
        let query_error = self.matched.as_ref().err().cloned();
        let matches: Vec<usize> = vault
            .notes
            .iter()
            .enumerate()
            .filter(|(i, _)| by_query.as_ref().is_none_or(|m| m.binary_search(i).is_ok()))
            .filter(|(_, n)| self.selected.iter().all(|t| n.components.contains(t)))
            .filter(|(_, n)| query.is_empty() || n.stem.to_lowercase().contains(&query))
            .map(|(i, _)| i)
            .collect();

        // Facet counts among the matches, so the numbers narrow as you pick.
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for &i in &matches {
            for c in &vault.notes[i].components {
                *counts.entry(c.as_str()).or_default() += 1;
            }
        }
        for t in &self.selected {
            counts.entry(t.as_str()).or_default();
        }

        let mut facets = v_flex().gap_0p5();
        for (name, count) in counts {
            let on = self.selected.contains(name);
            let key = name.to_string();
            facets = facets.child(
                h_flex()
                    .id(SharedString::from(format!("facet-{name}")))
                    .px_2()
                    .py_0p5()
                    .rounded_sm()
                    .cursor_pointer()
                    .text_sm()
                    .when(on, |d| d.bg(theme.accent).text_color(theme.accent_foreground))
                    .hover(|d| d.bg(theme.secondary_hover))
                    .child(div().flex_1().child(name.to_string()))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(count.to_string()),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.selected.remove(&key) {
                            this.selected.insert(key.clone());
                        }
                        cx.notify();
                    })),
            );
        }

        let current = lore.current;
        let shown = matches.len();
        let tiles = self.tiles;
        let entries: Vec<(usize, String, String, String)> = matches
            .iter()
            .take(500)
            .map(|&i| {
                let n = &vault.notes[i];
                let folder = n
                    .rel
                    .rsplit_once('/')
                    .map(|(d, _)| d.to_string())
                    .unwrap_or_default();
                (i, n.stem.clone(), n.components.join(", "), folder)
            })
            .collect();
        let pics: Vec<Option<std::path::PathBuf>> = if tiles {
            entries.iter().map(|e| self.thumb(e.0, cx)).collect()
        } else {
            Vec::new()
        };
        let theme = cx.theme();
        let mut rows = if tiles {
            h_flex().flex_wrap().gap_2().p_2().items_start()
        } else {
            v_flex()
        };
        for (k, (i, stem, traits, folder)) in entries.into_iter().enumerate() {
            if tiles {
                let monogram: String = stem
                    .split_whitespace()
                    .filter_map(|w| w.chars().next())
                    .filter(|c| c.is_alphanumeric())
                    .take(2)
                    .collect();
                let picture = match pics[k].clone() {
                    Some(p) => img(p).size_full().object_fit(ObjectFit::Cover).into_any_element(),
                    None => div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_2xl()
                        .text_color(theme.muted_foreground)
                        .bg(theme.secondary)
                        .child(monogram)
                        .into_any_element(),
                };
                rows = rows.child(
                    v_flex()
                        .id(("tile", i))
                        .w(px(132.))
                        .rounded_md()
                        .overflow_hidden()
                        .border_1()
                        .border_color(if current == Some(i) {
                            theme.primary
                        } else {
                            theme.border
                        })
                        .cursor_pointer()
                        .hover(|d| d.bg(theme.secondary_hover))
                        .child(div().w_full().h(px(96.)).child(picture))
                        .child(div().px_1p5().pt_1().text_xs().truncate().child(stem))
                        .child(
                            div()
                                .px_1p5()
                                .pb_1()
                                .text_xs()
                                .truncate()
                                .text_color(theme.primary)
                                .child(traits),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.lore.update(cx, |l, cx| l.open_note(i, cx));
                        })),
                );
                continue;
            }
            rows = rows.child(
                h_flex()
                    .id(("row", i))
                    .gap_3()
                    .px_2()
                    .py_0p5()
                    .text_sm()
                    .cursor_pointer()
                    .when(current == Some(i), |d| d.bg(theme.accent))
                    .hover(|d| d.bg(theme.secondary_hover))
                    .child(div().w(px(240.)).flex_shrink_0().truncate().child(stem))
                    .child(
                        div()
                            .w(px(200.))
                            .flex_shrink_0()
                            .truncate()
                            .text_color(theme.primary)
                            .child(traits),
                    )
                    .child(
                        div()
                            .flex_1()
                            .truncate()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(folder),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.lore.update(cx, |l, cx| l.open_note(i, cx));
                    })),
            );
        }

        h_flex()
            .size_full()
            .items_start()
            .child(
                div()
                    .id("facets")
                    .w(px(200.))
                    .h_full()
                    .flex_shrink_0()
                    .overflow_y_scroll()
                    .p_1()
                    .border_r_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .px_2()
                            .py_1()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("TRAITS"),
                    )
                    .child(facets),
            )
            .child(
                v_flex()
                    .flex_1()
                    .h_full()
                    .min_w_0()
                    .child(
                        h_flex()
                            .gap_2()
                            .p_1()
                            .child(
                                div()
                                    .w(px(200.))
                                    .child(Input::new(&self.search).small().cleanable(true)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(200.))
                                    .child(Input::new(&self.query).small().cleanable(true)),
                            )
                            .child(
                                Button::new("view-mode")
                                    .ghost()
                                    .small()
                                    .label(if tiles { "List" } else { "Tiles" })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.tiles = !this.tiles;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("save-query")
                                    .ghost()
                                    .small()
                                    .label("Save query")
                                    .on_click(cx.listener(|this, _, _, cx| this.save_query(cx))),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child(format!("{shown} notes")),
                            ),
                    )
                    .when_some(query_error, |d, e| {
                        d.child(div().px_2().text_xs().text_color(theme.danger).child(e))
                    })
                    .child(
                        div()
                            .id("results")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .child(rows),
                    ),
            )
    }
}
