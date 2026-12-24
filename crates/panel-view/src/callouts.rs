//! Callouts (`> [!note] Title`, `[!note]-` folded, `[!note]+` open) in a text view: a box
//! in the callout's colour, under a title that folds it. [`split`] takes them out of the Markdown
//! and [`dress`] draws them.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock};

use gpui_kit::component::text::{MarkdownExtensions, MarkdownNode, TextView, markdown_ast::Node};
use gpui_kit::component::{ActiveTheme as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_core::render::{self, Fact};
use lorewright_core::visibility::unquote;
use regex::Regex;

use crate::wikilinks::{fold_link, title_case};

/// `[!kind]`, `[!kind|how it looks]`, then whether it folds, then the title.
static MARKER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\[!([^\]\[|]+)(?:\|[^\]]*)?\]([+-]?)[ \t]*(.*?)[ \t\r]*$").unwrap());

/// A callout drawn as a box.
#[derive(Clone, Debug, PartialEq)]
pub struct Callout {
    /// The word in `[!word]`, in lower case.
    pub kind: String,
    /// Its title, as Markdown.
    pub title: String,
    /// Whether it is open, for one that folds.
    pub open: Option<bool>,
    /// What [`Folds`] knows it by.
    pub key: String,
    /// Drawn as a plain card.
    pub card: bool,
    /// The words beside its title, and the colour of their dot.
    pub mark: Option<(String, String)>,
    /// What goes under its text, as Markdown after a label.
    pub rows: Vec<(String, String)>,
}

/// The callouts of a note the reader has folded or opened by hand.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Folds(HashSet<String>);

impl Folds {
    /// Open the callout `key` if it is folded, and fold it if it is open.
    pub fn turn(&mut self, key: &str) {
        if !self.0.remove(key) {
            self.0.insert(key.to_string());
        }
    }
}

/// A paragraph of only this is drawn as nothing. The text view leaves out a box with nothing in it,
/// and one that is folded, or only a title, still has its title to show.
const NOTHING: &str = "lorewright-nothing";

/// A paragraph of this and a callout's number is drawn as its rows.
const ROWS: &str = "lorewright-rows-";

/// What the text view knows the box of callout `i` by.
fn name(i: usize) -> String {
    format!("lorewright-{i}")
}

