//! Maths in a text view: the formulas [`wikilinks::shown`](crate::wikilinks::shown) set aside, drawn
//! in the colour and size of the text round them.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::text::{
    InlineElement, InlineRenderContext, MarkdownExtensions, MarkdownNode, MarkdownParseContext,
    MarkdownPlugin, markdown_ast::Node,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_maths::{Formula, draw};

/// `view`'s extensions with maths drawn.
pub fn with_maths(extensions: MarkdownExtensions) -> MarkdownExtensions {
    extensions.plugin(Alone).plugin(InLine)
}

fn formula(node: &Node) -> Option<Formula> {
    match node {
        Node::InlineCode(code) => Formula::of_code(&code.value),
        _ => None,
    }
}

fn found(name: &'static str, formula: Formula) -> MarkdownNode {
    // Drawn here, off the window's thread, and kept for when it is shown.
    draw(&formula);
    let written = formula.written();
    MarkdownNode::new(name, formula)
        .text(written.clone())
        .markdown(written)
}

/// The formula at `size` pixels to the em, and how far down its line runs. TeX that doesn't read is
/// shown as written, in the colour of a mistake.
fn picture(formula: &Formula, size: Pixels, colour: Hsla, cx: &App) -> (Div, Option<Pixels>) {
    match draw(formula) {
        Some(p) => {
            let picture = svg().data(p.svg.as_bytes()).size_full().text_color(colour);
            let room = div()
                .flex_shrink_0()
                .w(size * p.width)
                .h(size * p.height)
                .child(picture);
            (room, Some(size * p.baseline))
        }
        None => (div().text_color(cx.theme().danger).child(formula.written()), None),
    }
}

/// A formula among words.
struct InLine;

impl MarkdownPlugin for InLine {
    fn name(&self) -> &str {
        "lorewright-maths"
    }

    fn parse(&self, node: &Node, _: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        formula(node).map(|f| found("lorewright-maths", f))
    }

    fn render_inline(
        &self,
        node: &MarkdownNode,
        context: &InlineRenderContext,
        _: &mut Window,
        cx: &mut App,
    ) -> Option<InlineElement> {
        let (picture, line) = picture(node.data()?, context.font_size(), context.text_style().color, cx);
        let element = InlineElement::new(picture);
        Some(match line {
            Some(line) => element.with_baseline(line),
            None => element,
        })
    }
}

/// A `$$` formula that is a paragraph of its own: in the middle.
struct Alone;

impl MarkdownPlugin for Alone {
    fn is_block(&self) -> bool {
        true
    }

    fn name(&self) -> &str {
        "lorewright-maths-alone"
    }

    fn parse(&self, node: &Node, _: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let Node::Paragraph(p) = node else { return None };
        let [only] = p.children.as_slice() else {
            return None;
        };
        let formula = formula(only).filter(|f| f.display)?;
        Some(found("lorewright-maths-alone", formula))
    }

    fn render(&self, node: &MarkdownNode, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let style = window.text_style();
        let size = style.font_size.to_pixels(window.rem_size());
        let drawn = node.data().map(|f| picture(f, size, style.color, cx).0);
        div()
            .id("maths")
            .w_full()
            .overflow_x_scroll()
            .flex()
            .py_1()
            .when_some(drawn, |d, p| d.child(p.mx_auto()))
    }
}
