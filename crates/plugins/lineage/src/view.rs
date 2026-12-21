//! The Family tree panel: the current character with their ancestors above and descendants below,
//! partners beside them and siblings to the left. Each card says what that person is to the one in
//! the middle ("grandmother", "first cousin"); the dead are dimmed; click a card to walk there.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_core::vault::Vault;
use lorewright_plugin_ui::{HostRef, MadeView};

use crate::kin::Family;
use crate::tree::{
    AddKin, KIN_STEPS, MAX_STEPS, MERMAID_STEPS, born_or_wed, candidates, dead, either_way, generations,
    house_key, house_of, lay_out,
};

const CARD_W: f32 = 132.;
const CARD_H: f32 = 44.;
const ROW_GAP: f32 = 46.;

/// Makes the panel for the app.
pub fn make(host: HostRef, window: &mut Window, cx: &mut App) -> MadeView {
    MadeView::new(cx.new(|cx| FamilyTree::new(host, window, cx)))
}

pub struct FamilyTree {
    focus_handle: FocusHandle,
    host: HostRef,
    family: Family,
    /// The vault changed since `family` was worked out: redo it at the next draw (not while the
    /// panel is hidden).
    stale: bool,
    up: usize,
    down: usize,
    size: Rc<Cell<Size<Pixels>>>,
    tab: Tab,
    /// Adding someone to the open person's family: what they'll be, and the name typed so far.
    adding: Option<AddKin>,
    query: Entity<InputState>,
    /// What the last add did, or why it didn't.
    added: String,
    _subs: Vec<Subscription>,
}

/// What the panel shows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    /// The tree around the current person.
    Tree,
    /// Everyone related to them, with what they are, then friends and rivals.
    Kin,
    /// Partners, kin and friends on rival sides.
    Tensions,
    /// The current person's house (or the house that is open), generation by generation.
    House,
    /// The titles open (a title note) or held (a person's `titles`), holder by holder, each with
    /// what they were to the one before.
    Succession,
}

impl FamilyTree {
    pub fn new(host: HostRef, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = cx.new(|cx| InputState::new(window, cx).placeholder("Type a name"));
        let me = cx.weak_entity();
        let subs = vec![host.subscribe(
            cx,
            Box::new(move |ev, cx| {
                let _ = me.update(cx, |this, cx| {
                    if ev.vault_changed() {
                        this.stale = true;
                    }
                    cx.notify()
                });
            }),
        )];
        let mut subs = subs;
        subs.push(cx.subscribe(&query, |_: &mut Self, _, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                cx.notify()
            }
        }));
        let family = host.vault(cx).map(crate::kin::family).unwrap_or_default();
        FamilyTree {
            focus_handle: cx.focus_handle(),
            host,
            family,
            stale: false,
            up: 2,
            down: 2,
            size: Rc::new(Cell::new(size(px(900.), px(600.)))),
            tab: Tab::Tree,
            adding: None,
            query,
            added: String::new(),
            _subs: subs,
        }
    }
}

impl EventEmitter<PanelEvent> for FamilyTree {}

impl Focusable for FamilyTree {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BasePanel for FamilyTree {
    fn panel_name(&self) -> &'static str {
        "FamilyTree"
    }
}

impl Panel for FamilyTree {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Family"
    }
}

/// From, to, and whether it joins partners (else a parent to a child).
type Line = ((f32, f32), (f32, f32), bool);

