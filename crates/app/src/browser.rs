//! Bottom panel: the content browser. Pick a way in (a trait), narrow by clicking words, and see
//! the notes as tiles or a table. The sentence, the chips and the table's column filters all edit
//! one filter state (`lorewright_core::browse::State`), and every state can be saved as a view.

use std::collections::HashMap;
use std::path::PathBuf;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_core::browse::{self, Kind, Mode, Output, Part, State};

use crate::state::{Lore, LoreEvent};

mod details;
mod results;
mod views;

const NAME_W: f32 = 220.;
const COL_W: f32 = 150.;
const TILE_W: f32 = 132.;

/// What the name box is being used for.
enum Naming {
    Rename(usize),
}

pub struct ContentBrowser {
    focus_handle: FocusHandle,
    lore: Entity<Lore>,
    state: State,
    out: Option<Output>,
    /// The field whose options are open (from the sentence or a column's filter button).
    open: Option<String>,
    open_options: Vec<String>,
    /// The note shown in Details.
    selected: Option<usize>,
    search: Entity<InputState>,
    query: Entity<InputState>,
    show_query: bool,
    name: Entity<InputState>,
    naming: Option<Naming>,
    /// Range or contains boxes, one per number or text field.
    boxes: HashMap<String, (Entity<InputState>, Subscription)>,
    thumbs: HashMap<usize, Option<PathBuf>>,
    /// Tiles that fit on one grid row, measured from the results box.
    per_row: std::rc::Rc<std::cell::Cell<usize>>,
    scroll: UniformListScrollHandle,
    /// The state the results were last drawn for.
    shown_state: Option<State>,
    _subs: Vec<Subscription>,
}

