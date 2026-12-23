//! Laying a canvas out and painting it.

use std::collections::HashMap;
use std::iter::Peekable;

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::*;

use super::board::{Board, Button, Spot};
use super::camera::Space;
use super::geom::{self, P, Rect};
use super::shape::{Ends, Item, Kind, Label, Layer, Map, PAPER, Picture, Placed, SMALLEST_TEXT, Shift};
use super::{Canvas, Host, mods};

/// How far past the edges labels still make room for each other, so that they don't blink as they
/// come into view.
const APRON: f64 = 100.;
/// How far a pinned card stays from its point, and from the canvas's edges.
const PIN_GAP: f64 = 12.;
const PIN_EDGE: f64 = 8.;
/// How much is left of the shapes that aren't near the one pointed at.
const FADED: f32 = 0.2;
/// How many lines of one colour and width are painted as one shape.
const BATCH: usize = 256;

/// A position in the window as one on the canvas.
pub fn inside(at: Point<Pixels>, bounds: Bounds<Pixels>) -> P {
    [
        f64::from(f32::from(at.x - bounds.origin.x)),
        f64::from(f32::from(at.y - bounds.origin.y)),
    ]
}

/// The element that fills a canvas.
pub struct Scene {
    canvas: Entity<Canvas>,
}

impl Scene {
    pub fn new(canvas: Entity<Canvas>) -> Self {
        Scene { canvas }
    }
}

/// What has to be worked out before anything is painted.
pub struct Ready {
    hitbox: Hitbox,
    /// In the order they are painted.
    labels: Vec<(Spot, Rect, Text)>,
    images: Vec<(Spot, AnyElement)>,
    pins: Vec<AnyElement>,
    /// The canvas has the keyboard.
    focused: bool,
}

enum Text {
    // Boxed for its size: the labels are sorted before they are painted.
    Line(Box<ShapedLine>),
    Lines(Vec<WrappedLine>),
}

impl Element for Scene {
    type RequestLayoutState = ();
    type PrepaintState = Ready;

    fn id(&self) -> Option<ElementId> {
        Some("canvas".into())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Ready {
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            let host = self.canvas.read(cx).host.clone();
            self.canvas.update(cx, |c, cx| {
                c.board.bounds = bounds;
                c.board.view.resize([
                    f64::from(f32::from(bounds.size.width)),
                    f64::from(f32::from(bounds.size.height)),
                ]);
                c.keep_time(window, cx);
            });
            // Behind the pins, which are over the canvas and have the pointer to themselves.
            let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);

            let labels = self.canvas.update(cx, |c, cx| {
                let labels = labels(&c.board, window, cx, |name, cx| host.colour(name, cx));
                c.board.labels = labels.iter().map(|(spot, r, _)| (*spot, *r)).collect();
                labels
            });
            let canvas = self.canvas.read(cx);
            let pictures = pictures(&canvas.board);
            let nodes = canvas.board.pins.clone();
            let map = canvas.board.view.map(Space::World);
            let tip = canvas
                .tip
                .filter(|(_, shows)| *shows)
                .and_then(|(s, _)| Some(canvas.board.item(s)?.tip.clone()));

            if let Some(tip) = tip {
                let view = cx.new(|_| Tooltip::new(tip)).into();
                let mouse_position = window.mouse_position();
                let canvas = self.canvas.downgrade();
                window.set_tooltip(AnyTooltip {
                    view,
                    mouse_position,
                    check_visible_and_update: std::rc::Rc::new(move |_, _, cx| {
                        canvas.upgrade().is_some_and(|c| c.read(cx).tip.is_some())
                    }),
                });
            }

            let images = pictures
                .into_iter()
                .filter_map(|(spot, p, r, opacity)| {
                    let source = host.picture(&p.name, p.blob, cx)?;
                    let (w, h) = (px(r.w() as f32), px(r.h() as f32));
                    let mut picture = img(source)
                        .w(w)
                        .h(h)
                        // Without it, the picture's own proportion wins over the height.
                        .aspect_ratio((r.w().max(1.) / r.h().max(1.)) as f32)
                        .object_fit(match p.contain {
                            true => ObjectFit::Contain,
                            false => ObjectFit::Fill,
                        })
                        .opacity(opacity)
                        .into_any_element();
                    picture.layout_as_root(size(w, h).map(AvailableSpace::Definite), window, cx);
                    picture.prepaint_at(bounds.origin + pixels([r.x0, r.y0]), window, cx);
                    Some((spot, picture))
                })
                .collect();

            let pins = nodes
                .iter()
                .enumerate()
                .filter_map(|(i, node)| {
                    let at = map.px([node.props.number("x")?, node.props.number("y")?]);
                    let view = whole(bounds);
                    if !view.has(at) {
                        return None;
                    }
                    let widgets: Vec<AnyElement> =
                        node.children.iter().map(|n| host.widget(n, window, cx)).collect();
                    let mut pin = div()
                        .id(("pin", i))
                        .occlude()
                        .flex()
                        .flex_col()
                        .children(widgets)
                        .into_any_element();
                    let room = size(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
                    let s = pin.layout_as_root(room, window, cx);
                    let s = [f64::from(f32::from(s.width)), f64::from(f32::from(s.height))];
                    let origin = pin_at(at, s, node.props.text("at"), &view);
                    pin.prepaint_at(bounds.origin + pixels(origin), window, cx);
                    Some(pin)
                })
                .collect();

            Ready {
                hitbox,
                labels,
                images,
                pins,
                focused: self.canvas.read(cx).focus.is_focused(window),
            }
        })
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        ready: &mut Ready,
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            window.set_cursor_style(self.canvas.read(cx).board.pointer(), &ready.hitbox);
            let host = self.canvas.read(cx).host.clone();
            self.canvas
                .update(cx, |c, cx| paint(&c.board, &*host, bounds, ready, window, cx));
            for pin in &mut ready.pins {
                pin.paint(window, cx);
            }
        });
        listen(&self.canvas, &ready.hitbox, window);
    }
}