impl FamilyTree {
    fn tabs(&self, cx: &Context<Self>) -> Div {
        let mut row = h_flex().gap_1();
        for (id, label, tab) in [
            ("tab-tree", "Tree", Tab::Tree),
            ("tab-kin", "Kin", Tab::Kin),
            ("tab-tensions", "Tensions", Tab::Tensions),
            ("tab-house", "House", Tab::House),
            ("tab-succession", "Succession", Tab::Succession),
        ] {
            let on = self.tab == tab;
            row = row.child(
                Button::new(id)
                    .xsmall()
                    .when(on, |b| b.primary())
                    .when(!on, |b| b.ghost())
                    .label(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.tab = tab;
                        cx.notify();
                    })),
            );
        }
        if self.tab == Tab::Tree {
            row = row.child(div().flex_1()).child(
                Button::new("copy-mermaid")
                    .xsmall()
                    .ghost()
                    .label("Copy as Mermaid")
                    .tooltip("A chart for a ```mermaid block: Obsidian draws it, names link to notes")
                    .on_click(cx.listener(|this, _, _, cx| {
                        let host = this.host.clone();
                        if let (Some(v), Some(n)) = (host.vault(cx), host.current(cx)) {
                            let chart = crate::kin::mermaid(&crate::kin::family(v), v, n, MERMAID_STEPS);
                            cx.write_to_clipboard(ClipboardItem::new_string(format!(
                                "```mermaid\n{chart}```\n"
                            )));
                        }
                    })),
            );
        }
        row
    }

    /// A clickable name.
    fn person(&self, v: &Vault, i: usize, id: (&'static str, usize), cx: &Context<Self>) -> Stateful<Div> {
        let theme = cx.theme().clone();
        div()
            .id(id)
            .text_sm()
            .text_color(theme.link)
            .cursor_pointer()
            .hover(|d| d.underline())
            .when(dead(v, i), |d| d.opacity(0.6))
            .child(v.notes[i].stem.clone())
            .on_click(cx.listener(move |this, _, _, cx| this.host.open_note(i, cx)))
    }

    fn heading(text: &str, cx: &App) -> Div {
        div()
            .pt_2()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(text.to_uppercase())
    }

    /// Each title in turn: its holders in order, the current one marked, and what each was to the
    /// holder before them ("Tertia's son"), or that they were no kin of theirs.
    fn succession(&self, v: &Vault, c: usize, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let mut col = v_flex().gap_1().p_3();
        let titles: Vec<usize> = if v.notes[c].field("holders").is_some() {
            vec![c]
        } else {
            v.linked(c, "titles")
        };
        if titles.is_empty() {
            return col
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child("No titles here: open a title (a note with holders), or someone whose titles are filled in."),
                )
                .into_any_element();
        }
        let mut row = 0usize;
        for t in titles {
            col = col.child(Self::heading(&v.notes[t].stem, cx));
            let holders = v.linked(t, "holders");
            let current = v.linked(t, "current_holder");
            if holders.is_empty() {
                col = col.child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child("No holders listed yet."),
                );
            }
            for (k, &h) in holders.iter().enumerate() {
                row += 1;
                let tie = match k.checked_sub(1).map(|p| holders[p]) {
                    None => "the first".to_string(),
                    Some(p) => match self.family.relation(v, p, h) {
                        Some(word) => format!("{}'s {}", v.notes[p].stem, self.family.marked(p, h, word)),
                        None => format!("no known kin of {}", v.notes[p].stem),
                    },
                };
                col = col.child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .w(px(22.))
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(format!("{}.", k + 1)),
                        )
                        .child(
                            self.person(v, h, ("holder", row), cx)
                                .when(h == c, |d| d.font_weight(FontWeight::BOLD)),
                        )
                        .child(div().text_xs().text_color(theme.muted_foreground).child(tie))
                        .when(current.contains(&h), |d| {
                            d.child(
                                div()
                                    .px_1()
                                    .rounded_sm()
                                    .text_xs()
                                    .text_color(theme.primary)
                                    .border_1()
                                    .border_color(theme.primary)
                                    .child("holds it now"),
                            )
                        }),
                );
            }
        }
        col.into_any_element()
    }

    /// "Add a parent / child / spouse / friend": pick the kind, type a name, click the person.
    /// Both notes are written in one change (the parent's `children` with the child's `parents`),
    /// so the link goes both ways and Undo takes it back.
    fn adder(&self, v: &Vault, c: usize, cx: &Context<Self>) -> Div {
        let theme = cx.theme().clone();
        let mut row = h_flex().gap_1().items_center().flex_wrap().child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .mr_1()
                .child("ADD A"),
        );
        for kind in AddKin::ALL {
            let on = self.adding == Some(kind);
            row = row.child(
                Button::new(("add-kin", kind as usize))
                    .xsmall()
                    .when(on, |b| b.primary())
                    .when(!on, |b| b.ghost())
                    .label(kind.word())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.adding = if this.adding == Some(kind) {
                            None
                        } else {
                            Some(kind)
                        };
                        this.query.update(cx, |q, cx| q.set_value("", window, cx));
                        if this.adding.is_some() {
                            let h = this.query.read(cx).focus_handle(cx);
                            window.focus(&h, cx);
                        }
                        this.added.clear();
                        cx.notify();
                    })),
            );
        }
        let mut col = v_flex().gap_1().child(row);
        if !self.added.is_empty() {
            col = col.child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(self.added.clone()),
            );
        }
        let Some(kind) = self.adding else {
            return col;
        };
        col = col.child(div().w(px(260.)).child(Input::new(&self.query).small()));
        let q = self.query.read(cx).value().to_lowercase();
        if q.trim().is_empty() {
            return col;
        }
        let matches = candidates(&self.family, v, c, &q);
        if matches.is_empty() {
            return col.child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child("No one by that name."),
            );
        }
        for i in matches {
            col = col.child(
                div()
                    .id(("add-kin-pick", i))
                    .px_2()
                    .py_0p5()
                    .rounded_md()
                    .text_sm()
                    .cursor_pointer()
                    .hover(|d| d.bg(theme.secondary_hover))
                    .child(format!(
                        "{} as {}'s {}",
                        v.notes[i].stem,
                        v.notes[c].stem,
                        kind.word()
                    ))
                    .on_click(cx.listener(move |this, _, window, cx| this.add_kin(kind, c, i, window, cx))),
            );
        }
        col
    }

    fn add_kin(&mut self, kind: AddKin, c: usize, other: usize, window: &mut Window, cx: &mut Context<Self>) {
        let host = self.host.clone();
        let Some(v) = host.vault(cx) else { return };
        let (me, them) = (v.notes[c].stem.clone(), v.notes[other].stem.clone());
        if let Some(why) = kind.refused(&self.family, v, c, other) {
            self.added = why;
            cx.notify();
            return;
        }
        let label = format!("family: {them} as {me}'s {}", kind.word());
        let (a, b) = (me.clone(), them.clone());
        let done = host.run(&label, Box::new(move |ops| kind.write(ops, &a, &b)), cx);
        self.added = match done {
            Ok(_) => format!("Added {them} as {me}'s {} (Undo takes it back).", kind.word()),
            Err(e) => format!("Not added: {e}"),
        };
        self.adding = None;
        self.query.update(cx, |q, cx| q.set_value("", window, cx));
        cx.notify();
    }

    /// Everyone related by blood or marriage, with what they are; then friends and rivals.
    fn kin_list(&self, v: &Vault, c: usize, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let mut col = v_flex().gap_1().p_3();
        let kin = self.family.kin_list(v, c, KIN_STEPS);
        col = col.child(self.adder(v, c, cx));
        if kin.is_empty() {
            col = col.child(Self::heading("Family", cx));
            col = col.child(
                div()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child("No family in the vault: add parents, children or a spouse to their fields."),
            );
        }
        // Nearest first within each section, as `kin_list` gives them.
        let mut n = 0;
        for group in crate::kin::KIN_GROUPS {
            let here: Vec<&(usize, String)> = kin
                .iter()
                .filter(|(_, w)| crate::kin::kin_group(w) == group)
                .collect();
            if here.is_empty() {
                continue;
            }
            col = col.child(Self::heading(group, cx));
            for (k, word) in here {
                n += 1;
                col = col.child(
                    h_flex().gap_2().child(self.person(v, *k, ("kin", n), cx)).child(
                        div()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child(word.clone()),
                    ),
                );
            }
        }
        for (field, title) in [("friends", "Friends"), ("rivals", "Rivals")] {
            let people = either_way(v, c, field);
            if people.is_empty() {
                continue;
            }
            col = col.child(Self::heading(title, cx));
            let id = if field == "friends" { "friend" } else { "rival" };
            for i in people {
                col = col.child(self.person(v, i, (id, i), cx));
            }
        }
        col.into_any_element()
    }

    /// A house's members, generation by generation: founders (no parent in the house) first,
    /// each child a row below its lowest parent, and those who married in beside their partner.
    fn house(&self, v: &Vault, c: usize, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let mut col = v_flex().gap_2().p_3();
        let Some(h) = house_of(v, c) else {
            return col
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child("Not of a house: open a house, or someone with a house or a house among their affiliations."),
                )
                .into_any_element();
        };
        let members: Vec<usize> = crate::ties_graph(v).members(h);
        let inside: BTreeSet<usize> = members.iter().copied().collect();
        let f = &self.family;
        col = col.child(
            h_flex().gap_2().child(self.person(v, h, ("house", h), cx)).child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(format!("{} members", members.len())),
            ),
        );
        if members.is_empty() {
            return col
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child("No one names this house in their house or affiliation fields yet."),
                )
                .into_any_element();
        }
        for (g, list) in generations(f, v, &inside) {
            col = col.child(Self::heading(&format!("Generation {}", g + 1), cx));
            for i in list {
                let note = born_or_wed(f, v, i, &inside);
                col = col.child(
                    h_flex()
                        .gap_2()
                        .when(i == c, |d| d.font_weight(FontWeight::BOLD))
                        .child(self.person(v, i, ("member", i), cx))
                        .child(div().text_xs().text_color(theme.muted_foreground).child(note)),
                );
            }
        }
        col.into_any_element()
    }

    /// Ties that pull against the sides people stand on: this person's first, then the vault's.
    fn tensions(&self, v: &Vault, c: usize, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let all = crate::ties_graph(v).tensions();
        let me = &v.notes[c].stem;
        let (mine, rest): (Vec<_>, Vec<_>) = all.into_iter().partition(|t| &t.a == me || &t.b == me);
        // Then ties that pull on anyone in this person's family.
        let family: BTreeSet<&str> = self
            .family
            .kin_list(v, c, KIN_STEPS)
            .into_iter()
            .map(|(k, _)| v.notes[k].stem.as_str())
            .collect();
        let (kin, rest): (Vec<_>, Vec<_>) = rest
            .into_iter()
            .partition(|t| family.contains(t.a.as_str()) || family.contains(t.b.as_str()));
        let mut col = v_flex().gap_2().p_3();
        let index = |name: &str| v.notes.iter().position(|n| n.stem == name);
        let mut n = 0;
        for (title, list) in [
            (format!("{me}'s"), mine),
            (format!("In {me}'s family"), kin),
            ("Across the vault".to_string(), rest),
        ] {
            if list.is_empty() {
                continue;
            }
            col = col.child(Self::heading(&title, cx));
            for t in list {
                n += 1;
                let mut row = h_flex().gap_2().items_center();
                for (k, name) in [(0, &t.a), (1, &t.b)] {
                    if k == 1 {
                        row = row.child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(format!("({})", t.tie)),
                        );
                    }
                    row = match index(name) {
                        Some(i) => row.child(self.person(v, i, ("tension", n * 2 + k), cx)),
                        None => row.child(div().text_sm().child(name.clone())),
                    };
                }
                col = col.child(
                    v_flex().child(row).child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(t.why.clone()),
                    ),
                );
            }
        }
        if n == 0 {
            col =
                col.child(div().text_sm().text_color(theme.muted_foreground).child(
                    "No tensions: no partners, kin or friends stand on rival sides (rival_factions).",
                ));
        }
        col.into_any_element()
    }
}

