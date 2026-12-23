//! Setting out boxes, the groups round them and the lines between them, in ranks along the way the lines
//! go: a flowchart, a map of what leans on what, a family. It knows sizes and nothing else, so what a box
//! looks like is its caller's.

use dugong::graphlib::{Graph, GraphOptions};
use dugong::{EdgeLabel, GraphLabel, NodeLabel, RankDir};
use lorewright_panel::Point;

/// Which way the lines go.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Way {
    #[default]
    Down,
    Up,
    Right,
    Left,
}

/// A box to place.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Node {
    pub width: f64,
    pub height: f64,
    /// The group it is in, as its place in [`Chart::groups`].
    pub group: Option<usize>,
}

/// A box round boxes, and round other groups.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Group {
    /// The group this one is in: one before it.
    pub parent: Option<usize>,
    /// The room its title needs along its top.
    pub title: (f64, f64),
}

/// What a line starts or ends at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Node(usize),
    Group(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tie {
    pub from: End,
    pub to: End,
    /// The room its words need, none for a line with no words.
    pub label: (f64, f64),
    /// How many ranks it spans at least: 1, or more for a line drawn longer.
    pub ranks: usize,
}

/// What to lay out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chart {
    pub way: Way,
    pub nodes: Vec<Node>,
    pub groups: Vec<Group>,
    pub ties: Vec<Tie>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl Rect {
    pub fn about(at: Point, width: f64, height: f64) -> Rect {
        Rect {
            x0: at.x - width / 2.,
            y0: at.y - height / 2.,
            x1: at.x + width / 2.,
            y1: at.y + height / 2.,
        }
    }

    pub fn has(&self, p: Point) -> bool {
        p.x >= self.x0 && p.x <= self.x1 && p.y >= self.y0 && p.y <= self.y1
    }

    fn join(&self, o: &Rect) -> Rect {
        Rect {
            x0: self.x0.min(o.x0),
            y0: self.y0.min(o.y0),
            x1: self.x1.max(o.x1),
            y1: self.y1.max(o.y1),
        }
    }

    fn shift(&mut self, x: f64, y: f64) {
        self.x0 += x;
        self.x1 += x;
        self.y0 += y;
        self.y1 += y;
    }

    pub fn corners(&self) -> [Point; 4] {
        [
            (self.x0, self.y0),
            (self.x1, self.y0),
            (self.x1, self.y1),
            (self.x0, self.y1),
        ]
        .map(|(x, y)| Point { x, y })
    }
}

/// Where a line goes: from the edge of one box to the edge of the other, bending at its points.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Route {
    pub points: Vec<Point>,
    /// The middle of its words.
    pub label: Option<Point>,
}

/// Where everything goes, from (0, 0) to (`width`, `height`). Each list is in the chart's own order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub width: f64,
    pub height: f64,
    /// The middles of the boxes.
    pub nodes: Vec<Point>,
    pub groups: Vec<Rect>,
    pub ties: Vec<Route>,
}

/// The room between a group's edge and what is in it.
const PAD: f64 = 12.;

/// Where the line from `inside` to `outside` leaves the outline `shape`.
pub fn crossing(shape: &[Point], inside: Point, outside: Point) -> Option<Point> {
    let (dx, dy) = (outside.x - inside.x, outside.y - inside.y);
    let mut far: Option<f64> = None;
    for (i, a) in shape.iter().enumerate() {
        let b = shape[(i + 1) % shape.len()];
        let (ex, ey) = (b.x - a.x, b.y - a.y);
        let across = dx * ey - dy * ex;
        if across.abs() < 1e-9 {
            continue;
        }
        let (fx, fy) = (a.x - inside.x, a.y - inside.y);
        // How far along the line, and how far along this side.
        let t = (fx * ey - fy * ex) / across;
        let u = (fx * dy - fy * dx) / across;
        if t >= 0. && (-1e-9..=1. + 1e-9).contains(&u) {
            far = Some(far.map_or(t, |f| f.max(t)));
        }
    }
    let t = far.filter(|t| t.is_finite())?;
    Some(Point {
        x: inside.x + dx * t,
        y: inside.y + dy * t,
    })
}

impl Chart {
    /// Whether group `inner` is `outer` or somewhere in it.
    fn within(&self, inner: Option<usize>, outer: usize) -> bool {
        let mut at = inner;
        while let Some(g) = at {
            if g == outer {
                return true;
            }
            at = self.groups[g].parent;
        }
        false
    }