fn whole(bounds: Bounds<Pixels>) -> Rect {
    Rect {
        x0: 0.,
        y0: 0.,
        x1: f64::from(f32::from(bounds.size.width)),
        y1: f64::from(f32::from(bounds.size.height)),
    }
}

fn pixels(p: P) -> Point<Pixels> {
    point(px(p[0] as f32), px(p[1] as f32))
}

/// Where a pinned card `w` by `h` goes: held at the point by its `at`, or else beside it on the side
/// with room; and inside the canvas either way.
fn pin_at(point: P, [w, h]: P, at: Option<&str>, view: &Rect) -> P {
    let [x, y] = match at {
        Some(at) => {
            let (ax, ay) = super::shape::anchor(at);
            [point[0] - w * ax, point[1] - h * ay]
        }
        None => {
            let right = point[0] + PIN_GAP;
            let left = point[0] - PIN_GAP - w;
            let fits = right + w <= view.x1 - PIN_EDGE || left < PIN_EDGE;
            [if fits { right } else { left }, point[1] - PIN_GAP]
        }
    };
    [
        x.min(view.x1 - PIN_EDGE - w).max(view.x0 + PIN_EDGE),
        y.min(view.y1 - PIN_EDGE - h).max(view.y0 + PIN_EDGE),
    ]
}

/// The images on screen: which picture each shows, and where it goes.
fn pictures(board: &Board) -> Vec<(Spot, Picture, Rect, f32)> {
    let view = whole(board.bounds);
    let mut out = Vec::new();
    for (l, layer, map) in board.shown() {
        for (i, item) in layer.items.iter().enumerate() {
            if let Kind::Image(picture) = &item.kind
                && board.draws(item)
                && let Some(Placed::Box(r)) = item.place(&map, board.shift(layer, item))
                && r.touches(&view)
            {
                out.push(((l, i), picture.clone(), r, seen(board, item)));
            }
        }
    }
    out
}

/// How much of a shape shows: less of it while another is pointed at.
fn seen(board: &Board, item: &Item) -> f32 {
    item.opacity * if board.faded(item) { FADED } else { 1. }
}

/// The boxes taken by labels, by the squares of a grid each lies on.
#[derive(Default)]
struct Taken(HashMap<(i32, i32), Vec<Rect>>);

impl Taken {
    fn squares(r: &Rect) -> impl Iterator<Item = (i32, i32)> + use<> {
        let of = |v: f64, by: f64| (v / by).floor() as i32;
        let (x0, x1) = (of(r.x0, 128.), of(r.x1, 128.));
        let (y0, y1) = (of(r.y0, 32.), of(r.y1, 32.));
        (y0..=y1).flat_map(move |y| (x0..=x1).map(move |x| (x, y)))
    }

    fn free(&self, r: &Rect) -> bool {
        Self::squares(r).all(|s| {
            self.0
                .get(&s)
                .is_none_or(|there| !there.iter().any(|t| t.touches(r)))
        })
    }

    fn take(&mut self, r: Rect) {
        for s in Self::squares(&r) {
            self.0.entry(s).or_default().push(r);
        }
    }
}

