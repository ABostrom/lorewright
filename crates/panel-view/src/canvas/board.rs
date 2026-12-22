//! What a canvas holds, and what the pointer does to it. No window in here: every method takes
//! positions in pixels from the canvas's top left and gives back the events to send.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use gpui_kit::{Bounds, CursorStyle, Pixels};
use lorewright_panel::{Click, Drag, Drop, Event, Mods, Node, Point, Shape};

use super::camera::{Rules, Space, View};
use super::geom::{P, Rect, dist};
use super::shape::{self, Axis, Item, Kind, Layer, Map, Shift, Zooms};

/// How far the pointer goes with the button down before it is a drag and not a click.
const DRAG_FROM: f64 = 4.;
/// How far an arrow key moves the view.
const STEP: f64 = 120.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Middle,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    Pan,
    Box,
    Draw,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hover {
    No,
    Shapes,
    Points,
}

/// A shape, by its place in [`Board::layers`] and in the layer.
pub type Spot = (usize, usize);

#[derive(Debug)]
enum Gesture {
    None,
    /// The button is down and may yet become a click or a drag.
    Press {
        from: P,
        /// The key of the shape under it.
        shape: String,
        count: u8,
        mods: Mods,
    },
    Pan {
        button: Button,
        last: P,
    },
    Drag(Dragging),
    /// Bare canvas dragged, to choose shapes or to draw; `from` and `to` in the canvas's units.
    Rub {
        pick: Pick,
        from: P,
        to: P,
        mods: Mods,
    },
}

#[derive(Debug)]
struct Dragging {
    shape: String,
    axis: Axis,
    /// Where the shape's first point was, and where on the canvas it was taken hold of, in the
    /// units of its layer.
    home: P,
    grip: P,
    /// Where the pointer is, in pixels.
    last: P,
    mods: Mods,
}

/// The shapes being moved about, and by how much. It outlives the drag, so that a shape stays
/// where it was dropped until the panel sends its new place.
#[derive(Debug)]
struct Carried {
    keys: HashSet<String>,
    /// The point of another shape that a handle holds.
    vertex: Option<(String, usize)>,
    space: Space,
    by: P,
    /// Layers sent again since with these shapes in new places: the panel's word is final.
    settled: HashSet<String>,
    dropped: bool,
}

pub struct Board {
    pub key: String,
    /// Where it was last drawn in the window.
    pub bounds: Bounds<Pixels>,
    pub view: View,
    pub layers: Vec<Layer>,
    pub pins: Vec<Node>,
    /// The labels in the last frame, by the shape each belongs to.
    pub labels: HashMap<Spot, Rect>,
    pick: Pick,
    hover: Hover,
    accept: Vec<String>,
    cursor: Option<CursorStyle>,
    gesture: Gesture,
    carried: Option<Carried>,
    /// The shape under the pointer.
    pub under: Option<Spot>,
    /// `focus-hover`: pointing at a shape fades those that aren't lit.
    fades: bool,
    lit: Option<Lit>,
    /// The shape with the keyboard, by key, and whether it was the keyboard that went there.
    focus: Option<(String, bool)>,
    /// Escape gave up the shapes, so the next Tab goes on to what is after the canvas.
    leaving: bool,
    /// The key last sent as hovered.
    told: String,
    /// The shape, or the canvas itself, that what is being dragged could be dropped on.
    pub target: Option<Option<Spot>>,
    /// Something on screen changed.
    pub dirty: bool,
}

/// What the user points at, or went to with the keyboard.
#[derive(PartialEq)]
struct Lit {
    /// The key of the shape itself.
    from: String,
    /// It, and those it has in `near`.
    keys: HashSet<String>,
}