/// The Markdown with each callout marked for [`dress`], and those callouts. The text view draws boxes
/// only at the top level; a callout inside a quote or a list gets a bold title, and an arrow to fold
/// it by. What is folded away is left out.
pub(crate) fn split(md: &str, folds: &Folds) -> (String, Vec<Callout>) {
    if !md.contains("[!") {
        return (md.to_string(), Vec::new());
    }
    let lines: Vec<&str> = md.split('\n').collect();
    let mut out: Vec<String> = Vec::with_capacity(lines.len() + 8);
    let mut boxes = Vec::new();
    // How often each kind and title was met, so that two alike fold apart.
    let mut met: HashMap<String, usize> = HashMap::new();
    // The fence of the code we are in, and how deeply it is quoted.
    let mut fence: Option<(&str, usize)> = None;
    let mut above = 0;
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let (depth, inner) = unquote(line);
        let start = inner.trim_start();
        i += 1;
        fence = fence.filter(|(_, d)| depth >= *d);
        let was_above = std::mem::replace(&mut above, depth);
        match fence {
            Some((f, _)) if start.starts_with(f) => fence = None,
            None if start.starts_with("```") || start.starts_with("~~~") => {
                fence = Some((&start[..3], depth))
            }
            _ => {}
        }
        let found = (depth > 0 && fence.is_none())
            .then(|| MARKER.captures(inner))
            .flatten();
        let Some(c) = found else {
            // Only a callout that is a box has facts, and it is the last one met.
            match (render::fact(inner), boxes.len()) {
                (Some(Fact::Row { label, value }), n) if n > 0 => {
                    let b: &mut Callout = &mut boxes[n - 1];
                    if b.rows.is_empty() {
                        out.extend([">".to_string(), format!("> {ROWS}{}", n - 1), ">".to_string()]);
                    }
                    b.rows.push((label.to_string(), value.to_string()));
                }
                (Some(_), _) => {}
                (None, _) => out.push(line.to_string()),
            }
            continue;
        };
        let kind = c[1].trim().to_lowercase();
        let written = &c[3];
        let alike = format!("{kind}|{written}");
        let nth = met.entry(alike.clone()).or_default();
        let key = format!("{alike}|{nth}");
        *nth += 1;
        let open = match &c[2] {
            "" => None,
            fold => Some((fold == "+") != folds.0.contains(&key)),
        };
        if depth == 1 && was_above == 0 && line.starts_with('>') {
            // A paragraph just above would otherwise run on into it.
            if out.last().is_some_and(|l| !l.trim().is_empty()) {
                out.push(String::new());
            }
            out.push(format!("> [!{}]", name(boxes.len())));
            let title = match written {
                "" => title_case(&kind),
                t => t.to_string(),
            };
            let mut within = lines[i..].iter().map(|l| unquote(l)).take_while(|(d, _)| *d > 0);
            let mark = |l: &str| matches!(render::fact(l), Some(Fact::Mark { .. }));
            let empty = |l: &str| l.trim().is_empty() || mark(l) || lorewright_core::footnotes::is_written(l);
            if open == Some(false) || within.all(|(_, l)| empty(l)) {
                out.extend([">".to_string(), format!("> {NOTHING}"), ">".to_string()]);
            }
            let mark = match lines.get(i).and_then(|l| render::fact(unquote(l).1)) {
                Some(Fact::Mark { words, colour, .. }) => Some((words.to_string(), colour.to_string())),
                _ => None,
            };
            boxes.push(Callout {
                card: render::card(&kind).is_some(),
                kind,
                title,
                open,
                key,
                mark,
                rows: Vec::new(),
            });
        } else {
            let quotes = &line[..line.len() - inner.len()];
            let arrow = open.map_or(String::new(), |open| fold_link(&key, open) + " ");
            let kind = title_case(&kind);
            if written.is_empty() {
                out.push(format!("{quotes}{arrow}**{kind}**"));
            } else {
                out.push(format!("{quotes}{arrow}**{kind}: {written}**"));
                out.push(quotes.to_string());
            }
        }
        if open == Some(false) {
            while i < lines.len() && unquote(lines[i]).0 >= depth {
                // The words of a footnote may be written here and referred to elsewhere.
                if lorewright_core::footnotes::is_written(lines[i]) {
                    out.push(lines[i].to_string());
                }
                i += 1;
            }
            if lines.get(i).is_some_and(|l| unquote(l).0 == 0) {
                out.push(String::new());
            }
        }
    }
    (out.join("\n"), boxes)
}

/// How a callout's kind looks: its colour and Lucide icon.
struct Look {
    colour: Hsla,
    icon: &'static str,
}

/// A plugin's own kind (`[!truth]`) has the look the plugin gives it, and the usual ones have theirs in
/// the theme's colours. Any other wears `other`.
fn look(kind: &str, other: Hsla, cx: &App) -> Look {
    let t = cx.theme();
    if let Some(c) = lorewright_plugin_ui::callout(kind) {
        let hex = c.colour.strip_prefix('#').filter(|h| h.len() == 6);
        let own = hex.and_then(|h| u32::from_str_radix(h, 16).ok());
        return Look {
            colour: own.map_or(other, |c| rgb(c).into()),
            icon: c.icon,
        };
    }
    let (colour, icon) = match kind {
        "note" => (t.link, "pencil"),
        "abstract" | "summary" | "tldr" => (t.info, "clipboard-list"),
        "info" => (t.info, "info"),
        "todo" => (t.info, "circle-check"),
        "tip" | "hint" | "important" => (t.info, "flame"),
        "success" | "check" | "done" => (t.success, "check"),
        "question" | "help" | "faq" => (t.warning, "circle-question-mark"),
        "warning" | "caution" | "attention" => (t.warning, "triangle-alert"),
        "failure" | "fail" | "missing" => (t.danger, "x"),
        "danger" | "error" => (t.danger, "zap"),
        "bug" => (t.danger, "bug"),
        "example" => (t.magenta, "list"),
        "quote" | "cite" => (t.muted_foreground, "quote"),
        _ => (other, "pencil"),
    };
    Look { colour, icon }
}