    /// The boxes at a line's end: the one, or all that are in the group.
    fn held(&self, end: End) -> impl DoubleEndedIterator<Item = usize> {
        (0..self.nodes.len()).filter(move |&n| match end {
            End::Node(of) => n == of,
            End::Group(g) => self.within(self.nodes[n].group, g),
        })
    }

    /// How far each box is along the lines, a line back to an earlier box aside.
    fn depths(&self) -> Vec<usize> {
        let mut after: Vec<Vec<usize>> = vec![Vec::new(); self.nodes.len()];
        for t in &self.ties {
            // A line to a group goes to all that's in it.
            for a in self.held(t.from) {
                after[a].extend(self.held(t.to).filter(|b| *b != a));
            }
        }
        // A walk without calling itself, so a chain of any length is safe: each box is listed once all
        // after it are.
        let mut order = Vec::with_capacity(after.len());
        let mut place: Vec<Option<usize>> = vec![None; after.len()];
        let mut seen = vec![false; after.len()];
        for start in 0..after.len() {
            let mut stack = vec![(start, 0)];
            if std::mem::replace(&mut seen[start], true) {
                continue;
            }
            while let Some((n, i)) = stack.pop() {
                match after[n].get(i) {
                    Some(&next) => {
                        stack.push((n, i + 1));
                        if !std::mem::replace(&mut seen[next], true) {
                            stack.push((next, 0));
                        }
                    }
                    None => {
                        place[n] = Some(order.len());
                        order.push(n);
                    }
                }
            }
        }
        let mut depth = vec![0; after.len()];
        for &n in order.iter().rev() {
            for &next in after[n].iter().filter(|&&next| place[next] < place[n]) {
                depth[next] = depth[next].max(depth[n] + 1);
            }
        }
        depth
    }

    /// A box to stand for a line's end, as lines can't be laid out to a group itself: the group's last
    /// for a line that leaves it, its first for one that comes.
    fn stand_in(&self, end: End, leaves: bool, depths: &[usize]) -> Option<usize> {
        let inside = self.held(end);
        if leaves {
            inside.rev().max_by_key(|&n| depths[n])
        } else {
            inside.min_by_key(|&n| depths[n])
        }
    }

    /// Place everything. None for a chart that can't be: a group with nothing in it, an end that isn't
    /// there, or one the layout gives up on.
    pub fn plan(&self) -> Option<Plan> {
        let sound = |(i, g): (usize, &Group)| g.parent.is_none_or(|p| p < i);
        let known = |g: Option<usize>| g.is_none_or(|g| g < self.groups.len());
        if !self.groups.iter().enumerate().all(sound) || !self.nodes.iter().all(|n| known(n.group)) {
            return None;
        }
        let mut g: Graph<NodeLabel, EdgeLabel, GraphLabel> = Graph::new(GraphOptions {
            multigraph: true,
            compound: true,
            directed: true,
        });
        g.set_graph(GraphLabel {
            rankdir: match self.way {
                Way::Down => RankDir::TB,
                Way::Up => RankDir::BT,
                Way::Right => RankDir::LR,
                Way::Left => RankDir::RL,
            },
            nodesep: 40.,
            ranksep: 40.,
            ..Default::default()
        });
        let (node, group) = (|i: usize| format!("n{i}"), |i: usize| format!("g{i}"));
        for (i, of) in self.groups.iter().enumerate() {
            g.set_node(group(i), NodeLabel::default());
            if let Some(p) = of.parent {
                g.set_parent(group(i), group(p));
            }
        }
        for (i, n) in self.nodes.iter().enumerate() {
            let label = NodeLabel {
                width: n.width,
                height: n.height,
                ..Default::default()
            };
            g.set_node(node(i), label);
            if let Some(of) = n.group {
                g.set_parent(node(i), group(of));
            }
        }
        let depths = self.depths();
        let mut ends = Vec::with_capacity(self.ties.len());
        for (i, t) in self.ties.iter().enumerate() {
            let from = self.stand_in(t.from, true, &depths)?;
            let to = self.stand_in(t.to, false, &depths)?;
            let label = EdgeLabel {
                width: t.label.0,
                height: t.label.1,
                minlen: t.ranks.max(1),
                weight: 1.,
                ..Default::default()
            };
            g.set_edge_named(node(from), node(to), Some(i.to_string()), Some(label));
            ends.push((from, to));
        }
        dugong::layout(&mut g).ok()?;

        let nodes: Option<Vec<Point>> = (0..self.nodes.len())
            .map(|i| {
                let n = g.node(&node(i))?;
                Some(Point { x: n.x?, y: n.y? })
            })
            .collect();
        let nodes = nodes?;
        let groups = self.boxes(&nodes)?;
        let mut ties = Vec::with_capacity(ends.len());
        for (i, (from, to)) in ends.into_iter().enumerate() {
            let e = g.edge(&node(from), &node(to), Some(&i.to_string()))?;
            let mut points: Vec<Point> = e.points.iter().map(|p| Point { x: p.x, y: p.y }).collect();
            let t = &self.ties[i];
            // A line to a group stops at its edge, unless it comes from in there.
            if let End::Group(b) = t.to
                && !self.within(self.nodes[from].group, b)
            {
                stop_at(&mut points, &groups[b]);
            }
            if let End::Group(b) = t.from
                && !self.within(self.nodes[to].group, b)
            {
                points.reverse();
                stop_at(&mut points, &groups[b]);
                points.reverse();
            }
            let label = (t.label.0 > 0.)
                .then(|| Some(Point { x: e.x?, y: e.y? }))
                .flatten();
            ties.push(Route { points, label });
        }
        Some(self.at_the_corner(nodes, groups, ties))
    }

