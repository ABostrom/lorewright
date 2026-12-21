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
    /// Click selects (Details shows it), as in an asset browser; double-click opens the note.
    /// Ctrl click (Cmd on a Mac) adds a note to the picked ones or takes it out, Shift click picks
    /// the run from the last one clicked; the right-click menu acts on every picked note.
    pub(super) fn pick(&mut self, i: usize, e: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        // The results take the keys from here: arrows move, Enter opens.
        window.focus(&self.focus_handle, cx);
        let m = e.modifiers();
        if m.shift {
            let run = self.run_to(i);
            if m.secondary(cx) {
                for r in run {
                    if !self.picked_ix.contains(&r) {
                        self.pick_add(r, cx);
                    }
                }
            } else {
                self.set_picked(run, cx);
            }
            cx.notify();
            return;
        }
        if m.secondary(cx) {
            if self.picked_ix.contains(&i) {
                self.pick_remove(i, cx);
            } else {
                self.pick_add(i, cx);
            }
            self.selected = Some(i);
            cx.notify();
            return;
        }
        self.selected = Some(i);
        self.set_picked(vec![i], cx);
        if e.click_count() >= 2 {
            self.lore.update(cx, |l, cx| l.open_note(i, cx));
        }
        cx.notify();
    }

    /// The results from the note clicked last to `i`, in the order shown.
    fn run_to(&self, i: usize) -> Vec<usize> {
        let Some(out) = self.out.as_ref() else {
            return vec![i];
        };
        let at = |x: usize| out.results.iter().position(|&r| r == x);
        match (self.selected.and_then(at), at(i)) {
            (Some(a), Some(b)) => out.results[a.min(b)..=a.max(b)].to_vec(),
            _ => vec![i],
        }
    }

    pub(super) fn set_picked(&mut self, ix: Vec<usize>, cx: &App) {
        let lore = self.lore.read(cx);
        let Some(vault) = lore.vault.as_ref() else { return };
        self.picked = ix
            .iter()
            .filter_map(|&i| vault.notes.get(i))
            .map(|n| n.rel.clone())
            .collect();
        self.picked_ix = ix.into_iter().filter(|&i| i < vault.notes.len()).collect();
    }

    fn pick_add(&mut self, i: usize, cx: &App) {
        if let Some(n) = self.lore.read(cx).vault.as_ref().and_then(|v| v.notes.get(i)) {
            self.picked.push(n.rel.clone());
            self.picked_ix.insert(i);
        }
    }

    fn pick_remove(&mut self, i: usize, cx: &App) {
        if let Some(n) = self.lore.read(cx).vault.as_ref().and_then(|v| v.notes.get(i)) {
            let rel = n.rel.clone();
            self.picked.retain(|r| *r != rel);
            self.picked_ix.remove(&i);
        }
    }

    /// The picked notes, in the order shown (any the filters now hide come last). A right click
    /// on a note that isn't picked picks it alone first, as in a file manager.
    pub(super) fn picked_for(&mut self, i: usize, cx: &App) -> Vec<usize> {
        if !self.picked_ix.contains(&i) {
            self.selected = Some(i);
            self.set_picked(vec![i], cx);
        }
        let shown: Vec<usize> = self
            .out
            .as_ref()
            .map(|o| {
                o.results
                    .iter()
                    .copied()
                    .filter(|r| self.picked_ix.contains(r))
                    .collect()
            })
            .unwrap_or_default();
        let mut rest: Vec<usize> = self
            .picked_ix
            .iter()
            .copied()
            .filter(|r| !shown.contains(r))
            .collect();
        rest.sort_unstable();
        shown.into_iter().chain(rest).collect()
    }

    /// Arrow keys move the selection through the results (left and right too in the grid), and
    /// with Shift pick as they go. Home and End jump, Enter opens the selected note, Ctrl A picks
    /// every result, Delete deletes the picked notes (after asking), Escape closes an open
    /// dropdown or else lets the picked notes go.
    pub(super) fn on_key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = e.keystroke.key.as_str();
        let m = e.keystroke.modifiers;
        if key == "escape" && self.open.is_some() {
            self.open = None;
            cx.stop_propagation();
            self.refresh(cx);
            return;
        }
        if key == "escape" && self.picked.len() > 1 {
            let keep = self.selected.into_iter().collect();
            self.set_picked(keep, cx);
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if key == "a" && m.secondary(cx) {
            let all = self.out.as_ref().map(|o| o.results.clone()).unwrap_or_default();
            self.set_picked(all, cx);
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if key == "delete" && !self.picked.is_empty() {
            let at = (self.selected)
                .filter(|s| self.picked_ix.contains(s))
                .or_else(|| self.picked_ix.iter().next().copied());
            if let Some(at) = at {
                let picked = self.picked_for(at, cx);
                super::menu::delete(self.lore.clone(), picked, window, cx);
            }
            cx.stop_propagation();
            return;
        }
        let Some(out) = self.out.as_ref() else { return };
        let n = out.results.len();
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
        let to = out.results[next];
        if m.shift {
            let run = self.run_to(to);
            self.set_picked(run, cx);
        } else {
            self.set_picked(vec![to], cx);
        }
        self.selected = Some(to);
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
            .border_color(if self.picked_ix.contains(&i) || current == Some(i) {
                theme.primary
            } else {
                theme.border
            })
            .when(self.picked_ix.contains(&i), |d| d.bg(theme.accent))
            .cursor_pointer()
            .hover(|d| d.bg(theme.secondary_hover))
            .child(div().w_full().h(px(96.)).child(picture))
            .child(div().px_1p5().py_1().text_xs().truncate().child(stem))
            .on_click(cx.listener(move |this, e, window, cx| this.pick(i, e, window, cx)))
            .on_mouse_down(MouseButton::Middle, self.middle(i))
            .on_mouse_down(MouseButton::Right, self.aim_menu(i))
            .into_any_element()
    }

    /// A right click marks the note the results' menu is for (the menu itself sits on the
    /// results box, built a frame later).
    fn aim_menu(&self, i: usize) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
        let on = self.menu_on.clone();
        move |_, _, _| on.set(Some(i))
    }

    /// A middle click opens the note in a new tab, as in a web browser.
    fn middle(&self, i: usize) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
        let lore = self.lore.clone();
        move |_, _, cx| lore.update(cx, |_, cx| cx.emit(LoreEvent::OpenTab(i)))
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
            .when(self.picked_ix.contains(&i), |d| {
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
            .on_mouse_down(MouseButton::Middle, self.middle(i))
            .on_mouse_down(MouseButton::Right, self.aim_menu(i))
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
