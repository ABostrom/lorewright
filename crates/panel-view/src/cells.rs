//! A table whose cells are chosen, typed in and filled as a spreadsheet's are (`select: cells`).
//! What is chosen lives here and in the panel; what is typed only in the panel, which puts a box in
//! the cell.

use std::collections::{BTreeMap, HashMap};
use std::ops::RangeInclusive;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_panel::{Event, Mods, Node, Props};

use crate::control::words;
use crate::list::{Column, Look, Want, heads};
use crate::over::menu_later;
use crate::view::{PanelView, mods};

/// The square one drags to fill the cells under what is chosen.
const HANDLE: f32 = 7.;

/// The table's cells, as far as choosing goes.
#[derive(Default)]
pub(crate) struct Grid {
    /// The columns, and whether each only names its row.
    columns: Vec<(String, bool)>,
    /// Where the rows seen so far are, and the ones that go across all the columns.
    at: HashMap<String, usize>,
    whole: HashMap<usize, bool>,
    /// The mouse is down and choosing.
    dragging: bool,
    /// The row the fill has been dragged to.
    filling: Option<usize>,
    /// What was typed on a cell and the panel hasn't put a box there for yet, with the event that
    /// told it.
    pub typed: Option<(u64, String)>,
}

/// What is chosen, by the numbers of the rows and columns.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Now {
    /// Where choosing began, and where it is.
    from: (usize, usize),
    to: (usize, usize),
    filling: Option<usize>,
}

impl Now {
    fn rows(&self) -> RangeInclusive<usize> {
        self.from.0.min(self.to.0)..=self.from.0.max(self.to.0)
    }

    fn columns(&self) -> RangeInclusive<usize> {
        self.from.1.min(self.to.1)..=self.from.1.max(self.to.1)
    }

    /// The rows a fill would write in.
    fn fills(&self) -> Option<RangeInclusive<usize>> {
        let (to, rows) = (self.filling?, self.rows());
        match to {
            to if to > *rows.end() => Some(rows.end() + 1..=to),
            to if to < *rows.start() => Some(to..=rows.start() - 1),
            _ => None,
        }
    }
}

/// The cell being drawn.
pub(crate) struct CellAt<'a> {
    pub row: usize,
    pub key: &'a str,
    pub column: usize,
    /// A box is open in it.
    pub typed: bool,
}

impl Grid {
    pub fn set_node(&mut self, table: &Node) {
        self.columns = heads(table)
            .map(|h| (words(h.props.get("value")), h.props.flag("label")))
            .collect();
    }

    /// Learn where rows are.
    pub fn take(&mut self, rows: &BTreeMap<usize, Arc<Node>>) {
        for (i, r) in rows {
            self.at.insert(r.key.clone(), *i);
            self.whole.insert(*i, r.props.flag("whole"));
        }
    }

    fn cell(&self, key: &str) -> Option<(usize, usize)> {
        let (row, column) = key.rsplit_once('\t')?;
        let column = self.columns.iter().position(|(v, _)| v == column)?;
        Some((*self.at.get(row)?, column))
    }

    pub fn now(&self, chosen: &[String]) -> Option<Now> {
        let from = self.cell(chosen.first()?)?;
        Some(Now {
            from,
            to: self.cell(chosen.get(1).unwrap_or(&chosen[0])).unwrap_or(from),
            filling: self.filling,
        })
    }

    fn key(&self, row: &str, column: usize) -> String {
        format!("{row}\t{}", self.columns.get(column).map_or("", |(v, _)| v))
    }

    /// The first and the last of the columns one can choose in.
    fn ends(&self) -> Option<(usize, usize)> {
        let choosable = |(_, label): &(String, bool)| !label;
        let first = self.columns.iter().position(choosable)?;
        Some((first, self.columns.iter().rposition(choosable)?))
    }