/// The boxes round the circles on screen, by the key of each, for labels that keep off them. None are
/// looked for when no label does.
fn dots(board: &Board, near: &Rect) -> HashMap<(i32, i32), Vec<(Rect, SharedString)>> {
    let mut out: HashMap<_, Vec<_>> = HashMap::new();
    let mut items = board.shown().flat_map(|(_, l, _)| &l.items);
    if !items.any(|i| matches!(&i.kind, Kind::Label(l) if l.off_dots)) {
        return out;
    }
    for (_, layer, map) in board.shown() {
        for item in &layer.items {
            if matches!(item.kind, Kind::Circle { .. })
                && !item.only_near
                && board.draws(item)
                && let Some(Placed::Disc(c, r)) = item.place(&map, board.shift(layer, item))
            {
                let r = Rect::about(c, r * 2., r * 2.);
                if r.touches(near) {
                    for s in Taken::squares(&r) {
                        out.entry(s).or_default().push((r, item.key.clone()));
                    }
                }
            }
        }
    }
    out
}

/// The labels to draw, with their text laid out. Those that must show take their places first; the
/// ones that `cull` then fill what is left, earliest first.
fn labels(
    board: &Board,
    window: &mut Window,
    cx: &mut App,
    colour: impl Fn(&str, &App) -> Hsla,
) -> Vec<(Spot, Rect, Text)> {
    let view = whole(board.bounds);
    let near = view.grow(APRON);
    let open = board.view.open();
    let font = window.text_style().font();
    let plain = colour("text", cx);
    let mut taken = Taken::default();
    let dots = dots(board, &near);
    let mut out: Vec<(Spot, Rect, Text)> = Vec::new();
    for culled in [false, true] {
        for (l, layer, map) in board.shown() {
            let mut inks: Option<Vec<Hsla>> = None;
            // Where a long bar's name may lie: clear of the rulers, unless the layer is one itself.
            let (x, y) = match layer.space {
                Space::World => (open, open),
                Space::X => (open, view),
                Space::Y => (view, open),
                Space::Screen => (view, view),
            };
            let clear = Rect {
                x0: x.x0,
                y0: y.y0,
                x1: x.x1,
                y1: y.y1,
            };
            for (i, item) in layer.items.iter().enumerate() {
                let Kind::Label(label) = &item.kind else {
                    continue;
                };
                if label.cull != culled || item.text.is_empty() || !board.draws(item) {
                    continue;
                }
                // What pointing at a shape brings out is over the rest: it needs no room, and
                // leaves the others where they are.
                let lit = board.is_lit(item);
                let look = board.look(item);
                let item = look.as_ref();
                let Kind::Label(label) = &item.kind else {
                    continue;
                };
                let height = item.text_px(&map);
                if height < SMALLEST_TEXT {
                    continue;
                }
                let shift = board.shift(layer, item);
                let points = item.points_px(&map, shift);
                let width = label.width.map(|w| w * if item.scales { map.size } else { 1. });
                // A name with a width stays in what is seen of its bar.
                let room = Label::span(&points, &clear).map(|s| (s.w() - label.by[0].abs() * 2.).max(0.));
                let short = width.zip(room).filter(|(w, room)| room < w);
                let width = short.map(|(_, room)| room).or(width);
                // The least room it could take: a label can be ruled out by it without laying out
                // its text, which is most of the work when there are thousands.
                let least = match label.measured.get() {
                    Some((at, w, h)) if at == height as f32 => (w, h),
                    _ => (item.text.len().min(4) as f64 * height * 0.2, height),
                };
                // Whether there is room for one that needs it.
                let free = |taken: &Taken, r: &Rect| {
                    let clear = |s| {
                        let there = dots.get(&s).into_iter().flatten();
                        let mut others = there.filter(|(_, key)| key.is_empty() || *key != item.key);
                        !others.any(|(dot, _)| dot.touches(r))
                    };
                    taken.free(r) && (!label.off_dots || Taken::squares(r).all(clear))
                };
                let least = (least.0.min(width.unwrap_or(f64::INFINITY)), least.1);
                let Some(r) = label.place(&points, least, &clear) else {
                    continue;
                };
                let far = height * item.text.len() as f64;
                if !r.grow(far).touches(&near) || (culled && !lit && !free(&taken, &r)) {
                    continue;
                }
                let inks = inks.get_or_insert_with(|| layer.inks.iter().map(|c| colour(c, cx)).collect());
                let ink = item
                    .colour
                    .map_or(plain, |c| inks[c as usize])
                    .opacity(seen(board, item));
                let (text, size) = lay_out(item, label, height, width, &font, ink, window);
                if short.is_none() {
                    label.measured.set(Some((height as f32, size.0, size.1)));
                } else if size.0 > width.unwrap_or(0.) + 1. {
                    // Not even its first letter fits.
                    continue;
                }
                let Some(r) = label.place(&points, size, &clear) else {
                    continue;
                };
                if !r.touches(&near) || (culled && !lit && !free(&taken, &r)) {
                    continue;
                }
                if !item.only_near && !(culled && lit && !free(&taken, &r)) {
                    taken.take(r);
                }
                if r.touches(&view) {
                    out.push(((l, i), r, text));
                }
            }
        }
    }
    out.sort_by_key(|(spot, ..)| *spot);
    out
}

