//! Everything above the results: the toolbar, the naming and query rows, the sentence, the open
//! field's options and the chips.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_core::browse::{self, Kind, Mode, Output, Part};
use lorewright_plugin_ui::{Handoff, views};

use super::{Boxes, ContentBrowser, chip, link_style};

/// Most options an open field shows; Search finds the rest.
const MAX_OPTIONS: usize = 60;

impl ContentBrowser {
    pub(super) fn render_toolbar(&self, out: &Output, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let tiles = self.state.mode == Mode::Grid;
        h_flex()
            .gap_2()
            .p_1()
            .child(
                div()
                    .w(px(200.))
                    .child(Input::new(&self.search).small().cleanable(true)),
            )
            .child(
                Button::new("view-mode")
                    .ghost()
                    .small()
                    .label(if tiles { "Table" } else { "Grid" })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state.mode = if this.state.mode == Mode::Grid {
                            Mode::Table
                        } else {
                            Mode::Grid
                        };
                        this.refresh(cx);
                    })),
            )
            .child(
                Button::new("save-view")
                    .ghost()
                    .small()
                    .label("Save view")
                    .on_click(cx.listener(|this, _, _, cx| this.save_view(cx))),
            )
            .child(
                Button::new("show-on-timeline")
                    .ghost()
                    .small()
                    .label("Show on timeline")
                    .tooltip("Draw only these notes on the Timeline")
                    .on_click(cx.listener(|this, _, _, cx| {
                        let q = {
                            let (host, config) = (this.host.clone(), &this.config);
                            let Some(vault) = host.vault(cx) else { return };
                            browse::to_query(
                                &browse::Ctx::new(&vault.notes, host.schema(cx), config),
                                &this.state,
                            )
                        };
                        this.host.hand(views::TIMELINE, Handoff::Query(q), cx);
                    })),
            )
            .child(
                Button::new("show-in-graph")
                    .ghost()
                    .small()
                    .label("Show in graph")
                    .tooltip("Narrow the Graph to these notes: its rings, references and the notes chains pass through")
                    .on_click(cx.listener(|this, _, _, cx| {
                        let q = {
                            let (host, config) = (this.host.clone(), &this.config);
                            let Some(vault) = host.vault(cx) else { return };
                            browse::to_query(
                                &browse::Ctx::new(&vault.notes, host.schema(cx), config),
                                &this.state,
                            )
                        };
                        this.host.hand(views::GRAPH, Handoff::Query(q), cx);
                    })),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(match out.results.len() {
                        1 => "1 note".to_string(),
                        n => format!("{n} notes"),
                    }),
            )
    }

    /// The name box, while a view is being renamed.
    pub(super) fn render_naming_row(&self, cx: &Context<Self>) -> Option<Div> {
        self.naming.as_ref()?;
        Some(
            h_flex()
                .gap_1()
                .px_2()
                .pb_1()
                .child(div().w(px(360.)).child(Input::new(&self.name).small()))
                .child(
                    Button::new("name-ok")
                        .small()
                        .label("Rename")
                        .on_click(cx.listener(|this, _, window, cx| this.finish_naming(window, cx))),
                )
                .child(
                    Button::new("name-cancel")
                        .ghost()
                        .small()
                        .label("Cancel")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.naming = None;
                            cx.notify();
                        })),
                ),
        )
    }

    /// The query bar: the whole state as a query. Typing there narrows the controls to match;
    /// a query that can't run says why, and the results stay those of the last one that did.
    pub(super) fn render_query_row(&self, out: &Output, cx: &Context<Self>) -> Option<Div> {
        let theme = cx.theme();
        let error = self
            .query_error
            .as_ref()
            .map(|(e, _)| e.clone())
            .or_else(|| out.errors.get("query").cloned());
        Some(
            v_flex()
                .gap_0p5()
                .px_2()
                .pb_1()
                .child(
                    h_flex()
                        .gap_2()
                        .child(div().text_xs().text_color(theme.muted_foreground).child("QUERY"))
                        .child(
                            div()
                                .flex_1()
                                .font_family("monospace")
                                .when(error.is_some(), |d| {
                                    d.border_1().border_color(theme.danger).rounded_md()
                                })
                                .child(Input::new(&self.query).small().cleanable(true)),
                        ),
                )
                .when_some(error, |d, e| {
                    d.child(
                        div()
                            .pl(px(46.))
                            .text_xs()
                            .text_color(theme.danger)
                            .child(format!("{e}. Showing the last query that ran.")),
                    )
                }),
        )
    }

    /// The filters read as a sentence; each field in it opens its options.
    pub(super) fn render_sentence(&self, out: &Output, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let mut sentence = h_flex().flex_wrap().px_2().py_1().text_sm();
        for (k, Part { text, field }) in out.sentence.iter().cloned().enumerate() {
            sentence = match field {
                Some(f) if !matches!(f.as_str(), "search" | "query") => sentence.child(
                    link_style(div().id(("part", k)).child(text), theme)
                        .on_click(cx.listener(move |this, _, _, cx| this.toggle_open(&f, cx))),
                ),
                _ => sentence.child(div().whitespace_nowrap().child(text.replace(' ', "\u{00a0}"))),
            };
        }
        sentence.child(
            div().pl_2().child(
                Button::new("add-filter")
                    .ghost()
                    .xsmall()
                    .label("+ narrow by…")
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_open("+fields", cx))),
            ),
        )
    }

    /// The open field's options: the dropdown the sentence, the chips and the table share.
    pub(super) fn render_options(&self, out: &Output, boxes: &Boxes, cx: &Context<Self>) -> Option<Div> {
        let f = self.open.clone()?;
        let theme = cx.theme();
        let caption = |t: String| div().text_xs().text_color(theme.muted_foreground).child(t);
        let mut strip = h_flex().flex_wrap().gap_1().px_2().pb_1();

        if f == "+fields" {
            strip = strip.child(caption("Narrow by".into()));
            for (k, c) in out.columns.iter().enumerate() {
                let field = c.field.clone();
                strip = strip.child(
                    chip(("addf", k), c.label.clone(), false, theme).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.open = Some(field.clone());
                            this.refresh(cx);
                        },
                    )),
                );
            }
            return Some(strip);
        }

        let traits = f == "traits";
        strip = strip.child(caption(if traits {
            "Showing".to_string()
        } else {
            browse::label(&f)
        }));
        if let Some(input) = boxes.input(&f, theme) {
            let number = self.kind(&f, cx) == Kind::Number;
            strip = strip.child(input.w(px(220.))).child(caption(
                if number {
                    ">25 · <25 · 20-30 · >20 <30 · commas mean any of"
                } else {
                    "commas mean any of"
                }
                .into(),
            ));
        } else {
            for (k, v) in self.open_options.iter().take(MAX_OPTIONS).enumerate() {
                let on = if traits {
                    self.state.traits.contains(v)
                } else {
                    self.state
                        .values(&f)
                        .iter()
                        .any(|x| browse::display(x).eq_ignore_ascii_case(v))
                };
                let text = if traits { browse::label(v) } else { v.clone() };
                let (field, value) = (f.clone(), v.clone());
                strip = strip.child(chip(("opt", k), text, on, theme).on_click(cx.listener(
                    move |this, _, _, cx| {
                        if field == "traits" {
                            if on {
                                this.state.traits.retain(|t| t != &value);
                            } else {
                                this.state.traits.push(value.clone());
                            }
                        } else {
                            this.state.toggle(&field, &value);
                        }
                        this.refresh(cx);
                    },
                )));
            }
            if self.open_options.len() > MAX_OPTIONS {
                strip = strip.child(caption("…type in Search to find more".into()));
            }
        }
        let clear = f.clone();
        Some(
            strip
                .child(
                    Button::new("opt-done")
                        .ghost()
                        .xsmall()
                        .label("Done")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open = None;
                            cx.notify();
                        })),
                )
                .when(!traits, |s| {
                    s.child(Button::new("opt-clear").ghost().xsmall().label("Clear").on_click(
                        cx.listener(move |this, _, window, cx| this.clear_field(&clear, window, cx)),
                    ))
                }),
        )
    }

    /// Chips: what's on (× to remove), then a few values worth narrowing by. None when there are
    /// neither.
    pub(super) fn render_chips(&self, out: &Output, cx: &Context<Self>) -> Option<Div> {
        let theme = cx.theme();
        let mut chips = h_flex().flex_wrap().gap_1().px_2().pb_1();
        let mut any = false;
        for (fi, f) in self.state.filters.iter().enumerate() {
            // A number or text filter is one typed value, so it is one chip.
            let typed = matches!(self.kind(&f.field, cx), Kind::Number | Kind::Text);
            let vals: Vec<String> = if typed {
                vec![f.values.join(", ")]
            } else {
                f.values.clone()
            };
            for (vi, v) in vals.into_iter().enumerate() {
                any = true;
                let text = format!("{}: {}  ×", browse::label(&f.field), browse::display(&v));
                let (field, value) = (f.field.clone(), v);
                chips = chips.child(
                    chip(("on", fi * 1000 + vi), text, true, theme).on_click(cx.listener(
                        move |this, _, window, cx| {
                            if typed {
                                this.clear_field(&field, window, cx);
                            } else {
                                this.state.remove(&field, Some(&value));
                                this.refresh(cx);
                            }
                        },
                    )),
                );
            }
        }
        for (fi, (field, vals)) in out.chips.iter().enumerate() {
            any = true;
            chips = chips.child(
                div()
                    .pl_1()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(browse::label(field)),
            );
            for (vi, v) in vals.iter().enumerate() {
                let (field, value) = (field.clone(), v.clone());
                chips = chips.child(chip(("sug", fi * 1000 + vi), v.clone(), false, theme).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.state.add(&field, &value);
                        this.refresh(cx);
                    }),
                ));
            }
        }
        any.then_some(chips)
    }
}