    /// The corners when `want` is done to rows with these keys.
    pub fn choose(&self, want: Want, chosen: &[String], keys: &[String]) -> Vec<String> {
        let Some((first, last)) = keys.first().zip(keys.last()) else {
            return chosen.to_vec();
        };
        match want {
            Want::Cell { column, extend } => {
                let key = self.key(first, column);
                match chosen.first().filter(|_| extend) {
                    Some(from) => vec![from.clone(), key],
                    None => vec![key.clone(), key],
                }
            }
            _ => match self.ends() {
                Some((a, b)) => vec![self.key(first, a), self.key(last, b)],
                None => chosen.to_vec(),
            },
        }
    }

    /// Where a row is, learned from its key alone.
    pub fn learn(&mut self, start: usize, keys: &[String]) {
        for (i, k) in keys.iter().enumerate() {
            self.at.insert(k.clone(), start + i);
        }
    }

    /// The panel has answered what was typed, without a box for it.
    pub fn answered(&mut self, seq: u64) {
        self.typed.take_if(|(s, _)| *s <= seq);
    }

    /// From row `from` to `to`, and past the rows with no cells there.
    fn land(&self, from: usize, to: usize, count: usize) -> usize {
        let no_cells = |i: usize| self.whole.get(&i).copied().unwrap_or(false);
        let mut i = to;
        while no_cells(i) {
            i = match to >= from {
                true if i + 1 < count => i + 1,
                false if i > 0 => i - 1,
                _ => return from,
            };
        }
        i
    }
}

impl PanelView {
    /// Choose from a cell to itself, or on from where choosing began.
    fn choose_cell(&mut self, list: &str, row: &str, column: usize, extend: bool, cx: &mut Context<Self>) {
        let Some(l) = self.lists.get(list) else { return };
        let want = Want::Cell { column, extend };
        let chosen = l.grid.choose(want, l.chosen(), &[row.to_string()]);
        if chosen != l.chosen() {
            self.select_rows(list, chosen, cx);
        }
    }

    pub(crate) fn cell_key(&mut self, list: &str, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let k = &ev.keystroke;
        let held = mods(k.modifiers, cx);
        let plain = !(k.modifiers.control || k.modifiers.platform);
        let writes = k
            .key_char
            .clone()
            .filter(|c| plain && !c.chars().any(char::is_control));
        let Some(l) = self.lists.get_mut(list) else { return };
        if let Some((_, typed)) = &mut l.grid.typed {
            // The box is on its way.
            if let Some(c) = writes {
                typed.push_str(&c);
            } else if k.key == "backspace" {
                typed.pop();
            }
            return cx.stop_propagation();
        }
        let Some(now) = l.grid.now(l.chosen()) else {
            // The first arrow, or Ctrl A, begins at the top.
            if let ("up" | "down" | "left" | "right" | "home", Some((first, _))) =
                (k.key.as_str(), l.grid.ends())
            {
                let row = l.grid.land(0, 0, l.count);
                self.go_cell(list, row, first, false, cx);
                cx.stop_propagation();
            }
            return;
        };
        let (first, last) = l.grid.ends().unwrap_or_default();
        // Shift moves the far corner, and without it one starts from where choosing began.
        let (row, column) = if held.shift { now.to } else { now.from };
        let page = l.seen.len().max(2) - 1;
        let bottom = l.count.saturating_sub(1);
        let key = l.chosen().first().cloned().unwrap_or_default();
        let to = match k.key.as_str() {
            "a" if held.ctrl => return self.all_cells(list, cx),
            "v" if held.ctrl => {
                let clip = cx.read_from_clipboard().and_then(|c| c.text());
                if let Some(text) = clip.filter(|t| !t.is_empty()) {
                    let props = Props::new().with("key", list).with("text", text);
                    self.send(Event::other("pasted", props), cx);
                }
                return cx.stop_propagation();
            }
            "up" if held.ctrl => (0, column),
            "down" if held.ctrl => (bottom, column),
            "left" if held.ctrl => (row, first),
            "right" if held.ctrl => (row, last),
            "home" if held.ctrl => (0, first),
            "end" if held.ctrl => (bottom, last),
            _ if held.ctrl => return,
            "up" => (row.saturating_sub(1), column),
            "down" => ((row + 1).min(bottom), column),
            "left" => (row, column.saturating_sub(1).max(first)),
            "right" => (row, (column + 1).min(last)),
            "home" => (row, first),
            "end" => (row, last),
            "pageup" => (row.saturating_sub(page), column),
            "pagedown" => ((row + page).min(bottom), column),
            "enter" => {
                cx.stop_propagation();
                return self.opened(list, &key, cx);
            }
            "f2" => {
                cx.stop_propagation();
                return self.type_in(list, key, None, cx);
            }
            _ => {
                if let Some(c) = writes {
                    cx.stop_propagation();
                    self.type_in(list, key, Some(c), cx);
                }
                return;
            }
        };
        cx.stop_propagation();
        let row = l.grid.land(row, to.0, l.count);
        self.go_cell(list, row, to.1, held.shift, cx);
    }