/// Told the key of a callout whose title was clicked.
pub type Turn = Arc<dyn Fn(&str, &mut Window, &mut App) + Send + Sync>;

/// Told the address of a link to follow, and whether in a new tab.
pub type Open = Arc<dyn Fn(&str, bool, &mut Window, &mut App) + Send + Sync>;

/// What [`dress`] needs of whoever shows the text.
#[derive(Clone)]
pub struct Dress {
    /// Gives a title's text view the links and pictures the text itself has.
    pub title: Arc<dyn Fn(TextView) -> TextView + Send + Sync>,
    /// A callout's title was clicked: [`Folds::turn`] it.
    pub turn: Turn,
    /// A box in a drawing was clicked that leads somewhere. The address is as the text's links have it.
    pub open: Open,
    /// The colour of a kind of callout nothing says more about.
    pub other: Hsla,
    /// The panels that stand in for blocks of the text.
    pub live: Arc<[Live]>,
}

/// A panel that is shown in place of a fenced block.
#[derive(Clone)]
pub struct Live {
    pub lang: String,
    pub text: String,
    /// Where the block starts in the Markdown.
    pub at: usize,
    pub panel: Entity<crate::PanelView>,
}

const LIVE: &str = "lorewright-live";

/// `view`, which shows a [`Shown`](crate::wikilinks::Shown)'s text, with the boxes of its callouts,
/// its drawings and its maths.
pub fn dress(view: TextView, callouts: &[Callout], how: Dress) -> TextView {
    let mut boxes = MarkdownExtensions::default()
        .block_parser(|node, cx| {
            let nothing = cx.node_source(node).is_some_and(|s| s == NOTHING);
            nothing.then(|| MarkdownNode::new(NOTHING, ()))
        })
        .block_renderer(NOTHING, |_, _, _| div())
        .plugin(crate::drawings::Drawings(how.open.clone()));
    if !how.live.is_empty() {
        let (found, shown) = (how.live.clone(), how.live.clone());
        boxes = boxes
            .block_parser(move |node, _| {
                let Node::Code(code) = node else { return None };
                let lang = code.lang.as_deref()?;
                let its = |l: &&Live| l.lang.eq_ignore_ascii_case(lang) && l.text == code.value;
                found.iter().find(its)?;
                Some(MarkdownNode::new(LIVE, code.value.clone()))
            })
            .block_renderer(LIVE, move |node, _, _| {
                let at = node.source_range().map_or(0, |r| r.start);
                let alike = shown.iter().filter(|l| Some(&l.text) == node.data::<String>());
                let panel = alike.min_by_key(|l| l.at.abs_diff(at)).map(|l| l.panel.clone());
                div().w_full().py_1().children(panel)
            });
    }
    if callouts.iter().any(|c| !c.rows.is_empty()) {
        let (all, how) = (callouts.to_vec(), how.clone());
        boxes = boxes
            .block_parser(|node, cx| {
                let i: usize = cx.node_source(node)?.strip_prefix(ROWS)?.parse().ok()?;
                Some(MarkdownNode::new(ROWS, i))
            })
            .block_renderer(ROWS, move |node, _, cx| {
                let i = node.data::<usize>().copied().unwrap_or(usize::MAX);
                all.get(i).map_or_else(div, |c| draw_rows(i, c, &how, cx))
            });
    }
    for (i, c) in callouts.iter().enumerate() {
        let (c, how) = (c.clone(), how.clone());
        boxes = boxes.block_surface(name(i), move |_, cx| draw(i, &c, &how, cx));
    }
    view.markdown_extensions(crate::maths::with_maths(boxes))
}