    /// The box of each group: round what is in it, with its title above.
    fn boxes(&self, nodes: &[Point]) -> Option<Vec<Rect>> {
        let mut out: Vec<Option<Rect>> = vec![None; self.groups.len()];
        let grow = |g: usize, by: Rect, out: &mut Vec<Option<Rect>>| {
            out[g] = Some(out[g].map_or(by, |r| r.join(&by)));
        };
        for (n, at) in self.nodes.iter().zip(nodes) {
            if let Some(g) = n.group {
                grow(g, Rect::about(*at, n.width, n.height), &mut out);
            }
        }
        // The innermost first: a group comes after the one it is in.
        for g in (0..self.groups.len()).rev() {
            let mut r = out[g]?;
            let (w, h) = self.groups[g].title;
            let short = ((w + PAD * 2.) - (r.x1 - r.x0 + PAD * 2.)).max(0.) / 2.;
            r = Rect {
                x0: r.x0 - PAD - short,
                x1: r.x1 + PAD + short,
                y0: r.y0 - PAD - h,
                y1: r.y1 + PAD,
            };
            out[g] = Some(r);
            if let Some(p) = self.groups[g].parent {
                grow(p, r, &mut out);
            }
        }
        out.into_iter().collect()
    }

    /// Everything moved so that it starts at (0, 0), and how big it is.
    fn at_the_corner(&self, mut nodes: Vec<Point>, mut groups: Vec<Rect>, mut ties: Vec<Route>) -> Plan {
        let boxes = self.nodes.iter().zip(&nodes);
        let boxes = boxes.map(|(n, at)| Rect::about(*at, n.width, n.height));
        let words = self.ties.iter().zip(&ties);
        let words = words.filter_map(|(t, r)| Some(Rect::about(r.label?, t.label.0, t.label.1)));
        let bends = ties
            .iter()
            .flat_map(|t| &t.points)
            .map(|p| Rect::about(*p, 0., 0.));
        let all = boxes.chain(words).chain(bends).chain(groups.iter().copied());
        let all = all.reduce(|a, b| a.join(&b)).unwrap_or_default();
        let (x, y) = (-all.x0, -all.y0);
        let shift = |p: &mut Point| {
            p.x += x;
            p.y += y;
        };
        nodes.iter_mut().for_each(shift);
        groups.iter_mut().for_each(|r| r.shift(x, y));
        for t in &mut ties {
            t.points.iter_mut().for_each(shift);
            t.label.iter_mut().for_each(shift);
        }
        Plan {
            width: all.x1 - all.x0,
            height: all.y1 - all.y0,
            nodes,
            groups,
            ties,
        }
    }
}

