//! Lists, tables, trees and tiles. Only the rows on screen, and some around them, are ever asked
//! for; choosing, the keyboard, folding, dragging and columns are done here, so every panel's
//! lists behave alike.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_panel::{Event, Mods, Node};

use crate::Carried;
use crate::cells::{CellAt, Grid};
use crate::control::words;
use crate::draw::{Drawn, Place, carry};
use crate::keys::{CellBefore, NextCell};
use crate::look::{GAP, dress, icon, pixels};
use crate::over::menu_later;
use crate::runner::{Ask, Rows, count_of};
use crate::view::{PanelView, canvas_of, click, mods};

/// Rows asked for beyond each edge of the screen, so that slow scrolling never shows a gap.
const AROUND: usize = 30;
/// The room between tiles, for a list that doesn't say.
const TILE_GAP: f32 = 4.;
/// How tall a list gets where its height isn't settled by what it is in.
const TALLEST: f32 = 320.;
/// And in a note, where it is part of what one reads.
const TALLEST_INLINE: f32 = 640.;
const INDENT: f32 = 14.;
/// The narrowest a column can be dragged to.
const NARROWEST: f32 = 32.;

/// Which rows can be chosen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Select {
    #[default]
    None,
    One,
    Many,
    /// Cells of a table, rather than rows.
    Cells,
}

/// What to do with rows once their keys are known.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Want {
    /// Choose this one alone.
    Only,
    /// Choose the rows from one to another, along with those chosen already if `add`.
    Run {
        from: usize,
        to: usize,
        add: bool,
    },
    All,
    /// Choose a cell of this row, or up to it.
    Cell {
        column: usize,
        extend: bool,
    },
}

pub(crate) struct ListState {
    pub scroll: UniformListScrollHandle,
    sideways: ScrollHandle,
    pub focus: FocusHandle,
    pub rows: BTreeMap<usize, Arc<Node>>,
    pub count: usize,
    select: Select,
    /// The rows last asked for, which the panel gives again by itself when they change.
    asked: Range<usize>,
    /// The rows on screen.
    pub seen: Range<usize>,
    /// The rows the panel says are chosen, and those it hasn't been told of or answered yet.
    selected: Vec<String>,
    ahead: Option<(Vec<String>, u64)>,
    /// The row the keyboard is on, and where a Shift click's run starts.
    at: Option<usize>,
    anchor: Option<usize>,
    /// What each chosen row carries when dragged, for the ones off screen.
    carries: HashMap<String, String>,
    /// Keys asked for: the ticket, and what for.
    waiting: Option<(u64, Want)>,
    tickets: u64,
    /// The `reveal` prop as last acted on.
    revealed: Option<usize>,
    /// Rows side by side.
    per_line: usize,
    /// How wide it was when last drawn.
    width: Option<Pixels>,
    /// Columns the user has dragged to a width.
    columns: HashMap<String, Pixels>,
    pub grid: Grid,
}

impl ListState {
    pub fn new(cx: &mut App) -> Self {
        ListState {
            scroll: UniformListScrollHandle::new(),
            sideways: ScrollHandle::new(),
            focus: cx.focus_handle(),
            rows: BTreeMap::new(),
            count: 0,
            select: Select::None,
            asked: 0..0,
            seen: 0..0,
            selected: Vec::new(),
            ahead: None,
            at: None,
            anchor: None,
            carries: HashMap::new(),
            waiting: None,
            tickets: 0,
            revealed: None,
            per_line: 1,
            width: None,
            columns: HashMap::new(),
            grid: Grid::default(),
        }
    }

    pub fn set_node(&mut self, node: &Node) {
        self.count = count_of(node);
        self.select = match node.props.text("select") {
            Some("one") => Select::One,
            Some("many") => Select::Many,
            Some("cells") => Select::Cells,
            _ => Select::None,
        };
        self.selected = match node.props.text("selected") {
            Some(one) if !one.is_empty() => vec![one.into()],
            _ => node.props.texts("selected").to_vec(),
        };
        self.grid.set_node(node);
        let count = self.count;
        self.rows.retain(|i, _| *i < count);
        let last = count.checked_sub(1);
        self.at = self.at.and_then(|i| last.map(|l| i.min(l)));
        self.anchor = self.anchor.filter(|i| *i < count);
        let reveal = node.props.number("reveal").map(|n| n.max(0.) as usize);
        if reveal != self.revealed {
            self.revealed = reveal;
            if let Some(row) = reveal {
                self.reveal(row);
            }
        }
    }

