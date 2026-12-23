//! Diagrams: an experimental plugin, off by default, that draws ```` ```mermaid ```` blocks, so the same
//! note shows the same picture here as in other Markdown apps and on GitHub. Flowcharts (`flowchart`, `graph`) and
//! sequence diagrams; the other kinds stay as they are written, with a line that says so.
//!
//! It answers with a [`lorewright_drawing::Drawing`], so the app, the website and handouts each draw it in
//! their own colours. A box with the class `internal-link` opens the note it names.

mod chart;
mod flow;
mod sequence;
mod words;

use lorewright_core::render::Renderer;
use lorewright_drawing::Drawing;
use lorewright_plugin::{Info, Kind, Plugin};

use words::{Block, Trouble};

pub struct Diagrams;

pub static DIAGRAMS: Diagrams = Diagrams;

impl Plugin for Diagrams {
    fn info(&self) -> Info {
        Info::new(
            "diagrams",
            "Diagrams",
            "flowcharts and sequence diagrams drawn from ```mermaid blocks, as GitHub and other Markdown apps draw them",
            Kind::Tool,
        )
        .experimental()
    }

    fn renderers(&self) -> Vec<Renderer> {
        vec![Renderer::new(
            "mermaid",
            "a Mermaid flowchart or sequence diagram",
            &mermaid,
        )]
    }
}

/// The kinds of diagram Mermaid has that aren't drawn here, by the word they begin with.
const OTHERS: &[(&str, &str)] = &[
    ("architecture", "architecture diagrams"),
    ("block", "block diagrams"),
    ("C4", "C4 diagrams"),
    ("classDiagram", "class diagrams"),
    ("erDiagram", "entity relationship diagrams"),
    ("gantt", "Gantt charts"),
    ("gitGraph", "git graphs"),
    ("journey", "user journeys"),
    ("kanban", "kanban boards"),
    ("mindmap", "mind maps"),
    ("packet", "packet diagrams"),
    ("pie", "pie charts"),
    ("quadrantChart", "quadrant charts"),
    ("radar", "radar charts"),
    ("requirementDiagram", "requirement diagrams"),
    ("sankey", "Sankey diagrams"),
    ("stateDiagram", "state diagrams"),
    ("timeline", "timelines"),
    ("treemap", "treemaps"),
    ("xychart", "XY charts"),
    ("zenuml", "ZenUML diagrams"),
];