impl Board {
    pub fn new(key: &str) -> Self {
        Board {
            key: key.into(),
            bounds: Bounds::default(),
            view: View::new(Rules::of(&Node::default())),
            layers: Vec::new(),
            pins: Vec::new(),
            labels: HashMap::new(),
            pick: Pick::Pan,
            hover: Hover::No,
            accept: Vec::new(),
            cursor: None,
            gesture: Gesture::None,
            carried: None,
            under: None,
            fades: false,
            lit: None,
            focus: None,
            leaving: false,
            told: String::new(),
            target: None,
            dirty: true,
        }
    }

    /// Take the canvas as a new tree has it. Layers keep their shapes until new ones come.
    pub fn set_node(&mut self, node: &Node) {
        self.view.rules = Rules::of(node);

        self.pick = match node.props.text("pick") {
            Some("box") => Pick::Box,
            Some("draw") => Pick::Draw,
            _ => Pick::Pan,
        };
        self.hover = match node.props.text("hover") {
            Some("shapes") => Hover::Shapes,
            Some("points") => Hover::Points,
            _ => Hover::No,
        };
        self.fades = node.props.flag("focus-hover");
        self.accept = node.props.texts("accept").to_vec();
        self.cursor = node.props.text("cursor").and_then(shape::cursor);
        self.pins = node
            .children
            .iter()
            .filter(|n| n.kind == "pin")
            .cloned()
            .collect();
        let mut old: Vec<Layer> = std::mem::take(&mut self.layers);
        let was: Vec<String> = old.iter().map(|l| l.key.clone()).collect();
        for n in node.children.iter().filter(|n| n.kind == "layer") {
            let mut l = match old.iter().position(|l| l.key == n.key) {
                Some(i) => old.swap_remove(i),
                None => Layer::new(&n.key),
            };
            let rev = n.props.text("rev").unwrap_or_default();
            // A layer with no rev says nothing about when it changes, so it is asked for every time.
            l.stale |= rev.is_empty() || rev != l.rev;
            l.rev = rev.into();
            l.space = Space::of(n.props.text("space"));
            l.zooms = Zooms::of(&n.props);
            l.hidden = n.props.flag("hidden");
            self.layers.push(l);
        }
        if !self.layers.iter().map(|l| &l.key).eq(&was) {
            // Spots are places in the list, and the list isn't the same one.
            self.labels.clear();
            self.under = None;
            self.target = None;
        }
        self.light();
        self.measure();
        self.dirty = true;
    }

    /// The layers whose shapes are out of date.
    pub fn wants(&self) -> impl Iterator<Item = &str> {
        self.layers
            .iter()
            .filter(|l| l.stale && !l.hidden)
            .map(|l| l.key.as_str())
    }

    /// Gives back how many shapes were left out for being more than [`shape::MOST`].
    pub fn set_layer(&mut self, key: &str, rev: &str, shapes: Vec<Shape>) -> usize {
        let Some(at) = self.layers.iter().position(|l| l.key == key) else {
            return 0;
        };
        let layer = &mut self.layers[at];
        let places = |l: &Layer, c: &Carried| -> Vec<Vec<P>> {
            c.keys
                .iter()
                .chain(c.vertex.as_ref().map(|(of, _)| of))
                .flat_map(|k| l.places(k).map(<[P]>::to_vec))
                .collect()
        };
        let before = self.carried.as_ref().map(|c| places(layer, c));
        let over = layer.fill(shapes);
        // Shapes for an older rev are better than none, but newer ones are still to come.
        layer.stale = rev != layer.rev;
        if let Some(c) = &mut self.carried
            && (c.dropped || before != Some(places(layer, c)))
        {
            c.settled.insert(key.into());
        }
        self.labels.retain(|(l, _), _| *l != at);
        if self.under.is_some_and(|(l, _)| l == at) {
            self.under = None;
        }
        if matches!(self.target, Some(Some((l, _))) if l == at) {
            self.target = None;
        }
        self.light();
        self.measure();
        self.dirty = true;
        over
    }

    fn measure(&mut self) {
        self.view.shapes = self
            .layers
            .iter()
            .filter(|l| l.space == Space::World && !l.hidden)
            .fold(Rect::EMPTY, |all, l| all.join(&l.bounds));
    }

