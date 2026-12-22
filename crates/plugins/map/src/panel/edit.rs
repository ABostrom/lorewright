//! Changing the map: dragging places and corners, drawing, and what follows the painted picture.

use std::time::Duration;

use lorewright_panel::{Answer, Click, Cx, Drag, Request};

use super::{Busy, MapPanel, WIDE, jobs, shapes};
use crate::edit::{self, Drawing, Shape, parts, shift};
use crate::map::{Feature, Pt};

/// What is being dragged.
#[derive(Clone, Copy, PartialEq)]
enum Held {
    /// A place, or only its name when it is a line or an area.
    Place,
    /// A corner, as (piece, corner).
    Corner(usize, usize),
    /// A corner being made on a side, as (piece, the corner before it).
    Side(usize, usize),
}

/// A place whose shape is changing under the pointer.
pub struct Moving {
    pub name: String,
    held: Held,
    before: Feature,
    pub now: Feature,
}

impl Moving {
    /// The shape the handles are of. A new corner's own handle comes when it is let go: until then the
    /// dot that it is dragged by must stay the same one.
    pub fn shape_of_handles(&self) -> &Feature {
        match self.held {
            Held::Side(..) => &self.before,
            _ => &self.now,
        }
    }

    /// Which side a new corner is dragged out of, and where it is by now.
    pub fn new_corner(&self) -> Option<((usize, usize), Pt)> {
        match self.held {
            Held::Side(k, i) => Some(((k, i), *parts(&self.now).get(k)?.get(i + 1)?)),
            _ => None,
        }
    }
}

/// `corner:2:5` is corner 5 of piece 2.
fn numbers(key: &str, of: &str) -> Option<(usize, usize)> {
    let (k, i) = key.strip_prefix(of)?.strip_prefix(':')?.split_once(':')?;
    Some((k.parse().ok()?, i.parse().ok()?))
}

fn corner_of(key: &str) -> Option<(usize, usize)> {
    numbers(key, "corner")
}

/// The panel does what takes a moment once it has shown that it is at it.
const AT_ONCE: Duration = Duration::from_millis(1);

impl MapPanel {
    /// Stop drawing, filling and dragging.
    pub(super) fn put_down(&mut self) {
        self.drawing = None;
        self.filling = None;
        self.waiting = None;
        self.picked = None;
        self.moving = None;
    }

    pub(super) fn dragged(&mut self, d: &Drag, cx: &mut Cx) -> bool {
        let Some(s) = self.shown.as_ref().filter(|_| self.editing) else {
            return false;
        };
        let (from, to) = (s.fraction(d.from), s.fraction(d.to));
        let (name, held) = match (shapes::place_of(&d.shape), &self.marked) {
            (Some(name), _) => (name.to_string(), Held::Place),
            (None, Some(name)) => {
                let held = match (corner_of(&d.shape), numbers(&d.shape, "side")) {
                    (Some((k, i)), _) => Held::Corner(k, i),
                    (_, Some((k, i))) => Held::Side(k, i),
                    _ => return false,
                };
                (name.clone(), held)
            }
            _ => return false,
        };
        let going_on = self.moving.take().filter(|m| m.name == name && m.held == held);
        let Some(before) = going_on
            .map(|m| m.before)
            .or_else(|| self.sheet.get(&name).cloned())
        else {
            return false;
        };
        let mut now = before.clone();
        let by = [to[0] - from[0], to[1] - from[1]];
        match held {
            // A line's or area's dot carries its name: it moves alone, or with Shift the whole shape.
            Held::Place => shift(&mut now, by, None, !d.mods.shift),
            Held::Corner(k, i) => {
                let Some(was) = parts(&before).get(k).and_then(|p| p.get(i)) else {
                    return false;
                };
                shift(&mut now, [to[0] - was[0], to[1] - was[1]], Some((k, i)), false);
            }
            Held::Side(k, i) => {
                if let Feature::Line { parts, .. } | Feature::Area { parts, .. } = &mut now
                    && let Some(piece) = parts.get_mut(k).filter(|p| i < p.len())
                {
                    piece.insert(i + 1, to);
                }
            }
        }
        self.picked = match held {
            Held::Place => self.picked,
            Held::Corner(k, i) => Some((k, i)),
            Held::Side(k, i) if d.ended => Some((k, i + 1)),
            Held::Side(..) => None,
        };
        if d.ended && d.from == d.to {
            // Escape puts it back where it was.
            self.picked = self.picked.filter(|_| !matches!(held, Held::Side(..)));
            self.edit_rev += 1;
            return true;
        }
        if d.ended {
            self.sheet.change(&name, |_| Some(now));
            self.link(cx);
            return true;
        }
        // Lorewright moves a dragged dot by itself; anything more is drawn from here.
        self.edit_rev += 1;
        if held != Held::Place || d.mods.shift {
            self.moving = Some(Moving {
                name,
                held,
                before,
                now,
            });
        }
        true
    }