fn line_height(text: f64) -> f64 {
    (text * 1.3).round()
}

/// Lay out a label's text, and say how big it came out.
fn lay_out(
    item: &Item,
    label: &Label,
    height: f64,
    width: Option<f64>,
    font: &Font,
    ink: Hsla,
    window: &mut Window,
) -> (Text, (f64, f64)) {
    let mut font = font.clone();
    if label.strong {
        font.weight = FontWeight::BOLD;
    }
    if label.italic {
        font.style = FontStyle::Italic;
    }
    let size = px(height as f32);
    let tall = line_height(height);
    let run = |len| TextRun {
        len,
        font: font.clone(),
        color: ink,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let system = window.text_system();
    if label.wrap || item.text.contains('\n') {
        let wrap = width.filter(|_| label.wrap).map(|w| px(w as f32));
        let lines: Vec<WrappedLine> = system
            .shape_text(item.text.clone(), size, &[run(item.text.len())], wrap, None)
            .map(|lines| lines.into_iter().collect())
            .unwrap_or_default();
        let (mut w, mut h) = (0f64, 0f64);
        for line in &lines {
            let s = line.size(px(tall as f32));
            w = w.max(f64::from(f32::from(s.width)));
            h += f64::from(f32::from(s.height));
        }
        return (Text::Lines(lines), (w, h));
    }
    let mut line = system.shape_line(item.text.clone(), size, &[run(item.text.len())], None);
    if let Some(width) = width.map(|w| px(w as f32))
        && line.width() > width
    {
        let mut wrapper = system.line_wrapper(font.clone(), size);
        let (cut, _) = wrapper.truncate_line(
            item.text.clone(),
            width,
            "…",
            &[run(item.text.len())],
            TruncateFrom::End,
        );
        line = system.shape_line(cut.clone(), size, &[run(cut.len())], None);
    }
    let w = f64::from(f32::from(line.width()));
    (Text::Line(line.into()), (w, tall))
}

impl Text {
    fn paint(&self, r: &Rect, origin: Point<Pixels>, item: &Item, window: &mut Window, cx: &mut App) {
        let Kind::Label(label) = &item.kind else { return };
        let at = origin + pixels([r.x0, r.y0]);
        // A glyph that can't be drawn leaves a gap; the next frame tries again.
        match self {
            Text::Line(line) => {
                let tall = px(r.h() as f32);
                line.paint(at, tall, TextAlign::Left, None, window, cx).ok();
            }
            Text::Lines(lines) => {
                let align = match label.anchor.0 {
                    0. => TextAlign::Left,
                    1. => TextAlign::Right,
                    _ => TextAlign::Center,
                };
                let count: usize = lines.iter().map(|l| l.wrap_boundaries().len() + 1).sum();
                let tall = px(r.h() as f32 / count.max(1) as f32);
                let mut at = at;
                for line in lines {
                    let s = size(px(r.w() as f32), line.size(tall).height);
                    line.paint(at, tall, align, Some(Bounds::new(at, s)), window, cx)
                        .ok();
                    at.y += s.height;
                }
            }
        }
    }
}

/// Something to paint. The window draws one kind at a time, quads under paths under text, for things
/// painted as one group.
enum Op<'a> {
    Quad(PaintQuad),
    Path(Path, Background),
    Text(&'a Item, Rect, &'a Text),
}

/// Gathers what to paint into groups that keep the order it was given in.
struct Painter<'a, 'w> {
    origin: Point<Pixels>,
    view: Rect,
    window: &'w mut Window,
    group: Vec<Op<'a>>,
    rank: u8,
    /// Lines of one colour and width, waiting to be painted as one.
    lines: Vec<(Vec<P>, bool)>,
    pen: (f32, Hsla),
    /// Text over the boxes behind it, waiting so that a run of labels is one group and not hundreds.
    texts: Vec<Op<'a>>,
}