/// A callout's box and title; the text view puts the rest of it below.
fn draw(i: usize, c: &Callout, how: &Dress, cx: &App) -> Div {
    let look = look(&c.kind, how.other, cx);
    let theme = cx.theme();
    let title = TextView::markdown(("callout-title", i), c.title.clone())
        .markdown_extensions(crate::maths::with_maths(MarkdownExtensions::default()));
    let head = h_flex()
        .id(("callout", i))
        .items_start()
        .gap_2()
        .font_weight(FontWeight::SEMIBOLD)
        .when(!c.card, |d| {
            d.text_color(look.colour).child(
                div()
                    .flex_shrink_0()
                    .pt(rems(0.25))
                    .child(crate::look::icon(look.icon).size(rems(1.))),
            )
        })
        .child(
            div()
                .min_w_0()
                .when(c.card, |d| d.flex_1())
                .child((how.title)(title)),
        )
        .when_some(c.mark.as_ref(), |d, (words, colour)| {
            let hue = crate::look::plain_colour(colour, cx).unwrap_or(theme.muted_foreground);
            // A ring for what is left open.
            let dot = div().size(rems(0.5)).rounded_full();
            let dot = match colour.as_str() {
                "muted" => dot.border_1().border_color(hue),
                _ => dot.bg(hue),
            };
            d.child(
                h_flex()
                    .flex_shrink_0()
                    .gap_1p5()
                    .pt(rems(0.125))
                    .text_sm()
                    .font_weight(FontWeight::NORMAL)
                    .text_color(theme.muted_foreground)
                    .child(dot)
                    .child(words.clone()),
            )
        })
        .when_some(c.open, |d, open| {
            let arrow = if open { "chevron-down" } else { "chevron-right" };
            let (turn, key) = (how.turn.clone(), c.key.clone());
            d.cursor_pointer()
                .child(
                    div()
                        .flex_shrink_0()
                        .pt(rems(0.25))
                        .child(crate::look::icon(arrow).size(rems(1.))),
                )
                .on_click(move |_, window, cx| turn(&key, window, cx))
        });
    div()
        .px_3()
        .py_2()
        .rounded(theme.radius)
        .map(|d| match c.card {
            true => d.border_1().border_color(theme.border).bg(theme.group_box),
            false => d
                .border_l_4()
                .border_color(look.colour)
                .bg(look.colour.opacity(0.1)),
        })
        .flex()
        .flex_col()
        .when(c.open != Some(false), |d| d.gap_1())
        .child(head)
}

/// What a card says under its text: a label, then the names or words of each row.
fn draw_rows(i: usize, c: &Callout, how: &Dress, cx: &App) -> Div {
    let theme = cx.theme();
    let row = |(n, (label, value)): (usize, &(String, String))| {
        let value = TextView::markdown(SharedString::from(format!("callout-row-{i}-{n}")), value.clone())
            .markdown_extensions(crate::maths::with_maths(MarkdownExtensions::default()));
        h_flex()
            .items_start()
            .gap_3()
            .child(
                div()
                    .w(rems(7.5))
                    .flex_shrink_0()
                    .text_color(theme.muted_foreground)
                    .child(label.clone()),
            )
            .child(div().flex_1().min_w_0().child((how.title)(value)))
    };
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_1()
        .pt_2()
        .border_t_1()
        .border_color(theme.border)
        .text_sm()
        .children(c.rows.iter().enumerate().map(row))
}

#[cfg(test)]
mod tests {
    // Rust's own, not the one `gpui_kit::*` brings in.
    use core::prelude::v1::test;

    use super::*;

    fn text(md: &str) -> String {
        split(md, &Folds::default()).0
    }