    /// A click while editing; false when it means what it means at any time.
    pub(super) fn edit_click(&mut self, c: &Click, spot: Pt, cx: &mut Cx) -> bool {
        if !self.editing {
            return false;
        }
        if let Some(corner) = corner_of(&c.shape) {
            self.picked = Some(corner);
            if c.right {
                self.remove_corner(cx);
            }
            self.changed();
            return true;
        }
        if c.right {
            return false;
        }
        if let (Some((k, i)), Some(name)) = (numbers(&c.shape, "side"), self.marked.clone()) {
            // The dot sits half way along: that spot becomes a corner.
            self.sheet.change(&name, |f| {
                let mut f = f?;
                if let Feature::Line { parts, .. } | Feature::Area { parts, .. } = &mut f
                    && let Some(piece) = parts.get_mut(k).filter(|p| i < p.len())
                {
                    let (a, b) = (piece[i], piece[(i + 1) % piece.len()]);
                    piece.insert(i + 1, [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.]);
                }
                Some(f)
            });
            self.picked = Some((k, i + 1));
            self.link(cx);
            return true;
        }
        if self.drawing.is_some() {
            if c.count == 2 {
                self.finish_drawing(cx);
            } else if self.waiting.is_none() {
                self.draw_to(edit::round(spot), cx);
            }
            return true;
        }
        if self.filling.is_some() {
            if c.count == 1 {
                self.waiting = Some(spot);
                cx.after("paint", AT_ONCE);
            }
            return true;
        }
        if c.count == 2 && shapes::place_of(&c.shape).is_none() {
            self.let_go = true;
            self.picked = None;
            self.mark(cx);
            return true;
        }
        false
    }

    /// Add a click to the drawing, by way of the painted map if it follows that.
    fn draw_to(&mut self, spot: Pt, cx: &mut Cx) {
        let wide = self.camera.map_or(1., |c| c.zoom_x).max(1.) * WIDE;
        let tall = self.shown.as_ref().map_or(1., |s| s.tall);
        let Some(d) = &mut self.drawing else { return };
        let to = self.sheet.get(&d.name);
        let at = d.snap(to, spot, |a, b| {
            ((a[0] - b[0]) * wide).hypot((a[1] - b[1]) * wide * tall)
        });
        if self.follow && d.shape != Shape::Point && !d.pts.is_empty() {
            self.waiting = Some(at);
            cx.after("paint", AT_ONCE);
        } else {
            d.add([], at);
            if d.shape == Shape::Point {
                self.finish_drawing(cx);
            }
        }
        self.changed();
    }

    /// Follow the painted map to the click that waits, or fill round it.
    pub(super) fn paint(&mut self, cx: &mut Cx) -> bool {
        let at = self.waiting.take();
        let Some(s) = &self.shown else { return false };
        if self.painted.is_none() {
            match crate::trace::open(&s.image) {
                Ok(p) => self.painted = Some(p),
                Err(why) => {
                    self.said = why;
                    return true;
                }
            }
        }
        let (Some(at), Some(p)) = (at, &self.painted) else {
            return false;
        };
        if let Some(d) = &mut self.drawing {
            let from = d.pts.last().copied().unwrap_or(at);
            let way = crate::trace::trace(p, from, at);
            // The clicked end stays exact: it may sit on a joined corner.
            let between = way.len().saturating_sub(2);
            d.add(way.into_iter().skip(1).take(between), at);
            self.changed();
        } else if let Some(name) = self.filling.clone() {
            match crate::fill::fill(p, at, self.spread, 0.35) {
                Ok(f) => {
                    self.said = format!(
                        "Filled {name}: {} corners. Drag them to tidy it, or Undo and click again",
                        f.corners.len()
                    );
                    self.sheet.fill(&name, f.corners);
                    self.filling = None;
                    self.link(cx);
                }
                Err(why) => self.said = why,
            }
        }
        true
    }

    fn start_drawing(&mut self, shape: Shape, branch: bool, cx: &mut Cx) {
        let Some(name) = self.open_place(cx) else { return };
        // Drawing on from a picked end corner starts there.
        let end = self
            .picked
            .filter(|_| branch && shape == Shape::Line)
            .and_then(|(k, i)| {
                let piece = parts(self.sheet.get(&name)?).get(k)?;
                (i == 0 || i + 1 == piece.len()).then(|| piece[i])
            });
        self.put_down();
        self.said.clear();
        self.drawing = Some(Drawing::new(&name, shape, branch, end));
        if self.follow && shape != Shape::Point {
            // Have the picture ready by the time it is needed.
            cx.after("paint", AT_ONCE);
        }
    }

    fn finish_drawing(&mut self, cx: &mut Cx) {
        if self.waiting.is_some() {
            self.paint(cx);
        }
        if let Some(d) = self.drawing.take() {
            self.sheet.finish(d);
        }
        self.link(cx);
    }

    fn remove_corner(&mut self, cx: &Cx) {
        if let (Some((k, i)), Some(name)) = (self.picked.take(), self.marked.clone()) {
            self.sheet.remove_corner(&name, k, i);
            self.link(cx);
        }
    }