impl<'a> Painter<'a, '_> {
    fn add(&mut self, op: Op<'a>, cx: &mut App) {
        self.end_lines(cx);
        self.end_texts(cx);
        self.push(op, cx);
    }

    fn push(&mut self, op: Op<'a>, cx: &mut App) {
        let rank = match op {
            Op::Quad(_) => 0,
            Op::Path(..) => 1,
            Op::Text(..) => 2,
        };
        if rank < self.rank {
            self.end_group(cx);
        }
        self.rank = rank;
        self.group.push(op);
    }

    fn end_group(&mut self, cx: &mut App) {
        self.rank = 0;
        if self.group.is_empty() {
            return;
        }
        let (group, origin) = (std::mem::take(&mut self.group), self.origin);
        self.window.paint_layer(|window| {
            for op in group {
                match op {
                    Op::Quad(q) => window.paint_quad(q),
                    Op::Path(p, c) => window.paint_path(p, c),
                    Op::Text(item, r, text) => text.paint(&r, origin, item, window, cx),
                }
            }
        });
    }

    /// Paint everything still waiting.
    fn end(&mut self, cx: &mut App) {
        self.end_lines(cx);
        self.end_texts(cx);
        self.end_group(cx);
    }

    fn end_texts(&mut self, cx: &mut App) {
        for op in std::mem::take(&mut self.texts) {
            self.push(op, cx);
        }
    }

    fn end_lines(&mut self, cx: &mut App) {
        if self.lines.is_empty() {
            return;
        }
        let (width, colour) = self.pen;
        let mut b = PathBuilder::stroke(px(width)).with_style(PathStyle::Stroke(StrokeOptions {
            line_width: width,
            line_join: LineJoin::Round,
            ..Default::default()
        }));
        for (points, closed) in std::mem::take(&mut self.lines) {
            for (i, p) in points.iter().enumerate() {
                let p = self.origin + pixels(*p);
                if i == 0 { b.move_to(p) } else { b.line_to(p) }
            }
            if closed {
                b.close();
            }
        }
        if let Ok(path) = b.build() {
            self.push(Op::Path(path, colour.into()), cx);
        }
    }

    fn quad(
        &mut self,
        r: &Rect,
        radius: f32,
        fill: impl Into<Background>,
        line: Option<(f32, Hsla, bool)>,
        cx: &mut App,
    ) {
        let (width, colour, dashed) = line.unwrap_or((0., transparent_black(), false));
        let style = if dashed {
            BorderStyle::Dashed
        } else {
            BorderStyle::Solid
        };
        let radius = radius.min(r.w().min(r.h()) as f32 / 2.);
        let bounds = Bounds::from_corners(
            self.origin + pixels([r.x0, r.y0]),
            self.origin + pixels([r.x1, r.y1]),
        );
        self.add(
            Op::Quad(quad(bounds, px(radius), fill, px(width), colour, style)),
            cx,
        );
    }

    /// A line, or the outline of a closed shape.
    fn line(
        &mut self,
        points: &[P],
        closed: bool,
        width: f64,
        colour: Hsla,
        dash: Option<f64>,
        cx: &mut App,
    ) {
        if colour.is_transparent() || width <= 0. {
            return;
        }
        let near = self.view.grow(width + 2.);
        // Straight up or across: a box, which is both sharper and quicker.
        if let ([a, b], None) = (points, dash)
            && (a[0] == b[0] || a[1] == b[1])
        {
            let r = Rect::around([*a, *b]);
            let half = width / 2.;
            let r = if a[0] == b[0] {
                Rect {
                    x0: r.x0 - half,
                    x1: r.x1 + half,
                    ..r
                }
            } else {
                Rect {
                    y0: r.y0 - half,
                    y1: r.y1 + half,
                    ..r
                }
            };
            if r.touches(&near) {
                self.quad(&r, 0., colour, None, cx);
            }
            return;
        }
        self.end_texts(cx);
        let pen = (width as f32, colour);
        if self.pen != pen || self.lines.len() >= BATCH {
            self.end_lines(cx);
            self.pen = pen;
        }
        if dash.is_none() && near.holds(&Rect::around(points.iter().copied())) {
            let mut points = points.to_vec();
            geom::thin(&mut points);
            self.lines.push((points, closed));
            return;
        }
        for mut piece in geom::cut_line(points, closed, &near) {
            match dash {
                Some(on) => {
                    let mut dashes = Vec::new();
                    geom::dashes(&piece, on, &mut dashes);
                    self.lines.extend(dashes.into_iter().map(|d| (d, false)));
                }
                None => {
                    geom::thin(&mut piece.1);
                    self.lines.push((piece.1, false));
                }
            }
        }
    }

    fn area(&mut self, points: &[P], colour: impl Into<Background>, cx: &mut App) {
        let near = self.view.grow(2.);
        let mut points = if near.holds(&Rect::around(points.iter().copied())) {
            points.to_vec()
        } else {
            geom::cut_area(points, &near)
        };
        geom::thin(&mut points);
        if points.len() < 3 {
            return;
        }
        let mut b = PathBuilder::fill();
        for (i, p) in points.iter().enumerate() {
            let p = self.origin + pixels(*p);
            if i == 0 { b.move_to(p) } else { b.line_to(p) }
        }
        b.close();
        if let Ok(path) = b.build() {
            self.add(Op::Path(path, colour.into()), cx);
        }
    }

    /// An arrow's head, its tip at the end of a line. Gives back where the line should stop, short
    /// of the tip, which would otherwise show its width.
    fn head(&mut self, points: &[P], width: f64, colour: Hsla, cx: &mut App) -> Option<P> {
        let long = (width * 3.).max(7.);
        let tip = *points.first()?;
        // Pointed along the line as it is a head's length away, so a bend at the end doesn't tilt it.
        let from = points
            .iter()
            .find(|p| geom::dist(**p, tip) >= long)
            .or(points.last())
            .copied()?;
        let d = geom::dist(from, tip);
        if d < 1. {
            return None;
        }
        let along = [(tip[0] - from[0]) / d, (tip[1] - from[1]) / d];
        let base = [tip[0] - along[0] * long, tip[1] - along[1] * long];
        let half = long * 0.45;
        let wing = |s: f64| [base[0] - along[1] * half * s, base[1] + along[0] * half * s];
        self.area(&[tip, wing(1.), wing(-1.)], colour, cx);
        (geom::dist(points[0], points[points.len() - 1]) > long)
            .then(|| [tip[0] - along[0] * long * 0.8, tip[1] - along[1] * long * 0.8])
    }
}