impl ContentBrowser {
    pub fn new(lore: Entity<Lore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search names…"));
        let query =
            cx.new(|cx| InputState::new(window, cx).placeholder("Add a query: character && age > 16"));
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Name this view"));
        let subs = vec![
            cx.subscribe_in(&lore, window, |this: &mut Self, _, ev: &LoreEvent, window, cx| {
                match ev {
                    LoreEvent::VaultOpened => {
                        this.state = State::default();
                        this.selected = None;
                        this.thumbs.clear();
                        this.boxes.clear();
                        this.refresh(cx);
                    }
                    LoreEvent::Reloaded => {
                        this.thumbs.clear();
                        this.refresh(cx)
                    }
                    LoreEvent::QueryChosen(k) => this.load_view(*k, window, cx),
                    _ => {}
                }
                cx.notify();
            }),
            cx.subscribe(&query, |this: &mut Self, s, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    this.state.query = s.read(cx).value().to_string();
                    this.refresh(cx);
                }
            }),
            cx.subscribe(&search, |this: &mut Self, s, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    this.state.search = s.read(cx).value().to_string();
                    this.refresh(cx);
                }
            }),
            cx.subscribe_in(
                &name,
                window,
                |this: &mut Self, _, ev: &InputEvent, window, cx| {
                    if matches!(ev, InputEvent::PressEnter { .. }) {
                        this.finish_naming(window, cx);
                    }
                },
            ),
        ];
        let mut b = ContentBrowser {
            focus_handle: cx.focus_handle(),
            lore,
            state: State::default(),
            out: None,
            open: None,
            open_options: Vec::new(),
            selected: None,
            search,
            query,
            show_query: false,
            name,
            naming: None,
            boxes: HashMap::new(),
            thumbs: HashMap::new(),
            per_row: std::rc::Rc::new(std::cell::Cell::new(6)),
            scroll: UniformListScrollHandle::new(),
            shown_state: None,
            _subs: subs,
        };
        b.refresh(cx);
        b
    }

    /// Re-run the engine for the current state.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let lore = self.lore.read(cx);
        let Some(vault) = lore.vault.as_ref() else {
            self.out = None;
            return;
        };
        let ctx = browse::Ctx::new(&vault.notes, lore.schema.as_ref(), &lore.browse);
        self.out = Some(browse::run(&ctx, &self.state));
        // New filters start the results at the top; a reload after a save keeps the place.
        if self.shown_state.as_ref() != Some(&self.state) {
            self.scroll.scroll_to_item(0, ScrollStrategy::Top);
            self.shown_state = Some(self.state.clone());
        }
        self.open_options = match self.open.as_deref() {
            None | Some("search") | Some("query") => Vec::new(),
            Some("traits") => {
                let mut t: Vec<String> = vault
                    .notes
                    .iter()
                    .flat_map(|n| n.components.iter().cloned())
                    .collect();
                t.sort();
                t.dedup();
                t
            }
            Some(f) => browse::options(&ctx, &self.state, f),
        };
        cx.notify();
    }

    fn kind(&self, field: &str, cx: &App) -> Kind {
        self.out
            .as_ref()
            .and_then(|o| o.columns.iter().find(|c| c.field == field).map(|c| c.kind))
            .unwrap_or_else(|| {
                let lore = self.lore.read(cx);
                lore.vault
                    .as_ref()
                    .map(|v| {
                        browse::Ctx::new(&v.notes, lore.schema.as_ref(), &lore.browse)
                            .kind(&self.state, field)
                    })
                    .unwrap_or(Kind::Text)
            })
    }

    fn set_state(&mut self, state: State, window: &mut Window, cx: &mut Context<Self>) {
        self.state = state;
        let (s, q) = (self.state.search.clone(), self.state.query.clone());
        self.search.update(cx, |i, cx| i.set_value(s, window, cx));
        self.query.update(cx, |i, cx| i.set_value(q, window, cx));
        self.show_query = !self.state.query.is_empty();
        let fields: Vec<String> = self.boxes.keys().cloned().collect();
        for f in fields {
            let v = self.state.values(&f).join(", ");
            if let Some((b, _)) = self.boxes.get(&f) {
                b.update(cx, |i, cx| i.set_value(v, window, cx));
            }
        }
        self.refresh(cx);
    }

    fn toggle_open(&mut self, field: &str, cx: &mut Context<Self>) {
        self.open = if self.open.as_deref() == Some(field) {
            None
        } else {
            Some(field.to_string())
        };
        self.refresh(cx);
    }

    fn pick_trait(&mut self, t: Option<String>, cx: &mut Context<Self>) {
        self.state.traits = t.into_iter().collect();
        self.state.filters.clear();
        self.state.sort = None;
        self.boxes.clear();
        self.open = None;
        self.refresh(cx);
    }

    /// A range or contains box for a field, made on first use.
    fn field_box(&mut self, field: &str, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some((b, _)) = self.boxes.get(field) {
            return b.clone();
        }
        let number = self.kind(field, cx) == Kind::Number;
        let value = self.state.values(field).join(", ");
        let b = cx.new(|cx| {
            let mut s =
                InputState::new(window, cx).placeholder(if number { ">25, 20-30" } else { "contains…" });
            s.set_value(value, window, cx);
            s
        });
        let key = field.to_string();
        let sub = cx.subscribe(&b, move |this: &mut Self, s, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                let text = s.read(cx).value().to_string();
                let number = this.kind(&key, cx) == Kind::Number;
                // A range that doesn't parse leaves the last good filter in place.
                if number && !text.trim().is_empty() && browse::parse_ranges(&text).is_err() {
                    cx.notify();
                    return;
                }
                this.state.set(&key, &text);
                this.refresh(cx);
            }
        });
        self.boxes.insert(field.to_string(), (b.clone(), sub));
        b
    }

    fn box_error(&self, field: &str, cx: &App) -> bool {
        self.boxes.get(field).is_some_and(|(b, _)| {
            let t = b.read(cx).value();
            !t.trim().is_empty() && browse::parse_ranges(&t).is_err()
        })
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
}

impl Panel for ContentBrowser {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Content Browser"
    }
}

/// Words that open something: the sentence's fields and the details' values.
fn link_style(d: Stateful<Div>, theme: &gpui_kit::component::Theme) -> Stateful<Div> {
    let c = theme.primary;
    d.text_color(c)
        .cursor_pointer()
        .border_b_1()
        .border_color(c.opacity(0.4))
        .hover(move |d| d.border_color(c))
}

fn chip(
    id: impl Into<ElementId>,
    text: String,
    on: bool,
    theme: &gpui_kit::component::Theme,
) -> Stateful<Div> {
    div()
        .id(id)
        .px_2()
        .py_0p5()
        .rounded_full()
        .border_1()
        .text_xs()
        .cursor_pointer()
        .when(on, |d| {
            d.bg(theme.accent)
                .text_color(theme.accent_foreground)
                .border_color(theme.accent)
        })
        .when(!on, |d| {
            d.border_color(theme.border)
                .hover(|d| d.bg(theme.secondary_hover))
        })
        .child(text)
}

