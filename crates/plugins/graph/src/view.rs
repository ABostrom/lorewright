//! The Graph panel: three ways of following links to find things.
//!
//! - **Around**: the notes round the current one, gathered by trait so the picture reads as "its
//!   people, its places, its events". Click a note to walk to it; the graph re-centres. Traits can
//!   be hidden, and a second ring shows the notes one step further out. Links made through a
//!   frontmatter field are solid and say which field on hover; a note only mentioned in the text
//!   is dashed. A head on a line shows which way it points when only one side links.
//! - **References**: every note that links here (or that this note links to), by field, with the
//!   sentence that mentions it; one to three steps back, to follow chains of references.
//! - **Chains**: the ways the current note and another are linked, shortest first, round the
//!   notes that link to everything. Walking along a chain keeps the other end, so the chains
//!   shorten as you go.
//!
//! The Narrow box (a query, or a saved view from its menu) hides what doesn't match: in Around
//! and References the notes, in Chains the notes a chain may pass through. The content browser's
//! "Show in graph" fills it.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_core::Vault;
use lorewright_core::query;
use lorewright_plugin_ui::{Handoff, HostEvent, HostRef, MadeView, views};

use crate::walk::{self, Hop, Walk};
use crate::{BODY, Links, first_trait};

/// The panel's name in the dock, for handing it a query.
pub const PANEL: &str = views::GRAPH.0;
/// The most notes drawn in the outer ring, so a hub note stays readable.
const OUTER_MAX: usize = 80;
/// Below this many pixels between neighbours, a ring's names show only on hover.
const LABEL_ROOM: f32 = 15.;
/// A panel narrower than this puts the legend above the graph instead of beside it.
const NARROW: f32 = 520.;
/// Show which field links the inner ring without hovering, when there are this few of them.
const FIELD_LABELS_UPTO: usize = 12;
/// The most chains listed.
const CHAINS: usize = 8;
/// The longest chain looked for.
const CHAIN_LEN: usize = 6;

/// Makes the panel for the app.
pub fn make(host: HostRef, window: &mut Window, cx: &mut App) -> MadeView {
    MadeView::new(cx.new(|cx| GraphView::new(host, window, cx)))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Around,
    Refs,
    Chains,
}

pub struct GraphView {
    focus_handle: FocusHandle,
    host: HostRef,
    links: Links,
    /// The vault changed since `links` was worked out: redo it at the next draw (not while the
    /// panel is hidden).
    stale: bool,
    tab: Tab,
    depth: u8,
    hidden: BTreeSet<String>,
    hovered: Option<usize>,
    /// The drawing area's size at the last paint, so the next render fits it.
    size: Rc<Cell<Size<Pixels>>>,
    /// The whole panel's width at the last paint: a narrow panel puts the legend on top.
    width: Rc<Cell<f32>>,
    /// The Narrow box: a query.
    narrow: Entity<InputState>,
    narrow_text: String,
    /// Which notes match the Narrow box, by index; `None` when it is empty or doesn't parse.
    keep: Option<Vec<bool>>,
    keep_dirty: bool,
    narrow_error: Option<String>,
    /// A query another view handed over, to put in the Narrow box at the next draw.
    incoming: Option<String>,
    /// References: the notes linking here, or the notes this one links to.
    refs_out: bool,
    /// References: how many steps back to follow.
    ref_depth: usize,
    /// Chains: the other end, by name (so it survives the vault being read again).
    target: Option<String>,
    pick: Entity<InputState>,
    /// What the Chain box held when a name was picked from it: its suggestions stay hidden until
    /// it changes.
    picked_from: String,
    fields_only: bool,
    through_hubs: bool,
    _subs: Vec<Subscription>,
}

impl GraphView {
    pub fn new(host: HostRef, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let me = cx.weak_entity();
        let mut subs = vec![host.subscribe(
            cx,
            Box::new(move |ev, cx| {
                let _ = me.update(cx, |this, cx| {
                    if ev.vault_changed() {
                        this.stale = true;
                        this.keep_dirty = true;
                    }
                    if ev == HostEvent::QueryHandedOver
                        && let Some(Handoff::Query(q)) = this.host.clone().take(views::GRAPH, cx)
                    {
                        this.incoming = Some(q);
                    }
                    this.hovered = None;
                    cx.notify()
                });
            }),
        )];
        let narrow = cx
            .new(|cx| InputState::new(window, cx).placeholder("Narrow: a query, e.g. character || faction"));
        subs.push(cx.subscribe(&narrow, |this: &mut Self, s, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                this.narrow_text = s.read(cx).value().to_string();
                this.keep_dirty = true;
                cx.notify();
            }
        }));
        let pick = cx.new(|cx| InputState::new(window, cx).placeholder("Chain to… type a name"));
        subs.push(cx.subscribe(&pick, |this: &mut Self, _, ev: &InputEvent, cx| {
            if let InputEvent::PressEnter { .. } = ev {
                this.pick_first(cx);
            }
            cx.notify();
        }));
        let links = host.vault(cx).map(Links::of).unwrap_or_default();
        GraphView {
            focus_handle: cx.focus_handle(),
            host,
            links,
            stale: false,
            tab: Tab::Around,
            depth: 1,
            hidden: BTreeSet::new(),
            hovered: None,
            size: Rc::new(Cell::new(size(px(800.), px(600.)))),
            width: Rc::new(Cell::new(1000.)),
            narrow,
            narrow_text: String::new(),
            keep: None,
            keep_dirty: false,
            narrow_error: None,
            incoming: None,
            refs_out: false,
            ref_depth: 1,
            target: None,
            pick,
            picked_from: String::new(),
            fields_only: false,
            through_hubs: false,
            _subs: subs,
        }
    }
}