/// A line's points without the last stretch before `stop`, where an arrow's head is.
fn stop_at(points: &mut Vec<P>, stop: P) {
    let tip = points[points.len() - 1];
    let room = geom::dist(tip, stop);
    while points.len() > 2 && geom::dist(points[points.len() - 2], tip) < room {
        points.pop();
    }
    if let Some(last) = points.last_mut() {
        *last = stop;
    }
}

fn paint(
    board: &Board,
    host: &dyn Host,
    bounds: Bounds<Pixels>,
    ready: &mut Ready,
    window: &mut Window,
    cx: &mut App,
) {
    let colour = |name: &str, cx: &App| host.colour(name, cx);
    let (plain, accent, paper) = (colour("text", cx), colour("accent", cx), colour("background", cx));
    let view = whole(bounds);
    let Ready {
        labels,
        images,
        focused,
        ..
    } = ready;
    let mut labels = labels.iter().peekable();
    let mut images = images.iter_mut().peekable();
    let mut to = Painter {
        origin: bounds.origin,
        view,
        window,
        group: Vec::new(),
        rank: 0,
        lines: Vec::new(),
        pen: (0., plain),
        texts: Vec::new(),
    };
    for (l, layer, map) in board.shown() {
        let inks: Vec<Hsla> = layer.inks.iter().map(|c| colour(c, cx)).collect();
        for (i, item) in layer.items.iter().enumerate() {
            if let Some((_, r, text)) = next_at(&mut labels, (l, i)) {
                to.end_lines(cx);
                let Kind::Label(label) = &item.kind else { continue };
                if let Some(halo) = label.halo {
                    // The panel's own background is let through a little, so that lines aren't cut.
                    let ink =
                        inks[halo as usize].opacity(if halo == PAPER { 0.8 } else { 1. } * seen(board, item));
                    let r = Rect {
                        x0: r.x0 - 4.,
                        x1: r.x1 + 4.,
                        ..*r
                    };
                    let behind = bounds_of(&r, bounds.origin);
                    to.push(Op::Quad(fill(behind, ink).corner_radii(px(3.))), cx);
                }
                to.texts.push(Op::Text(item, *r, text));
                continue;
            }
            if let Some((_, picture)) = next_at(&mut images, (l, i)) {
                to.end(cx);
                picture.paint(to.window, cx);
                continue;
            }
            let shift = board.shift(layer, item);
            let look = board.look(item);
            if !board.draws(item) || !look.reach(&map, shift).touches(&view) {
                continue;
            }
            let seen = seen(board, item);
            let ink = |c: Option<u16>| c.map(|c| inks[c as usize].opacity(seen));
            draw(
                &mut to,
                &look,
                &map,
                shift,
                ink(look.colour),
                ink(look.fill),
                plain.opacity(seen),
                (accent.opacity(seen), paper),
                cx,
            );
        }
    }
    if let Some(target) = &board.target {
        mark(&mut to, board, *target, accent, cx);
    }
    if *focused && let Some(spot) = board.ringed().and_then(|k| board.spot(k)) {
        mark(&mut to, board, Some(spot), accent, cx);
    }
    if let Some(r) = board.rubber() {
        to.quad(&r, 0., accent.opacity(0.12), Some((1., accent, false)), cx);
    }
    to.end(cx);
}