    /// Tab: done with this cell, and on to the one beside it.
    pub(crate) fn next_cell(&mut self, list: &str, back: bool, cx: &mut Context<Self>) {
        self.finish_all(None, cx);
        let Some(l) = self.lists.get(list) else { return };
        let (Some(now), Some((first, last))) = (l.grid.now(l.chosen()), l.grid.ends()) else {
            return cx.propagate();
        };
        let (row, column) = now.from;
        let to = match back {
            true if column > first => column - 1,
            false if column < last => column + 1,
            _ => column,
        };
        self.go_cell(list, row, to, false, cx);
    }

    fn go_cell(&mut self, list: &str, row: usize, column: usize, extend: bool, cx: &mut Context<Self>) {
        let Some(l) = self.lists.get_mut(list) else { return };
        l.reveal(row);
        self.want(list, row..row + 1, Want::Cell { column, extend }, cx);
    }

    fn all_cells(&mut self, list: &str, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let count = self.lists.get(list).map_or(0, |l| l.count);
        self.want(list, 0..count, Want::All, cx);
    }

    /// Ask for a box in a cell; what is typed until it is there goes in it.
    fn type_in(&mut self, list: &str, cell: String, text: Option<String>, cx: &mut Context<Self>) {
        let mut props = Props::new().with("key", list).with("cell", cell);
        if let Some(t) = &text {
            props = props.with("text", t.clone());
        }
        let seq = self.send(Event::other("typed", props), cx);
        if let Some(l) = self.lists.get_mut(list) {
            l.grid.typed = text.map(|t| (seq, t));
        }
    }

    /// The mouse came up, wherever.
    pub(crate) fn cells_let_go(&mut self, list: &str, cx: &mut Context<Self>) {
        let Some(l) = self.lists.get_mut(list) else { return };
        l.grid.dragging = false;
        let Some(to) = l.grid.filling.take() else { return };
        cx.notify();
        let now = l.grid.now(l.chosen());
        let row = l.rows.get(&to).map(|r| r.key.clone());
        if let (Some(now), Some(row)) = (now, row)
            && !now.rows().contains(&to)
        {
            let cell = l.grid.key(&row, now.to.1);
            let props = Props::new().with("key", list).with("cell", cell);
            self.send(Event::other("filled", props), cx);
        }
    }

    fn cell_down(
        &mut self,
        list: &str,
        row: &str,
        at: (usize, usize),
        ev: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let held: Mods = mods(ev.modifiers, cx);
        let Some(l) = self.lists.get_mut(list) else { return };
        l.focus.focus(window, cx);
        let label = l.grid.columns.get(at.1).is_some_and(|(_, label)| *label);
        let key = l.grid.key(row, at.1);
        if label {
            // The row's number chooses the row, and with Shift the rows from the last one.
            let Some((first, last)) = l.grid.ends() else {
                return;
            };
            let from = l
                .chosen()
                .first()
                .and_then(|k| k.rsplit_once('\t'))
                .map(|(r, _)| r.to_string());
            let from = from.filter(|_| held.shift).unwrap_or_else(|| row.to_string());
            let chosen = vec![l.grid.key(&from, first), l.grid.key(row, last)];
            self.select_rows(list, chosen, cx);
        } else if held.ctrl {
            let click = lorewright_panel::Click::on(key);
            self.send(Event::Clicked(click), cx);
        } else if ev.click_count == 2 {
            self.opened(list, &key, cx);
        } else {
            l.grid.dragging = true;
            self.choose_cell(list, row, at.1, held.shift, cx);
        }
    }