impl EventEmitter<PanelEvent> for GraphView {}

impl Focusable for GraphView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BasePanel for GraphView {
    fn panel_name(&self) -> &'static str {
        PANEL
    }
}

impl Panel for GraphView {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Graph"
    }
}

struct Node {
    i: usize,
    /// Pixels from the drawing area's top left.
    at: (f32, f32),
    ring: u8,
    parent: Option<usize>,
    /// Name shown without hovering.
    label: bool,
}

/// A line to draw.
struct Edge {
    a: (f32, f32),
    b: (f32, f32),
    /// Through a frontmatter field (solid) or a mention in the text (dashed).
    typed: bool,
    inner: bool,
    lit: bool,
    dim: bool,
    /// A head pointing at `b` (`Some(true)`) or at `a` (`Some(false)`); none when both link.
    arrow: Option<bool>,
}

impl Render for GraphView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(q) = self.incoming.take() {
            self.narrow_text = q.clone();
            self.keep_dirty = true;
            self.narrow.update(cx, |s, cx| s.set_value(q, window, cx));
        }
        let theme = cx.theme().clone();
        let host = self.host.clone();
        let (Some(v), Some(c)) = (host.vault(cx), host.current(cx)) else {
            return div()
                .size_full()
                .p_3()
                .text_sm()
                .text_color(theme.muted_foreground)
                .child("Open a note to see what it connects to.")
                .into_any_element();
        };
        if self.stale || self.links.adj.len() != v.notes.len() {
            self.stale = false;
            self.links = Links::of(v);
        }
        if self.keep_dirty || self.keep.as_ref().is_some_and(|k| k.len() != v.notes.len()) {
            self.keep_dirty = false;
            let text = self.narrow_text.trim();
            (self.keep, self.narrow_error) = if text.is_empty() {
                (None, None)
            } else {
                match query::parse(text) {
                    Ok(e) => (
                        Some(
                            v.notes
                                .iter()
                                .map(|n| query::matches(&e, n, host.schema(cx)))
                                .collect(),
                        ),
                        None,
                    ),
                    Err(e) => (None, Some(e)),
                }
            };
        }
        let bar = self.toolbar(cx);
        let body = match self.tab {
            Tab::Around => self.around(v, c, cx),
            Tab::Refs => self.references(v, c, cx),
            Tab::Chains => self.chains(v, c, cx),
        };
        v_flex()
            .size_full()
            .child(bar)
            .child(div().flex_1().min_h_0().relative().child(body))
            .into_any_element()
    }
}