fn bounds_of(r: &Rect, origin: Point<Pixels>) -> Bounds<Pixels> {
    Bounds::from_corners(origin + pixels([r.x0, r.y0]), origin + pixels([r.x1, r.y1]))
}

fn next_at<T: At>(list: &mut Peekable<impl Iterator<Item = T>>, spot: Spot) -> Option<T> {
    list.next_if(|t| t.at() == spot)
}

/// Something laid out ahead for one shape.
trait At {
    fn at(&self) -> Spot;
}

impl At for &(Spot, Rect, Text) {
    fn at(&self) -> Spot {
        self.0
    }
}

impl At for &mut (Spot, AnyElement) {
    fn at(&self) -> Spot {
        self.0
    }
}

/// A shape's fill: flat, or slanting lines.
fn filling(item: &Item, fill: Hsla) -> Background {
    match item.hatch {
        true => pattern_slash(fill, 1.5, 5.),
        false => fill.into(),
    }
}

/// Draw any shape but a label or an image.
#[allow(clippy::too_many_arguments)]
fn draw(
    to: &mut Painter,
    item: &Item,
    map: &Map,
    shift: Shift,
    line: Option<Hsla>,
    fill: Option<Hsla>,
    plain: Hsla,
    (accent, paper): (Hsla, Hsla),
    cx: &mut App,
) {
    let width = item.px(map);
    let dash = item.dash;
    // A shape given no colour at all is outlined, so that it can be seen.
    let outline = line.or(fill.is_none().then_some(plain));
    match (&item.kind, item.place(map, shift)) {
        (Kind::Line { arrow, .. }, Some(Placed::Path(mut points, _))) => {
            let colour = line.unwrap_or(plain);
            for on in [arrow.end, arrow.start] {
                points.reverse();
                if on && let Some(stop) = to.head(&points, width, colour, cx) {
                    points.reverse();
                    stop_at(&mut points, stop);
                    points.reverse();
                }
            }
            to.line(&points, false, width, colour, dash, cx);
        }
        (Kind::Area { .. }, Some(Placed::Path(points, _))) => {
            if let Some(fill) = fill {
                to.area(&points, filling(item, fill), cx);
            }
            if let Some(outline) = outline {
                to.line(&points, true, width, outline, dash, cx);
            }
        }
        (Kind::Circle { outline: wide }, Some(Placed::Disc(c, r))) => {
            let line = outline.map(|o| (*wide, o, dash.is_some()));
            let around = Rect::about(c, r * 2., r * 2.);
            to.quad(&around, r as f32, fill.unwrap_or(transparent_black()), line, cx);
        }
        (Kind::Rect { rounded, fade, .. }, Some(Placed::Box(r))) => {
            let radius = *rounded * if item.scales { map.size as f32 } else { 1. };
            let line = outline.map(|o| (width as f32, o, dash.is_some()));
            let Some(fill) = fill.filter(|_| *fade != Ends::default() && !item.hatch) else {
                let fill = fill.map_or(transparent_black().into(), |f| filling(item, f));
                to.quad(&r, radius, fill, line, cx);
                return;
            };
            let faint = fill.opacity(0.05);
            let [x, _] = r.middle();
            let mut half = |r: Rect, from: (Hsla, f32), until: (Hsla, f32), radius: f32| {
                let blend = linear_gradient(
                    90.,
                    linear_color_stop(from.0, from.1),
                    linear_color_stop(until.0, until.1),
                );
                to.quad(&r, radius, blend, None, cx);
            };
            match (fade.start, fade.end) {
                (true, true) => {
                    half(Rect { x1: x, ..r }, (faint, 0.), (fill, 1.), 0.);
                    half(Rect { x0: x, ..r }, (fill, 0.), (faint, 1.), 0.);
                }
                (true, false) => half(r, (faint, 0.), (fill, 0.5), radius),
                _ => half(r, (fill, 0.5), (faint, 1.), radius),
            }
            if line.is_some() {
                to.quad(&r, radius, transparent_black(), line, cx);
            }
        }
        (Kind::Handle { .. }, Some(Placed::Box(r))) => {
            let colour = line.unwrap_or(accent);
            to.quad(&r, 1., fill.unwrap_or(colour), Some((1., paper, false)), cx);
        }
        _ => {}
    }
}