    /// The mouse, over a cell.
    fn cell_over(&mut self, list: &str, row: &str, at: (usize, usize), cx: &mut Context<Self>) {
        let Some(l) = self.lists.get_mut(list) else { return };
        if l.grid.filling.is_some_and(|r| r != at.0) {
            l.grid.filling = Some(at.0);
            cx.notify();
        } else if l.grid.filling.is_none() && l.grid.dragging {
            let label = l.grid.columns.get(at.1).is_some_and(|(_, label)| *label);
            if !label {
                self.choose_cell(list, row, at.1, true, cx);
            }
        }
    }

    /// A cell with what shows that it is chosen, and what choosing it does.
    pub(crate) fn dress_cell(
        &mut self,
        cell: Div,
        look: &Rc<Look>,
        column: &Column,
        at: CellAt,
        now: Option<&Now>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let place = (at.row, at.column);
        let (list, row) = (look.list.clone(), at.key.to_string());
        let on = now.filter(|n| n.rows().contains(&place.0) && n.columns().contains(&place.1));
        let last = look
            .columns
            .as_ref()
            .is_some_and(|c| c.all.len() == at.column + 1);
        let cell = cell
            .id(("cell", at.column))
            .relative()
            .px(px(if at.typed { 4. } else { 10. }))
            .when(!last, |d| d.border_r_1().border_color(theme.border.opacity(0.6)))
            .when(column.label, |d| d.bg(theme.table_head.opacity(0.6)));
        if at.typed {
            // The box answers for itself.
            return cell
                .bg(theme.background)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(edges(theme.primary, [true; 4]))
                .into_any_element();
        }
        let filled =
            now.filter(|n| n.fills().is_some_and(|r| r.contains(&place.0)) && n.columns().contains(&place.1));
        let alone = |n: &Now| n.from == n.to;
        let cell = cell
            .when_some(on, |d, n| {
                let (r, c) = (n.rows(), n.columns());
                let sides = [
                    place.0 == *r.start(),
                    place.1 == *c.end(),
                    place.0 == *r.end(),
                    place.1 == *c.start(),
                ];
                // The first keeps its ground, so that one sees where typing goes.
                let tint = if place == n.from || alone(n) { 0. } else { 0.13 };
                d.child(edges(theme.primary, sides).bg(theme.primary.opacity(tint)))
            })
            .when(filled.is_some(), |d| {
                let around = [false, true, true, true];
                d.child(edges(theme.primary.opacity(0.5), around).border_dashed())
            });
        let corner = on.filter(|n| look.fills && place == (*n.rows().end(), *n.columns().end()));
        let cell = cell.when(corner.is_some(), |d| {
            let list = list.clone();
            d.child(
                div()
                    .id("fill")
                    .debug_selector(|| "fill".into())
                    .absolute()
                    .right_0()
                    .bottom_0()
                    // Easier to hit than it looks.
                    .size(px(HANDLE * 2.))
                    .flex()
                    .items_end()
                    .justify_end()
                    .child(div().size(px(HANDLE)).bg(theme.primary))
                    .cursor(CursorStyle::Crosshair)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |v, _, window, cx| {
                            cx.stop_propagation();
                            if let Some(l) = v.lists.get_mut(&list) {
                                l.focus.focus(window, cx);
                                l.grid.filling = Some(place.0);
                            }
                        }),
                    ),
            )
        });
        let key = format!("{row}\t{}", column.value);
        cell.cursor_default()
            .debug_selector(move || key)
            .on_mouse_down(MouseButton::Left, {
                let (list, row) = (list.clone(), row.clone());
                cx.listener(move |v, ev, window, cx| {
                    cx.stop_propagation();
                    v.cell_down(&list, &row, place, ev, window, cx);
                })
            })
            .on_mouse_down(MouseButton::Right, {
                let (list, row, chosen) = (list.clone(), row.clone(), on.is_some());
                cx.listener(move |v, ev: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    let Some(l) = v.lists.get(&list) else { return };
                    l.focus.focus(window, cx);
                    let key = l.grid.key(&row, place.1);
                    if chosen {
                        return v.open_context_menu(Some(list.clone()), &row, ev.position, window, cx);
                    }
                    // The menu is about what is chosen, so it waits for the panel to know.
                    let seq = v.select_rows(&list, vec![key.clone(), key], cx);
                    v.after(seq, menu_later(&list, &row, ev.position));
                })
            })
            .on_mouse_move(cx.listener(move |v, ev: &MouseMoveEvent, _, cx| {
                if ev.pressed_button == Some(MouseButton::Left) {
                    v.cell_over(&list, &row, place, cx);
                }
            }))
            .into_any_element()
    }
}