    /// Every layer on show, back to front, with how its units become pixels.
    pub fn shown(&self) -> impl DoubleEndedIterator<Item = (usize, &Layer, Map)> {
        let times = self.view.times();
        self.layers
            .iter()
            .enumerate()
            .filter(move |(_, l)| !l.hidden && l.zooms.has(times))
            .map(|(i, l)| (i, l, self.view.map(l.space)))
    }

    /// Work out which shapes are lit: the one pointed at (or with the keyboard), those it has in
    /// `near`, and those that have it in theirs, which is how a line names its two ends.
    fn light(&mut self) {
        let of = |s: Spot| self.item(s).map(|i| i.key.to_string());
        let matters = self.fades || self.layers.iter().any(|l| l.glows);
        let from = self
            .under
            .and_then(of)
            .or_else(|| self.ringed().map(str::to_string))
            .filter(|k| matters && !k.is_empty());
        let lit = from.map(|from| {
            let items = self.layers.iter().flat_map(|l| &l.items);
            let mut keys: HashSet<String> = items
                .filter(|i| i.key.as_ref() == from)
                .flat_map(|i| i.near.iter().cloned())
                .collect();
            keys.insert(from.clone());
            Lit { from, keys }
        });
        if lit != self.lit {
            self.lit = lit;
            self.dirty = true;
        }
    }

    pub fn is_lit(&self, item: &Item) -> bool {
        self.lit
            .as_ref()
            .is_some_and(|lit| lit.keys.contains(item.key.as_ref()) || item.near.contains(&lit.from))
    }

    /// Whether a shape is faded, for not being lit while others are.
    pub fn faded(&self, item: &Item) -> bool {
        self.fades && self.lit.is_some() && !self.is_lit(item)
    }

    /// Whether a shape is drawn at all, wherever it is.
    pub fn draws(&self, item: &Item) -> bool {
        item.zooms.has(self.view.times()) && (!item.only_near || self.is_lit(item))
    }