impl Render for FamilyTree {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let host = self.host.clone();
        let muted = |text: String| {
            div()
                .size_full()
                .p_3()
                .text_sm()
                .text_color(theme.muted_foreground)
                .child(text)
                .into_any_element()
        };
        let (Some(v), Some(c)) = (host.vault(cx), host.current(cx)) else {
            return muted("Open a character to see their family.".into());
        };
        if self.stale || self.family.len() != v.notes.len() {
            self.stale = false;
            self.family = crate::kin::family(v);
        }
        let tabs = self.tabs(cx);
        if self.tab != Tab::Tree {
            let body = match self.tab {
                Tab::Kin => self.kin_list(v, c, cx),
                Tab::House => self.house(v, c, cx),
                Tab::Succession => self.succession(v, c, cx),
                _ => self.tensions(v, c, cx),
            };
            return v_flex()
                .size_full()
                .child(
                    h_flex()
                        .px_2()
                        .py_1()
                        .border_b_1()
                        .border_color(theme.border)
                        .child(tabs),
                )
                .child(
                    div()
                        .id("lineage-list")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .child(body),
                )
                .into_any_element();
        }
        if !self.family.has_kin(c) {
            // Keep the tabs: a house or a title has no family of its own, but its other tabs do.
            return v_flex()
                .size_full()
                .child(
                    h_flex()
                        .px_2()
                        .py_1()
                        .border_b_1()
                        .border_color(theme.border)
                        .child(self.tabs(cx)),
                )
                .child(muted(format!(
                    "{} has no family in the vault yet: add parents, children or a spouse to their fields.",
                    v.notes[c].stem
                )))
                .into_any_element();
        }