/// End a line where it first comes to a box.
fn stop_at(points: &mut Vec<Point>, to: &Rect) {
    let Some(i) = points.iter().position(|p| to.has(*p)).filter(|i| *i > 0) else {
        return;
    };
    let edge = crossing(&to.corners(), points[i], points[i - 1]);
    // The far side of the box is behind the point inside, so what is found is the near one.
    points.truncate(i);
    points.extend(edge);
}

/// A line's bends, leaving a box in the middle of the side that faces the way lines go and coming in at the
/// middle of the other. The layout aims straight at a box's middle, and where the next box along is far
/// up or down, that line would run behind the ones between; this one does its climbing between the ranks.
pub fn through_the_gaps(
    points: &[Point],
    from: Option<Rect>,
    to: Option<Rect>,
    way: Way,
    boxes: &[Rect],
) -> Vec<Point> {
    let sideways = matches!(way, Way::Right | Way::Left);
    let along = |r: Rect| if sideways { (r.x0, r.x1) } else { (r.y0, r.y1) };
    let forward = match (from, to) {
        (Some(a), Some(b)) => along(a).1 < along(b).0,
        _ => true,
    };
    let [_, bends @ .., _] = points else {
        return points.to_vec();
    };
    // One that goes back, round a circle, is left as it is.
    let (Some(first), Some(last), true) = (bends.first(), bends.last(), forward) else {
        return points.to_vec();
    };
    let point = |along: f64, across: f64| match sideways {
        true => Point { x: along, y: across },
        false => Point { x: across, y: along },
    };
    let middle = |r: Rect| match sideways {
        true => (r.y0 + r.y1) / 2.,
        false => (r.x0 + r.x1) / 2.,
    };
    let deep = |p: &Point| if sideways { p.x } else { p.y };
    if let (Some(a), Some(b)) = (from, to) {
        // One climb will do where nothing is in the way.
        for at in [deep(last), deep(first)] {
            let one = vec![
                point(along(a).1, middle(a)),
                point(at, middle(a)),
                point(at, middle(b)),
                point(along(b).0, middle(b)),
            ];
            let others = boxes.iter().filter(|r| **r != a && **r != b);
            if !others.clone().any(|r| crosses(&one, r)) {
                return one;
            }
        }
    }
    // The first and last bends are half way to the next rank: where to climb.
    let mut out = match from {
        Some(a) => vec![point(along(a).1, middle(a)), point(deep(first), middle(a))],
        None => vec![points[0], *first],
    };
    if bends.len() > 2 {
        out.extend(&bends[1..bends.len() - 1]);
    }
    out.extend(match to {
        Some(b) => [point(deep(last), middle(b)), point(along(b).0, middle(b))],
        None => [*last, points[points.len() - 1]],
    });
    out
}