impl Render for ContentBrowser {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.lore.read(cx).vault.is_none() {
            return div().size_full().p_3().child("No vault open.");
        }
        if self.out.is_none() {
            self.refresh(cx);
        }
        let Some(out) = self.out.clone() else {
            return div().size_full().p_3().child("No vault open.");
        };
        // Boxes for the table's number and text columns, and for an open number/text field.
        let mut box_fields: Vec<String> = if self.state.mode == Mode::Table {
            out.columns
                .iter()
                .filter(|c| matches!(c.kind, Kind::Number | Kind::Text))
                .map(|c| c.field.clone())
                .collect()
        } else {
            Vec::new()
        };
        if let Some(f) = self.open.clone()
            && !matches!(f.as_str(), "traits" | "search" | "query")
            && matches!(self.kind(&f, cx), Kind::Number | Kind::Text)
        {
            box_fields.push(f);
        }
        let boxes: HashMap<String, Entity<InputState>> = box_fields
            .iter()
            .map(|f| (f.clone(), self.field_box(f, window, cx)))
            .collect();
        let tiles = self.state.mode == Mode::Grid;
        let box_err: HashMap<String, bool> =
            boxes.keys().map(|f| (f.clone(), self.box_error(f, cx))).collect();

        let left = self.render_left(cx);
        let details = self.render_details(cx);

        let lore = self.lore.read(cx);
        let vault = lore.vault.as_ref().unwrap();
        let theme = cx.theme().clone();