    /// A shape as it looks now.
    pub fn look<'a>(&self, item: &'a Item) -> Cow<'a, Item> {
        if item.glow.is_some() && self.is_lit(item) {
            item.glowing()
        } else {
            Cow::Borrowed(item)
        }
    }

    /// The shape the keyboard went to, to be marked as such.
    pub fn ringed(&self) -> Option<&str> {
        self.focus
            .as_ref()
            .filter(|(_, ring)| *ring)
            .map(|(k, _)| k.as_str())
    }

    /// The shape that keys are about: the one last gone to or clicked, if it is still there.
    pub fn focused(&self) -> Option<&str> {
        let (key, _) = self.focus.as_ref()?;
        self.spot(key).map(|_| key.as_str())
    }

    /// The first shape on show with a key.
    pub fn spot(&self, key: &str) -> Option<Spot> {
        self.shown().find_map(|(l, layer, _)| {
            let i = layer
                .items
                .iter()
                .position(|i| i.key.as_ref() == key && self.draws(i))?;
            Some((l, i))
        })
    }

    /// The box round a shape as it is on screen.
    fn seen(&self, spot: Spot) -> Option<Rect> {
        let layer = self.layers.get(spot.0)?;
        let item = layer.items.get(spot.1)?;
        Some(item.reach(&self.view.map(layer.space), self.shift(layer, item)))
    }

    /// Give the keyboard to the next shape, or the one before. False past the last.
    pub fn step(&mut self, back: bool) -> bool {
        if std::mem::take(&mut self.leaving) {
            return false;
        }
        let times = self.view.times();
        let mut known = HashSet::new();
        let mut keys: Vec<(&str, Spot)> = Vec::new();
        for (l, layer, _) in self.shown() {
            for (i, item) in layer.items.iter().enumerate() {
                if !item.key.is_empty()
                    && item.zooms.has(times)
                    && !item.only_near
                    && known.insert(item.key.as_ref())
                {
                    keys.push((&item.key, (l, i)));
                }
            }
        }
        let now = self
            .focus
            .as_ref()
            .and_then(|(key, _)| keys.iter().position(|(k, _)| k == key));
        let window = self.window();
        let next = match now {
            Some(i) if back => i.checked_sub(1),
            Some(i) => Some(i + 1),
            // Start where the user is looking.
            None => keys
                .iter()
                .position(|(_, s)| self.seen(*s).is_some_and(|r| r.touches(&window)))
                .or(Some(0)),
        };
        let next = next.and_then(|i| keys.get(i)).map(|(k, s)| (k.to_string(), *s));
        self.dirty = true;
        let Some((key, spot)) = next else {
            self.focus = None;
            self.light();
            return false;
        };
        self.focus = Some((key, true));
        if let Some(r) = self.seen(spot)
            && !window.holds(&r)
        {
            let ([x, y], [mx, my]) = (r.middle(), window.middle());
            self.view.pan_by([mx - x, my - y]);
        }
        self.light();
        true
    }

    fn window(&self) -> Rect {
        Rect {
            x0: 0.,
            y0: 0.,
            x1: self.view.size[0],
            y1: self.view.size[1],
        }
    }

    /// How far a shape is from where its panel put it.
    pub fn shift(&self, layer: &Layer, item: &Item) -> Shift {
        let Some(c) = &self.carried else {
            return Shift::None;
        };
        if c.settled.contains(&layer.key) {
            return Shift::None;
        }
        let map = self.view.map(c.space);
        let by = [c.by[0] * map.scale[0], c.by[1] * map.scale[1]];
        if c.keys.contains(item.key.as_ref()) {
            return Shift::Whole(by);
        }
        // A handle goes with the point it holds, whichever way that is moved.
        if let Kind::Handle {
            of: Some((of, vertex)),
        } = &item.kind
        {
            let same = c
                .vertex
                .as_ref()
                .is_some_and(|(o, v)| o == of && Some(*v) == *vertex);
            if same || c.keys.contains(of) {
                return Shift::Whole(by);
            }
        }
        match &c.vertex {
            Some((of, i)) if *of == item.key.as_ref() => Shift::Vertex(*i, by),
            _ => Shift::None,
        }
    }

    /// The topmost shape at a point that `fits`. A small one missed by a hair beats a big one
    /// underneath, so a dot on a region needn't be hit exactly.
    fn find(&self, p: P, fits: impl Fn(&Item) -> bool) -> Option<Spot> {
        let mut near: Option<(f64, Spot)> = None;
        for (l, layer, map) in self.shown().rev() {
            for (i, item) in layer.items.iter().enumerate().rev() {
                if !fits(item) || !self.draws(item) {
                    continue;
                }
                let off = if matches!(item.kind, Kind::Label(_)) {
                    match self.labels.get(&(l, i)) {
                        Some(r) if r.has(p) => Some(0.),
                        _ => None,
                    }
                } else {
                    let shift = self.shift(layer, item);
                    if !item.reach(&map, shift).grow(shape::SLOP).has(p) {
                        continue;
                    }
                    item.place(&map, shift)
                        .and_then(|placed| shape::off(item, &placed, &map, p))
                };
                match off {
                    Some(0.) => {
                        let big =
                            matches!(item.kind, Kind::Area { .. } | Kind::Image(..) | Kind::Rect { .. });
                        return match near {
                            Some((_, spot)) if big => Some(spot),
                            _ => Some((l, i)),
                        };
                    }
                    Some(d) if near.is_none_or(|(n, _)| d < n) => near = Some((d, (l, i))),
                    _ => {}
                }
            }
        }
        near.map(|(_, spot)| spot)
    }

    pub fn item(&self, (l, i): Spot) -> Option<&Item> {
        self.layers.get(l)?.items.get(i)
    }

    fn key_at(&self, p: P) -> String {
        self.find(p, |i| !i.key.is_empty())
            .and_then(|s| self.item(s))
            .map(|i| i.key.to_string())
            .unwrap_or_default()
    }

    fn units(&self, p: P) -> Point {
        point(self.view.map(Space::World).units(p))
    }

    fn click(&self, at: P, shape: String, count: u8, right: bool, mods: Mods) -> Event {
        Event::Clicked(Click {
            key: self.key.clone(),
            shape,
            at: self.units(at),
            count,
            right,
            middle: false,
            mods,
        })
    }

    pub fn down(&mut self, p: P, button: Button, count: usize, mods: Mods) -> Vec<Event> {
        if !matches!(self.gesture, Gesture::None) {
            return Vec::new();
        }
        let count = count.clamp(1, 255) as u8;
        // Keys are now about what was clicked, but only the keyboard's own moves are marked.
        let key = self.key_at(p);
        self.dirty |= self.ringed().is_some();
        self.focus = (!key.is_empty()).then(|| (key.clone(), false));
        self.leaving = false;
        self.light();
        match button {
            Button::Left => {
                self.gesture = Gesture::Press {
                    from: p,
                    shape: key,
                    count,
                    mods,
                };
                Vec::new()
            }
            Button::Middle => {
                self.gesture = Gesture::Pan { button, last: p };
                Vec::new()
            }
            // On the press, so that the panel knows what was clicked by the time a menu is open.
            Button::Right => vec![self.click(p, key, count, true, mods)],
        }
    }

    /// The pointer moved. `held`: a button is down.
    pub fn moved(&mut self, p: P, held: bool, mods: Mods) -> Vec<Event> {
        if !held && !matches!(self.gesture, Gesture::None) {
            // The button was let go where the window couldn't see it.
            return self.cancel();
        }
        if let Gesture::Press { from, shape, .. } = &self.gesture {
            if dist(*from, p) < DRAG_FROM {
                return Vec::new();
            }
            let (from, shape) = (*from, shape.clone());
            self.gesture = self.begin(from, shape, mods);
        }
        match &mut self.gesture {
            Gesture::None | Gesture::Press { .. } => self.hovers(p),
            Gesture::Pan { last, .. } => {
                let by = [p[0] - last[0], p[1] - last[1]];
                *last = p;
                self.dirty |= self.view.pan_by(by);
                Vec::new()
            }
            Gesture::Drag(d) => {
                d.last = p;
                d.mods = mods;
                self.drag(false).into_iter().collect()
            }
            Gesture::Rub { to, mods: m, .. } => {
                *to = self.view.map(Space::World).units(p);
                *m = mods;
                self.dirty = true;
                self.drawing(false).into_iter().collect()
            }
        }
    }

    /// What a drag that started at `from` does.
    fn begin(&mut self, from: P, shape: String, mods: Mods) -> Gesture {
        // Shapes that share a key are one thing, so taking hold of a dot's name drags the dot.
        let held = (!shape.is_empty())
            .then(|| {
                self.shown()
                    .flat_map(|(_, l, _)| l.items.iter().map(move |i| (l, i)))
                    .find(|(_, i)| i.key.as_ref() == shape && i.drag.is_some())
            })
            .flatten();
        if let Some((layer, item)) = held {
            let map = self.view.map(layer.space);
            let mut keys: HashSet<String> = item.with.iter().cloned().collect();
            keys.insert(shape.clone());
            let vertex = match &item.kind {
                Kind::Handle {
                    of: Some((of, Some(v))),
                } => Some((of.clone(), *v)),
                _ => None,
            };
            let dragging = Dragging {
                shape,
                axis: item.drag.unwrap_or(Axis::Free),
                home: item.points[0],
                grip: map.units(from),
                last: from,
                mods,
            };
            self.carried = Some(Carried {
                keys,
                vertex,
                space: layer.space,
                by: [0., 0.],
                settled: HashSet::new(),
                dropped: false,
            });
            return Gesture::Drag(dragging);
        }
        if self.pick == Pick::Pan {
            return Gesture::Pan {
                button: Button::Left,
                last: from,
            };
        }
        let at = self.view.map(Space::World).units(from);
        Gesture::Rub {
            pick: self.pick,
            from: at,
            to: at,
            mods,
        }
    }

    /// Move the shape held to the pointer, and say so.
    fn drag(&mut self, ended: bool) -> Option<Event> {
        let Gesture::Drag(d) = &self.gesture else {
            return None;
        };
        let c = self.carried.as_mut()?;
        let now = self.view.map(c.space).units(d.last);
        c.by = [now[0] - d.grip[0], now[1] - d.grip[1]];
        match d.axis {
            Axis::Free => {}
            Axis::X => c.by[1] = 0.,
            Axis::Y => c.by[0] = 0.,
        }
        c.dropped = ended;
        self.dirty = true;
        Some(Event::Dragged(Drag {
            canvas: self.key.clone(),
            shape: d.shape.clone(),
            from: point(d.home),
            to: point([d.home[0] + c.by[0], d.home[1] + c.by[1]]),
            ended,
            mods: d.mods,
        }))
    }

    fn drawing(&self, ended: bool) -> Option<Event> {
        match &self.gesture {
            Gesture::Rub {
                pick: Pick::Draw,
                from,
                to,
                mods,
            } => Some(Event::Dragged(Drag {
                canvas: self.key.clone(),
                shape: String::new(),
                from: point(*from),
                to: point(*to),
                ended,
                mods: *mods,
            })),
            _ => None,
        }
    }

    pub fn up(&mut self, p: P, button: Button, mods: Mods) -> Vec<Event> {
        let ours = match &self.gesture {
            Gesture::None => false,
            Gesture::Pan { button: b, .. } => *b == button,
            _ => button == Button::Left,
        };
        if !ours {
            return Vec::new();
        }
        // The last move may have been some way short of here.
        self.moved(p, true, mods);
        let mut out = Vec::new();
        out.extend(self.drag(true));
        out.extend(self.drawing(true));
        match std::mem::replace(&mut self.gesture, Gesture::None) {
            Gesture::Press {
                shape, count, mods, ..
            } => out.push(self.click(p, shape, count, false, mods)),
            Gesture::Rub {
                pick: Pick::Box,
                from,
                to,
                ..
            } => out.push(Event::Selected {
                key: self.key.clone(),
                keys: self.within(Rect::around([from, to])),
            }),
            _ => {}
        }
        self.dirty = true;
        out
    }

    /// The keys of the shapes in a box, in the canvas's units.
    fn within(&self, chosen: Rect) -> Vec<String> {
        let chosen = self.view.map(Space::World).rect(&chosen);
        let mut seen = HashSet::new();
        let mut keys = Vec::new();
        for (l, layer, map) in self.shown() {
            for (i, item) in layer.items.iter().enumerate() {
                if item.key.is_empty() || !self.draws(item) || seen.contains(&item.key) {
                    continue;
                }
                let inside = match item.place(&map, Shift::None) {
                    Some(placed) => shape::in_box(&placed, &chosen),
                    None => self.labels.get(&(l, i)).is_some_and(|r| r.touches(&chosen)),
                };
                if inside {
                    seen.insert(item.key.clone());
                    keys.push(item.key.to_string());
                }
            }
        }
        keys
    }

    /// Give up what the pointer is doing: Escape, or a button let go out of sight. A shape goes back.
    pub fn cancel(&mut self) -> Vec<Event> {
        let mut out = Vec::new();
        match &mut self.gesture {
            Gesture::Drag(d) => {
                let map = self.carried.as_ref().map(|c| self.view.map(c.space));
                d.last = map.map_or(d.last, |m| m.px(d.grip));
                out.extend(self.drag(true));
                self.carried = None;
            }
            Gesture::Rub { from, to, .. } => {
                *to = *from;
                out.extend(self.drawing(true));
            }
            _ => {}
        }
        self.gesture = Gesture::None;
        self.dirty = true;
        out
    }

    /// Whether the panel thinks the pointer is on a shape.
    pub fn told(&self) -> bool {
        !self.told.is_empty()
    }

    pub fn busy(&self) -> bool {
        !matches!(self.gesture, Gesture::None)
    }

    /// Whether a shape waits where it was dropped for the panel to say where it goes.
    pub fn waiting(&self) -> bool {
        self.carried.as_ref().is_some_and(|c| c.dropped)
    }

    /// The panel never did: the shape goes back.
    pub fn give_up_waiting(&mut self) {
        if self.waiting() {
            self.carried = None;
            self.dirty = true;
        }
    }

    /// The box being drawn to choose shapes, in pixels.
    pub fn rubber(&self) -> Option<Rect> {
        match &self.gesture {
            Gesture::Rub {
                pick: Pick::Box,
                from,
                to,
                ..
            } => Some(self.view.map(Space::World).rect(&Rect::around([*from, *to]))),
            _ => None,
        }
    }

    fn hovers(&mut self, p: P) -> Vec<Event> {
        let under = self.find(p, Item::answers);
        if under != self.under {
            // Going from dot to dot changes nothing on screen but the pointer and a tip.
            let look = self.pointer();
            let tip = self.under_has_tip();
            self.under = under;
            self.dirty |= tip || self.pointer() != look;
            self.light();
        }
        let key = under
            .and_then(|s| self.item(s))
            .map(|i| i.key.to_string())
            .unwrap_or_default();
        let tell = match self.hover {
            Hover::No => false,
            Hover::Shapes => key != self.told,
            Hover::Points => true,
        };
        if !tell {
            return Vec::new();
        }
        self.told = key;
        vec![Event::Hovered {
            canvas: self.key.clone(),
            shape: self.told.clone(),
            at: self.units(p),
        }]
    }

    fn under_has_tip(&self) -> bool {
        self.under
            .and_then(|s| self.item(s))
            .is_some_and(|i| !i.tip.is_empty())
    }

    /// The pointer went off the canvas.
    pub fn left(&mut self, p: P) -> Vec<Event> {
        if self.busy() {
            return Vec::new();
        }
        self.dirty |= self.under.take().is_some();
        self.light();
        if std::mem::take(&mut self.told).is_empty() {
            return Vec::new();
        }
        vec![Event::Hovered {
            canvas: self.key.clone(),
            shape: String::new(),
            at: self.units(p),
        }]
    }

    /// The view moved under a pointer that is still doing something.
    fn follow(&mut self) -> Vec<Event> {
        self.dirty = true;
        self.drag(false).into_iter().collect()
    }

    /// Turn the wheel by notches, or slide a touchpad by pixels. None when the canvas has no use for
    /// it, so what is round it may scroll.
    pub fn scroll(&mut self, p: P, by: P, notches: bool, mods: Mods) -> Option<Vec<Event>> {
        let zoom = self.view.rules.zoom;
        let zooms = zoom.x || zoom.y;
        if zooms && !mods.shift && !mods.alt && by[1] != 0. && (notches || mods.ctrl) {
            let factor = if notches {
                1.25f64.powf(by[1])
            } else {
                1.01f64.powf(by[1])
            };
            self.view.zoom_by(factor, p);
            return Some(self.follow());
        }
        let by = if !notches {
            by
        } else if mods.shift {
            // Some systems turn a Shift and wheel sideways themselves.
            [(by[0] + by[1]) * 60., 0.]
        } else {
            [by[0] * 60., by[1] * 60.]
        };
        if self.view.pan_by(by) {
            Some(self.follow())
        } else {
            // One that zooms keeps the wheel at its edges, or the panel round it would jump.
            zooms.then(Vec::new)
        }
    }

    pub fn pinch(&mut self, p: P, by: f64) -> Vec<Event> {
        let zoom = self.view.rules.zoom;
        if !zoom.x && !zoom.y {
            return Vec::new();
        }
        self.view.zoom_by((1. + by).max(0.1), p);
        self.follow()
    }

    /// A key the panel had no use for. None when the canvas hasn't either.
    pub fn press(&mut self, key: &str, mods: Mods) -> Option<Vec<Event>> {
        let middle = [self.view.size[0] / 2., self.view.size[1] / 2.];
        let zoom = self.view.rules.zoom;
        let by = match key {
            "escape" if self.busy() => return Some(self.cancel()),
            "escape" if self.ringed().is_some() => {
                self.focus = None;
                self.leaving = true;
                self.dirty = true;
                self.light();
                return Some(Vec::new());
            }
            "enter" | "space" => {
                let shape = self.focused()?.to_string();
                let [x, y] = self.seen(self.spot(&shape)?)?.middle();
                return Some(vec![self.click([x, y], shape, 1, false, mods)]);
            }
            "+" | "=" | "-" if zoom.x || zoom.y => {
                self.view.zoom_by(if key == "-" { 0.8 } else { 1.25 }, middle);
                return Some(self.follow());
            }
            "0" => {
                self.view.reset();
                return Some(self.follow());
            }
            "left" => [STEP, 0.],
            "right" => [-STEP, 0.],
            "up" => [0., STEP],
            "down" => [0., -STEP],
            _ => return None,
        };
        self.view.pan_by(by).then(|| self.follow())
    }

    /// The items carried that something at `p` accepts, and what that is.
    fn accepts(&self, p: P, items: &[String]) -> Option<(Option<Spot>, Vec<String>)> {
        let kind = |item: &String| item.split(':').next().unwrap_or_default().to_string();
        let kinds: Vec<String> = items.iter().map(kind).collect();
        let takes = |accept: &[String]| accept.iter().any(|a| kinds.contains(a));
        let spot = self.find(p, |i| takes(&i.accept));
        let accept = match spot.and_then(|s| self.item(s)) {
            Some(i) => &i.accept,
            None if takes(&self.accept) => &self.accept,
            None => return None,
        };
        let taken = items
            .iter()
            .filter(|i| accept.contains(&kind(i)))
            .cloned()
            .collect();
        Some((spot, taken))
    }

    /// Something is carried over the canvas, or (with none) away from it.
    pub fn carried_over(&mut self, p: P, items: &[String]) {
        let target = self.accepts(p, items).map(|(spot, _)| spot);
        self.dirty |= target != self.target;
        self.target = target;
    }

    pub fn dropped(&mut self, p: P, items: &[String]) -> Option<Event> {
        self.target = None;
        self.dirty = true;
        let (spot, items) = self.accepts(p, items)?;
        Some(Event::Dropped(Drop {
            items,
            key: self.key.clone(),
            shape: spot
                .and_then(|s| self.item(s))
                .map(|i| i.key.to_string())
                .unwrap_or_default(),
            at: self.units(p),
        }))
    }

    /// The pointer's look, from what it is doing or what is under it.
    pub fn pointer(&self) -> CursorStyle {
        let held = |axis: Axis, free| match axis {
            Axis::Free => free,
            Axis::X => CursorStyle::ResizeLeftRight,
            Axis::Y => CursorStyle::ResizeUpDown,
        };
        match &self.gesture {
            Gesture::Drag(d) => return held(d.axis, CursorStyle::ClosedHand),
            Gesture::Pan { .. } => return CursorStyle::ClosedHand,
            _ => {}
        }
        if let Some(item) = self.under.and_then(|s| self.item(s)) {
            if let Some(c) = item.cursor {
                return c;
            }
            if let Some(axis) = item.drag {
                return held(axis, CursorStyle::OpenHand);
            }
            if !item.key.is_empty() {
                return CursorStyle::PointingHand;
            }
        }
        self.cursor.unwrap_or(match self.pick {
            Pick::Pan => CursorStyle::Arrow,
            _ => CursorStyle::Crosshair,
        })
    }
}

fn point(p: P) -> Point {
    Point {
        x: p[0] as f32,
        y: p[1] as f32,
    }
}

#[cfg(test)]
#[path = "board_tests.rs"]
mod tests;