/// Whether a line with only level and upright stretches comes to a box, or too near it.
fn crosses(line: &[Point], r: &Rect) -> bool {
    const NEAR: f64 = 6.;
    line.windows(2).any(|w| {
        let (x0, x1) = (w[0].x.min(w[1].x), w[0].x.max(w[1].x));
        let (y0, y1) = (w[0].y.min(w[1].y), w[0].y.max(w[1].y));
        x0 < r.x1 + NEAR && x1 > r.x0 - NEAR && y0 < r.y1 + NEAR && y1 > r.y0 - NEAR
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(group: Option<usize>) -> Node {
        Node {
            width: 60.,
            height: 30.,
            group,
        }
    }

    fn tie(from: End, to: End) -> Tie {
        Tie {
            from,
            to,
            label: (0., 0.),
            ranks: 1,
        }
    }

    #[test]
    fn boxes_follow_the_lines() {
        let mut c = Chart {
            nodes: vec![node(None); 3],
            ties: vec![tie(End::Node(0), End::Node(1)), tie(End::Node(1), End::Node(2))],
            ..Default::default()
        };
        c.ties[0].label = (50., 18.);
        let p = c.plan().unwrap();
        assert!(
            p.nodes[0].y < p.nodes[1].y && p.nodes[1].y < p.nodes[2].y,
            "{p:?}"
        );
        assert!(p.ties[0].label.is_some() && p.ties[1].label.is_none());
        assert_eq!(p.ties[0].points[0].y, p.nodes[0].y + 15.);
        c.way = Way::Left;
        let p = c.plan().unwrap();
        assert!(p.nodes[0].x > p.nodes[1].x, "{p:?}");
        assert!(p.width > p.height);
    }

    #[test]
    fn groups_hold_what_is_in_them_and_lines_stop_at_them() {
        let group = |parent| Group {
            parent,
            title: (40., 20.),
        };
        let c = Chart {
            nodes: vec![node(None), node(Some(1)), node(Some(1)), node(Some(0))],
            groups: vec![group(None), group(Some(0))],
            ties: vec![
                tie(End::Node(1), End::Node(2)),
                tie(End::Node(0), End::Group(0)),
                tie(End::Node(3), End::Group(1)),
            ],
            ..Default::default()
        };
        let p = c.plan().unwrap();
        let (outer, inner) = (p.groups[0], p.groups[1]);
        assert!(inner.corners().iter().all(|c| outer.has(*c)), "{p:?}");
        assert!(inner.has(p.nodes[1]) && inner.has(p.nodes[2]) && !inner.has(p.nodes[3]));
        assert!(!outer.has(p.nodes[0]), "{p:?}");
        let end = *p.ties[1].points.last().unwrap();
        let on = |v: f64, edge: f64| (v - edge).abs() < 0.01;
        let edge = on(end.y, outer.y0) || on(end.x, outer.x0) || on(end.x, outer.x1);
        assert!(edge && outer.has(end), "{end:?} {outer:?}");
    }

    /// How much two boxes share, across and down.
    fn shared(a: &Rect, b: &Rect) -> f64 {
        (a.x1.min(b.x1) - a.x0.max(b.x0)).min(a.y1.min(b.y1) - a.y0.max(b.y0))
    }

    #[test]
    fn nothing_lies_across_a_group_it_isnt_in() {
        let mut seed = 7_u64;
        let mut pick = |below: usize| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) as usize % below
        };
        let (mut bad, mut worst) = (0, 0_f64);
        for round in 0..400 {
            let groups = vec![
                Group {
                    parent: None,
                    title: (70., 20.),
                },
                Group {
                    parent: Some(0),
                    title: (120., 20.),
                },
                Group {
                    parent: None,
                    title: (90., 20.),
                },
            ];
            let mut nodes: Vec<Node> = (0..3).map(|g| node(Some(g))).collect();
            nodes.extend((0..3 + pick(6)).map(|_| node(Some(pick(5)).filter(|g| *g < 3))));
            let count = nodes.len();
            let ties = (0..count + pick(4)).map(|_| {
                let mut end = || {
                    if pick(8) == 0 {
                        End::Group(pick(3))
                    } else {
                        End::Node(pick(count))
                    }
                };
                tie(end(), end())
            });
            let ties = ties.collect();
            let way = [Way::Down, Way::Right, Way::Up, Way::Left][round % 4];
            let c = Chart {
                way,
                nodes,
                groups,
                ties,
            };
            let p = c.plan().unwrap();
            let boxes: Vec<Rect> = c
                .nodes
                .iter()
                .zip(&p.nodes)
                .map(|(n, at)| Rect::about(*at, n.width, n.height))
                .collect();
            let mut most = shared(&p.groups[0], &p.groups[2]).max(shared(&p.groups[1], &p.groups[2]));
            for (n, r) in c.nodes.iter().zip(&boxes) {
                for (g, whole) in p.groups.iter().enumerate() {
                    if !c.within(n.group, g) {
                        most = most.max(shared(r, whole));
                    }
                }
            }
            if most > 0. {
                bad += 1;
                worst = worst.max(most);
            }
        }
        assert_eq!((bad, worst), (0, 0.));
    }

    #[test]
    fn what_cant_be_laid_out_is_no_plan() {
        let empty = Chart {
            groups: vec![Group::default()],
            ..Default::default()
        };
        assert_eq!(empty.plan(), None);
        let nowhere = Chart {
            nodes: vec![node(None)],
            ties: vec![tie(End::Node(0), End::Node(7))],
            ..Default::default()
        };
        assert_eq!(nowhere.plan(), None);
        assert_eq!(Chart::default().plan(), Some(Plan::default()));
    }

    #[test]
    fn a_line_leaves_a_box_at_its_edge() {
        let r = Rect::about(Point { x: 0., y: 0. }, 10., 10.);
        let at = |x, y| Point { x, y };
        assert_eq!(crossing(&r.corners(), at(0., 0.), at(50., 0.)), Some(at(5., 0.)));
        assert_eq!(crossing(&r.corners(), at(0., 0.), at(0., 0.)), None);
    }
}
