//! A drawing as SVG, for pages. Its colours are the page's own (the CSS variables Lorewright's website
//! and phone app share), or the colour of the text where a page has none.

use std::fmt::Write;

use lorewright_panel::{Point, Shape, Value};

use crate::{Drawing, LEAST};

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// A theme role or `#rrggbb` as CSS. Anything else is the text's colour.
fn colour(name: &str) -> &str {
    let hex = |h: &str| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit());
    match name {
        "muted" => "var(--muted,currentColor)",
        "accent" => "var(--accent,currentColor)",
        "link" => "var(--link,currentColor)",
        // Pages have none of their own for these: ones that can be read on light and dark.
        "warning" => "var(--warning,#c07a1c)",
        "success" => "var(--success,#4f9a55)",
        "danger" => "var(--missing,currentColor)",
        "background" => "var(--bg,none)",
        "surface" => "var(--panel,none)",
        "hover" => "var(--hover,none)",
        "border" => "var(--line,currentColor)",
        _ if name.strip_prefix('#').is_some_and(hex) => name,
        _ => "var(--fg,currentColor)",
    }
}

fn n(v: f64) -> String {
    crate::tenth(v).to_string()
}

/// The points as a path, closed or not.
fn path(points: &[Point], closed: bool) -> String {
    let mut d = String::new();
    for (i, p) in points.iter().enumerate() {
        let _ = write!(d, "{}{} {}", if i == 0 { "M" } else { "L" }, n(p.x), n(p.y));
    }
    if closed {
        d.push('Z');
    }
    d
}

fn dist(a: Point, b: Point) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// Take the head of an arrow off the end of a line, and give its three corners. Of a size and shape
/// with the canvas's own.
fn head(points: &mut Vec<Point>, width: f64) -> Option<[Point; 3]> {
    let long = (width * 3.).max(7.);
    let tip = *points.last()?;
    let from = points.iter().rev().find(|p| dist(**p, tip) >= long);
    let from = *from.or(points.first())?;
    let d = dist(from, tip);
    if d < 1. {
        return None;
    }
    let (x, y) = ((tip.x - from.x) / d, (tip.y - from.y) / d);
    let back = |along: f64, aside: f64| Point {
        x: tip.x - x * along - y * aside,
        y: tip.y - y * along + x * aside,
    };
    let half = long * 0.45;
    let stop = back(long * 0.8, 0.);
    while points.len() > 2 && dist(points[points.len() - 2], tip) < long * 0.8 {
        points.pop();
    }
    if let Some(last) = points.last_mut() {
        *last = stop;
    }
    Some([tip, back(long, half), back(long, -half)])
}

/// The outline of a shape: its colour, or the text's for one with no colour at all.
fn pen(s: &Shape, width: f64) -> String {
    let filled = s.props.text("fill").is_some();
    if s.colour.is_empty() && filled && s.kind != "line" {
        return String::new();
    }
    let mut out = format!(";stroke:{};stroke-width:{}", colour(&s.colour), n(width));
    let dash = match s.props.get("dash") {
        Some(Value::Flag(true)) => Some(4.),
        _ => s.props.number("dash"),
    };
    if let Some(d) = dash {
        let _ = write!(out, ";stroke-dasharray:{0} {0}", n(d));
    }
    out
}

fn fill(s: &Shape) -> &str {
    s.props.text("fill").map_or("none", colour)
}