impl GraphView {
    fn toolbar(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme().clone();
        let mut row = h_flex()
            .flex_wrap()
            .gap_1()
            .px_2()
            .py_1()
            .border_b_1()
            .border_color(theme.border);
        for (id, label, tab, tip) in [
            ("graph-around", "Around", Tab::Around, "The notes round this one"),
            (
                "graph-refs",
                "References",
                Tab::Refs,
                "Who links here, with the sentence that does",
            ),
            (
                "graph-chains",
                "Chains",
                Tab::Chains,
                "The ways this note and another are linked",
            ),
        ] {
            let on = self.tab == tab;
            row = row.child(
                Button::new(id)
                    .xsmall()
                    .when(on, |b| b.primary())
                    .when(!on, |b| b.ghost())
                    .label(label)
                    .tooltip(tip)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.tab = tab;
                        this.hovered = None;
                        cx.notify();
                    })),
            );
        }
        let views = self
            .host
            .root(cx)
            .map(|r| lorewright_core::views::load(&r))
            .unwrap_or_default();
        let me = cx.entity().downgrade();
        row = row
            .child(div().w(px(8.)))
            .child(
                div()
                    .flex_1()
                    .min_w(px(160.))
                    .max_w(px(420.))
                    .child(Input::new(&self.narrow).xsmall()),
            )
            .child(
                Button::new("graph-views")
                    .xsmall()
                    .ghost()
                    .dropdown_caret(true)
                    .label("Views")
                    .tooltip("Narrow by a saved view")
                    .dropdown_menu(move |mut menu, _, _| {
                        if views.is_empty() {
                            return menu.item(PopupMenuItem::new("No saved views yet").disabled(true));
                        }
                        for view in &views {
                            let (q, me) = (view.query.clone(), me.clone());
                            menu =
                                menu.item(PopupMenuItem::new(view.name.clone()).on_click(move |_, _, cx| {
                                    let _ = me.update(cx, |this, cx| {
                                        this.incoming = Some(q.clone());
                                        cx.notify();
                                    });
                                }));
                        }
                        let me = me.clone();
                        menu.separator()
                            .item(PopupMenuItem::new("Everything").on_click(move |_, _, cx| {
                                let _ = me.update(cx, |this, cx| {
                                    this.incoming = Some(String::new());
                                    cx.notify();
                                });
                            }))
                    }),
            );
        if let Some(e) = &self.narrow_error {
            row = row.child(
                div()
                    .text_xs()
                    .text_color(theme.danger)
                    .child(lorewright_core::note::shorten(e, 60)),
            );
        }
        row
    }

    fn keeps(&self, i: usize) -> bool {
        self.keep.as_ref().is_none_or(|k| k[i])
    }

    /// A note as a clickable chip: its trait's dot and its name. Click opens it.
    fn chip(
        &self,
        v: &Vault,
        i: usize,
        id: impl Into<ElementId>,
        bold: bool,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let theme = cx.theme().clone();
        h_flex()
            .id(id)
            .gap_1()
            .px_1()
            .rounded_sm()
            .flex_shrink_0()
            .cursor_pointer()
            .hover(|d| d.bg(theme.secondary_hover))
            .child(
                div()
                    .size(px(8.))
                    .rounded_full()
                    .flex_shrink_0()
                    .bg(self.host.trait_colour(&first_trait(v, i))),
            )
            .child(
                div()
                    .text_sm()
                    .whitespace_nowrap()
                    .when(bold, |d| d.font_weight(FontWeight::BOLD))
                    .child(v.notes[i].stem.clone()),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    this.hovered = None;
                    this.host.open_note(i, cx);
                }),
            )
    }

    fn heading(text: String, cx: &Context<Self>) -> Div {
        div()
            .pt_2()
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(cx.theme().muted_foreground)
            .child(text)
    }

    fn muted(text: impl Into<SharedString>, cx: &Context<Self>) -> Div {
        div()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(text.into())
    }

    /// Who links here (or what this links to), by field, with the sentence for text links; then
    /// the notes further back along the references.
    fn references(&self, v: &Vault, c: usize, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let l = &self.links;
        let all = if self.refs_out {
            walk::links_out(v, l, c)
        } else {
            walk::refs(v, l, c)
        };
        let shown: Vec<&walk::Ref> = all.iter().filter(|r| self.keeps(r.from)).collect();
        let mut controls = h_flex().gap_1().flex_wrap().items_center();
        for (id, label, out) in [("refs-in", "Linked from", false), ("refs-out", "Links to", true)] {
            let on = self.refs_out == out;
            controls = controls.child(
                Button::new(id)
                    .xsmall()
                    .when(on, |b| b.outline())
                    .when(!on, |b| b.ghost())
                    .label(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.refs_out = out;
                        cx.notify();
                    })),
            );
        }
        if !self.refs_out {
            controls = controls
                .child(div().w(px(12.)))
                .child(Self::muted("Steps back", cx));
            for d in 1..=3usize {
                let on = self.ref_depth == d;
                controls = controls.child(
                    Button::new(("refs-depth", d))
                        .xsmall()
                        .when(on, |b| b.outline())
                        .when(!on, |b| b.ghost())
                        .label(d.to_string())
                        .tooltip(match d {
                            1 => "The notes that link here",
                            2 => "And the notes that link to those",
                            _ => "Three links back",
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.ref_depth = d;
                            cx.notify();
                        })),
                );
            }
        }
        let mut col = v_flex().gap_0p5().p_3().child(controls);
        let what = if self.refs_out {
            "links to"
        } else {
            "is linked from"
        };
        let count = match self.keep {
            Some(_) => format!(
                "{} {what} {} of {} notes matching the narrowing.",
                v.notes[c].stem,
                shown.len(),
                all.len()
            ),
            None => format!(
                "{} {what} {} note{}.",
                v.notes[c].stem,
                all.len(),
                if all.len() == 1 { "" } else { "s" }
            ),
        };
        col = col.child(div().pt_1().text_sm().child(count));

        // Field links: one line a field, the notes as chips.
        let mut by_field: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for r in &shown {
            for f in &r.fields {
                by_field.entry(f).or_default().push(r.from);
            }
        }
        let mut n = 0usize;
        for (f, notes) in by_field {
            let mut line = h_flex().flex_wrap().gap_x_1().gap_y_0p5().items_center();
            line = line.child(
                div()
                    .text_xs()
                    .italic()
                    .text_color(theme.muted_foreground)
                    .w(px(110.))
                    .flex_shrink_0()
                    .child(f.to_string()),
            );
            for i in notes {
                n += 1;
                line = line.child(self.chip(v, i, ("ref-field", n), false, cx));
            }
            col = col.child(line);
        }
        // Text links: the sentence under each.
        let mentions: Vec<&&walk::Ref> = shown
            .iter()
            .filter(|r| r.quote.is_some() || r.fields.is_empty())
            .collect();
        if !mentions.is_empty() {
            col = col.child(Self::heading(
                if self.refs_out {
                    "What it says about them".into()
                } else {
                    "What they say about it".into()
                },
                cx,
            ));
            for r in mentions {
                n += 1;
                col = col.child(
                    v_flex()
                        .py_0p5()
                        .child(h_flex().child(self.chip(v, r.from, ("ref-text", n), false, cx)))
                        .when_some(r.quote.clone(), |d, q| {
                            d.child(
                                div()
                                    .pl(px(18.))
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child(q),
                            )
                        }),
                );
            }
        }
        if !self.refs_out && self.ref_depth > 1 {
            let further = walk::ref_chains(v, l, c, self.ref_depth, &Walk::all());
            for d in 2..=self.ref_depth {
                let here: Vec<&walk::Reach> = further
                    .iter()
                    .filter(|r| r.dist == d && self.keeps(r.i))
                    .collect();
                if here.is_empty() {
                    continue;
                }
                col = col.child(Self::heading(format!("{d} links back ({})", here.len()), cx));
                for r in here {
                    n += 1;
                    let hop = Hop::of(l, r.i, r.via);
                    col = col.child(
                        h_flex()
                            .gap_1()
                            .items_center()
                            .child(self.chip(v, r.i, ("ref-far", n), false, cx))
                            .child(Self::muted(hop.arrow(), cx))
                            .child(self.chip(v, r.via, ("ref-far-via", n), false, cx)),
                    );
                }
            }
        }
        div()
            .id("graph-refs-list")
            .size_full()
            .overflow_y_scroll()
            .child(col)
            .into_any_element()
    }

    /// Choose the first name the Chain box suggests.
    fn pick_first(&mut self, cx: &mut Context<Self>) {
        let host = self.host.clone();
        let (Some(v), Some(c)) = (host.vault(cx), host.current(cx)) else {
            return;
        };
        if let Some(&i) = self.suggestions(v, c, cx).first() {
            self.target = Some(v.notes[i].stem.clone());
            self.picked_from = self.pick.read(cx).value().to_string();
        }
    }

    fn suggestions(&self, v: &Vault, c: usize, cx: &App) -> Vec<usize> {
        let typed = self.pick.read(cx).value();
        let q = typed.trim().to_lowercase();
        if q.is_empty() || (self.target.is_some() && *typed == *self.picked_from) {
            return Vec::new();
        }
        let mut hits: Vec<(bool, usize)> = (0..v.notes.len())
            .filter(|&i| i != c)
            .filter_map(|i| {
                let s = v.notes[i].stem.to_lowercase();
                s.contains(&q).then_some((!s.starts_with(&q), i))
            })
            .collect();
        hits.sort_by_key(|&(later, i)| (later, v.notes[i].stem.len()));
        hits.into_iter().map(|(_, i)| i).take(8).collect()
    }

    /// The ways the current note and the chosen one are linked.
    fn chains(&self, v: &Vault, c: usize, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let l = &self.links;
        let mut col = v_flex().gap_1().p_3();
        let mut top = h_flex()
            .gap_1()
            .flex_wrap()
            .items_center()
            .child(div().text_sm().child("From"))
            .child(self.chip(v, c, "chain-from", true, cx))
            .child(div().text_sm().child("to"))
            .child(div().w(px(220.)).child(Input::new(&self.pick).xsmall()));
        for (id, label, tip, on, flip) in [
            (
                "chain-fields",
                "Fields only",
                "Leave out links that are only in the text",
                self.fields_only,
                0,
            ),
            (
                "chain-hubs",
                "Through hubs",
                "Walk through notes that link to almost everything (the realm, a continent)",
                self.through_hubs,
                1,
            ),
        ] {
            top = top.child(
                Button::new(id)
                    .xsmall()
                    .when(on, |b| b.outline())
                    .when(!on, |b| b.ghost())
                    .label(label)
                    .tooltip(tip)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if flip == 0 {
                            this.fields_only = !this.fields_only;
                        } else {
                            this.through_hubs = !this.through_hubs;
                        }
                        cx.notify();
                    })),
            );
        }
        col = col.child(top);
        let picks = self.suggestions(v, c, cx);
        if !picks.is_empty() {
            let mut list = h_flex().flex_wrap().gap_1().child(Self::muted("Pick:", cx));
            for i in picks {
                let name = v.notes[i].stem.clone();
                list = list.child(
                    h_flex()
                        .id(("chain-pick", i))
                        .gap_1()
                        .px_1()
                        .rounded_sm()
                        .border_1()
                        .border_color(theme.border)
                        .cursor_pointer()
                        .hover(|d| d.bg(theme.secondary_hover))
                        .child(
                            div()
                                .size(px(8.))
                                .rounded_full()
                                .bg(self.host.trait_colour(&first_trait(v, i))),
                        )
                        .child(div().text_sm().child(name.clone()))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.target = Some(name.clone());
                            this.picked_from = this.pick.read(cx).value().to_string();
                            cx.notify();
                        })),
                );
            }
            col = col.child(list);
        }
        let target = self.target.as_deref().and_then(|t| walk::find(v, t));
        let Some(b) = target else {
            return col
                .child(Self::muted(
                    "Choose another note to see how the two are linked: the shortest chains first, then other ways round.",
                    cx,
                ))
                .into_any_element();
        };
        if b == c {
            return col
                .child(Self::muted(
                    format!("You're at {}, the end of the chain.", v.notes[b].stem),
                    cx,
                ))
                .into_any_element();
        }
        let mut w = Walk {
            text: !self.fields_only,
            through_hubs: self.through_hubs,
            ..Walk::default()
        };
        if let Some(k) = &self.keep {
            w.avoid = (0..v.notes.len()).filter(|&i| !k[i]).collect();
        }
        let found = walk::chains(v, l, c, b, &w, CHAINS, CHAIN_LEN);
        let mut head = h_flex()
            .gap_1()
            .items_center()
            .child(div().text_sm().child(match found.first() {
                Some(p) => {
                    format!(
                        "{} way{} to",
                        found.len(),
                        if found.len() == 1 { "" } else { "s" }
                    ) + &format!(
                        ", shortest {} step{}:",
                        p.len() - 1,
                        if p.len() == 2 { "" } else { "s" }
                    )
                }
                None => "No chain to".into(),
            }));
        head = head.child(self.chip(v, b, "chain-to", true, cx)).child(
            Button::new("chain-clear")
                .xsmall()
                .ghost()
                .label("✕")
                .tooltip("Clear")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.target = None;
                    cx.notify();
                })),
        );
        col = col.child(head);
        if found.is_empty() {
            col = col.child(Self::muted(
                format!(
                    "Nothing within {CHAIN_LEN} links{}.",
                    if self.through_hubs {
                        ""
                    } else {
                        ": try Through hubs, or clear Fields only and the narrowing"
                    }
                ),
                cx,
            ));
        }
        let mut n = 0usize;
        // A sentence is quoted under the first chain that uses it.
        let mut quoted = BTreeSet::new();
        for (k, p) in found.iter().enumerate() {
            let mut line = h_flex()
                .flex_wrap()
                .gap_x_1()
                .gap_y_0p5()
                .items_center()
                .child(Self::muted(format!("{}.", k + 1), cx));
            let mut quotes = v_flex().pl(px(18.));
            for (s, pair) in p.windows(2).enumerate() {
                let h = Hop::of(l, pair[0], pair[1]);
                if s == 0 {
                    n += 1;
                    line = line.child(self.chip(v, pair[0], ("chain-note", n), false, cx));
                }
                line = line.child(
                    div()
                        .text_xs()
                        .italic()
                        .text_color(if h.text_only() {
                            theme.muted_foreground
                        } else {
                            theme.foreground
                        })
                        .child(h.arrow()),
                );
                n += 1;
                line = line.child(self.chip(v, pair[1], ("chain-note", n), false, cx));
                if h.text_only() {
                    let (from, to) = if h.fwd.iter().any(|f| f == BODY) {
                        (h.from, h.to)
                    } else {
                        (h.to, h.from)
                    };
                    if quoted.insert((from, to))
                        && let Some(q) = walk::quote(v, from, to)
                    {
                        quotes = quotes.child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(format!("{} on {}: {q}", v.notes[from].stem, v.notes[to].stem)),
                        );
                    }
                }
            }
            col = col.child(v_flex().py_1().child(line).child(quotes));
        }
        div()
            .id("graph-chains-list")
            .size_full()
            .overflow_y_scroll()
            .child(col)
            .into_any_element()
    }
}

