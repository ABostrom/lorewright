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
use lorewright_core::views::View;

use crate::state::{Lore, LoreEvent};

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

    // ---- saved views ----

    fn query_text(&self, cx: &App) -> String {
        let lore = self.lore.read(cx);
        lore.vault
            .as_ref()
            .map(|v| {
                let ctx = browse::Ctx::new(&v.notes, lore.schema.as_ref(), &lore.browse);
                browse::to_query(&ctx, &self.state)
            })
            .unwrap_or_default()
    }

    /// A name for the current view, read off the sentence: "Deceased characters of the Firebrand
    /// Empire".
    fn suggested_name(&self) -> String {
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
    fn save_view(&mut self, cx: &mut Context<Self>) {
        let view = View {
            name: self.suggested_name(),
            query: self.query_text(cx),
            state: Some(self.saved_state()),
        };
        self.lore.update(cx, |l, cx| l.add_view(view, cx));
        cx.notify();
    }

    /// The state as it is kept in a view: which note is selected or which dropdown is open don't
    /// belong to it.
    fn saved_state(&self) -> State {
        self.state.clone()
    }

    /// Whether the browser has moved away from the view it loaded.
    fn view_changed(&self, cx: &App) -> bool {
        let lore = self.lore.read(cx);
        lore.loaded()
            .and_then(|k| lore.queries.get(k))
            .is_some_and(|v| match &v.state {
                Some(s) => s != &self.state,
                None => v.query != self.state.query,
            })
    }

    fn start_rename(&mut self, k: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = self.lore.read(cx).queries.get(k).map(|v| v.name.clone()) else {
            return;
        };
        self.name.update(cx, |i, cx| i.set_value(text, window, cx));
        self.name.update(cx, |i, cx| i.focus(window, cx));
        self.naming = Some(Naming::Rename(k));
        cx.notify();
    }

    fn finish_naming(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(Naming::Rename(k)) = self.naming.take() else {
            return;
        };
        let name = self.name.read(cx).value().to_string();
        self.lore.update(cx, |l, cx| l.rename_view(k, &name, cx));
        cx.notify();
    }

    fn load_view(&mut self, k: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(v) = self.lore.read(cx).queries.get(k).cloned() else {
            return;
        };
        self.lore.update(cx, |l, _| l.loaded_view = Some(v.name.clone()));
        self.boxes.clear();
        self.open = None;
        self.naming = None;
        let state = v.state.unwrap_or_else(|| State {
            query: v.query.clone(),
            ..State::default()
        });
        self.set_state(state, window, cx);
    }

    fn update_view(&mut self, k: usize, cx: &mut Context<Self>) {
        let query = self.query_text(cx);
        let state = self.saved_state();
        self.lore.update(cx, |l, cx| l.update_view(k, query, state, cx));
        cx.notify();
    }

    fn clone_view(&mut self, k: usize, cx: &mut Context<Self>) {
        self.lore.update(cx, |l, cx| l.clone_view(k, cx));
        cx.notify();
    }

    fn delete_view(&mut self, k: usize, cx: &mut Context<Self>) {
        self.naming = None;
        self.lore.update(cx, |l, cx| l.delete_view(k, cx));
        cx.notify();
    }

    fn undo_delete(&mut self, cx: &mut Context<Self>) {
        self.lore.update(cx, |l, cx| l.undo_delete_view(cx));
        cx.notify();
    }

    // ---- results ----

    /// Click selects (Details shows it); double-click opens the note.
    fn pick(&mut self, i: usize, e: &ClickEvent, cx: &mut Context<Self>) {
        if e.click_count() >= 2 {
            self.lore.update(cx, |l, cx| l.open_note(i, cx));
        } else {
            self.selected = Some(i);
            cx.notify();
        }
    }

    fn render_tile(&mut self, i: usize, cx: &mut Context<Self>) -> AnyElement {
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
            .on_click(cx.listener(move |this, e, _, cx| this.pick(i, e, cx)))
            .into_any_element()
    }

    fn render_row(&mut self, i: usize, cx: &mut Context<Self>) -> AnyElement {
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
        row.on_click(cx.listener(move |this, e, _, cx| this.pick(i, e, cx)))
            .into_any_element()
    }

    // ---- pictures and details ----

    fn thumb(&mut self, i: usize, cx: &App) -> Option<PathBuf> {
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
        let selected_pic = self.selected.and_then(|i| self.thumb(i, cx));
        let box_err: HashMap<String, bool> =
            boxes.keys().map(|f| (f.clone(), self.box_error(f, cx))).collect();
        let changed = self.view_changed(cx);

        let lore = self.lore.read(cx);
        let loaded = lore.loaded();
        let vault = lore.vault.as_ref().unwrap();
        let theme = cx.theme().clone();

        // ---- left: ways in and saved views ----
        let mut traits: Vec<String> = vault
            .notes
            .iter()
            .flat_map(|n| n.components.iter().cloned())
            .collect();
        traits.sort();
        traits.dedup();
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
        let heading = |t: &str| {
            div()
                .px_2()
                .pt_2()
                .pb_0p5()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(t.to_string())
        };
        let mut left = v_flex().gap_0p5().child(heading("WAYS IN")).child(
            way(
                ElementId::from(SharedString::from("way-all")),
                "All notes".into(),
                self.state.traits.is_empty(),
            )
            .on_click(cx.listener(|this, _, _, cx| this.pick_trait(None, cx))),
        );
        for t in traits {
            let on = self.state.traits.len() == 1 && self.state.traits[0] == t;
            let key = t.clone();
            left = left.child(
                way(
                    ElementId::from(SharedString::from(format!("way-{t}"))),
                    browse::label(&t),
                    on,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.pick_trait(Some(key.clone()), cx))),
            );
        }
        left = left.child(heading("SAVED VIEWS"));
        if lore.queries.is_empty() {
            left = left.child(
                div()
                    .px_2()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child("None yet. Narrow, then Save view."),
            );
        }
        for (k, v) in lore.queries.iter().enumerate() {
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
            left = left.child(row);
        }
        if let Some((_, v)) = &lore.deleted_view {
            left = left.child(
                Button::new("undo-delete")
                    .ghost()
                    .xsmall()
                    .label(format!("Undo delete of “{}”", v.name))
                    .on_click(cx.listener(|this, _, _, cx| this.undo_delete(cx))),
            );
        }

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

        let link_style = |d: Stateful<Div>| {
            d.text_color(theme.primary)
                .cursor_pointer()
                .border_b_1()
                .border_color(theme.primary.opacity(0.4))
                .hover(|d| d.border_color(theme.primary))
        };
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

        // ---- right: details and more like this ----
        let details = self.selected.filter(|&i| i < vault.notes.len()).map(|i| {
            let n = &vault.notes[i];
            let bcx = browse::Ctx::new(&vault.notes, lore.schema.as_ref(), &lore.browse);
            let like = browse::more_like(&bcx, i, 8);
            let mut d = v_flex().gap_1().p_2();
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
                        line = line.child(link_style(div().id(("dv", k * 100 + vi)).child(v)).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.state.add(&field, &value);
                                this.refresh(cx);
                            }),
                        ));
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
            d = d.child(Button::new("open-note").small().label("Open note").on_click(
                cx.listener(move |this, _, _, cx| this.lore.update(cx, |l, cx| l.open_note(i, cx))),
            ));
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
                            .on_click(cx.listener(move |this, e, _, cx| this.pick(j, e, cx))),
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
        });

        h_flex()
            .size_full()
            .items_start()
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