    /// Take rows the panel gave.
    pub fn take(&mut self, new: Rows) {
        if new.fresh {
            self.rows.clear();
            let chosen: HashSet<&String> = self.chosen().iter().collect();
            let carries = &self.carries;
            let kept = (carries.iter())
                .filter(|(k, _)| chosen.contains(k))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            self.carries = kept;
        }
        if self.asked.is_empty() {
            // They came with the list, unasked.
            self.asked = new.start..new.start + new.rows.len();
        }
        for (i, row) in new.rows.into_iter().enumerate() {
            if let Some(what) = row.props.get("drag") {
                self.carries.insert(row.key.clone(), words(Some(what)));
            }
            self.rows.insert(new.start + i, Arc::new(row));
        }
        self.grid.take(&self.rows);
        // The keyboard stays on its row when rows come or go above it.
        if new.fresh
            && self.select != Select::Cells
            && let Some(key) = self.chosen().last()
            && let Some(i) = self.index_of(key)
        {
            self.at = Some(i);
        }
    }

    /// The panel has answered up to event `seq`.
    pub fn settle(&mut self, seq: u64) {
        if self.ahead.as_ref().is_some_and(|(_, s)| *s <= seq) {
            self.ahead = None;
        }
    }

    pub fn chosen(&self) -> &[String] {
        self.ahead.as_ref().map_or(&self.selected, |(k, _)| k)
    }

    fn index_of(&self, key: &str) -> Option<usize> {
        self.rows.iter().find(|(_, r)| r.key == key).map(|(i, _)| *i)
    }

    /// The row the keyboard is on: the one chosen last, if nothing has moved it.
    fn cursor(&self) -> Option<usize> {
        self.at.or_else(|| self.index_of(self.chosen().last()?))
    }

    /// Scroll just far enough to show a row.
    pub fn reveal(&mut self, row: usize) {
        let line = row / self.per_line;
        // `Nearest` in the list's own words: nothing moves when the row is on screen.
        if self.seen.is_empty() || !self.seen.contains(&row) || row + self.per_line >= self.seen.end {
            self.scroll.scroll_to_item(line, ScrollStrategy::Nearest);
        }
    }

    /// The rows to ask for, now that these are on screen; None when they are on hand or on the way.
    /// More are asked for well before the edge of those comes on screen, so scrolling shows no gaps.
    fn needs(&mut self, seen: Range<usize>) -> Option<Range<usize>> {
        self.seen = seen.clone();
        let around = AROUND.max(seen.len() * 2);
        let wide = |by: usize| seen.start.saturating_sub(by)..(seen.end + by).min(self.count);
        let near = wide(around / 2);
        if seen.is_empty() || (self.asked.start <= near.start && near.end <= self.asked.end) {
            return None;
        }
        self.asked = wide(around);
        Some(self.asked.clone())
    }

    /// The rows chosen when `want` is done to rows whose keys, from row `start`, are `keys`.
    fn choose(&self, want: Want, start: usize, keys: &[String]) -> Vec<String> {
        if self.select == Select::Cells {
            return self.grid.choose(want, self.chosen(), keys);
        }
        let key = |i: usize| i.checked_sub(start).and_then(|i| keys.get(i)).cloned();
        match want {
            Want::Only | Want::Cell { .. } => keys.first().cloned().into_iter().collect(),
            Want::All => {
                // The row the keyboard is on stays it, by being last.
                let mut all = keys.to_vec();
                if let Some(i) = self.cursor().and_then(|i| i.checked_sub(start))
                    && i < all.len()
                {
                    let k = all.remove(i);
                    all.push(k);
                }
                all
            }
            Want::Run { from, to, add } => {
                let mut run: Vec<String> = (from.min(to)..=from.max(to)).filter_map(key).collect();
                if to < from {
                    run.reverse();
                }
                let mut chosen = if add { self.chosen().to_vec() } else { Vec::new() };
                chosen.retain(|k| !run.contains(k));
                chosen.extend(run);
                chosen
            }
        }
    }

    /// The keys of `range`, if every row of it is on hand.
    fn keys(&self, range: Range<usize>) -> Option<Vec<String>> {
        range.map(|i| Some(self.rows.get(&i)?.key.clone())).collect()
    }
}

impl PanelView {
    // ---- Choosing ----

    /// Tell the panel which rows are chosen now, and show it at once.
    pub(crate) fn select_rows(&mut self, list: &str, keys: Vec<String>, cx: &mut Context<Self>) -> u64 {
        let event = Event::selected(list, keys.clone());
        let seq = self.send(event, cx);
        if let Some(l) = self.lists.get_mut(list) {
            l.ahead = Some((keys, seq));
        }
        cx.notify();
        seq
    }

    /// Do `want` to rows of a list, asking the panel for their keys first if they aren't on hand.
    pub(crate) fn want(&mut self, list: &str, range: Range<usize>, want: Want, cx: &mut Context<Self>) {
        let Some(l) = self.lists.get_mut(list) else { return };
        if let Some(keys) = l.keys(range.clone()) {
            l.waiting = None;
            let chosen = l.choose(want, range.start, &keys);
            self.select_rows(list, chosen, cx);
            return;
        }
        l.tickets += 1;
        let ticket = l.tickets;
        l.waiting = Some((ticket, want));
        self.ask(
            Ask::Keys {
                list: list.into(),
                range,
                ticket,
            },
            cx,
        );
    }