        let layout = lay_out(&self.family, v, c, self.up, self.down);
        let area = self.size.get();
        let (w, h) = (f32::from(area.width).max(200.), f32::from(area.height).max(200.));
        let widest = layout.rows.values().map(Vec::len).max().unwrap_or(1) as f32;
        // Shrink the gap between cards (and then the cards' spacing) to fit the widest row.
        let step = ((w - 16.) / widest).clamp(CARD_W * 0.6, CARD_W + 24.);
        let top_row = *layout.rows.keys().next().unwrap_or(&0);
        let rows_n = layout.rows.len() as f32;
        let row_h = CARD_H + ROW_GAP;
        let y0 = ((h - rows_n * row_h + ROW_GAP) / 2.).max(8.);
        let mut pos: BTreeMap<usize, (f32, f32)> = BTreeMap::new();
        for (g, row) in &layout.rows {
            let width = row.len() as f32 * step;
            let x0 = (w - width) / 2. + step / 2.;
            let y = y0 + (g - top_row) as f32 * row_h;
            for (k, &i) in row.iter().enumerate() {
                pos.insert(i, (x0 + k as f32 * step, y));
            }
        }

        // Lines: a parent's bottom to a child's top, with an elbow; partners joined side by side.
        let mut lines: Vec<Line> = Vec::new();
        for (&i, &(x, y)) in &pos {
            for c2 in self.family.children(i) {
                if let Some(&(cx2, cy)) = pos.get(c2) {
                    lines.push(((x, y + CARD_H), (cx2, cy), false));
                }
            }
            for p in self.family.partners(i) {
                if let Some(&(px2, py)) = pos.get(p)
                    && i < *p
                    && (py - y).abs() < 1.
                {
                    lines.push(((x, y + CARD_H / 2.), (px2, py + CARD_H / 2.), true));
                }
            }
        }
        let line_colour = theme.muted_foreground.opacity(0.55);
        let partner_colour = theme.muted_foreground.opacity(0.9);
        let size_cell = self.size.clone();
        let wires = canvas(
            move |bounds, window, _| {
                if size_cell.get() != bounds.size {
                    size_cell.set(bounds.size);
                    window.on_next_frame(|w, _| w.refresh());
                }
                lines
            },
            move |bounds, lines, window, _| {
                let at = |p: (f32, f32)| bounds.origin + point(px(p.0), px(p.1));
                for (a, b, partner) in lines {
                    let mut pb = PathBuilder::stroke(px(if partner { 2. } else { 1.2 }));
                    pb.move_to(at(a));
                    if partner {
                        pb.line_to(at(b));
                    } else {
                        let mid = a.1 + (b.1 - a.1) / 2.;
                        pb.line_to(at((a.0, mid)));
                        pb.line_to(at((b.0, mid)));
                        pb.line_to(at(b));
                    }
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, if partner { partner_colour } else { line_colour });
                    }
                }
            },
        )
        .absolute()
        .size_full();

        let card_w = (step - 10.).min(CARD_W);
        // People on the tree tied to someone else on it across rival sides (the Tensions tab
        // says why): their card says so.
        let on_tree: BTreeSet<&str> = pos.keys().map(|&i| v.notes[i].stem.as_str()).collect();
        let mut torn: BTreeSet<String> = BTreeSet::new();
        for t in crate::ties_graph(v).tensions() {
            if on_tree.contains(t.a.as_str()) && on_tree.contains(t.b.as_str()) {
                torn.insert(t.a);
                torn.insert(t.b);
            }
        }
        let warn = theme.danger;
        let mut field = div().relative().size_full().child(wires);
        for (&i, &(x, y)) in &pos {
            let n = &v.notes[i];
            let is_focus = i == c;
            let rival = torn.contains(&n.stem);
            let word = if is_focus {
                rival.then(|| "rival side".to_string())
            } else {
                self.family
                    .relation(v, c, i)
                    .map(|w| self.family.marked(c, i, w))
                    .map(|w| if rival { format!("{w} · rival side") } else { w })
            };
            let gone = dead(v, i);
            let edge = host.trait_colour(&house_key(v, i));
            // Faded, not see-through: the lines behind a card mustn't show through it.
            let edge = if gone { edge.opacity(0.45) } else { edge };
            field = field.child(
                v_flex()
                    .id(("person", i))
                    .absolute()
                    .left(px(x - card_w / 2.))
                    .top(px(y))
                    .w(px(card_w))
                    .h(px(CARD_H))
                    .px_2()
                    .justify_center()
                    .rounded_md()
                    .bg(theme.secondary)
                    .border_1()
                    .border_l_4()
                    .border_color(edge)
                    .when(is_focus, |d| d.border_2().border_l_4().bg(theme.secondary_hover))
                    .when(gone, |d| d.text_color(theme.muted_foreground))
                    .cursor_pointer()
                    .hover(|d| d.bg(theme.secondary_hover))
                    .child(
                        div()
                            .text_sm()
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .when(is_focus, |d| d.font_weight(FontWeight::BOLD))
                            .child(n.stem.clone()),
                    )
                    .when_some(word, |d, w| {
                        d.child(
                            div()
                                .text_xs()
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .text_ellipsis()
                                .text_color(if rival { warn } else { theme.muted_foreground })
                                .child(w),
                        )
                    })
                    .on_click(cx.listener(move |this, _, _, cx| this.host.open_note(i, cx))),
            );
        }

        let stepper = |id: &'static str, label: &'static str, value: usize, up: bool| {
            h_flex()
                .gap_1()
                .items_center()
                .child(div().text_xs().text_color(theme.muted_foreground).child(label))
                .child(
                    Button::new(SharedString::from(format!("{id}-less")))
                        .ghost()
                        .xsmall()
                        .label("−")
                        .disabled(value == 0)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let v = if up { &mut this.up } else { &mut this.down };
                            *v = v.saturating_sub(1);
                            cx.notify();
                        })),
                )
                .child(div().text_xs().child(value.to_string()))
                .child(
                    Button::new(SharedString::from(format!("{id}-more")))
                        .ghost()
                        .xsmall()
                        .label("+")
                        .disabled(value >= MAX_STEPS)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let v = if up { &mut this.up } else { &mut this.down };
                            *v = (*v + 1).min(MAX_STEPS);
                            cx.notify();
                        })),
                )
        };
        let bar = h_flex()
            .gap_4()
            .px_2()
            .py_1()
            .border_b_1()
            .border_color(theme.border)
            .child(tabs)
            .child(stepper("up", "Generations up", self.up, true))
            .child(stepper("down", "down", self.down, false))
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child("Edge: house or side · faded: dead · red: rival sides"),
            );

        v_flex()
            .size_full()
            .child(bar)
            .child(div().flex_1().min_h_0().overflow_hidden().child(field))
            .into_any_element()
    }
}