/// Show where something carried over the canvas would land, or which shape has the keyboard.
fn mark(to: &mut Painter, board: &Board, target: Option<Spot>, accent: Hsla, cx: &mut App) {
    let pen = Some((2., accent, false));
    let Some((spot, item)) = target.and_then(|s| Some((s, board.item(s)?))) else {
        let all = to.view;
        to.quad(&all, 0., transparent_black(), pen, cx);
        return;
    };
    let Some(layer): Option<&Layer> = board.layers.get(spot.0) else {
        return;
    };
    let map = board.view.map(layer.space);
    let look = board.look(item);
    let item = look.as_ref();
    match item.place(&map, board.shift(layer, item)) {
        Some(Placed::Path(points, closed)) => {
            to.line(&points, closed, item.px(&map) + 3., accent, None, cx);
        }
        Some(Placed::Disc(c, r)) => {
            let r = r + 4.;
            to.quad(
                &Rect::about(c, r * 2., r * 2.),
                r as f32,
                transparent_black(),
                pen,
                cx,
            );
        }
        Some(Placed::Box(r)) => to.quad(&r.grow(3.), 3., transparent_black(), pen, cx),
        None => {
            if let Some(r) = board.labels.get(&spot) {
                to.quad(&r.grow(3.), 3., transparent_black(), pen, cx);
            }
        }
    }
}

/// Hear the pointer until the next frame.
fn listen(canvas: &Entity<Canvas>, hitbox: &Hitbox, window: &mut Window) {
    let button = |b: MouseButton| match b {
        MouseButton::Left => Some(Button::Left),
        MouseButton::Middle => Some(Button::Middle),
        MouseButton::Right => Some(Button::Right),
        _ => None,
    };
    let bounds = hitbox.bounds;

    let (this, hit) = (canvas.clone(), hitbox.clone());
    window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
        let Some(b) = button(e.button).filter(|_| phase.bubble() && hit.is_hovered(window)) else {
            return;
        };
        let focus = this.read(cx).focus.clone();
        window.focus(&focus, cx);
        // From here the pointer is ours until it is let go, wherever it wanders.
        window.capture_pointer(hit.id);
        Canvas::act(&this, window, cx, |board| {
            board.down(inside(e.position, bounds), b, e.click_count, mods(&e.modifiers))
        });
    });

    let (this, hit) = (canvas.clone(), hitbox.clone());
    window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
        // Something carried from a list has the pointer: see the canvas's own `on_drag_move`.
        if !phase.bubble() || cx.has_active_drag() {
            return;
        }
        let p = inside(e.position, bounds);
        let over = hit.is_hovered(window);
        let board = &this.read(cx).board;
        if over || board.busy() {
            Canvas::act(&this, window, cx, |b| {
                b.moved(p, e.pressed_button.is_some(), mods(&e.modifiers))
            });
        } else if board.under.is_some() || board.told() {
            Canvas::act(&this, window, cx, |b| b.left(p));
        }
    });

    let this = canvas.clone();
    window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| {
        let Some(b) = button(e.button).filter(|_| phase.bubble()) else {
            return;
        };
        if this.read(cx).board.busy() {
            Canvas::act(&this, window, cx, |board| {
                board.up(inside(e.position, bounds), b, mods(&e.modifiers))
            });
        }
    });

    let this = canvas.clone();
    window.on_mouse_event(move |e: &MouseExitEvent, phase, window, cx| {
        if phase.bubble() {
            Canvas::act(&this, window, cx, |b| b.left(inside(e.position, bounds)));
        }
    });

    let (this, hit) = (canvas.clone(), hitbox.clone());
    window.on_mouse_event(move |e: &ScrollEvent, phase, window, cx| {
        if !phase.bubble() || !hit.should_handle_scroll(window) {
            return;
        }
        let (by, notches) = match e.delta {
            // Windows counts a notch of the wheel as three lines, other systems as one.
            ScrollDelta::Lines(d) => {
                let lines = if cfg!(windows) { 3. } else { 1. };
                ([f64::from(d.x) / lines, f64::from(d.y) / lines], true)
            }
            ScrollDelta::Pixels(d) => ([f64::from(f32::from(d.x)), f64::from(f32::from(d.y))], false),
        };
        let mut used = false;
        Canvas::act(&this, window, cx, |b| {
            let events = b.scroll(inside(e.position, bounds), by, notches, mods(&e.modifiers));
            used = events.is_some();
            events.unwrap_or_default()
        });
        if used {
            cx.stop_propagation();
        }
    });

    let (this, hit) = (canvas.clone(), hitbox.clone());
    window.on_mouse_event(move |e: &PinchEvent, phase, window, cx| {
        if phase.bubble() && hit.should_handle_scroll(window) {
            Canvas::act(&this, window, cx, |b| {
                b.pinch(inside(e.position, bounds), f64::from(e.delta))
            });
            cx.stop_propagation();
        }
    });
}
