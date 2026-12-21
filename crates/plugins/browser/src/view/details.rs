//! The browser's own Details column: the selected note's picture, opening lines, fields and
//! "more like this".

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;
use lorewright_core::browse::{self, Kind, State};

use super::{ContentBrowser, link_style};

impl ContentBrowser {
    pub(super) fn render_details(&mut self, cx: &mut Context<Self>) -> Option<Div> {
        let selected_pic = self.selected.and_then(|i| self.thumb(i, cx));
        let many = self.picked_ix.len();
        let (host, config) = (self.host.clone(), &self.config);
        let vault = host.vault(cx)?;
        let theme = cx.theme().clone();
        let out = self.out.clone()?;
        self.selected.filter(|&i| i < vault.notes.len()).map(|i| {
            let n = &vault.notes[i];
            let bcx = browse::Ctx::new(&vault.notes, host.schema(cx), config);
            let like = browse::more_like(&bcx, i, 8);
            let mut d = v_flex().gap_1().p_2();
            if many > 1 {
                d = d.child(div().text_xs().text_color(theme.primary).child(format!(
                    "{many} notes picked: right-click one for what to do with them. Esc lets them go."
                )));
            }
            if let Some(p) = selected_pic.clone() {
                d = d.child(
                    img(p)
                        .w_full()
                        .h(px(140.))
                        .object_fit(ObjectFit::Cover)
                        .rounded_md(),
                );
            }
            d = d.child(div().text_lg().child(n.stem.clone())).child(
                div().text_xs().text_color(theme.primary).child(
                    n.components
                        .iter()
                        .map(|c| browse::label(c))
                        .collect::<Vec<_>>()
                        .join(", "),
                ),
            );
            for (k, c) in out.columns.iter().enumerate() {
                let vals = browse::cell_values(n, &c.field);
                if vals.is_empty() {
                    continue;
                }
                let mut line = h_flex().flex_wrap().gap_1().text_xs().child(
                    div()
                        .text_color(theme.muted_foreground)
                        .child(format!("{}:", c.label)),
                );
                for (vi, v) in vals.into_iter().enumerate() {
                    if matches!(c.kind, Kind::Link | Kind::Enum) {
                        let (field, value) = (c.field.clone(), v.clone());
                        line = line.child(
                            link_style(div().id(("dv", k * 100 + vi)).child(v), &theme).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.state.add(&field, &value);
                                    this.refresh(cx);
                                }),
                            ),
                        );
                    } else {
                        line = line.child(div().child(v));
                    }
                }
                d = d.child(line);
            }
            let open = opening(&n.body);
            if !open.is_empty() {
                d = d.child(div().text_sm().text_color(theme.foreground).child(open));
            }
            d = d.child(
                Button::new("open-note")
                    .small()
                    .label("Open note")
                    .on_click(cx.listener(move |this, _, _, cx| this.host.open_note(i, cx))),
            );
            if !like.is_empty() {
                d = d.child(
                    div()
                        .pt_2()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child("MORE LIKE THIS"),
                );
                for (j, shared) in like {
                    let o = &vault.notes[j];
                    let why = shared
                        .iter()
                        .map(|s| format!("same {}", browse::label(s).to_lowercase()))
                        .collect::<Vec<_>>()
                        .join(", ");
                    d = d.child(
                        v_flex()
                            .id(("like", j))
                            .px_1()
                            .py_0p5()
                            .rounded_sm()
                            .cursor_pointer()
                            .hover(|d| d.bg(theme.secondary_hover))
                            .child(div().text_sm().truncate().child(o.stem.clone()))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .truncate()
                                    .child(why),
                            )
                            .on_click(cx.listener(move |this, e, window, cx| this.pick(j, e, window, cx))),
                    );
                }
                let me = n.clone();
                d = d.child(
                    Button::new("narrow-like")
                        .ghost()
                        .xsmall()
                        .label("Show everything like this")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            // Narrow to the selected note's trait and its link and enum values.
                            let mut s = State {
                                traits: me.components.first().cloned().into_iter().collect(),
                                mode: this.state.mode,
                                ..State::default()
                            };
                            let cols: Vec<(String, Kind)> = this
                                .out
                                .as_ref()
                                .map(|o| o.columns.iter().map(|c| (c.field.clone(), c.kind)).collect())
                                .unwrap_or_default();
                            for (f, k) in cols {
                                if matches!(k, Kind::Link) {
                                    for v in browse::cell_values(&me, &f) {
                                        s.add(&f, &v);
                                    }
                                }
                            }
                            this.state = s;
                            this.boxes.clear();
                            this.refresh(cx);
                        })),
                );
            }
            d
        })
    }
}

/// The note's opening lines: the first paragraph of plain text, skipping headings, callouts
/// (where secrets live), pictures and generated blocks.
fn opening(body: &str) -> String {
    let mut out = Vec::new();
    let mut in_block = false;
    for line in body.lines() {
        let t = line.trim();
        if t.starts_with("%%") {
            in_block = !(t.len() > 2 && t.ends_with("%%") && t != "%%") && !in_block;
            continue;
        }
        if in_block {
            continue;
        }
        if t.is_empty() {
            if !out.is_empty() {
                break;
            }
            continue;
        }
        if t.starts_with('#')
            || t.starts_with('>')
            || t.starts_with("![[")
            || t.starts_with('|')
            || t.starts_with("---")
        {
            if !out.is_empty() {
                break;
            }
            continue;
        }
        out.push(t.to_string());
    }
    let text = out.join(" ");
    let text = regex::Regex::new(r"\[\[([^\]|]*\|)?([^\]]*)\]\]")
        .unwrap()
        .replace_all(&text, "$2")
        .replace("**", "")
        .replace('*', "");
    if text.chars().count() > 360 {
        format!("{}…", text.chars().take(360).collect::<String>())
    } else {
        text
    }
}