/// Lines along the top, right, bottom and left of a cell, over what is in it.
fn edges(colour: Hsla, [top, right, bottom, left]: [bool; 4]) -> Div {
    div()
        .absolute()
        .inset_0()
        .border_color(colour)
        .when(top, |d| d.border_t_1())
        .when(right, |d| d.border_r_1())
        .when(bottom, |d| d.border_b_1())
        .when(left, |d| d.border_l_1())
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use lorewright_panel::{item, text};

    use super::*;

    fn grid() -> Grid {
        let head = |v: &str| Node::new("column-head").prop("value", v);
        let table = Node::new("table").children([head("#").prop("label", true), head("name"), head("age")]);
        let mut g = Grid::default();
        g.set_node(&table);
        let rows = ["group", "a", "b", "c"].into_iter().enumerate();
        let row = |(i, k): (usize, &str)| (i, Arc::new(item(k, [text(k)]).prop("whole", i == 0)));
        g.take(&rows.map(row).collect());
        g
    }

    fn keys(of: &[&str]) -> Vec<String> {
        of.iter().map(|k| k.to_string()).collect()
    }

    #[test]
    fn the_corners_of_what_is_chosen() {
        let g = grid();
        let age = |extend| Want::Cell { column: 2, extend };
        assert_eq!(g.choose(age(false), &[], &keys(&["a"])), ["a\tage", "a\tage"]);
        let from = keys(&["c\tname"]);
        let chosen = g.choose(age(true), &from, &keys(&["a"]));
        assert_eq!(chosen, ["c\tname", "a\tage"]);
        let now = g.now(&chosen).unwrap();
        assert_eq!((now.rows(), now.columns()), (1..=3, 1..=2));
        // Not the column that only names the rows.
        assert_eq!(
            g.choose(Want::All, &[], &keys(&["a", "b", "c"])),
            ["a\tname", "c\tage"]
        );
        assert_eq!(g.now(&keys(&["gone\tage"])), None);
    }

    #[test]
    fn a_fill_goes_down_or_up() {
        let mut g = grid();
        let chosen = keys(&["b\tage", "b\tage"]);
        let fills = |g: &Grid| g.now(&chosen).unwrap().fills();
        assert_eq!(fills(&g), None);
        g.filling = Some(3);
        assert_eq!(fills(&g), Some(3..=3));
        g.filling = Some(1);
        assert_eq!(fills(&g), Some(1..=1));
        g.filling = Some(2);
        assert_eq!(fills(&g), None);
    }

    #[test]
    fn the_keyboard_steps_over_headings() {
        let mut g = grid();
        assert_eq!(g.land(1, 0, 4), 1);
        g.whole.insert(2, true);
        assert_eq!(g.land(1, 2, 4), 3);
        assert_eq!(g.land(3, 2, 4), 1);
    }
}
