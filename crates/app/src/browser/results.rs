//! The results: tiles or table rows, drawn only as they scroll into view, and their pictures.

use std::path::PathBuf;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_core::browse::{self, Mode, Output};

use super::{Boxes, ContentBrowser, NAME_W, TILE_W};
use crate::state::LoreEvent;

impl ContentBrowser {
    /// Click opens the note, as the Outliner and the website do, and selects it so Details
    /// shows it too. Ctrl click (Cmd on a Mac) opens it in a new tab. The arrow keys only move
    /// the selection, for looking through Details; Enter opens.
    pub(super) fn pick(&mut self, i: usize, e: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        // The results take the keys from here: arrows move, Enter opens.
        window.focus(&self.focus_handle, cx);
        self.selected = Some(i);
        if e.modifiers().secondary(cx) {
            self.lore.update(cx, |_, cx| cx.emit(LoreEvent::OpenTab(i)));
        } else {
            self.lore.update(cx, |l, cx| l.open_note(i, cx));
        }
        cx.notify();
    }

    /// Arrow keys move the selection through the results (left and right too in the grid),
    /// Home and End jump, Enter opens the selected note, Escape closes an open dropdown.
    pub(super) fn on_key(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) {
        let Some(out) = self.out.as_ref() else { return };
        let n = out.results.len();
        let key = e.keystroke.key.as_str();
        if key == "escape" && self.open.is_some() {
            self.open = None;
            cx.stop_propagation();
            self.refresh(cx);
            return;
        }
        if n == 0 {
            return;
        }
        let at = self
            .selected
            .and_then(|i| out.results.iter().position(|&r| r == i));
        let across = if self.state.mode == Mode::Grid {
            self.per_row()
        } else {
            1
        };
        let next = match (key, at) {
            ("enter", Some(k)) => {
                let i = out.results[k];
                self.lore.update(cx, |l, cx| l.open_note(i, cx));
                cx.stop_propagation();
                return;
            }
            ("down", None) | ("right", None) | ("home", _) => 0,
            ("up", None) | ("left", None) | ("end", _) => n - 1,
            ("down", Some(k)) => (k + across).min(n - 1),
            ("up", Some(k)) => k.saturating_sub(across),
            ("right", Some(k)) if across > 1 => (k + 1).min(n - 1),
            ("left", Some(k)) if across > 1 => k.saturating_sub(1),
            _ => return,
        };
        self.selected = Some(out.results[next]);
        self.scroll.scroll_to_item(next / across, ScrollStrategy::Center);
        cx.stop_propagation();
        cx.notify();
    }

