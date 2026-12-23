//! What plugins with a panel of their own have in common: a bar over it, a line under it, something
//! beside it, a block in a note, and the words on the buttons. A plugin that uses these looks and
//! behaves like the others without copying them.
//!
//! Everything here is made of the ordinary widgets ([`lorewright_panel`]), so nothing depends on it.

mod narrow;
mod words;

pub use narrow::Narrow;
pub use words::{count, name_of, title_case};

use lorewright_panel::{
    Answer, Click, Cx, Node, Request, button, column, divider, heading, icon, icon_button, option, row,
    scroll, text,
};

/// With less room than this, what is beside a panel goes under it.
const NARROW: f32 = 640.;
/// How tall a view in a note may be, before it scrolls.
const TALLEST: f32 = 640.;

/// A panel in its own tab: a bar, what it is about, and perhaps a line under it.
pub fn page(bar: Node, main: Node, foot: Option<Node>) -> Node {
    let foot = foot.into_iter().flat_map(|f| [divider(), f]);
    column([bar, divider(), main].into_iter().chain(foot))
        .gap(0.)
        .grow()
}

/// The bar over a panel. Its buttons and boxes are small ones.
pub fn bar(parts: impl IntoIterator<Item = Node>) -> Node {
    row(parts)
        .prop("wrap", true)
        .gap(8.)
        .prop("pad-x", 12)
        .prop("pad-y", 8)
}

/// The line under a panel: what there is, and hints.
pub fn foot(parts: impl IntoIterator<Item = Node>) -> Node {
    row(parts)
        .prop("wrap", true)
        .gap(14.)
        .prop("pad-x", 12)
        .prop("pad-y", 6)
}

/// A panel with something beside it, or under it where there is little room.
pub fn beside(main: Node, side: Option<Node>) -> Node {
    let side = side.into_iter().flat_map(|s| [divider().prop("axis", "y"), s]);
    row([main].into_iter().chain(side))
        .prop("stack-under", NARROW)
        .align("stretch")
        .grow()
}

/// What is beside a panel: what is known of the thing chosen. With what it is about in its `key`,
/// another one starts at the top.
pub fn side(key: &str, rows: impl IntoIterator<Item = Node>) -> Node {
    scroll(&format!("about:{key}"), rows).pad(12.).gap(6.).width(300.)
}

/// The name of what the side is about, its buttons, and one that closes it, which sends `shut`.
pub fn head(title: &str, buttons: impl IntoIterator<Item = Node>) -> Node {
    let shut = icon_button("shut", "x", "Close").small().style("ghost");
    row([heading(3, title).grow()]
        .into_iter()
        .chain(buttons)
        .chain([shut]))
}

/// A heading in the side.
pub fn section(title: &str) -> Node {
    text(title).style("strong").muted().prop("pad-y", 4)
}

/// A few small words with an icon before them.
pub fn sign(of: &str, words: impl Into<String>, colour: &str) -> Node {
    row([
        icon(of).prop("size", 12).colour(colour),
        text(words).small().colour(colour).prop("lines", 1),
    ])
    .gap(4.)
}

/// A button that opens a note. It sends `open:` and the note's path.
pub fn open_note(note: &str) -> Node {
    button(format!("open:{note}"), "Open note").small()
}

/// The first two lines of the menu on anything that is a note, sending `open` and `tab`.
pub fn open_options() -> [Node; 2] {
    [
        option("open", "Open note"),
        option("tab", "Open in a new tab").prop("keys", "Ctrl click"),
    ]
}

/// Whether a click asks for a new tab, as it does on a link.
pub fn in_new_tab(click: &Click) -> bool {
    click.middle || click.mods.ctrl
}

/// A box to tick.
pub fn checkbox(key: impl Into<String>, words: impl Into<String>, on: bool) -> Node {
    Node::new("checkbox")
        .key(key)
        .prop("text", words.into())
        .prop("on", on)
}

// ---- In a note ----

/// A view in a note: a caption and what it shows.
pub fn block(parts: impl IntoIterator<Item = Node>) -> Node {
    column(parts).gap(0.).prop("border", "border").prop("rounded", 6)
}

/// The line over a view in a note: its title, what it shows in a few words, and its buttons.
pub fn caption(title: &str, about: impl Into<String>, buttons: impl IntoIterator<Item = Node>) -> Node {
    row([
        text(title).style("strong").prop("lines", 1),
        text(about).small().muted().prop("lines", 1).grow(),
        row(buttons).gap(8.),
    ])
    .prop("wrap", true)
    .gap(8.)
    .prop("pad-x", 10)
    .prop("pad-y", 5)
}

/// A canvas in a note: all of it at once, standing still, so that a wheel over it scrolls the note.
pub fn in_a_note(canvas: Node) -> Node {
    let canvas = canvas
        .prop("zoom", "none")
        .prop("pan", "none")
        .prop("max-scale", 1)
        .prop("fit", true);
    scroll("picture", [canvas]).prop("max-height", TALLEST)
}

/// What is known of the thing chosen in a view in a note, under it: a [`side`] that is as wide as the view.
pub fn under(mut side: Node) -> Node {
    side.props = side.props.into_iter().filter(|(p, _)| p != "width").collect();
    side.prop("max-height", TALLEST / 2.)
}

/// The button that shows a view in a note in a tab of its own. It sends `tab`.
pub fn as_tab() -> Node {
    button("tab", "Open as tab")
        .icon("arrow-up-right")
        .style("ghost")
        .small()
}

/// What stands in place of a view that can't be shown.
pub fn cant_show(what: &str, why: &str) -> Node {
    text(format!("This {what} can't be shown: {why}"))
        .colour("warning")
        .pad(12.)
}

/// The button that copies a view as a block, to put in a note. It sends `for-note`.
pub fn copy_block(what: &str) -> Node {
    let tip = format!("Copy this {what} as a block to paste in a note");
    icon_button("for-note", "copy", tip).small()
}

/// Copy a block, and say so.
pub fn copied(cx: &mut Cx, what: &str, lang: &str, says: &str) {
    cx.copy(format!("```{lang}\n{says}```\n"));
    cx.say(format!("Copied. Paste it in any note, and the {what} is there."));
}

// ---- Undo ----

/// Ctrl Z in a panel takes back the last change, as it does in a spreadsheet. A text box keeps its own.
pub const UNDO: [(&str, &str); 2] = [("ctrl-z", "undo"), ("cmd-z", "undo")];

/// Take back the last change. What came of it arrives as `Done` with the key `undo`: see [`undone`].
pub fn undo(cx: &mut Cx) {
    cx.request(Request::Undo { key: "undo".into() });
}

/// Say what was taken back.
pub fn undone(cx: &mut Cx, what: &Answer) {
    cx.say(format!("Undid: {}", what.line));
}
