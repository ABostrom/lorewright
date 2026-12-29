//! Widgets: what a panel shows, as a tree of plain data.
//!
//! A [`Node`] has a kind (`button`), a key that names it in events, props and children. The
//! functions here build them, and [`WIDGETS`] lists every kind with the props it takes; the test
//! driver holds a panel's tree against that list, so a misspelt prop fails a test instead of
//! being quietly ignored.
//!
//! Lorewright draws the tree and owns what happens between two trees: focus, scrolling, typing,
//! hover, open menus and the theme. Keys tie one tree to the next, so give anything that is
//! clicked, typed in or scrolled a key that stays the same for as long as it is the same thing.

use crate::value::{Props, Value};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Node {
    pub kind: String,
    /// Names the widget in events, and to the next tree. Unique in the panel where not empty.
    pub key: String,
    pub props: Props,
    pub children: Vec<Node>,
}

/// One kind of widget: the props it takes beside [`COMMON`].
pub struct WidgetSpec {
    pub kind: &'static str,
    pub about: &'static str,
    pub props: &'static [&'static str],
    /// It answers the user, so it needs a key.
    pub keyed: bool,
}

/// Props every widget takes.
///
/// Size and place, in logical pixels: `width`, `height`, `min-width`, `min-height`, `max-width`,
/// `max-height`, `grow` (share of the spare room; children that all grow by 1 are equally wide,
/// whatever is in them), `pad`, `pad-x`, `pad-y`, `gap`, `align` and `justify` (`start`, `center`,
/// `end`, `between`, `stretch`). Look: `colour`, `background`, `border` (a line round it),
/// `rounded`, `opacity`; a colour is one of [`COLOURS`] or as [`is_colour`] says. `tip`: a tooltip,
/// and what a screen reader says for a button with only an icon, which must have one. `drag`: what it
/// carries when dragged; `accept`: the
/// kinds of thing that may be dropped on it (see [`crate::Drop`]). `clicks`: clicking it sends
/// [`crate::Event::Clicked`], for widgets that don't by themselves. `hold`: `left` or `top`, the edge of
/// the scroll it is in where it stays in view, over what passes under it, so it wants a `background`.
pub const COMMON: &[&str] = &[
    "width",
    "height",
    "min-width",
    "min-height",
    "max-width",
    "max-height",
    "grow",
    "pad",
    "pad-x",
    "pad-y",
    "gap",
    "align",
    "justify",
    "colour",
    "background",
    "border",
    "rounded",
    "opacity",
    "tip",
    "drag",
    "accept",
    "clicks",
    "hold",
];

/// The theme's colours, by what they are for: a panel names one and follows whatever theme is on.
pub const COLOURS: &[&str] = &[
    "text",
    "muted",
    "accent",
    "link",
    "success",
    "warning",
    "danger",
    // What the panel lies on, a card on it, either under the pointer, and lines between things.
    "background",
    "surface",
    "hover",
    "border",
];