    pub(super) fn render_tile(&mut self, i: usize, cx: &mut Context<Self>) -> AnyElement {
        let pic = self.thumb(i, cx);
        let theme = cx.theme().clone();
        let lore = self.lore.read(cx);
        let (Some(vault), current) = (lore.vault.as_ref(), lore.current) else {
            return div().into_any_element();
        };
        let n = &vault.notes[i];
        let monogram: String = n
            .stem
            .split_whitespace()
            .filter_map(|w| w.chars().next())
            .filter(|c| c.is_alphanumeric())
            .take(2)
            .collect();
        let picture = match pic {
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
        let stem = n.stem.clone();
        v_flex()
            .id(("tile", i))
            .w(px(TILE_W))
            .flex_shrink_0()
            .rounded_md()
            .overflow_hidden()
            .border_1()
            .border_color(if self.selected == Some(i) || current == Some(i) {
                theme.primary
            } else {
                theme.border
            })
            .cursor_pointer()
            .hover(|d| d.bg(theme.secondary_hover))
            .child(div().w_full().h(px(96.)).child(picture))
            .child(div().px_1p5().py_1().text_xs().truncate().child(stem))
            .on_click(cx.listener(move |this, e, window, cx| this.pick(i, e, window, cx)))
            .into_any_element()
    }

    pub(super) fn render_row(&mut self, i: usize, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let lore = self.lore.read(cx);
        let (Some(vault), Some(out)) = (lore.vault.as_ref(), self.out.as_ref()) else {
            return div().into_any_element();
        };
        let n = &vault.notes[i];
        let mut row = h_flex()
            .id(("row", i))
            .px_2()
            .py_0p5()
            .text_sm()
            .cursor_pointer()
            .when(self.selected == Some(i), |d| {
                d.bg(theme.accent).text_color(theme.accent_foreground)
            })
            .hover(|d| d.bg(theme.secondary_hover))
            .child(
                div()
                    .w(px(NAME_W))
                    .flex_shrink_0()
                    .truncate()
                    .child(n.stem.clone()),
            );
        let col_w = self.col_w();
        for c in &out.columns {
            row = row.child(
                div()
                    .w(px(col_w))
                    .flex_shrink_0()
                    .truncate()
                    .pr_1()
                    .child(browse::cell(n, &c.field)),
            );
        }
        row.on_click(cx.listener(move |this, e, window, cx| this.pick(i, e, window, cx)))
            .into_any_element()
    }

    /// The results box's contents. Rows are drawn only as they scroll into view: no cap however
    /// many notes match.
    pub(super) fn render_results(&self, out: &Output, boxes: &Boxes, cx: &Context<Self>) -> AnyElement {
        let count = out.results.len();
        if self.state.mode == Mode::Grid {
            let per = self.per_row();
            let rows = uniform_list(
                "tile-rows",
                count.div_ceil(per),
                cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                    range
                        .map(|r| {
                            let ids: Vec<usize> = this
                                .out
                                .as_ref()
                                .map(|o| o.results.iter().skip(r * per).take(per).copied().collect())
                                .unwrap_or_default();
                            let mut line = h_flex().gap_2().px_2().pt_2().items_start();
                            for i in ids {
                                line = line.child(this.render_tile(i, cx));
                            }
                            line.into_any_element()
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(&self.scroll)
            .size_full()
            .into_any_element();
            return rows;
        }
        let mut rows = uniform_list(
            "table-rows",
            count,
            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                let ids: Vec<usize> = range
                    .filter_map(|r| this.out.as_ref().and_then(|o| o.results.get(r).copied()))
                    .collect();
                ids.into_iter()
                    .map(|i| this.render_row(i, cx))
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.scroll)
        .size_full();
        // A sideways scroll moves the columns, not the rows (and the wheel the rows, not the columns).
        rows.style().restrict_scroll_to_axis = Some(true);
        // Columns that don't fit scroll sideways, header and rows together; the header stays
        // put as the rows scroll down.
        let wide = NAME_W + 16. + self.col_w() * out.columns.len() as f32;
        div()
            .id("table-across")
            .size_full()
            .overflow_x_scroll()
            .restrict_scroll_to_axis()
            .child(
                v_flex()
                    .h_full()
                    .min_w_full()
                    .w(px(wide))
                    .child(self.render_table_header(out, boxes, cx))
                    .child(div().flex_1().min_h_0().child(rows)),
            )
            .into_any_element()
    }

    /// Column names (click to sort) over a row of column filters: a box for numbers and text, a
    /// dropdown for the rest.
    fn render_table_header(&self, out: &Output, boxes: &Boxes, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let col_w = self.col_w();
        let sort = out.sort.clone();
        let arrow = |field: &str| match (sort.field == field, sort.desc) {
            (true, true) => " ▾",
            (true, false) => " ▴",
            _ => "",
        };
        let sorter = |field: String| {
            let sort = sort.clone();
            cx.listener(move |this, _, _, cx| {
                this.state.sort_by(&field, &sort);
                this.refresh(cx);
            })
        };
        let line = || h_flex().px_2().py_0p5().border_b_1().border_color(theme.border);
        let mut head = line().text_xs().text_color(theme.muted_foreground).child(
            div()
                .id("h-name")
                .w(px(NAME_W))
                .flex_shrink_0()
                .cursor_pointer()
                .child(format!("Name{}", arrow("name")))
                .on_click(sorter("name".into())),
        );
        let mut filt = line().child(div().w(px(NAME_W)).flex_shrink_0());
        for (k, c) in out.columns.iter().enumerate() {
            head = head.child(
                div()
                    .id(("h", k))
                    .w(px(col_w))
                    .flex_shrink_0()
                    .truncate()
                    .cursor_pointer()
                    .child(format!("{}{}", c.label, arrow(&c.field)))
                    .on_click(sorter(c.field.clone())),
            );
            let cell = match boxes.input(&c.field, theme) {
                Some(input) => input.into_any_element(),
                None => {
                    // What's chosen, in words (no counts); the cell's width cuts a long list short.
                    let chosen: Vec<String> = self
                        .state
                        .values(&c.field)
                        .iter()
                        .map(|v| browse::display(v))
                        .collect();
                    let f = c.field.clone();
                    Button::new(("hf", k))
                        .ghost()
                        .xsmall()
                        .label(if chosen.is_empty() {
                            "Any ▾".to_string()
                        } else {
                            format!("{} ▾", chosen.join(", "))
                        })
                        .on_click(cx.listener(move |this, _, _, cx| this.toggle_open(&f, cx)))
                        .into_any_element()
                }
            };
            filt = filt.child(
                div()
                    .w(px(col_w))
                    .flex_shrink_0()
                    .overflow_hidden()
                    .pr_1()
                    .child(cell),
            );
        }
        v_flex().child(head).child(filt)
    }

    // ---- pictures and details ----

    pub(super) fn thumb(&mut self, i: usize, cx: &App) -> Option<PathBuf> {
        use std::sync::LazyLock;
        static EMBED: LazyLock<regex::Regex> = LazyLock::new(|| {
            regex::Regex::new(r"(?i)!\[\[([^\[\]|#]+\.(?:png|jpe?g|webp|gif))(?:\|[^\]]*)?\]\]").unwrap()
        });
        if let Some(t) = self.thumbs.get(&i) {
            return t.clone();
        }
        let lore = self.lore.read(cx);
        let found = lore.vault.as_ref().and_then(|v| {
            let n = &v.notes[i];
            // The note's own first picture, else its place-map picture.
            EMBED
                .captures_iter(&n.body)
                .map(|c| c[1].trim().to_string())
                .find(|f| !f.ends_with(" map.jpg"))
                .and_then(|f| v.attachment(&f).map(|p| p.to_path_buf()))
                .or_else(|| {
                    v.attachment(&format!("{} map.jpg", n.stem))
                        .map(|p| p.to_path_buf())
                })
        });
        self.thumbs.insert(i, found.clone());
        found
    }
}