    pub(crate) fn keys_came(
        &mut self,
        list: String,
        ticket: u64,
        start: usize,
        keys: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        let Some(l) = self.lists.get_mut(&list) else {
            return;
        };
        // Something else was chosen since.
        let Some((_, want)) = l.waiting.take_if(|(t, _)| *t == ticket) else {
            return;
        };
        if l.select == Select::Cells {
            l.grid.learn(start, &keys);
        }
        let chosen = l.choose(want, start, &keys);
        self.select_rows(&list, chosen, cx);
    }

    /// Click row `ix`, whose key is `key`.
    fn choose_row(&mut self, list: &str, ix: usize, key: &str, mods: Mods, cx: &mut Context<Self>) {
        let Some(l) = self.lists.get_mut(list) else { return };
        l.at = Some(ix);
        if l.select == Select::Many && mods.shift {
            let from = l.anchor.unwrap_or(ix);
            l.anchor = Some(from);
            let want = Want::Run {
                from,
                to: ix,
                add: mods.ctrl,
            };
            self.want(list, from.min(ix)..from.max(ix) + 1, want, cx);
            return;
        }
        l.anchor = Some(ix);
        l.waiting = None;
        let mut chosen = match l.select == Select::Many && mods.ctrl {
            true => l.chosen().to_vec(),
            false => Vec::new(),
        };
        match chosen.iter().position(|k| k == key) {
            Some(i) => {
                chosen.remove(i);
            }
            None => chosen.push(key.into()),
        }
        self.select_rows(list, chosen, cx);
    }

    /// Move the keyboard to row `to`.
    fn go(&mut self, list: &str, to: usize, shift: bool, cx: &mut Context<Self>) {
        let Some(l) = self.lists.get_mut(list) else { return };
        let from = l.anchor.or(l.cursor()).unwrap_or(to);
        l.at = Some(to);
        l.reveal(to);
        if shift && l.select == Select::Many {
            l.anchor = Some(from);
            let want = Want::Run { from, to, add: false };
            self.want(list, from.min(to)..from.max(to) + 1, want, cx);
        } else {
            l.anchor = Some(to);
            self.want(list, to..to + 1, Want::Only, cx);
        }
    }

    fn list_key(&mut self, list: &str, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(l) = self.lists.get(list) else { return };
        let k = &ev.keystroke;
        let held = mods(k.modifiers, cx);
        // A key typed in something the row holds is that thing's.
        if !l.focus.is_focused(window) || l.count == 0 || l.select == Select::None || held.alt {
            return;
        }
        if l.select == Select::Cells {
            return self.cell_key(list, ev, cx);
        }
        let (last, per) = (l.count - 1, l.per_line);
        let page = (l.seen.len().saturating_sub(per)).max(per);
        let now = l.cursor();
        let step = |by: isize| match now {
            None => 0,
            Some(i) => i.saturating_add_signed(by).min(last),
        };
        let row = now.and_then(|i| l.rows.get(&i)).cloned();
        let open = row
            .as_ref()
            .and_then(|r| r.props.get("open").map(|_| r.props.flag("open")));
        let to = match k.key.as_str() {
            "a" if held.ctrl && l.select == Select::Many => {
                self.want(list, 0..last + 1, Want::All, cx);
                None
            }
            _ if held.ctrl => return,
            "up" => Some(step(-(per as isize))),
            "down" => Some(step(per as isize)),
            "home" => Some(0),
            "end" => Some(last),
            "pageup" => Some(step(-(page as isize))),
            "pagedown" => Some(step(page as isize)),
            "left" if per > 1 => Some(step(-1)),
            "right" if per > 1 => Some(step(1)),
            "left" if open == Some(true) => return self.fold(list, row, false, cx),
            "right" if open == Some(false) => return self.fold(list, row, true, cx),
            // To the row this one is under, and into the one that is open.
            "left" => now.and_then(|i| parent(&l.rows, i)),
            "right" if open == Some(true) => Some(step(1)),
            "enter" | "space" => {
                if let Some(r) = row {
                    self.opened(list, &r.key, cx);
                }
                None
            }
            _ => return,
        };
        cx.stop_propagation();
        if let Some(to) = to {
            self.go(list, to, held.shift, cx);
        }
    }

    fn fold(&mut self, list: &str, row: Option<Arc<Node>>, open: bool, cx: &mut Context<Self>) {
        cx.stop_propagation();
        if let Some(row) = row {
            let event = Event::folded(list, row.key.clone(), open);
            self.send(event, cx);
        }
    }

    pub(crate) fn opened(&mut self, list: &str, row: &str, cx: &mut Context<Self>) {
        let event = Event::opened(list, row);
        self.send(event, cx);
    }

    // ---- Drawing ----