/// Whether `c` names a colour: one of [`COLOURS`], `trait:<name>` for the colour the app gives a
/// trait, or `#rrggbb` for one that comes from the vault. Empty is the widget's own.
pub fn is_colour(c: &str) -> bool {
    c.is_empty()
        || COLOURS.contains(&c)
        || c.strip_prefix("trait:").is_some_and(|t| !t.is_empty())
        || c.strip_prefix('#')
            .is_some_and(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

macro_rules! widgets {
    ($($kind:literal $(($keyed:ident))? : $about:literal [$($prop:literal),*];)*) => {
        /// Every widget this version of the interface has.
        pub const WIDGETS: &[WidgetSpec] = &[$(WidgetSpec {
            kind: $kind,
            about: $about,
            props: &[$($prop),*],
            keyed: widgets!(@keyed $($keyed)?),
        }),*];
    };
    (@keyed keyed) => { true };
    (@keyed) => { false };
}

widgets! {
    // Layout
    "row": "Children side by side; `wrap` onto more lines. `stack-under`: in fewer pixels than this they go one under another at full width, whatever their own `width`" ["wrap", "stack-under"];
    "column": "Children one under another; `fit` as for scroll" ["fit"];
    "scroll" (keyed): "Children one under another, scrolled when they don't fit; `axis`: y, x or both. `fit`: only as tall as what is in it, up to the room there is" ["axis", "fit"];
    "stack": "Children on top of one another; each may be pinned with `at`: top-left, top, top-right, left, center, right, bottom-left, bottom, bottom-right" [];
    "split" (keyed): "Two children with a divider the user drags; `axis`: x or y; `size`: the first one's to start with" ["axis", "size"];
    "group" (keyed): "A titled section the user folds; `folded` to start with" ["title", "folded"];
    "card": "Children on a raised surface" [];
    "divider": "A line across" ["axis"];
    "space": "Empty room" [];
    // Text and pictures
    "text": "Plain text; `style`: body, small, strong, mono, heading1, heading2, heading3; `lines` before it is cut" ["text", "style", "lines", "italic", "strike", "select"];
    "markdown": "Markdown, with working note links; raw HTML shows as text" ["text"];
    "note": "A link that opens a note, given by its path (Ctrl click: in a tab); `text` when it isn't the note's name. One not written yet is in italics, and clicking it offers to make it, with the trait `make` if given; `style` and `lines` as for text" ["note", "text", "strong", "strike", "make", "style", "lines"];
    "url": "A link to a web page, opened in the browser" ["url", "text"];
    "icon": "A Lucide icon by name" ["name", "size"];
    "badge": "A short word in a pill" ["text"];
    "callout": "Children in a box that says how serious it is; `level`: info, success, warning, danger" ["level", "title"];
    "image": "A picture: a file of the vault's (`path`), or one the panel sent (`blob`); `fit`: contain, cover, none" ["path", "blob", "fit"];
    "progress": "How far along something is, 0 to 1; without `part`, that it is busy" ["part"];
    // Controls
    "button" (keyed): "`style`: plain, primary, ghost, danger, link; `enter`: Enter presses it, from an input beside it or beside its row, or anywhere in its dialog" ["text", "icon", "style", "small", "disabled", "selected", "keys", "enter", "no-tab"];
    "switch" (keyed): "On or off" ["on", "text", "disabled", "no-tab"];
    "checkbox" (keyed): "On or off, in a list" ["on", "text", "disabled", "no-tab"];
    "choice" (keyed): "Buttons in a row, one of them on; children are options" ["value", "small", "disabled"];
    "select" (keyed): "A drop-down; children are options" ["value", "placeholder", "disabled", "search", "small"];
    "input" (keyed): "A text box; `mode`: text, number, search, lines; `live`: send every change, not only Enter and leaving it; `enter`: send on Enter alone, for a box that adds something; `clear`: a × that empties it; `mono`: fixed-width text; `style`: plain has no box of its own, for one in a table's cell; children are suggestions, shown as given: Enter sends the `value` of the one lit up (the first to start with), leaving the box sends what was typed" ["value", "placeholder", "mode", "live", "enter", "error", "disabled", "small", "focus", "clear", "mono", "style"];
    "pick-note" (keyed): "A button that opens the note picker, searched as the user types, and sends the chosen note's path; `traits` offers only notes with one of them; `title` heads the picker" ["text", "icon", "style", "small", "disabled", "title", "traits", "no-tab"];
    "slider" (keyed): "A number between two ends" ["value", "min", "max", "step", "disabled"];
    "colour" (keyed): "A colour picker" ["value", "disabled"];
    "option": "One entry of a choice, select, menu or suggestion list; `value` is what is sent" ["value", "text", "icon", "about", "disabled", "checked", "keys", "danger"];
    "menu" (keyed): "A button that opens a menu; children are options, dividers and more menus" ["text", "icon", "style", "small", "disabled", "no-tab"];
    "context-menu" (keyed): "The menu a right click on its parent opens; children as in a menu. In a list or table it is every row's, and the row clicked is chosen first; a row may hold its own instead" [];
    "tabs" (keyed): "Tabs across the top; children are tabs" ["value"];
    "tab": "One tab of tabs: its contents are its children, needed only while it is on" ["value", "text", "icon"];
    // Lists: Lorewright asks for the rows on screen, see `Panel::rows`
    "list" (keyed): "`count` rows of `row-height`, or tiles side by side with `tile-width`; `select`: none, one or many; `selected`: the rows' keys. Dragging a chosen row carries every chosen one" ["count", "row-height", "tile-width", "select", "selected", "reveal", "rev", "columns"];
    "table" (keyed): "A list with headings; children are columns. `select`: cells chooses cells rather than rows, as a spreadsheet does; `selected` is then two of them, the corners of what is chosen, each `<row's key>\t<column's value>`; `fills: false` leaves out the corner one drags to fill. See “Tables one types in” in docs/Panels.md" ["count", "row-height", "select", "selected", "fills", "reveal", "rev", "sort", "descending"];
    "column-head": "One column of a table; children, such as a filter box, go under its heading. A sortable one needs a key, and a click on it is `Clicked` with that. `label`: its cells only name the row (a number), and with `select`: cells a click on one chooses the row's cells" ["value", "text", "sortable", "resizable", "end", "label"];
    "item" (keyed): "One row; in a table it has a child per column, and may end with a context-menu; with `whole` its children go across all of them instead, for a heading between rows. `depth` and `open` make a tree (`open` only on rows that fold)" ["depth", "open", "strong", "whole"];
    // Drawing
    "canvas" (keyed): "Shapes the user pans and zooms; children are layers. See `canvas`" [
        "x0", "y0", "x1", "y1", "zoom", "min-zoom", "max-zoom", "pan", "pick", "hover", "cursor", "watch-camera", "keep-inside", "steady", "max-scale", "fit", "focus-hover", "inset-left", "inset-top", "inset-right", "inset-bottom"];
    "layer" (keyed): "One layer of a canvas; its shapes are asked for again when `rev` changes" ["rev", "space", "min-zoom", "max-zoom", "hidden"];
    "pin": "Widgets held at a point of a canvas: a card beside a place" ["x", "y", "at"];
    // Over everything
    "dialog" (keyed): "A window over the app for as long as it is in the tree; closing it sends `Dismissed`" ["title", "danger"];
    "popover" (keyed): "Children in a box beside the widget `beside` names; clicking away sends `Dismissed`" ["beside"];
}

/// The entry for a kind of widget.
pub fn widget(kind: &str) -> Option<&'static WidgetSpec> {
    WIDGETS.iter().find(|w| w.kind == kind)
}

impl Node {
    pub fn new(kind: &str) -> Self {
        Node {
            kind: kind.into(),
            ..Default::default()
        }
    }

    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = key.into();
        self
    }

    /// Set a prop by name; the methods below are the common ones.
    pub fn prop(mut self, name: &str, value: impl Into<Value>) -> Self {
        self.props.set(name, value);
        self
    }

    /// Set a prop only when there is a value.
    pub fn maybe(self, name: &str, value: Option<impl Into<Value>>) -> Self {
        match value {
            Some(v) => self.prop(name, v),
            None => self,
        }
    }

    pub fn child(mut self, child: Node) -> Self {
        self.children.push(child);
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = Node>) -> Self {
        self.children.extend(children);
        self
    }

    /// Change it when `yes`.
    pub fn when(self, yes: bool, f: impl FnOnce(Self) -> Self) -> Self {
        if yes { f(self) } else { self }
    }

    pub fn grow(self) -> Self {
        self.prop("grow", 1)
    }
    pub fn gap(self, px: f32) -> Self {
        self.prop("gap", px)
    }
    pub fn pad(self, px: f32) -> Self {
        self.prop("pad", px)
    }
    pub fn width(self, px: f32) -> Self {
        self.prop("width", px)
    }
    pub fn height(self, px: f32) -> Self {
        self.prop("height", px)
    }
    pub fn align(self, how: &str) -> Self {
        self.prop("align", how)
    }
    pub fn colour(self, c: impl Into<String>) -> Self {
        self.prop("colour", c.into())
    }
    pub fn background(self, c: impl Into<String>) -> Self {
        self.prop("background", c.into())
    }
    pub fn muted(self) -> Self {
        self.colour("muted")
    }
    pub fn tip(self, text: impl Into<String>) -> Self {
        self.prop("tip", text.into())
    }
    pub fn small(self) -> Self {
        match self.kind.as_str() {
            "text" | "note" => self.style("small"),
            _ => self.prop("small", true),
        }
    }
    pub fn style(self, name: &str) -> Self {
        self.prop("style", name)
    }
    pub fn icon(self, name: &str) -> Self {
        self.prop("icon", name)
    }
    pub fn disabled(self, yes: bool) -> Self {
        self.prop("disabled", yes)
    }
    /// Tab passes over this button; clicking it still works. For the small ones between text boxes,
    /// so that Tab goes from one box to the next.
    pub fn no_tab(self) -> Self {
        self.prop("no-tab", true)
    }
    pub fn selected(self, yes: bool) -> Self {
        self.prop("selected", yes)
    }

    /// This node and everything under it, parents first.
    pub fn walk(&self) -> impl Iterator<Item = &Node> {
        let mut todo = vec![self];
        std::iter::from_fn(move || {
            let n = todo.pop()?;
            todo.extend(n.children.iter().rev());
            Some(n)
        })
    }

    /// The node with this key.
    pub fn find(&self, key: &str) -> Option<&Node> {
        self.walk().find(|n| !key.is_empty() && n.key == key)
    }

    /// What is wrong with a tree: kinds and props the interface doesn't have, missing keys, and
    /// keys used twice. Empty for a good one.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut keys = std::collections::BTreeSet::new();
        for n in self.walk() {
            let Some(spec) = widget(&n.kind) else {
                out.push(format!("there is no widget '{}'", n.kind));
                continue;
            };
            let at = if n.key.is_empty() {
                n.kind.clone()
            } else {
                format!("{} '{}'", n.kind, n.key)
            };
            if n.key.is_empty() {
                let answers =
                    ["clicks", "sortable"].iter().any(|p| n.props.flag(p)) || n.props.get("accept").is_some();
                if spec.keyed || answers {
                    out.push(format!("{at} needs a key"));
                }
            } else if !keys.insert(n.key.as_str()) {
                out.push(format!("two widgets have the key '{}'", n.key));
            }
            if n.kind == "button"
                && [n.props.text("text"), n.props.text("tip")]
                    .iter()
                    .all(|t| t.is_none_or(str::is_empty))
            {
                out.push(format!("{at} needs a `text` or a `tip`"));
            }
            for (p, v) in n.props.iter() {
                if matches!(v, Value::Number(x) if !x.is_finite()) {
                    out.push(format!("{at}: '{p}' isn't a number"));
                }
                // `at` places a child in a stack, whatever it is.
                if ["colour", "background", "border"].contains(&p) && !n.props.text(p).is_some_and(is_colour)
                {
                    out.push(format!("{at}: '{p}' isn't a colour the interface has"));
                }
                if !COMMON.contains(&p) && !spec.props.contains(&p) && p != "at" {
                    out.push(format!("{at} has no prop '{p}'"));
                }
            }
        }
        out
    }
}

