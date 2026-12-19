//! The results: tiles or table rows, drawn only as they scroll into view, and their pictures.

use std::path::PathBuf;

use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_core::browse::{self, Mode};

use super::{COL_W, ContentBrowser, NAME_W, TILE_W};

impl ContentBrowser {
    /// Click selects (Details shows it); double-click opens the note.
    pub(super) fn pick(&mut self, i: usize, e: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        // The results take the keys from here: arrows move, Enter opens.
        window.focus(&self.focus_handle, cx);
        if e.click_count() >= 2 {
            self.lore.update(cx, |l, cx| l.open_note(i, cx));
        } else {
            self.selected = Some(i);
            cx.notify();
        }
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
            self.per_row.get().max(1)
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
        for c in &out.columns {
            row = row.child(
                div()
                    .w(px(COL_W))
                    .flex_shrink_0()
                    .truncate()
                    .pr_1()
                    .child(browse::cell(n, &c.field)),
            );
        }
        row.on_click(cx.listener(move |this, e, window, cx| this.pick(i, e, window, cx)))
            .into_any_element()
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