    pub(crate) fn draw_list(
        &mut self,
        node: &Node,
        room: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Drawn {
        let theme = cx.theme().clone();
        let Some(l) = self.lists.get_mut(&node.key) else {
            return Drawn::of(Empty);
        };
        let row_height = pixels(node, "row-height").unwrap_or(px(28.)).max(px(8.));
        let width = l.width;
        l.per_line = per_line(node, width);
        let (per, count) = (l.per_line, l.count);
        let lines = count.div_ceil(per);
        let columns = (node.kind == "table").then(|| Rc::new(lay_out(node, &l.columns, width)));
        let (scroll, sideways, focus) = (l.scroll.clone(), l.sideways.clone(), l.focus.clone());

        let head = columns.as_ref().map(|c| self.draw_head(node, c, window, cx));
        let select = self.lists.get(&node.key).map(|l| l.select).unwrap_or_default();
        let look = Rc::new(Look {
            list: node.key.clone(),
            row_height,
            per,
            clicks_choose: matches!(select, Select::One | Select::Many),
            cells: select == Select::Cells,
            fills: node.props.get("fills") != Some(&lorewright_panel::Value::Flag(false)),
            menu: node.children.iter().any(|c| c.kind == "context-menu"),
            gap: pixels(node, "gap").unwrap_or(px(TILE_GAP)).max(px(0.)),
            columns: columns.clone(),
        });
        let rows = uniform_list(
            "rows",
            lines,
            cx.processor(move |v, lines: Range<usize>, window, cx| v.draw_lines(&look, lines, window, cx)),
        )
        .track_scroll(&scroll);

        let (measure, me) = (node.key.clone(), cx.entity().downgrade());
        let matters = columns.is_some() || node.props.number("tile-width").is_some();
        let (keyed, grabbed) = (node.key.clone(), node.key.clone());
        let mut d = div()
            .relative()
            .flex()
            .flex_col()
            .min_w_0()
            .overflow_hidden()
            .child(canvas_of(move |b, cx| {
                let _ = me.update(cx, |v, cx| {
                    let Some(l) = v.lists.get_mut(&measure) else {
                        return;
                    };
                    if l.width.replace(b.size.width) != Some(b.size.width) && matters {
                        // Once this draw is over: it takes the ones it is told of meanwhile as done.
                        let me = cx.entity();
                        cx.defer(move |cx| me.update(cx, |_, cx| cx.notify()));
                    }
                });
            }));
        let body = div()
            .id("list")
            .track_focus(&focus)
            .on_key_down(cx.listener(move |v, ev: &KeyDownEvent, window, cx| {
                v.list_key(&keyed, ev, window, cx);
            }))
            .when(select == Select::Cells, |d| {
                let list = node.key.clone();
                let (next, before) = (list.clone(), list.clone());
                d.key_context(crate::keys::CELLS)
                    .on_action(cx.listener(move |v, _: &NextCell, _, cx| v.next_cell(&next, false, cx)))
                    .on_action(cx.listener(move |v, _: &CellBefore, _, cx| v.next_cell(&before, true, cx)))
                    .capture_any_mouse_up(cx.listener(move |v, _, _, cx| v.cells_let_go(&list, cx)))
            })
            .flex()
            .flex_col()
            .w_full();
        let tallest = if self.env.inline.is_some() {
            px(TALLEST_INLINE)
        } else {
            px(TALLEST)
        };
        let natural = (row_height * lines as f32).min(tallest);
        let rows = match room {
            true => rows.flex_1().min_h_0(),
            false => rows.h(natural),
        };
        let inner = match &columns {
            Some(c) => body
                .overflow_x_scroll()
                .restrict_scroll_to_axis()
                .track_scroll(&sideways)
                .on_drag_move(cx.listener(move |v, ev: &DragMoveEvent<Grip>, _, cx| {
                    v.drag_column(&grabbed, ev, cx);
                }))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .w(c.width)
                        .min_w_full()
                        .when(room, |d| d.h_full())
                        .children(head)
                        .child(rows.w_full()),
                ),
            None => body.child(rows.w_full()),
        };
        d = d.child(if room { inner.flex_1().min_h_0() } else { inner });
        d = d
            .text_sm()
            .text_color(theme.foreground)
            .vertical_scrollbar(&scroll);
        if columns.is_some() {
            d = d.horizontal_scrollbar(&sideways);
        }
        Drawn::Around(d)
    }