    /// The name the open note's place has or would have on the map.
    pub(super) fn open_place(&self, cx: &Cx) -> Option<String> {
        let note = cx.note.filter(|_| !self.let_go)?;
        // Its own, not that of a place standing in for it.
        let own = |name: &&String| self.pins[*name].note.as_ref() == Some(&note.rel);
        Some(self.pins.keys().find(own).unwrap_or(&note.stem).clone())
    }

    /// The panel's keys, while editing.
    pub(super) fn edit_command(&mut self, name: &str, cx: &mut Cx) -> bool {
        match name {
            "finish" if self.drawing.is_some() => self.finish_drawing(cx),
            "undo" | "redo" | "save" => return self.tool(name, cx),
            "remove" => match &mut self.drawing {
                Some(d) => d.back(),
                None => self.remove_corner(cx),
            },
            "stop" => {
                self.let_go |= self.drawing.is_none() && self.filling.is_none() && self.picked.is_none();
                self.put_down();
                self.mark(cx);
            }
            _ => return false,
        }
        self.changed();
        true
    }

    /// A button of the toolbox.
    pub(super) fn tool(&mut self, key: &str, cx: &mut Cx) -> bool {
        let place = self.open_place(cx);
        match key {
            "undo" => {
                self.sheet.undo();
                self.picked = None;
            }
            "redo" => {
                self.sheet.redo();
                self.picked = None;
            }
            "save" => self.save_map(cx),
            "follow" => self.follow = !self.follow,
            "spread" => return false,
            "spread-less" => self.spread = (self.spread - 5.).max(5.),
            "spread-more" => self.spread = (self.spread + 5.).min(120.),
            "stop" => self.put_down(),
            "delete-corner" => self.remove_corner(cx),
            "draw-on" => self.start_drawing(Shape::Line, true, cx),
            "fill" => {
                self.put_down();
                self.said.clear();
                self.filling = place;
                cx.after("paint", AT_ONCE);
            }
            "give-map" => cx.request(Request::Pick {
                key: "picture".into(),
                save: false,
                folder: false,
                name: String::new(),
            }),
            _ => {
                let Some(name) = place else { return false };
                let kind = self.sheet.get(&name).map(Shape::of);
                match (key, kind) {
                    ("remove-piece", _) => {
                        if let Some((k, _)) = self.picked.take() {
                            self.sheet.remove_part(&name, k);
                        }
                    }
                    ("centre-name", _) => self.sheet.change(&name, |f| {
                        let mut f = f?;
                        edit::reset_label(&mut f);
                        Some(f)
                    }),
                    ("take-off", _) => self.sheet.change(&name, |_| None),
                    ("branch", Some(kind)) => self.start_drawing(kind, true, cx),
                    ("redraw", Some(kind)) => self.start_drawing(kind, false, cx),
                    ("place-point", _) => self.start_drawing(Shape::Point, false, cx),
                    ("place-line", _) => self.start_drawing(Shape::Line, false, cx),
                    ("place-area", _) => self.start_drawing(Shape::Area, false, cx),
                    _ => return false,
                }
            }
        }
        self.link(cx);
        true
    }

    /// Write the map file, and redraw the changed notes' maps, in the background.
    fn save_map(&mut self, cx: &mut Cx) {
        let Some(s) = self
            .shown
            .as_ref()
            .filter(|_| !self.sheet.changed.is_empty() && self.saving.is_empty())
        else {
            return;
        };
        let args = jobs::Save {
            data: crate::draw::beside_notes(cx.vault, &s.data).unwrap_or_default(),
            places: self.sheet.places().clone(),
            known: self.sheet.known.clone(),
            names: self.sheet.changed.iter().cloned().collect(),
        };
        self.saving = std::mem::take(&mut self.sheet.changed);
        self.said.clear();
        self.busy = Some(Busy {
            line: "Saving the map".into(),
            part: None,
        });
        cx.start("save", jobs::SAVE, &args);
    }

    /// Something asked for is done.
    pub(super) fn done(&mut self, key: &str, result: Result<Answer, String>, cx: &mut Cx) -> bool {
        match (key, result) {
            ("save", Ok(a)) => {
                self.busy = None;
                self.said = a.line;
                let saved = std::mem::take(&mut self.saving);
                self.sheet.known.extend(saved);
                self.read(cx, None);
            }
            ("save", Err(why)) => {
                self.busy = None;
                self.said = format!("Couldn't save the map: {why}");
                let unsaved = std::mem::take(&mut self.saving);
                self.sheet.changed.extend(unsaved);
            }
            ("picture", Ok(a)) => {
                if let Some(name) = self.open_place(cx) {
                    cx.start_with("give-map", jobs::GIVE_MAP, &name, vec![a.line]);
                }
                return false;
            }
            ("give-map", Ok(a)) => {
                self.said = format!(
                    "{} has a map of its own: place its districts and buildings on it",
                    a.line
                );
                if !self.unsaved_edits() {
                    self.put_down();
                    self.read(cx, Some(&a.line));
                }
            }
            // Nothing was picked.
            ("picture", Err(_)) => return false,
            ("give-map", Err(why)) => self.said = why,
            _ => return false,
        }
        true
    }
}