fn shape(s: &Shape) -> Option<String> {
    let size = f64::from(s.size);
    let first = *s.points.first()?;
    // As styles: a page's own rule for all SVG text would win over attributes.
    let seen = match s.props.number("opacity") {
        Some(o) => format!(";opacity:{o}"),
        None => String::new(),
    };
    Some(match s.kind.as_str() {
        "line" => {
            let mut points = s.points.clone();
            let arrow = s.props.text("arrow").unwrap_or_default();
            let mut heads = String::new();
            for on in [matches!(arrow, "start" | "both"), matches!(arrow, "end" | "both")] {
                points.reverse();
                if let Some(h) = on.then(|| head(&mut points, size)).flatten() {
                    let ink = colour(&s.colour);
                    let _ = write!(
                        heads,
                        "<path d=\"{}\" style=\"fill:{ink}{seen}\"/>",
                        path(&h, true)
                    );
                }
            }
            format!(
                "<path d=\"{}\" style=\"fill:none{}{seen}\"/>{heads}",
                path(&points, false),
                pen(s, size)
            )
        }
        "area" => format!(
            "<path d=\"{}\" style=\"fill:{}{}{seen}\"/>",
            path(&s.points, true),
            fill(s),
            pen(s, size)
        ),
        "circle" => format!(
            "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" style=\"fill:{}{}{seen}\"/>",
            n(first.x),
            n(first.y),
            n(size),
            fill(s),
            pen(s, s.props.number("outline").unwrap_or(1.))
        ),
        "rect" => {
            let to = s.points.get(1)?;
            format!(
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" style=\"fill:{}{}{seen}\"/>",
                n(first.x.min(to.x)),
                n(first.y.min(to.y)),
                n((to.x - first.x).abs()),
                n((to.y - first.y).abs()),
                n(s.props.number("rounded").unwrap_or(0.)),
                fill(s),
                pen(s, size)
            )
        }
        "label" => {
            let anchor = s.props.text("anchor").unwrap_or("center");
            let side = match anchor {
                a if a.ends_with("left") => "start",
                a if a.ends_with("right") => "end",
                _ => "middle",
            };
            let down = match anchor {
                a if a.starts_with("top") => 1.,
                a if a.starts_with("bottom") => -0.3,
                _ => 0.35,
            };
            let weight = if s.props.flag("strong") {
                ";font-weight:600"
            } else {
                ""
            };
            let slant = if s.props.flag("italic") {
                ";font-style:italic"
            } else {
                ""
            };
            format!(
                "<text x=\"{}\" y=\"{}\" style=\"fill:{};font-size:{}px;text-anchor:{side}{weight}{slant}{seen}\">{}</text>",
                n(first.x),
                n(first.y + size * down),
                colour(&s.colour),
                n(size),
                escape(&s.text)
            )
        }
        _ => return None,
    })
}

impl Drawing {
    /// It for a page: an `<svg>` in a box that scrolls sideways where the page is much too narrow for it.
    /// It needs no style of the page's own. `href` gives the address of where a shape's key leads, or None where
    /// the reader can't go: then the shape is only a shape.
    pub fn svg(&self, href: &dyn Fn(&str) -> Option<String>) -> String {
        let (w, h) = (n(self.width), n(self.height));
        let mut out = format!(
            "<div class=\"drawing\" style=\"overflow-x:auto;margin:1em 0\"><svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" width=\"{w}\" height=\"{h}\" role=\"group\" aria-label=\"{}\" style=\"display:block;margin:0 auto;max-width:100%;min-width:{}px;height:auto\">",
            escape(&self.about),
            n(self.width * LEAST),
        );
        for run in self.shapes.chunk_by(|a, b| a.key == b.key) {
            let to = Some(&run[0].key).filter(|k| !k.is_empty()).and_then(|k| href(k));
            if let Some(to) = &to {
                let _ = write!(out, "<a href=\"{}\">", escape(to));
            }
            for s in run {
                let plain;
                let s = if to.is_none() && !s.key.is_empty() && s.colour == "link" {
                    plain = s.clone().colour("text");
                    &plain
                } else {
                    s
                };
                out.push_str(&shape(s).unwrap_or_default());
            }
            if to.is_some() {
                out.push_str("</a>");
            }
        }
        out.push_str("</svg></div>");
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lorewright_panel::{at, label, line, rect};

    #[test]
    fn what_leads_somewhere_is_a_link_and_the_rest_is_drawn() {
        let d = Drawing::new(
            100.,
            50.,
            [
                rect(at(0, 0), at(40, 20)).key("note:Mill").fill("surface"),
                label(at(20, 10), "Mill <&>").key("note:Mill").colour("link"),
                label(at(20, 40), "Vault").key("note:Vault").colour("link"),
                line([at(40, 10), at(90, 10)], 1.).prop("arrow", "end"),
            ],
        )
        .about("A \"mill\"");
        let svg = d.svg(&|k| (k == "note:Mill").then(|| "#/n/Mill".into()));
        assert_eq!(svg.matches("<a ").count(), 1, "{svg}");
        assert!(svg.contains("Mill &lt;&amp;&gt;</text></a>"), "{svg}");
        // One that leads nowhere for this reader doesn't look as if it did, or say where it would.
        assert!(!svg.contains("note:"), "{svg}");
        assert_eq!(svg.matches("var(--link").count(), 1, "{svg}");
        assert!(svg.contains("aria-label=\"A &quot;mill&quot;\""));
        // The arrow's head ends where the line did, and the line stops short of it.
        assert!(
            svg.contains("M90 10L83 13.2L83 6.9Z") && svg.contains("M40 10L84.4 10"),
            "{svg}"
        );
    }

    #[test]
    fn a_colour_cant_bring_css_with_it() {
        let d = Drawing::new(
            9.,
            9.,
            [rect(at(0, 0), at(1, 1)).fill("#fff\"/><script>").colour("red;x")],
        );
        let svg = d.svg(&|_| None);
        assert!(!svg.contains("script") && !svg.contains("red"), "{svg}");
    }
}