    fn draw_lines(
        &mut self,
        look: &Rc<Look>,
        lines: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(l) = self.lists.get_mut(&look.list) else {
            return Vec::new();
        };
        let count = l.count;
        // The list measures itself by its first line, which says nothing of what is on screen, unless
        // it is scrolled to the top: then that may be all there is room for.
        let at_top = l.scroll.0.borrow().base_handle.offset().y > -look.row_height;
        if lines != (0..1) || at_top {
            let seen = lines.start * look.per..(lines.end * look.per).min(count);
            if let Some(range) = l.needs(seen) {
                let list = look.list.clone();
                self.ask(Ask::Rows { list, range }, cx);
            }
        }
        let Some(l) = self.lists.get(&look.list) else {
            return Vec::new();
        };
        let chosen: Rc<HashSet<String>> = Rc::new(l.chosen().iter().cloned().collect());
        let items = l.chosen().iter().filter_map(|k| l.carries.get(k).cloned());
        let all = Rc::new(Carried {
            items: items.collect(),
        });
        let mut out = Vec::with_capacity(lines.len());
        for line in lines {
            let cells = line * look.per..((line + 1) * look.per).min(count);
            if look.per == 1 {
                out.push(self.draw_row(look, line, &chosen, &all, window, cx));
                continue;
            }
            let mut across = div().flex().w_full().h(look.row_height);
            let short = look.per - cells.len();
            for ix in cells {
                let cell = self.draw_row(look, ix, &chosen, &all, window, cx);
                across = across.child(div().flex_1().min_w_0().h_full().p(look.gap / 2.).child(cell));
            }
            // The last line's tiles are as wide as the others'.
            across = across.children((0..short).map(|_| div().flex_1()));
            out.push(across.into_any_element());
        }
        out
    }

    fn draw_row(
        &mut self,
        look: &Rc<Look>,
        ix: usize,
        chosen: &Rc<HashSet<String>>,
        all: &Rc<Carried>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let tile = look.per > 1;
        let blank = div().w_full().map(|d| match tile {
            true => d.h_full(),
            false => d.h(look.row_height),
        });
        let Some(l) = self.lists.get(&look.list) else {
            return blank.into_any_element();
        };
        let Some(row) = l.rows.get(&ix).cloned() else {
            return blank.into_any_element();
        };
        let on = chosen.contains(&row.key);
        let here = l.focus.is_focused(window) && l.cursor() == Some(ix);
        let depth = row.props.number("depth");
        let place = Place::row(ix);

        let mut d = blank
            .flex()
            .items_center()
            .overflow_hidden()
            .border_1()
            .border_color(match here {
                true => theme.ring,
                false => gpui_kit::transparent_black(),
            })
            .when(look.cells, |d| {
                d.border_0().border_b_1().border_color(theme.border.opacity(0.6))
            })
            .when(tile, |d| d.rounded(theme.radius))
            .when(on, |d| d.bg(theme.list_active))
            .when(look.clicks_choose || row.props.flag("clicks"), |d| {
                d.cursor_pointer()
                    .when(!on, |d| d.hover(|s| s.bg(theme.list_hover)))
            })
            .when(row.props.flag("strong"), |d| d.font_weight(FontWeight::SEMIBOLD));

        let mut lead = None;
        if let Some(depth) = depth {
            let open = row.props.get("open").map(|_| row.props.flag("open"));
            lead = Some(self.draw_fold(look, &row, depth.max(0.) as f32, open, cx));
        }
        let whole = row.props.flag("whole");
        if let Some(columns) = look.columns.as_ref().filter(|_| !whole) {
            let now = look
                .cells
                .then(|| self.lists.get(&look.list).and_then(|l| l.grid.now(l.chosen())));
            let cells: Vec<&Node> = (row.children.iter())
                .filter(|c| c.kind != "context-menu")
                .collect();
            for (i, column) in columns.all.iter().enumerate() {
                let mut cell = div()
                    .flex()
                    .items_center()
                    .flex_shrink_0()
                    .h_full()
                    .w(column.width)
                    .px(px(6.))
                    .overflow_hidden()
                    .when(column.end, |d| d.justify_end());
                if i == 0 {
                    cell = cell.children(lead.take());
                }
                if let Some(c) = cells.get(i) {
                    // One line, unless it asks for more.
                    if c.props.number("lines").is_none_or(|n| n <= 1.) {
                        cell = cell.truncate();
                    }
                    cell = cell.child(self.draw(c, place.child(i), window, cx));
                }
                if look.cells {
                    let typed = (cells.get(i)).is_some_and(|c| c.walk().any(|n| n.kind == "input"));
                    let at = CellAt {
                        row: ix,
                        key: &row.key,
                        column: i,
                        typed,
                    };
                    let now = now.clone().flatten();
                    d = d.child(self.dress_cell(cell, look, column, at, now.as_ref(), cx));
                    continue;
                }
                d = d.child(cell);
            }
        } else {
            let gap = pixels(&row, "gap").unwrap_or(px(GAP));
            d = d
                .gap(gap)
                .px(px(if look.cells { 10. } else { 6. }))
                .children(lead)
                .children(self.draw_children(&row, place, window, cx));
        }
        d = dress(d, &row, &self.env.host, cx);
        // A tile's own border gives way to what says it is chosen.
        d = match tile {
            true if here => d.border_color(theme.ring),
            true if on => d.border_color(theme.primary),
            _ => d,
        };
        let d = self.answers(d.id(SharedString::from(row.key.clone())), &row, cx);
        if look.cells {
            // Each cell answers for itself.
            return d.into_any_element();
        }
        let d = self.row_answers(d, look, ix, &row, on, all, cx);
        d.into_any_element()
    }