/// Why there is no picture.
#[derive(Debug, PartialEq)]
enum Not {
    /// A kind that isn't drawn here.
    Kind(&'static str),
    Read(Trouble),
}

fn draw(code: &str) -> Result<Drawing, Not> {
    let block = Block::read(code);
    let read = |line: usize, what: &str| {
        Not::Read(Trouble {
            line,
            what: what.into(),
        })
    };
    let Some((n, first)) = block.lines.first() else {
        return Err(read(1, "there is nothing here yet"));
    };
    let kind = first.split([' ', ';', '\t']).next().unwrap_or_default();
    let drawn = match kind {
        "flowchart" | "graph" | "flowchart-elk" => {
            let f = flow::read(&block).map_err(Not::Read)?;
            if f.nodes.is_empty() {
                return Err(read(*n, "there are no boxes yet"));
            }
            chart::draw(&f, &block.title, &block.about)
        }
        "sequenceDiagram" => {
            let s = sequence::read(&block).map_err(Not::Read)?;
            s.draw(&block.title, &block.about)
        }
        _ => match OTHERS.iter().find(|(word, _)| kind.starts_with(word)) {
            Some((_, name)) => return Err(Not::Kind(name)),
            None => {
                return Err(read(
                    *n,
                    "it should begin with the kind of diagram, such as \"flowchart LR\"",
                ));
            }
        },
    };
    drawn.ok_or_else(|| read(*n, "there is nothing to draw yet"))
}

/// A ```mermaid block as its picture. One that can't be drawn stays as it was written, and a line under
/// it says why: whoever is typing it needs to know, and an error would only be in a log.
pub fn mermaid(lang: &str, code: &str) -> Result<String, String> {
    let why = match draw(code) {
        Ok(d) => return Ok(d.markdown()),
        Err(Not::Kind(name)) => format!("Lorewright doesn't draw {name} yet."),
        Err(Not::Read(t)) => format!("Not drawn: line {}, {}.", t.line, t.what),
    };
    let longest = code.lines().map(|l| l.trim_start());
    let longest = longest
        .map(|l| l.len() - l.trim_start_matches('`').len())
        .max()
        .unwrap_or(0);
    let fence = "`".repeat(longest.max(2) + 1);
    // What was typed is quoted in it: nothing there is Markdown.
    let marks = [
        '\\', '`', '*', '_', '[', ']', '<', '>', '$', '=', '|', '~', '^', '#', '%',
    ];
    let why: String = why
        .chars()
        .flat_map(|c| marks.contains(&c).then_some('\\').into_iter().chain([c]))
        .collect();
    Ok(format!("{fence}{lang}\n{code}\n{fence}\n\n*{why}*"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawing(code: &str) -> Drawing {
        let md = mermaid("mermaid", code).unwrap();
        Drawing::read(md.lines().nth(1).unwrap()).unwrap_or_else(|| panic!("{md}"))
    }

    fn words(d: &Drawing) -> Vec<&str> {
        d.shapes
            .iter()
            .filter(|s| s.kind == "label")
            .map(|s| s.text.as_str())
            .collect()
    }

    /// Every shape is one the canvas has.
    fn sound(d: &Drawing) {
        for s in &d.shapes {
            assert_eq!(s.problems(), Vec::<String>::new(), "{s:?}");
            assert!(s.props.flag("scales"), "{s:?}");
        }
    }

    #[test]
    fn a_flowchart_is_drawn() {
        let d = drawing(
            "---\ntitle: The toll\n---\nflowchart LR\n%% the ferryman is lying\nA[Mill] -->|grain| B{Paid?}\nsubgraph River\nB --> C[(Barn)]\nend\nB -.-x D((Gaol))\nC ==>|a|D\nD o--o A\nA --> A\nclass A internal-link\nstyle D fill:#200",
        );
        sound(&d);
        let said = words(&d);
        for w in ["The toll", "Mill", "grain", "Paid?", "River", "Barn", "Gaol"] {
            assert!(said.contains(&w), "{w}: {said:?}");
        }
        assert!(!d.markdown().contains("ferryman"));
        assert!(
            d.shapes
                .iter()
                .any(|s| s.key == "note:Mill" && s.colour == "link")
        );
        assert!(d.shapes.iter().any(|s| s.text == "Gaol" && s.colour == "#ffffff"));
        for p in d.shapes.iter().flat_map(|s| &s.points) {
            assert!(
                p.x >= 0. && p.y >= 0. && p.x <= d.width && p.y <= d.height,
                "{p:?} {} {}",
                d.width,
                d.height
            );
        }
    }

    #[test]
    fn a_sequence_is_drawn() {
        let d = drawing(
            "sequenceDiagram\nactor W as Warden\nW->>+M: Where is it?\nM--x-W: Gone\nloop Nightly\nM->>M: Counts\nend",
        );
        sound(&d);
        let said = words(&d);
        assert_eq!(said.iter().filter(|w| **w == "Warden").count(), 2);
        assert!(said.contains(&"[Nightly]") && said.contains(&"loop"), "{said:?}");
    }

    #[test]
    fn what_isnt_drawn_stays_and_says_why() {
        let md = mermaid("mermaid", "gantt\n title A").unwrap();
        assert_eq!(
            md,
            "```mermaid\ngantt\n title A\n```\n\n*Lorewright doesn't draw Gantt charts yet.*"
        );
        let md = mermaid("mermaid", "graph LR\nA[*x* --> B").unwrap();
        assert!(md.contains("line 2, the box \"A\" is never closed"), "{md}");
        let md = mermaid("mermaid", "hello").unwrap();
        assert!(md.contains("begin with the kind"), "{md}");
        assert!(mermaid("mermaid", "").unwrap().contains("nothing here"));
    }

    #[test]
    fn a_large_chart_is_quick_enough_to_type_in() {
        let mut code = String::from("flowchart TD\n");
        for i in 1..150 {
            code.push_str(&format!("n{} --> n{i}[Box {i}]\n", i / 3));
        }
        let from = std::time::Instant::now();
        sound(&drawing(&code));
        assert!(from.elapsed().as_secs() < 10, "{:?}", from.elapsed());
    }
}