    #[test]
    fn a_callout_is_a_box_with_a_title() {
        let (md, boxes) = split(
            "Before\n> [!Note] The *ash*\n> It fell.\n\n> [!my-kind|wide]\n> x",
            &Folds::default(),
        );
        assert_eq!(
            md,
            "Before\n\n> [!lorewright-0]\n> It fell.\n\n> [!lorewright-1]\n> x"
        );
        let got: Vec<_> = boxes.iter().map(|c| (&*c.kind, &*c.title, c.open)).collect();
        assert_eq!(got, [("note", "The *ash*", None), ("my-kind", "My-kind", None)]);
    }

    #[test]
    fn folded_ones_open_and_open_ones_fold() {
        let md = "> [!tip]- Same\n> one\n> > two\n> [^1]: Words.\nafter\n\n> [!tip]- Same\n> three\n\n> [!tip]+ Open\n> four";
        let mut folds = Folds::default();
        let (shown, boxes) = split(md, &folds);
        assert_eq!(
            shown,
            "> [!lorewright-0]\n>\n> lorewright-nothing\n>\n> [^1]: Words.\n\nafter\n\n> [!lorewright-1]\n>\n> lorewright-nothing\n>\n\n\n> [!lorewright-2]\n> four"
        );
        let open = |b: &[Callout]| b.iter().map(|c| c.open.unwrap()).collect::<Vec<_>>();
        assert_eq!(open(&boxes), [false, false, true]);
        folds.turn(&boxes[1].key);
        folds.turn(&boxes[2].key);
        let (shown, boxes) = split(md, &folds);
        assert_eq!(open(&boxes), [false, true, false]);
        assert!(shown.contains("three") && !shown.contains("four"));
        folds.turn(&boxes[1].key);
        assert_eq!(open(&split(md, &folds).1), [false, false, false]);
    }

    #[test]
    fn one_with_only_a_title_still_shows() {
        let shown = "> [!lorewright-0]\n>\n> lorewright-nothing\n>\n";
        assert_eq!(text("> [!note] A\n"), shown);
        assert_eq!(
            text("> [!note] A\n>\n> [^1]: b\n"),
            format!("{shown}>\n> [^1]: b\n")
        );
    }

    #[test]
    fn inside_a_quote_or_a_list_the_title_is_bold() {
        assert_eq!(
            text("> [!note] A\n> > [!tip]- B\n> > gone\n> kept"),
            "> [!lorewright-0]\n> > [▸](lorewright-fold:tip|B|0) **Tip: B**\n> > \n> kept"
        );
        assert_eq!(text("- x\n  > [!tip]\n  > y"), "- x\n  > **Tip**\n  > y");
    }

    #[test]
    fn a_card_has_its_mark_and_rows() {
        let look = render::Card::new("truth", &[("false", "False", "danger")]);
        let mut now = lorewright_core::snapshot::Snapshot::default();
        now.cards.push(("claim", look));
        let shown = |md: &str, folds: &Folds| {
            lorewright_core::snapshot::with(now.clone().settled(), || split(&render::cards(md), folds))
        };
        let md = "> [!claim]- Rot\n> truth:: false\n> told_by:: [[Edda]]\n> They say so.\n\nAfter";
        let (text, boxes) = shown(md, &Folds::default());
        let c = &boxes[0];
        assert!(c.card && c.mark == Some(("False".into(), "danger".into())));
        // Folded, only the title and its mark are left.
        assert!(c.rows.is_empty() && text.contains(NOTHING) && !text.contains("They"));
        let mut folds = Folds::default();
        folds.turn(&c.key);
        let (text, boxes) = shown(md, &folds);
        assert_eq!(boxes[0].rows, [("Told by".to_string(), "[[Edda]]".to_string())]);
        assert_eq!(
            text,
            "> [!lorewright-0]\n> They say so.\n>\n> lorewright-rows-0\n>\n\nAfter"
        );
    }

    #[test]
    fn code_keeps_its_callouts_as_written() {
        for md in ["```\n> [!note] A\n```", "> ```\n> [!note] A\n> ```", "[!note] A"] {
            assert_eq!(text(md), md);
        }
    }
}