    /// The indent of a row in a tree, and its arrow if it folds.
    fn draw_fold(
        &self,
        look: &Rc<Look>,
        row: &Arc<Node>,
        depth: f32,
        open: Option<bool>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let indent = div().flex().flex_shrink_0().items_center().pl(px(depth * INDENT));
        let Some(open) = open else {
            return indent.child(div().w(px(16.))).into_any_element();
        };
        let (list, row) = (look.list.clone(), row.clone());
        let arrow = if open { "chevron-down" } else { "chevron-right" };
        let quiet = cx.theme().muted_foreground;
        indent
            .child(
                div()
                    .id("fold")
                    .w(px(16.))
                    .h_full()
                    .cursor_pointer()
                    .child(icon(arrow).size(px(14.)).text_color(quiet))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.fold(&list, Some(row.clone()), !open, cx);
                    })),
            )
            .into_any_element()
    }

    /// What a row does when it is clicked, opened, dragged or asked for its menu.
    #[allow(clippy::too_many_arguments)]
    fn row_answers(
        &mut self,
        mut d: Stateful<Div>,
        look: &Rc<Look>,
        ix: usize,
        row: &Arc<Node>,
        on: bool,
        all: &Rc<Carried>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let clicks = row.props.flag("clicks");
        let (list, key) = (look.list.clone(), row.key.clone());
        let choose = look.clicks_choose;
        d = d.on_click(cx.listener({
            let (list, key) = (list.clone(), key.clone());
            move |v, ev: &ClickEvent, window, cx| {
                cx.stop_propagation();
                if let Some(l) = v.lists.get(&list) {
                    l.focus.focus(window, cx);
                }
                let times = ev.click_count();
                if choose && times == 1 {
                    v.choose_row(&list, ix, &key, mods(ev.modifiers(), cx), cx);
                }
                if clicks {
                    v.clicked(&key, ev, cx);
                } else if times == 2 {
                    v.opened(&list, &key, cx);
                }
            }
        }));
        if clicks {
            let key = key.clone();
            d = d.on_aux_click(cx.listener(move |v, ev: &ClickEvent, _, cx| {
                if ev.is_middle_click() {
                    cx.stop_propagation();
                    v.send(Event::Clicked(click(&key, ev, cx)), cx);
                }
            }));
        }
        let menu = look.menu || row.children.iter().any(|c| c.kind == "context-menu");
        if menu || choose {
            let (list, key) = (list.clone(), key.clone());
            d = d.on_mouse_down(
                MouseButton::Right,
                cx.listener(move |v, ev: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    if let Some(l) = v.lists.get(&list) {
                        l.focus.focus(window, cx);
                    }
                    if on || !choose {
                        v.open_context_menu(Some(list.clone()), &key, ev.position, window, cx);
                        return;
                    }
                    if let Some(l) = v.lists.get_mut(&list) {
                        (l.at, l.anchor) = (Some(ix), Some(ix));
                    }
                    // The menu may be about what is chosen, so it waits for the panel to know.
                    let seq = v.select_rows(&list, vec![key.clone()], cx);
                    v.after(seq, menu_later(&list, &key, ev.position));
                }),
            );
        }
        if let Some(what) = row.props.get("drag") {
            // One that is chosen takes the others along.
            d = carry(
                d,
                match on {
                    true => (**all).clone(),
                    false => Carried {
                        items: vec![words(Some(what))],
                    },
                },
            );
        }
        d
    }

    // ---- Columns ----

    fn draw_head(
        &mut self,
        table: &Node,
        columns: &Rc<Columns>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let grid = table.props.text("select") == Some("cells");
        let sorted = table.props.text("sort").unwrap_or_default().to_string();
        let down = table.props.flag("descending");
        let mut head = h_flex()
            .flex_shrink_0()
            .items_start()
            .w_full()
            .border_b_1()
            .border_color(theme.border)
            .when(grid, |d| d.bg(theme.table_head));
        let heads: Vec<&Node> = heads(table).collect();
        for (i, (column, node)) in columns.all.iter().zip(heads).enumerate() {
            let p = &node.props;
            let by_this = !sorted.is_empty() && column.value == sorted;
            let key = node.key.clone();
            let label = h_flex()
                .id("sort")
                .gap_1()
                .h(px(24.))
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.muted_foreground)
                .when(column.end, |d| d.justify_end())
                .child(
                    div()
                        .truncate()
                        .child(p.text("text").unwrap_or_default().to_string()),
                )
                .when(by_this, |d| {
                    let arrow = if down { "arrow-down" } else { "arrow-up" };
                    d.text_color(theme.foreground).child(icon(arrow).size(px(12.)))
                })
                .when(p.flag("sortable"), |d| {
                    d.cursor_pointer()
                        .hover(|s| s.text_color(theme.foreground))
                        .on_click(cx.listener(move |v, ev: &ClickEvent, _, cx| v.clicked(&key, ev, cx)))
                });
            let under = self.draw_children(node, Place::row(usize::MAX).across(false).child(i), window, cx);
            let mut cell = div()
                .relative()
                .flex()
                .flex_col()
                .flex_shrink_0()
                .w(column.width)
                .px(px(if grid { 10. } else { 6. }))
                .when(grid, |d| d.h(px(30.)).justify_center())
                .when(grid && i + 1 < columns.all.len(), |d| {
                    d.border_r_1().border_color(theme.border.opacity(0.6))
                })
                .child(label);
            if !under.is_empty() {
                cell = cell.child(div().flex().flex_col().pb_1().children(under));
            }
            if p.flag("resizable") {
                let grip = Grip {
                    list: table.key.clone(),
                    column: column.value.clone(),
                    left: column.left,
                };
                cell = cell.child(
                    div()
                        .id("grip")
                        .absolute()
                        .top_0()
                        .right_0()
                        .w(px(6.))
                        .h(px(24.))
                        .cursor_col_resize()
                        .hover(|s| s.bg(theme.border))
                        .on_drag(grip, |g, _, _, cx| {
                            cx.stop_propagation();
                            cx.new(|_| g.clone())
                        }),
                );
            }
            let tip = p.text("tip").map(str::to_string);
            let cell = cell.id(i);
            head = head.child(match tip {
                Some(tip) => cell.tooltip(move |window, cx| {
                    gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
                }),
                None => cell,
            });
        }
        head.into_any_element()
    }

    fn drag_column(&mut self, list: &str, ev: &DragMoveEvent<Grip>, cx: &mut Context<Self>) {
        let grip = ev.drag(cx).clone();
        let Some(l) = self.lists.get_mut(list).filter(|_| grip.list == list) else {
            return;
        };
        // `offset` is how far it is scrolled sideways, and never above zero.
        let left = ev.bounds.left() + l.sideways.offset().x + grip.left;
        let width = (ev.event.position.x - left).max(px(NARROWEST));
        l.columns.insert(grip.column, width);
        cx.notify();
    }
}

