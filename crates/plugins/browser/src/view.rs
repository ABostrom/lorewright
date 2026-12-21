//! Bottom panel: the content browser. Pick a trait, narrow by clicking words or type a query, and
//! see the notes as tiles or a table. The query bar, the sentence, the chips and the table's column
//! filters all edit one filter state (`lorewright_core::browse::State`): the bar always shows that
//! state as a query, and what is typed there is read back into the controls. Every state can be
//! saved as a view.

use std::collections::HashMap;
use std::path::PathBuf;

use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_core::browse::{self, Kind, Mode, Output, State};

use lorewright_plugin_ui::{Handoff, HostEvent, HostRef, MadeView, views as panels};

/// Make the panel, once, when the app starts.
pub fn make(host: HostRef, window: &mut Window, cx: &mut App) -> MadeView {
    MadeView::new(cx.new(|cx| ContentBrowser::new(host, window, cx)))
}

mod bar;
mod details;
mod menu;
mod results;
mod views;

const NAME_W: f32 = 220.;
/// Table columns share the width left after Name, within these bounds.
const COL_MIN: f32 = 130.;
const COL_MAX: f32 = 260.;
const TILE_W: f32 = 132.;

/// The range and contains boxes on screen this frame, and which hold a range that doesn't parse.
#[derive(Default)]
struct Boxes {
    inputs: HashMap<String, Entity<InputState>>,
    bad: HashMap<String, bool>,
}

impl Boxes {
    /// The box with a red edge when what's typed in it doesn't parse.
    fn input(&self, field: &str, theme: &gpui_kit::component::Theme) -> Option<Div> {
        let b = self.inputs.get(field)?;
        Some(
            div()
                .when(self.bad.get(field).copied().unwrap_or(false), |d| {
                    d.border_1().border_color(theme.danger).rounded_md()
                })
                .child(Input::new(b).xsmall().cleanable(true)),
        )
    }
}

/// What the name box is being used for.
enum Naming {
    Rename(usize),
}

pub struct ContentBrowser {
    focus_handle: FocusHandle,
    host: HostRef,
    /// The vault's content browser settings (`.lorewright/browse.toml`).
    config: browse::Config,
    state: State,
    out: Option<Output>,
    /// The field whose options are open (from the sentence or a column's filter button).
    open: Option<String>,
    open_options: Vec<String>,
    /// Tags among the notes the other filters leave, for the tag list.
    tags: Vec<String>,
    /// Left-column sections folded away by their heading.
    folded: std::collections::HashSet<&'static str>,
    /// The note shown in Details: the one clicked last, and where a Shift click's range starts.
    selected: Option<usize>,
    /// Every note picked (Ctrl click, Shift click, Ctrl A), by path so a reload keeps them.
    /// The right-click menu acts on all of them.
    picked: Vec<String>,
    /// `picked` as indices into the vault's notes, worked out again when either changes.
    picked_ix: std::collections::HashSet<usize>,
    /// The note right-clicked last, for the results' menu.
    menu_on: std::rc::Rc<std::cell::Cell<Option<usize>>>,
    search: Entity<InputState>,
    /// The query bar: the whole state as a query, and editable.
    query: Entity<InputState>,
    /// The query the bar was last given, so the bar is rewritten only when the state moves.
    bar_text: String,
    /// Why the typed query can't run, and the state it was typed over. The results stay those of
    /// the last query that ran.
    query_error: Option<(String, State)>,
    name: Entity<InputState>,
    naming: Option<Naming>,
    /// Range or contains boxes, one per number or text field.
    boxes: HashMap<String, (Entity<InputState>, Subscription)>,
    thumbs: HashMap<usize, Option<PathBuf>>,
    /// The results box's width, measured as it is drawn: how many tiles fit on a row, how wide a column is.
    width: std::rc::Rc<std::cell::Cell<f32>>,
    scroll: UniformListScrollHandle,
    /// The state the results were last drawn for.
    shown_state: Option<State>,
    /// A saved view or handed-over query waiting to be shown, taken up when the panel draws.
    incoming: Option<Incoming>,
    _subs: Vec<Subscription>,
}