        // ---- centre: toolbar, sentence, options, chips, results ----
        let toolbar = h_flex()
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
                Button::new("show-query")
                    .ghost()
                    .small()
                    .label(if self.show_query {
                        "Hide query"
                    } else {
                        "Show as query"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_query = !this.show_query;
                        cx.notify();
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
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(format!("{} notes", out.results.len())),
            );

        let link_style = |d: Stateful<Div>| link_style(d, &theme);
        let mut sentence = h_flex().flex_wrap().px_2().py_1().text_sm();
        for (k, Part { text, field }) in out.sentence.iter().cloned().enumerate() {
            sentence = match field {
                Some(f) if !matches!(f.as_str(), "search" | "query") => sentence.child(
                    link_style(div().id(("part", k)).child(text))
                        .on_click(cx.listener(move |this, _, _, cx| this.toggle_open(&f, cx))),
                ),
                _ => sentence.child(div().whitespace_nowrap().child(text.replace(' ', "\u{00a0}"))),
            };
        }
        let more = Button::new("add-filter")
            .ghost()
            .xsmall()
            .label("+ narrow by…")
            .on_click(cx.listener(|this, _, _, cx| this.toggle_open("+fields", cx)));
        let sentence = sentence.child(div().pl_2().child(more));

        // The open field's options: the dropdown the sentence, the chips and the table share.
        let options =
            self.open.clone().map(|f| {
                let mut strip = h_flex().flex_wrap().gap_1().px_2().pb_1();
                if f == "+fields" {
                    strip = strip.child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("Narrow by"),
                    );
                    for (k, c) in out.columns.iter().enumerate() {
                        let field = c.field.clone();
                        strip = strip.child(chip(("addf", k), c.label.clone(), false, &theme).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.open = Some(field.clone());
                                this.refresh(cx);
                            }),
                        ));
                    }
                    return strip;
                }
                let label = if f == "traits" {
                    "Showing".to_string()
                } else {
                    browse::label(&f)
                };
                strip = strip.child(div().text_xs().text_color(theme.muted_foreground).child(label));
                if let Some(b) = boxes.get(&f) {
                    let number = self
                        .out
                        .as_ref()
                        .and_then(|o| o.columns.iter().find(|c| c.field == f))
                        .map(|c| c.kind)
                        == Some(Kind::Number);
                    strip = strip
                        .child(
                            div()
                                .w(px(220.))
                                .when(box_err.get(&f).copied().unwrap_or(false), |d| {
                                    d.border_1().border_color(theme.danger).rounded_md()
                                })
                                .child(Input::new(b).xsmall().cleanable(true)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(if number {
                                    ">25 · <25 · 20-30 · >20 <30 · commas mean any of"
                                } else {
                                    "commas mean any of"
                                }),
                        );
                } else {
                    for (k, v) in self.open_options.iter().take(60).enumerate() {
                        let on = if f == "traits" {
                            self.state.traits.contains(v)
                        } else {
                            self.state
                                .values(&f)
                                .iter()
                                .any(|x| browse::display(x).eq_ignore_ascii_case(v))
                        };
                        let (field, value) = (f.clone(), v.clone());
                        let text = if f == "traits" {
                            browse::label(v)
                        } else {
                            v.clone()
                        };
                        strip = strip.child(chip(("opt", k), text, on, &theme).on_click(cx.listener(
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
                    if self.open_options.len() > 60 {
                        strip = strip.child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child("…type in Search to find more"),
                        );
                    }
                }
                let clear = f.clone();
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
                    .when(f != "traits", |s| {
                        s.child(Button::new("opt-clear").ghost().xsmall().label("Clear").on_click(
                            cx.listener(move |this, _, window, cx| {
                                this.state.remove(&clear, None);
                                if let Some((b, _)) = this.boxes.get(&clear) {
                                    b.update(cx, |i, cx| i.set_value("", window, cx));
                                }
                                this.refresh(cx);
                            }),
                        ))
                    })
            });

        // Chips: what's on (× to remove), then a few values worth narrowing by.
        let mut chips = h_flex().flex_wrap().gap_1().px_2().pb_1();
        let mut any_chip = false;
        for (fi, f) in self.state.filters.iter().enumerate() {
            let number = matches!(self.kind(&f.field, cx), Kind::Number | Kind::Text);
            let vals: Vec<String> = if number {
                vec![f.values.join(", ")]
            } else {
                f.values.clone()
            };
            for (vi, v) in vals.into_iter().enumerate() {
                any_chip = true;
                let (field, value) = (f.field.clone(), v.clone());
                let text = format!("{}: {}  ×", browse::label(&f.field), browse::display(&v));
                chips = chips.child(
                    chip(("on", fi * 1000 + vi), text, true, &theme).on_click(cx.listener(
                        move |this, _, window, cx| {
                            if number {
                                this.state.remove(&field, None);
                                if let Some((b, _)) = this.boxes.get(&field) {
                                    b.update(cx, |i, cx| i.set_value("", window, cx));
                                }
                            } else {
                                this.state.remove(&field, Some(&value));
                            }
                            this.refresh(cx);
                        },
                    )),
                );
            }
        }
        for (fi, (field, vals)) in out.chips.iter().enumerate() {
            any_chip = true;
            chips = chips.child(
                div()
                    .pl_1()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(browse::label(field)),
            );
            for (vi, v) in vals.iter().enumerate() {
                let (field, value) = (field.clone(), v.clone());
                chips = chips.child(chip(("sug", fi * 1000 + vi), v.clone(), false, &theme).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.state.add(&field, &value);
                        this.refresh(cx);
                    }),
                ));
            }
        }

        let query_row = self.show_query.then(|| {
            let q = browse::to_query(
                &browse::Ctx::new(&vault.notes, lore.schema.as_ref(), &lore.browse),
                &self.state,
            );
            v_flex()
                .gap_1()
                .px_2()
                .pb_1()
                .child(
                    div()
                        .text_xs()
                        .font_family("monospace")
                        .text_color(theme.muted_foreground)
                        .child(if q.is_empty() {
                            "(every note)".to_string()
                        } else {
                            q
                        }),
                )
                .child(Input::new(&self.query).small().cleanable(true))
                .when_some(out.errors.get("query").cloned(), |d, e| {
                    d.child(div().text_xs().text_color(theme.danger).child(e))
                })
        });

        let naming_row = self.naming.as_ref().map(|_| {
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
                )
        });

        // Results.
        // Measures the results box so the grid knows how many tiles fit on a row.
        let per_row = self.per_row.clone();
        let width_probe = canvas(
            move |bounds, window, _| {
                let per = ((f32::from(bounds.size.width) - 16. + 8.) / (TILE_W + 8.))
                    .floor()
                    .max(1.) as usize;
                if per_row.replace(per) != per {
                    window.refresh();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        let mut header = None;
        let count = out.results.len();
        let rows = if tiles {
            // Rows of tiles, drawn only as they scroll into view: no cap however many notes match.
            let per = self.per_row.get().max(1);
            uniform_list(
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
            .into_any_element()
        } else {
            // Sticky header and filter row: they sit above the scroll box.
            let sort = out.sort.clone();
            let arrow = |field: &str| {
                if sort.field == field {
                    if sort.desc { " ▾" } else { " ▴" }
                } else {
                    ""
                }
            };
            let mut head = h_flex()
                .px_2()
                .py_0p5()
                .text_xs()
                .text_color(theme.muted_foreground)
                .border_b_1()
                .border_color(theme.border)
                .child(
                    div()
                        .id("h-name")
                        .w(px(NAME_W))
                        .flex_shrink_0()
                        .cursor_pointer()
                        .child(format!("Name{}", arrow("name")))
                        .on_click(cx.listener({
                            let sort = sort.clone();
                            move |this, _, _, cx| {
                                this.state.sort_by("name", &sort);
                                this.refresh(cx);
                            }
                        })),
                );
            let mut filt = h_flex()
                .px_2()
                .py_0p5()
                .gap_0()
                .border_b_1()
                .border_color(theme.border)
                .child(div().w(px(NAME_W)).flex_shrink_0());
            for (k, c) in out.columns.iter().enumerate() {
                let f = c.field.clone();
                let sort_c = sort.clone();
                head = head.child(
                    div()
                        .id(("h", k))
                        .w(px(COL_W))
                        .flex_shrink_0()
                        .truncate()
                        .cursor_pointer()
                        .child(format!("{}{}", c.label, arrow(&c.field)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.sort_by(&f, &sort_c);
                            this.refresh(cx);
                        })),
                );
                let cell = match boxes.get(&c.field) {
                    Some(b) => div()
                        .when(box_err.get(&c.field).copied().unwrap_or(false), |d| {
                            d.border_1().border_color(theme.danger).rounded_md()
                        })
                        .child(Input::new(b).xsmall().cleanable(true))
                        .into_any_element(),
                    None => {
                        let n = self.state.values(&c.field).len();
                        let f = c.field.clone();
                        Button::new(("hf", k))
                            .ghost()
                            .xsmall()
                            .label(match n {
                                0 => "Any ▾".to_string(),
                                1 => format!("{} ▾", browse::display(&self.state.values(&c.field)[0])),
                                n => format!("{n} chosen ▾"),
                            })
                            .on_click(cx.listener(move |this, _, _, cx| this.toggle_open(&f, cx)))
                            .into_any_element()
                    }
                };
                filt = filt.child(div().w(px(COL_W)).flex_shrink_0().pr_1().child(cell));
            }
            header = Some(v_flex().child(head).child(filt));
            uniform_list(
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
            .size_full()
            .into_any_element()
        };

        h_flex()
            .size_full()
            .items_start()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                // Keys typed into the search, query or range boxes stay theirs.
                if this.focus_handle.is_focused(window) {
                    this.on_key(e, cx);
                }
            }))
            .child(
                div()
                    .id("ways-in")
                    .w(px(190.))
                    .h_full()
                    .flex_shrink_0()
                    .overflow_y_scroll()
                    .p_1()
                    .border_r_1()
                    .border_color(theme.border)
                    .child(left),
            )
            .child(
                v_flex()
                    .flex_1()
                    .h_full()
                    .min_w_0()
                    // A wide table must not draw over the Details column.
                    .overflow_hidden()
                    .child(toolbar)
                    .children(naming_row)
                    .children(query_row)
                    .child(sentence)
                    .children(options)
                    .when(any_chip, |d| d.child(chips))
                    .children(header)
                    .child(
                        div()
                            .id("results")
                            .relative()
                            .flex_1()
                            .min_h_0()
                            .child(rows)
                            .child(width_probe),
                    ),
            )
            .when_some(details, |d, det| {
                d.child(
                    div()
                        .id("browse-details")
                        .w(px(260.))
                        .h_full()
                        .flex_shrink_0()
                        .overflow_y_scroll()
                        .border_l_1()
                        .border_color(theme.border)
                        .child(det),
                )
            })
    }
}