/// How a list's rows are drawn: what is the same for all of them.
pub(crate) struct Look {
    pub list: String,
    row_height: Pixels,
    per: usize,
    clicks_choose: bool,
    /// Its cells are chosen one by one.
    pub cells: bool,
    /// What is chosen has a corner to drag, to fill the cells under it.
    pub fills: bool,
    /// The list has a menu for its rows.
    menu: bool,
    /// The room between tiles.
    gap: Pixels,
    pub columns: Option<Rc<Columns>>,
}

/// The edge of a column being dragged.
#[derive(Clone)]
struct Grip {
    list: String,
    column: String,
    left: Pixels,
}

impl Render for Grip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

#[derive(Debug, PartialEq)]
pub(crate) struct Column {
    pub value: String,
    left: Pixels,
    width: Pixels,
    pub end: bool,
    /// Its cells only name their row.
    pub label: bool,
}

#[derive(Debug, PartialEq)]
pub(crate) struct Columns {
    pub all: Vec<Column>,
    /// Theirs together, which may be more than the table has.
    width: Pixels,
}

pub(crate) fn heads(table: &Node) -> impl Iterator<Item = &Node> {
    table.children.iter().filter(|c| c.kind == "column-head")
}

/// The columns' widths in a table `room` wide: what the user dragged them to or the panel gave them,
/// and for the ones that `grow` or say nothing, a share of what is left.
fn lay_out(table: &Node, dragged: &HashMap<String, Pixels>, room: Option<Pixels>) -> Columns {
    const LEAST: f32 = 60.;
    let name = |h: &Node| words(h.props.get("value"));
    let fixed = |h: &Node| dragged.get(&name(h)).copied().or(pixels(h, "width"));
    let share = |h: &Node| match fixed(h) {
        Some(_) => 0.,
        None => h.props.number("grow").unwrap_or(1.).max(0.1) as f32,
    };
    let taken: f32 = heads(table).filter_map(fixed).map(f32::from).sum();
    let shares: f32 = heads(table).map(share).sum();
    let spare = (room.map_or(0., f32::from) - taken).max(0.);
    let mut left = px(0.);
    let all = heads(table)
        .map(|h| {
            let least = pixels(h, "min-width").unwrap_or(px(LEAST));
            let width = fixed(h).unwrap_or_else(|| px((spare * share(h) / shares).floor()).max(least));
            let at = left;
            left += width;
            Column {
                value: name(h),
                left: at,
                width,
                end: h.props.flag("end"),
                label: h.props.flag("label"),
            }
        })
        .collect();
    Columns { all, width: left }
}