pub fn row(children: impl IntoIterator<Item = Node>) -> Node {
    Node::new("row").children(children)
}
pub fn column(children: impl IntoIterator<Item = Node>) -> Node {
    Node::new("column").children(children)
}
pub fn scroll(key: &str, children: impl IntoIterator<Item = Node>) -> Node {
    Node::new("scroll").key(key).children(children)
}
pub fn stack(children: impl IntoIterator<Item = Node>) -> Node {
    Node::new("stack").children(children)
}
pub fn group(
    key: impl Into<String>,
    title: impl Into<String>,
    children: impl IntoIterator<Item = Node>,
) -> Node {
    Node::new("group")
        .key(key)
        .prop("title", title.into())
        .children(children)
}
pub fn card(children: impl IntoIterator<Item = Node>) -> Node {
    Node::new("card").children(children)
}
pub fn divider() -> Node {
    Node::new("divider")
}
pub fn space() -> Node {
    Node::new("space")
}
pub fn text(t: impl Into<String>) -> Node {
    Node::new("text").prop("text", t.into())
}
pub fn heading(level: u8, t: impl Into<String>) -> Node {
    text(t).style(match level {
        0 | 1 => "heading1",
        2 => "heading2",
        _ => "heading3",
    })
}
pub fn markdown(t: impl Into<String>) -> Node {
    Node::new("markdown").prop("text", t.into())
}
/// A link that opens `note`, by name.
pub fn note(note: impl Into<String>) -> Node {
    Node::new("note").prop("note", note.into())
}
pub fn icon(name: &str) -> Node {
    Node::new("icon").prop("name", name)
}
pub fn badge(t: impl Into<String>) -> Node {
    Node::new("badge").prop("text", t.into())
}
pub fn button(key: impl Into<String>, label: impl Into<String>) -> Node {
    Node::new("button").key(key).prop("text", label.into())
}
/// A button that is only an icon; say what it does in `tip`.
pub fn icon_button(key: impl Into<String>, icon: &str, tip: impl Into<String>) -> Node {
    Node::new("button").key(key).style("ghost").icon(icon).tip(tip)
}
pub fn switch(key: impl Into<String>, label: impl Into<String>, on: bool) -> Node {
    Node::new("switch")
        .key(key)
        .prop("text", label.into())
        .prop("on", on)
}
pub fn input(key: impl Into<String>, value: impl Into<String>) -> Node {
    Node::new("input").key(key).prop("value", value.into())
}
/// A button that lets the user choose one of the vault's notes: its path comes as `Changed`.
pub fn pick_note(key: impl Into<String>, label: impl Into<String>, title: impl Into<String>) -> Node {
    Node::new("pick-note")
        .key(key)
        .prop("text", label.into())
        .prop("title", title.into())
}
pub fn option(value: impl Into<String>, label: impl Into<String>) -> Node {
    Node::new("option")
        .prop("value", value.into())
        .prop("text", label.into())
}
pub fn choice(
    key: impl Into<String>,
    value: impl Into<String>,
    options: impl IntoIterator<Item = Node>,
) -> Node {
    Node::new("choice")
        .key(key)
        .prop("value", value.into())
        .children(options)
}
pub fn select(
    key: impl Into<String>,
    value: impl Into<String>,
    options: impl IntoIterator<Item = Node>,
) -> Node {
    Node::new("select")
        .key(key)
        .prop("value", value.into())
        .children(options)
}
pub fn menu(
    key: impl Into<String>,
    label: impl Into<String>,
    options: impl IntoIterator<Item = Node>,
) -> Node {
    Node::new("menu")
        .key(key)
        .prop("text", label.into())
        .children(options)
}
pub fn tabs(key: impl Into<String>, value: impl Into<String>, tabs: impl IntoIterator<Item = Node>) -> Node {
    Node::new("tabs")
        .key(key)
        .prop("value", value.into())
        .children(tabs)
}
pub fn tab(
    value: impl Into<String>,
    label: impl Into<String>,
    children: impl IntoIterator<Item = Node>,
) -> Node {
    Node::new("tab")
        .prop("value", value.into())
        .prop("text", label.into())
        .children(children)
}
/// `count` rows, `row_height` tall, asked for as they scroll into view.
pub fn list(key: impl Into<String>, count: usize, row_height: f32) -> Node {
    Node::new("list")
        .key(key)
        .prop("count", count)
        .prop("row-height", row_height)
}
pub fn item(key: impl Into<String>, children: impl IntoIterator<Item = Node>) -> Node {
    Node::new("item").key(key).children(children)
}
pub fn dialog(
    key: impl Into<String>,
    title: impl Into<String>,
    children: impl IntoIterator<Item = Node>,
) -> Node {
    Node::new("dialog")
        .key(key)
        .prop("title", title.into())
        .children(children)
}

/// What a panel with nothing to show says, in one muted line.
pub fn nothing(why: impl Into<String>) -> Node {
    text(why).muted().pad(12.)
}