/// The panel's name: saved layouts find it by this, and other views hand it queries by it.
pub const PANEL: &str = panels::CONTENT_BROWSER.0;

/// What another view asked the browser to show.
enum Incoming {
    View(usize),
    Query(String),
}

impl ContentBrowser {
    pub fn new(host: HostRef, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search names…"));
        let query = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Query: Character && house == [[House Medani]] && age > 16")
        });
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Name this view"));
        let me = cx.weak_entity();
        let subs = vec![
            host.subscribe(
                cx,
                Box::new(move |ev, cx| {
                    let _ = me.update(cx, |this: &mut Self, cx| {
                        match ev {
                            HostEvent::VaultOpened => {
                                this.config = this
                                    .host
                                    .root(cx)
                                    .map(|r| browse::Config::load(&r))
                                    .unwrap_or_default();
                                this.state = State::default();
                                this.selected = None;
                                this.picked.clear();
                                this.thumbs.clear();
                                this.boxes.clear();
                                this.refresh(cx);
                            }
                            HostEvent::Reloaded => {
                                this.thumbs.clear();
                                this.refresh(cx)
                            }
                            // A saved view chosen in the Outliner. Loading it sets the boxes,
                            // which needs the window: it happens when the panel next draws.
                            HostEvent::ViewChosen(k) => this.incoming = Some(Incoming::View(k)),
                            // "Show in browser" from another view: its query becomes ours.
                            HostEvent::QueryHandedOver => {
                                if let Some(Handoff::Query(q)) =
                                    this.host.clone().take(panels::CONTENT_BROWSER, cx)
                                {
                                    this.incoming = Some(Incoming::Query(q));
                                }
                            }
                            _ => {}
                        }
                        cx.notify();
                    });
                }),
            ),
            cx.subscribe_in(
                &query,
                window,
                |this: &mut Self, s, ev: &InputEvent, window, cx| {
                    if matches!(ev, InputEvent::Change) {
                        let text = s.read(cx).value().to_string();
                        this.typed_query(&text, window, cx);
                    }
                },
            ),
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
            config: host
                .root(cx)
                .map(|r| browse::Config::load(&r))
                .unwrap_or_default(),
            host,
            incoming: None,
            state: State::default(),
            out: None,
            open: None,
            open_options: Vec::new(),
            tags: Vec::new(),
            folded: Default::default(),
            selected: None,
            picked: Vec::new(),
            picked_ix: Default::default(),
            menu_on: Default::default(),
            search,
            query,
            bar_text: String::new(),
            query_error: None,
            name,
            naming: None,
            boxes: HashMap::new(),
            thumbs: HashMap::new(),
            width: std::rc::Rc::new(std::cell::Cell::new(900.)),
            scroll: UniformListScrollHandle::new(),
            shown_state: None,
            _subs: subs,
        };
        b.refresh(cx);
        b
    }

    /// Re-run the engine for the current state.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let (host, config) = (self.host.clone(), &self.config);
        let Some(vault) = host.vault(cx) else {
            self.out = None;
            return;
        };
        let ctx = browse::Ctx::new(&vault.notes, host.schema(cx), config);
        self.out = Some(browse::run(&ctx, &self.state));
        self.picked_ix = picked_ix(&vault.notes, &self.picked);
        // New filters start the results at the top; a reload after a save keeps the place.
        if self.shown_state.as_ref() != Some(&self.state) {
            self.scroll.scroll_to_item(0, ScrollStrategy::Top);
            self.shown_state = Some(self.state.clone());
        }
        let mut tags = browse::options(&ctx, &self.state, "tags");
        for t in self.state.values("tags") {
            if !tags.iter().any(|x| x.eq_ignore_ascii_case(&t)) {
                tags.push(t);
            }
        }
        tags.sort_by_key(|t| t.to_lowercase());
        self.tags = tags;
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
                let (host, config) = (self.host.clone(), &self.config);
                host.vault(cx)
                    .map(|v| browse::Ctx::new(&v.notes, host.schema(cx), config).kind(&self.state, field))
                    .unwrap_or(Kind::Text)
            })
    }

    /// A query as browser state: what the controls can hold goes into them, the rest stays a query.
    /// A query that doesn't parse is kept whole, so its error shows.
    pub(super) fn read_query(&self, q: &str, cx: &App) -> State {
        let base = State {
            mode: self.state.mode,
            ..State::default()
        };
        let (host, config) = (self.host.clone(), &self.config);
        host.vault(cx)
            .and_then(|v| {
                let ctx = browse::Ctx::new(&v.notes, host.schema(cx), config);
                browse::from_query(&ctx, &base, q).ok()
            })
            .unwrap_or_else(|| State {
                query: q.to_string(),
                ..base
            })
    }

    /// What was typed in the query bar: read back into the controls when it parses, else say why
    /// not and keep the results of the last query that ran.
    fn typed_query(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let read = {
            let (host, config) = (self.host.clone(), &self.config);
            let Some(vault) = host.vault(cx) else { return };
            let ctx = browse::Ctx::new(&vault.notes, host.schema(cx), config);
            browse::from_query(&ctx, &self.state, text)
        };
        self.bar_text = text.to_string();
        match read {
            Ok(state) => {
                self.query_error = None;
                self.apply_state(state, window, cx);
            }
            Err(e) => {
                self.query_error = Some((e, self.state.clone()));
                cx.notify();
            }
        }
    }

    /// Take a state into the controls without touching the query bar (which may be mid-typing).
    fn apply_state(&mut self, state: State, window: &mut Window, cx: &mut Context<Self>) {
        // A trait that came or went changes which fields there are.
        if state.traits != self.state.traits {
            self.boxes.clear();
            self.open = None;
        }
        self.state = state;
        let s = self.state.search.clone();
        if self.search.read(cx).value() != s {
            self.search.update(cx, |i, cx| i.set_value(s, window, cx));
        }
        let fields: Vec<String> = self.boxes.keys().cloned().collect();
        for f in fields {
            let v = self.state.values(&f).join(", ");
            if let Some((b, _)) = self.boxes.get(&f)
                && b.read(cx).value() != v
            {
                b.update(cx, |i, cx| i.set_value(v, window, cx));
            }
        }
        self.refresh(cx);
    }

    /// Show the state in the query bar, unless someone is typing there. A query that didn't parse
    /// stays until the controls move the state on.
    fn sync_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.query.read(cx).focus_handle(cx).is_focused(window) {
            return;
        }
        if let Some((_, at)) = &self.query_error {
            if *at == self.state {
                return;
            }
            self.query_error = None;
        }
        let q = self.query_text(cx);
        if q != self.bar_text {
            self.query.update(cx, |i, cx| i.set_value(q.clone(), window, cx));
            self.bar_text = q;
        }
    }

    fn set_state(&mut self, state: State, window: &mut Window, cx: &mut Context<Self>) {
        self.state = state;
        self.query_error = None;
        let s = self.state.search.clone();
        self.search.update(cx, |i, cx| i.set_value(s, window, cx));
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

    /// A trait from the list: a fresh start on that trait, as if `Settlement` were typed.
    pub(super) fn pick_trait(&mut self, t: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.boxes.clear();
        self.open = None;
        // A fresh start isn't an edit of the view that was loaded.
        self.host.edit_views(Box::new(|s| s.loaded = None), cx);
        let state = State {
            traits: t.into_iter().collect(),
            mode: self.state.mode,
            ..State::default()
        };
        self.set_state(state, window, cx);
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

    /// Take a number or text field's filter off and empty its box.
    fn clear_field(&mut self, field: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.state.remove(field, None);
        if let Some((b, _)) = self.boxes.get(field) {
            b.update(cx, |i, cx| i.set_value("", window, cx));
        }
        self.refresh(cx);
    }

    /// Tiles that fit on one grid row.
    fn per_row(&self) -> usize {
        ((self.width.get() - 16. + 8.) / (TILE_W + 8.)).floor().max(1.) as usize
    }

    /// How wide each table column is: the room left after Name, shared out.
    fn col_w(&self) -> f32 {
        let n = self.out.as_ref().map_or(0, |o| o.columns.len()).max(1) as f32;
        ((self.width.get() - 16. - NAME_W) / n).clamp(COL_MIN, COL_MAX)
    }

    /// The boxes this frame shows: the table's number and text columns, and an open number or
    /// text field's dropdown.
    fn boxes_for_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Boxes {
        let mut fields: Vec<String> = match (&self.out, self.state.mode) {
            (Some(out), Mode::Table) => out
                .columns
                .iter()
                .filter(|c| matches!(c.kind, Kind::Number | Kind::Text))
                .map(|c| c.field.clone())
                .collect(),
            _ => Vec::new(),
        };
        if let Some(f) = self.open.clone()
            && !matches!(f.as_str(), "traits" | "search" | "query" | "+fields")
            && matches!(self.kind(&f, cx), Kind::Number | Kind::Text)
        {
            fields.push(f);
        }
        let mut boxes = Boxes::default();
        for f in fields {
            let b = self.field_box(&f, window, cx);
            boxes.bad.insert(f.clone(), self.box_error(&f, cx));
            boxes.inputs.insert(f, b);
        }
        boxes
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
        PANEL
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

/// Paths as indices into `notes`; a path no longer there (deleted, renamed) is dropped.
fn picked_ix(notes: &[lorewright_core::Note], picked: &[String]) -> std::collections::HashSet<usize> {
    if picked.is_empty() {
        return Default::default();
    }
    let want: std::collections::HashSet<&str> = picked.iter().map(String::as_str).collect();
    notes
        .iter()
        .enumerate()
        .filter(|(_, n)| want.contains(n.rel.as_str()))
        .map(|(i, _)| i)
        .collect()
}

impl Render for ContentBrowser {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self.incoming.take() {
            Some(Incoming::View(k)) => self.load_view(k, window, cx),
            Some(Incoming::Query(q)) => {
                let state = self.read_query(&q, cx);
                self.set_state(state, window, cx);
            }
            None => {}
        }
        if self.host.vault(cx).is_none() {
            return div().size_full().p_3().child("No vault open.");
        }
        if self.out.is_none() {
            self.refresh(cx);
        }
        let Some(out) = self.out.clone() else {
            return div().size_full().p_3().child("No vault open.");
        };
        let boxes = self.boxes_for_frame(window, cx);
        self.sync_bar(window, cx);
        let theme = cx.theme().clone();

        let left = self.render_left(cx);
        let details = self.render_details(cx);
        let toolbar = self.render_toolbar(&out, cx);
        let naming_row = self.render_naming_row(cx);
        let query_row = self.render_query_row(&out, cx);
        let sentence = self.render_sentence(&out, cx);
        let options = self.render_options(&out, &boxes, cx);
        let chips = self.render_chips(&out, cx);
        let rows = self.render_results(&out, &boxes, cx);
        let menu = self.results_menu(cx);

        // Measures the results box: how many tiles fit on a row and how wide a column is.
        let width = self.width.clone();
        let width_probe = canvas(
            move |bounds, window, _| {
                let w = f32::from(bounds.size.width);
                if (width.replace(w) - w).abs() > 0.5 {
                    window.refresh();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();

        h_flex()
            .size_full()
            .items_start()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                // Keys typed into the search, query or range boxes stay theirs.
                if this.focus_handle.is_focused(window) {
                    this.on_key(e, window, cx);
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
                    .children(chips)
                    .child(
                        div()
                            .id("results")
                            .relative()
                            .flex_1()
                            .min_h_0()
                            .child(rows)
                            .child(width_probe)
                            .context_menu(menu),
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