/// How many rows go side by side.
fn per_line(list: &Node, width: Option<Pixels>) -> usize {
    if let Some(n) = list.props.number("columns") {
        return (n as usize).max(1);
    }
    let Some(tile) = list.props.number("tile-width").filter(|w| *w > 0.) else {
        return 1;
    };
    ((width.map_or(tile, |w| f64::from(f32::from(w))) / tile) as usize).max(1)
}

/// The nearest row above that this one is under, of the rows on hand.
fn parent(rows: &BTreeMap<usize, Arc<Node>>, ix: usize) -> Option<usize> {
    let depth = |r: &Node| r.props.number("depth").unwrap_or(0.);
    let mine = depth(rows.get(&ix)?);
    let mut above = rows.range(..ix).rev();
    above.find(|(_, r)| depth(r) < mine).map(|(i, _)| *i)
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use lorewright_panel::{item, list, text};

    use super::*;

    fn rows(range: Range<usize>, fresh: bool) -> Rows {
        Rows {
            list: "l".into(),
            start: range.start,
            rows: range.map(|i| item(format!("r{i}"), [text("x")])).collect(),
            fresh,
        }
    }

    fn state(count: usize, cx: &mut App) -> ListState {
        let mut l = ListState::new(cx);
        l.set_node(&list("l", count, 20.).prop("select", "many"));
        l
    }

    #[gpui_kit::test]
    fn rows_are_asked_for_once_with_some_to_spare(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let mut l = state(1000, cx);
            assert_eq!(l.needs(100..120), Some(60..160));
            assert_eq!(l.needs(105..125), None);
            // Before the edge of what is on hand is on screen.
            assert_eq!(l.needs(130..150), Some(90..190));
            assert_eq!(l.needs(200..205), Some(170..235));
            assert_eq!(l.needs(980..1000), Some(940..1000));
            assert_eq!(l.needs(975..995), None);
            // More rows came at the end, and they are on screen.
            l.set_node(&list("l", 1001, 20.));
            assert_eq!(l.needs(986..1001), Some(956..1001));
        });
    }

    #[gpui_kit::test]
    fn choosing(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let mut l = state(10, cx);
            l.take(rows(0..10, true));
            let keys = l.keys(2..6).unwrap();
            let run = |l: &ListState, from, to, add| l.choose(Want::Run { from, to, add }, 2, &keys);
            assert_eq!(run(&l, 2, 5, false), ["r2", "r3", "r4", "r5"]);
            // Upwards: the row clicked is last.
            assert_eq!(run(&l, 5, 3, false), ["r5", "r4", "r3"]);
            l.selected = vec!["r9".into(), "r3".into()];
            assert_eq!(run(&l, 3, 4, true), ["r9", "r3", "r4"]);
            l.at = Some(4);
            let all = l.choose(Want::All, 0, &l.keys(0..10).unwrap());
            assert_eq!((all.len(), all[9].as_str()), (10, "r4"));
            assert_eq!(l.keys(5..11), None);
        });
    }

    #[gpui_kit::test]
    fn the_keyboard_stays_on_its_row_when_rows_move(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let mut l = state(5, cx);
            l.take(rows(0..5, true));
            l.selected = vec!["r2".into()];
            l.at = Some(2);
            // Two rows came in above.
            l.set_node(&list("l", 7, 20.).prop("selected", vec!["r2".to_string()]));
            let mut moved = rows(0..5, true);
            moved.rows.insert(0, item("new1", []));
            moved.rows.insert(0, item("new2", []));
            l.take(moved);
            assert_eq!(l.cursor(), Some(4));
        });
    }

    #[test]
    fn columns_share_what_is_left() {
        let head = |v: &str| Node::new("column-head").prop("value", v);
        let table =
            Node::new("table").children([head("a").width(100.), head("b"), head("c").prop("grow", 3)]);
        let widths = |c: &Columns| c.all.iter().map(|c| f32::from(c.width)).collect::<Vec<_>>();
        let c = lay_out(&table, &HashMap::new(), Some(px(500.)));
        assert_eq!((widths(&c), c.width), (vec![100., 100., 300.], px(500.)));
        assert_eq!(c.all[2].left, px(200.));
        // Dragged wide, the others keep a readable width and the table scrolls sideways.
        let c = lay_out(&table, &[("a".to_string(), px(480.))].into(), Some(px(500.)));
        assert_eq!((widths(&c), c.width), (vec![480., 60., 60.], px(600.)));
    }

    #[test]
    fn tiles_fill_the_line() {
        let tiles = list("l", 9, 80.).prop("tile-width", 120);
        assert_eq!(per_line(&tiles, Some(px(500.))), 4);
        assert_eq!(per_line(&tiles, Some(px(50.))), 1);
        assert_eq!(per_line(&list("l", 9, 80.).prop("columns", 3), None), 3);
    }
}