impl GraphView {
    /// The rings round the current note.
    fn around(&self, v: &Vault, c: usize, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let host = self.host.clone();
        let adj = &self.links.adj;
        // Narrowing hides the notes that don't match it (never the one in the middle).
        let keep = |i: usize| self.keep.as_ref().is_none_or(|k| k[i]);

        // Fit the circle to the space: room at the sides for names, a little above and below.
        let area = self.size.get();
        let (w, h) = (f32::from(area.width).max(120.), f32::from(area.height).max(120.));
        let centre = (w / 2., h / 2.);
        // Too small for names round the edge: dots only, names on hover.
        let cramped = w < 420.;
        let side = if cramped { 14. } else { (w * 0.22).clamp(40., 140.) };
        let radius = (w / 2. - side).min(h / 2. - 22.).max(30.);
        let at = |r: f32, a: f32| (centre.0 + r * a.cos(), centre.1 + r * a.sin());

        // Inner ring: direct links, grouped by trait. The legend counts every trait, hidden or not.
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut inner: Vec<usize> = Vec::new();
        for &j in adj[c].iter().filter(|&&j| keep(j)) {
            let t = first_trait(v, j);
            *counts.entry(t.clone()).or_default() += 1;
            if !self.hidden.contains(&t) {
                inner.push(j);
            }
        }
        inner.sort_by_key(|&j| (first_trait(v, j), v.notes[j].stem.to_lowercase()));

        // Sectors: each trait gets a slice of the circle in proportion to its count, with a gap.
        let mut nodes = vec![Node {
            i: c,
            at: centre,
            ring: 0,
            parent: None,
            label: true,
        }];
        let n = inner.len().max(1) as f32;
        let groups = inner
            .chunk_by(|a, b| first_trait(v, *a) == first_trait(v, *b))
            .count()
            .max(1) as f32;
        // A gap between traits, but never more than a quarter of the circle in all: a note linked to
        // twenty kinds of thing would otherwise have no room left for the notes themselves.
        let gap = if groups > 1. {
            0.35f32.min(std::f32::consts::TAU * 0.25 / groups)
        } else {
            0.
        };
        let step = (std::f32::consts::TAU - gap * groups) / n;
        let r1 = if self.depth > 1 { radius * 0.55 } else { radius };
        let inner_labels = !cramped && r1 * step >= LABEL_ROOM;
        let mut angle = -std::f32::consts::FRAC_PI_2;
        let mut last: Option<String> = None;
        let mut angles = BTreeMap::new();
        for &j in &inner {
            let t = first_trait(v, j);
            if last.as_ref().is_some_and(|l| *l != t) {
                angle += gap;
            }
            last = Some(t);
            angle += step / 2.;
            angles.insert(j, angle);
            nodes.push(Node {
                i: j,
                at: at(r1, angle),
                ring: 1,
                parent: Some(c),
                label: inner_labels,
            });
            angle += step / 2.;
        }

        // Outer ring: one step further, placed round the circle in the order of their inner parent.
        if self.depth > 1 {
            let seen: BTreeSet<usize> = inner.iter().copied().chain([c]).collect();
            let mut outer: Vec<(f32, usize, usize)> = Vec::new();
            let mut taken = BTreeSet::new();
            for &j in &inner {
                for &k in &adj[j] {
                    if !seen.contains(&k)
                        && keep(k)
                        && !self.hidden.contains(&first_trait(v, k))
                        && taken.insert(k)
                    {
                        outer.push((angles[&j], j, k));
                    }
                }
            }
            outer.sort_by(|a, b| a.0.total_cmp(&b.0));
            outer.truncate(OUTER_MAX);
            let m = outer.len().max(1) as f32;
            let outer_labels = !cramped && radius * std::f32::consts::TAU / m >= LABEL_ROOM;
            for (k, (_, parent, i)) in outer.into_iter().enumerate() {
                // Even spacing, in parent order, so each sits near the note that leads to it.
                let a = -std::f32::consts::FRAC_PI_2 + (k as f32 + 0.5) * std::f32::consts::TAU / m;
                nodes.push(Node {
                    i,
                    at: at(radius, a),
                    ring: 2,
                    parent: Some(parent),
                    label: outer_labels,
                });
            }
        }

        // Names that would run into one already placed (side by side at the top and bottom of the
        // circle) show on hover instead. The middle's name first, then the inner ring's.
        let mut placed: Vec<(f32, f32, f32, f32)> = Vec::new();
        for node in nodes.iter_mut() {
            if !node.label {
                continue;
            }
            let (char_w, dot) = match node.ring {
                0 => (8.5, 16.),
                1 => (6.6, 10.),
                _ => (5.6, 7.),
            };
            let text_w = v.notes[node.i].stem.chars().count() as f32 * char_w + 8.;
            let left = node.at.0 < centre.0 && node.ring > 0;
            let (x0, x1) = if left {
                (node.at.0 - dot / 2. - 4. - text_w, node.at.0 + dot / 2.)
            } else {
                (node.at.0 - dot / 2., node.at.0 + dot / 2. + 4. + text_w)
            };
            let rect = (x0, node.at.1 - 8., x1, node.at.1 + 8.);
            let hits =
                |r: &(f32, f32, f32, f32)| rect.0 < r.2 && r.0 < rect.2 && rect.1 < r.3 && r.1 < rect.3;
            if placed.iter().any(hits) {
                node.label = false;
            } else {
                placed.push(rect);
            }
        }

        // Hovering a note: its own links light up, everything not linked to it fades.
        let hovered = self.hovered.filter(|h| nodes.iter().any(|n| n.i == *h));
        let near = |i: usize| hovered.is_none_or(|h| h == i || adj[h].contains(&i));
        let pos: BTreeMap<usize, (f32, f32)> = nodes.iter().map(|n| (n.i, n.at)).collect();
        let mut edges: Vec<Edge> = Vec::new();
        let mut drawn = BTreeSet::new();
        for node in &nodes {
            let Some(p) = node.parent else { continue };
            let lit = hovered.is_some_and(|h| h == p || h == node.i);
            drawn.insert((p.min(node.i), p.max(node.i)));
            edges.push(Edge {
                a: pos[&p],
                b: node.at,
                typed: self.links.typed(p, node.i),
                inner: node.ring == 1,
                lit,
                dim: hovered.is_some() && !lit,
                arrow: self.arrow(p, node.i),
            });
        }
        // The hovered note's links to other notes on screen, which the rings don't draw.
        if let Some(h) = hovered {
            for &k in &adj[h] {
                if let Some(&b) = pos.get(&k)
                    && drawn.insert((h.min(k), h.max(k)))
                {
                    edges.push(Edge {
                        a: pos[&h],
                        b,
                        typed: self.links.typed(h, k),
                        inner: false,
                        lit: true,
                        dim: false,
                        arrow: self.arrow(h, k),
                    });
                }
            }
        }

        // Field names on lines: the hovered note's, or the whole inner ring when it is small. Set
        // towards the far end, clear of the note in the middle.
        let mut field_labels: Vec<((f32, f32), String)> = Vec::new();
        let mut pairs: Vec<(usize, usize)> = Vec::new();
        // A hub's every link would bury the picture in words: then only its line to the middle.
        let busy = hovered
            .is_some_and(|h| adj[h].iter().filter(|k| pos.contains_key(k)).count() > FIELD_LABELS_UPTO);
        for node in &nodes {
            let Some(p) = node.parent else { continue };
            let show = match hovered {
                Some(h) if busy => h == node.i && p == c,
                Some(h) => h == p || h == node.i,
                None => node.ring == 1 && inner.len() <= FIELD_LABELS_UPTO,
            };
            if show {
                pairs.push((p, node.i));
            }
        }
        if let Some(h) = hovered.filter(|_| !busy) {
            for &k in &adj[h] {
                if pos.contains_key(&k) && !pairs.iter().any(|&(a, b)| (a, b) == (h, k) || (a, b) == (k, h)) {
                    pairs.push((h, k));
                }
            }
        }
        for (a, b) in pairs {
            let fields: Vec<&str> = self.links.fields(a, b).collect();
            if !fields.is_empty() {
                let (pa, pb) = (pos[&a], pos[&b]);
                let t = if a == c { 0.62 } else { 0.5 };
                let at = (pa.0 + (pb.0 - pa.0) * t, pa.1 + (pb.1 - pa.1) * t);
                field_labels.push((at, fields.join(", ")));
            }
        }

        let line = theme.border;
        let strong = theme.muted_foreground.opacity(0.6);
        let bright = theme.foreground.opacity(0.85);
        let size_cell = self.size.clone();
        let wires = canvas(
            move |bounds, window, _| {
                // Remember the area's size; a new size draws again to fit.
                if size_cell.get() != bounds.size {
                    size_cell.set(bounds.size);
                    window.on_next_frame(|w, _| w.refresh());
                }
                edges
            },
            move |bounds, edges, window, _| {
                let to = |p: (f32, f32)| bounds.origin + point(px(p.0), px(p.1));
                for e in edges {
                    let mut pb = PathBuilder::stroke(px(if e.lit {
                        2.
                    } else if e.inner {
                        1.5
                    } else {
                        1.
                    }));
                    if !e.typed {
                        pb = pb.dash_array(&[px(4.), px(4.)]);
                    }
                    pb.move_to(to(e.a));
                    pb.line_to(to(e.b));
                    let colour = if e.lit {
                        bright
                    } else if e.inner {
                        strong
                    } else {
                        line
                    };
                    let colour = if e.dim { colour.opacity(0.2) } else { colour };
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, colour);
                    }
                    // Which way the link points: a small head at the note linked to.
                    let head = match e.arrow {
                        Some(true) => Some((e.a, e.b)),
                        Some(false) => Some((e.b, e.a)),
                        None => None,
                    };
                    // Drawn part way along, not at the dot, so the heads of many links into one
                    // note don't pile up on it.
                    if let Some((from, tip)) = head {
                        let (dx, dy) = (tip.0 - from.0, tip.1 - from.1);
                        let len = (dx * dx + dy * dy).sqrt();
                        if len > 24. {
                            let (ux, uy) = (dx / len, dy / len);
                            let t = (from.0 + dx * 0.6, from.1 + dy * 0.6);
                            let s = if e.lit { 7. } else { 5.5 };
                            let wing = |side: f32| {
                                let (c, sn) = (0.42f32.cos(), side * 0.42f32.sin());
                                let (wx, wy) = (ux * c - uy * sn, ux * sn + uy * c);
                                (t.0 - wx * s, t.1 - wy * s)
                            };
                            let mut hb = PathBuilder::fill();
                            hb.move_to(to(t));
                            hb.line_to(to(wing(1.)));
                            hb.line_to(to(wing(-1.)));
                            hb.close();
                            if let Ok(path) = hb.build() {
                                window.paint_path(path, colour);
                            }
                        }
                    }
                }
            },
        )
        .absolute()
        .size_full();

        let mut field = div().relative().size_full().child(wires);
        for node in &nodes {
            let note = &v.notes[node.i];
            let colour = host.trait_colour(&first_trait(v, node.i));
            let size = match node.ring {
                0 => 16.,
                1 => 10.,
                _ => 7.,
            };
            let left_side = node.at.0 < centre.0 && node.ring > 0;
            let i = node.i;
            let is_hovered = hovered == Some(i);
            let show_label = node.label || is_hovered || hovered.is_some_and(|h| adj[h].contains(&i));
            let faded = !near(i);
            field = field.child(
                div().absolute().left(px(node.at.0)).top(px(node.at.1)).child(
                    h_flex()
                        .id(("node", i))
                        .absolute()
                        .top(px(-size / 2. - 4.))
                        .when(!left_side, |d| d.left(px(-size / 2.)))
                        .when(left_side, |d| d.right(px(-size / 2.)).flex_row_reverse())
                        .gap_1()
                        .items_center()
                        .cursor_pointer()
                        .when(faded, |d| d.opacity(0.3))
                        .child(
                            div()
                                .size(px(size))
                                .flex_shrink_0()
                                .rounded_full()
                                .bg(colour)
                                .when(node.ring == 0 || is_hovered, |d| {
                                    d.border_2().border_color(theme.foreground)
                                }),
                        )
                        .when(show_label, |d| {
                            d.child(
                                div()
                                    .whitespace_nowrap()
                                    .text_size(px(match node.ring {
                                        0 => 15.,
                                        1 => 12.,
                                        _ => 10.,
                                    }))
                                    .when(node.ring == 0 || is_hovered, |d| d.font_weight(FontWeight::BOLD))
                                    .text_color(if node.ring == 2 && !is_hovered {
                                        theme.muted_foreground
                                    } else {
                                        theme.foreground
                                    })
                                    .px_1()
                                    .rounded_sm()
                                    .bg(theme.background.opacity(0.8))
                                    .child(note.stem.clone()),
                            )
                        })
                        .on_hover(cx.listener(move |this, on: &bool, _, cx| {
                            if *on {
                                this.hovered = Some(i);
                            } else if this.hovered == Some(i) {
                                this.hovered = None;
                            }
                            cx.notify();
                        }))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.hovered = None;
                                this.host.open_note(i, cx);
                            }),
                        ),
                ),
            );
        }

        for (mid, text) in field_labels {
            field = field.child(
                div().absolute().left(px(mid.0)).top(px(mid.1 - 7.)).child(
                    div()
                        .absolute()
                        .left(px(-60.))
                        .w(px(120.))
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .text_size(px(9.))
                                .italic()
                                .text_color(theme.muted_foreground)
                                .px_0p5()
                                .rounded_sm()
                                .bg(theme.background.opacity(0.85))
                                .child(text),
                        ),
                ),
            );
        }
        // Legend: one chip per trait in the editor's colours, with its count; click to hide or show.
        let narrow = self.width.get() < NARROW;
        let mut legend = if narrow {
            h_flex().flex_wrap().gap_x_2().gap_y_0p5().px_2().py_1().w_full()
        } else {
            v_flex().gap_0p5().p_2().w(px(150.)).flex_shrink_0()
        };
        legend = legend.child(div().text_xs().text_color(theme.muted_foreground).pb_1().child(
            match self.keep.as_ref() {
                Some(k) => format!(
                    "{} of {} linked match",
                    adj[c].iter().filter(|&&j| k[j]).count(),
                    adj[c].len()
                ),
                None => format!("{} linked", adj[c].len()),
            },
        ));
        for (t, count) in counts {
            let off = self.hidden.contains(&t);
            let key = t.clone();
            legend = legend.child(
                h_flex()
                    .id(SharedString::from(format!("legend-{t}")))
                    .gap_2()
                    .px_1()
                    .rounded_sm()
                    .cursor_pointer()
                    .hover(|d| d.bg(theme.secondary_hover))
                    .when(off, |d| d.opacity(0.4))
                    .child(div().size(px(9.)).rounded_full().bg(host.trait_colour(&t)))
                    .child(div().flex_1().text_sm().child(t))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(count.to_string()),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.hidden.remove(&key) {
                            this.hidden.insert(key.clone());
                        }
                        cx.notify();
                    })),
            );
        }
        let key_line = |dashed: bool, text: &'static str| {
            h_flex()
                .gap_2()
                .px_1()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(div().w(px(18.)).child(if dashed { "╌╌" } else { "──" }))
                .child(text)
        };
        legend = legend
            .when(!narrow, |d| d.child(div().h(px(8.))))
            .child(key_line(false, "linked by a field"))
            .child(key_line(true, "mentioned in the text"))
            .child(
                h_flex()
                    .gap_2()
                    .px_1()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(div().w(px(18.)).child("─▸"))
                    .child("points this way"),
            )
            .when(!narrow, |d| d.child(div().h(px(8.))))
            .child(
                Button::new("depth")
                    .ghost()
                    .xsmall()
                    .label(if self.depth > 1 {
                        "One step out"
                    } else {
                        "Two steps out"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.depth = if this.depth > 1 { 1 } else { 2 };
                        cx.notify();
                    })),
            );

        let width_cell = self.width.clone();
        let measure = canvas(
            move |bounds, window, _| {
                let w = f32::from(bounds.size.width);
                if (width_cell.get() - w).abs() > 1. {
                    width_cell.set(w);
                    window.on_next_frame(|w, _| w.refresh());
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        let graph = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .p_2()
            .overflow_hidden()
            .child(field);
        let body = if narrow {
            v_flex()
                .size_full()
                .child(legend.border_b_1().border_color(theme.border))
                .child(graph.w_full())
        } else {
            h_flex()
                .size_full()
                .items_start()
                .child(
                    legend
                        .h_full()
                        .border_r_1()
                        .border_color(theme.border)
                        .overflow_hidden(),
                )
                .child(graph.h_full())
        };
        div()
            .relative()
            .size_full()
            .child(measure)
            .child(body)
            .into_any_element()
    }

    /// Which way to point the line between two notes: `Some(true)` when only `a` links to `b`,
    /// `Some(false)` when only `b` to `a`, none when both do.
    fn arrow(&self, a: usize, b: usize) -> Option<bool> {
        match (self.links.points(a, b), self.links.points(b, a)) {
            (true, false) => Some(true),
            (false, true) => Some(false),
            _ => None,
        }
    }
}
