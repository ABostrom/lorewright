//! HTML as Markdown. World-building tools keep their text as HTML from an editor in the page, so it
//! is seldom tidy: tags left open or crossed, lists in lists without an item, headings from any
//! level. All of the text comes through; what Markdown has no word for (colours, sizes) doesn't.
//!
//! What was text stays text: `*`, `[[` and a `#` at the start of a line are escaped, so nothing in a
//! page can turn into a heading, a link or a comment that wasn't one.

/// The deepest tags are nested; anything further in is read as if it were beside its parent.
const DEEPEST: usize = 100;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Node {
    Text(String),
    Element(Element),
}

/// A tag with what it holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Element {
    /// Its name, lowercase.
    pub tag: String,
    attributes: Vec<(String, String)>,
    children: Vec<Node>,
}

impl Element {
    pub fn attribute(&self, name: &str) -> Option<&str> {
        let found = self.attributes.iter().find(|(n, _)| n == name);
        found.map(|(_, v)| v.as_str())
    }

    pub fn has_class(&self, class: &str) -> bool {
        self.attribute("class")
            .is_some_and(|c| c.split_whitespace().any(|c| c == class))
    }
}

/// What to do with an element in a line of text (a link, a picture, a `span`), given what is in it as
/// Markdown: `Some` is what to write instead, `None` leaves it to [`markdown`].
pub type Inline<'a> = &'a dyn Fn(&Element, &str) -> Option<String>;

/// A page or a piece of one as Markdown. Its highest heading becomes a heading of level `top`, and the
/// others keep their distance from it.
pub fn markdown(html: &str, top: usize, inline: Inline) -> String {
    let nodes = parse(html);
    let highest = highest(&nodes).unwrap_or(1);
    let w = Writer { top, highest, inline };
    w.blocks(&nodes, false).trim().to_string()
}

/// Plain text as Markdown that reads the same: lines are kept, and nothing in it is taken for markup.
pub fn plain(text: &str) -> String {
    let lines: Vec<String> = text
        .trim()
        .lines()
        .map(|l| line_start(&escape(l.trim())))
        .collect();
    lines.join("\n")
}

struct Writer<'a> {
    top: usize,
    highest: usize,
    inline: Inline<'a>,
}

const VOID: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track",
    "wbr",
];
const DROPPED: &[&str] = &[
    "script", "style", "head", "template", "noscript", "svg", "button", "select",
];
const BLOCKS: &[&str] = &[
    "address",
    "article",
    "aside",
    "blockquote",
    "body",
    "center",
    "dd",
    "details",
    "div",
    "dl",
    "dt",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "html",
    "li",
    "main",
    "nav",
    "ol",
    "p",
    "pre",
    "section",
    "summary",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "tr",
    "ul",
    "caption",
    "colgroup",
];

fn heading(tag: &str) -> Option<usize> {
    match tag.as_bytes() {
        [b'h', n @ b'1'..=b'6'] => Some((n - b'0') as usize),
        _ => None,
    }
}

fn highest(nodes: &[Node]) -> Option<usize> {
    let of = |n: &Node| match n {
        Node::Element(e) => heading(&e.tag).or_else(|| highest(&e.children)),
        Node::Text(_) => None,
    };
    nodes.iter().filter_map(of).min()
}

impl Writer<'_> {
    /// Nodes as paragraphs and other blocks, a blank line between them. `within` a list, a quote or
    /// a table, a heading is only bold: a `#` there would cut the note's section in two.
    fn blocks(&self, nodes: &[Node], within: bool) -> String {
        let mut out: Vec<String> = Vec::new();
        self.collect(nodes, within, &mut out);
        out.join("\n\n")
    }

    fn collect(&self, nodes: &[Node], within: bool, out: &mut Vec<String>) {
        let mut run: Vec<&Node> = Vec::new();
        for n in nodes {
            match n {
                Node::Element(e) if holds_block(e) => {
                    self.paragraph(&mut run, out);
                    self.block(e, within, out);
                }
                n => run.push(n),
            }
        }
        self.paragraph(&mut run, out);
    }

    fn paragraph(&self, run: &mut Vec<&Node>, out: &mut Vec<String>) {
        let text = tidy(&self.line(run.drain(..)), "  \n");
        if !text.is_empty() {
            let lines: Vec<String> = text.split('\n').map(line_start).collect();
            out.push(lines.join("\n"));
        }
    }

    fn block(&self, e: &Element, within: bool, out: &mut Vec<String>) {
        let some = |text: String, out: &mut Vec<String>| {
            if !text.trim().is_empty() {
                out.push(text);
            }
        };
        if let Some(level) = heading(&e.tag) {
            let text = tidy(&self.line(e.children.iter()), " ");
            if text.is_empty() {
                return;
            }
            // A picture in a heading is one the editor put there: it stands by itself.
            if text.starts_with("![") && !text.contains(' ') {
                out.push(text);
            } else if within {
                out.push(bold(&text, "**"));
            } else {
                let level = (self.top + level.saturating_sub(self.highest)).min(6);
                out.push(format!("{} {text}", "#".repeat(level)));
            }
            return;
        }
        match e.tag.as_str() {
            "hr" => out.push("---".into()),
            "ul" | "ol" => some(self.list(e), out),
            "li" => some(self.list(&one(e)), out),
            "blockquote" => {
                let text = self.blocks(&e.children, true);
                let lines: Vec<String> = text.lines().map(|l| format!("> {l}")).collect();
                some(lines.join("\n").replace("> \n", ">\n"), out);
            }
            "pre" => {
                let mut text = String::new();
                raw_text(&e.children, &mut text);
                let text = text.trim_matches('\n');
                if !text.trim().is_empty() {
                    // Never a line in it that could be taken for the end of it.
                    let text = text.replace("```", "'''").replace("~~~", "'''");
                    out.push(format!("```\n{text}\n```"));
                }
            }
            "table" => some(self.table(e, out), out),
            "summary" | "dt" | "caption" => {
                let text = tidy(&self.line(e.children.iter()), " ");
                some(bold(&text, "**"), out);
            }
            // What is only there to be hovered over or typed in has no text worth keeping.
            _ => self.collect(&e.children, within, out),
        }
    }

    fn list(&self, list: &Element) -> String {
        let ordered = list.tag == "ol";
        let mut number: usize = list
            .attribute("start")
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(1);
        // Each item as its blocks; a list put straight in a list belongs to the item before it.
        let mut items: Vec<Vec<String>> = Vec::new();
        for n in &list.children {
            match n {
                Node::Element(e) if e.tag == "li" => {
                    let mut blocks = Vec::new();
                    self.collect(&e.children, true, &mut blocks);
                    if let Some(done) = ticked(e) {
                        let mark = if done { "[x] " } else { "[ ] " };
                        match blocks.first_mut() {
                            Some(b) => b.insert_str(0, mark),
                            None => blocks.push(mark.trim_end().into()),
                        }
                    }
                    if !blocks.is_empty() {
                        items.push(blocks);
                    }
                }
                Node::Text(t) if t.trim().is_empty() => {}
                n => {
                    let mut blocks = Vec::new();
                    self.collect(std::slice::from_ref(n), true, &mut blocks);
                    match items.last_mut() {
                        Some(last) => last.extend(blocks),
                        None if !blocks.is_empty() => items.push(blocks),
                        None => {}
                    }
                }
            }
        }
        let mut out: Vec<String> = Vec::new();
        for blocks in items {
            let mark = if ordered {
                format!("{number}. ")
            } else {
                "- ".into()
            };
            number += 1;
            let mut text = String::new();
            for b in blocks {
                if !text.is_empty() {
                    // A list goes right under its item; a second paragraph needs the blank line.
                    text.push_str(if is_list(&b) { "\n" } else { "\n\n" });
                }
                text.push_str(&b);
            }
            let indent = " ".repeat(mark.len());
            let lines: Vec<String> = text
                .lines()
                .enumerate()
                .map(|(i, l)| match (i, l.is_empty()) {
                    (0, _) => format!("{mark}{l}"),
                    (_, true) => String::new(),
                    _ => format!("{indent}{l}"),
                })
                .collect();
            out.push(lines.join("\n"));
        }
        out.join("\n")
    }

    /// A table, its first row the header. One with a single column is only there for its looks, so what
    /// is in it comes out as it would by itself.
    fn table(&self, table: &Element, out: &mut Vec<String>) -> String {
        let mut rows: Vec<Vec<&Element>> = Vec::new();
        gather_rows(table, &mut rows, &mut |caption| self.block(caption, true, out));
        rows.retain(|r| !r.is_empty());
        let width = rows.iter().map(Vec::len).max().unwrap_or(0);
        if width < 2 {
            let cells = rows.iter().flatten();
            let text: Vec<String> = cells.map(|c| self.blocks(&c.children, true)).collect();
            return text.join("\n\n");
        }
        let mut lines = Vec::new();
        for (i, row) in rows.iter().enumerate() {
            let mut cells: Vec<String> = row
                .iter()
                .map(|c| {
                    let text = self.blocks(&c.children, true);
                    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
                    lines.join("<br>").replace("\\|", "|").replace('|', "\\|")
                })
                .collect();
            cells.resize(width, String::new());
            lines.push(format!("| {} |", cells.join(" | ")));
            if i == 0 {
                lines.push(format!("|{}", " --- |".repeat(width)));
            }
        }
        lines.join("\n")
    }

    /// Nodes in a line of text. `\n` in it is a line break the page asked for.
    fn line<'n>(&self, nodes: impl Iterator<Item = &'n Node>) -> String {
        let mut out = String::new();
        for n in nodes {
            match n {
                Node::Text(t) => out.push_str(&escape(&squeeze(t))),
                Node::Element(e) => out.push_str(&self.inline(e)),
            }
        }
        out
    }

    fn inline(&self, e: &Element) -> String {
        if DROPPED.contains(&e.tag.as_str()) {
            return String::new();
        }
        let inner = self.line(e.children.iter());
        if let Some(text) = (self.inline)(e, &inner) {
            return text;
        }
        match e.tag.as_str() {
            "br" => "\n".into(),
            "b" | "strong" => bold(&inner, "**"),
            "i" | "em" | "cite" => bold(&inner, "*"),
            "s" | "del" | "strike" => bold(&inner, "~~"),
            "mark" => bold(&inner, "=="),
            "code" | "kbd" | "samp" => {
                let mut text = String::new();
                raw_text(&e.children, &mut text);
                let text = squeeze(&text).replace('`', "'");
                match text.trim() {
                    "" => String::new(),
                    text => format!("`{text}`"),
                }
            }
            "a" => {
                let to = e.attribute("href").unwrap_or("").trim();
                match (inner.trim().is_empty(), is_web(to)) {
                    (false, true) => around(&inner, |t| format!("[{t}]({})", web(to))),
                    _ => inner,
                }
            }
            "img" => {
                let from = e.attribute("src").unwrap_or("").trim();
                let alt = escape(&squeeze(e.attribute("alt").unwrap_or("")));
                match is_web(from) {
                    true => format!("![{}]({})", alt.trim(), web(from)),
                    false => String::new(),
                }
            }
            "iframe" | "video" | "audio" | "embed" | "source" => {
                let from = e.attribute("src").unwrap_or("").trim();
                match is_web(from) {
                    true => format!("[{}]({}){inner}", escape(from), web(from)),
                    false => inner,
                }
            }
            _ => inner,
        }
    }
}

/// An item by itself, as the list it should have been in.
fn one(item: &Element) -> Element {
    Element {
        tag: "ul".into(),
        children: vec![Node::Element(item.clone())],
        ..Element::default()
    }
}

fn is_list(block: &str) -> bool {
    let rest = block.trim_start_matches(|c: char| c.is_ascii_digit());
    block.starts_with("- ") || (rest.len() < block.len() && rest.starts_with(". "))
}

/// Whether an item is a task, and done: a checkbox in it, or what editors put on the item.
fn ticked(item: &Element) -> Option<bool> {
    if let Some(v) = item.attribute("data-checked") {
        return Some(v != "false");
    }
    fn find(nodes: &[Node], deep: usize) -> Option<bool> {
        nodes.iter().find_map(|n| match n {
            Node::Element(e) if e.tag == "input" && e.attribute("type") == Some("checkbox") => {
                Some(e.attribute("checked").is_some())
            }
            Node::Element(e) if deep > 0 && !matches!(e.tag.as_str(), "ul" | "ol") => {
                find(&e.children, deep - 1)
            }
            _ => None,
        })
    }
    find(&item.children, 3)
}

fn gather_rows<'e>(e: &'e Element, rows: &mut Vec<Vec<&'e Element>>, caption: &mut dyn FnMut(&Element)) {
    for n in &e.children {
        let Node::Element(c) = n else { continue };
        match c.tag.as_str() {
            "tr" => {
                let cells = c.children.iter().filter_map(|n| match n {
                    Node::Element(c) if c.tag == "td" || c.tag == "th" => Some(c),
                    _ => None,
                });
                rows.push(cells.collect());
            }
            "caption" => caption(c),
            _ => gather_rows(c, rows, caption),
        }
    }
}

/// Whether an element is a block, or has one in it (`<span><p>…`, `<a><div>…`).
fn holds_block(e: &Element) -> bool {
    BLOCKS.contains(&e.tag.as_str())
        || (!DROPPED.contains(&e.tag.as_str())
            && e.tag != "a"
            && e.children
                .iter()
                .any(|n| matches!(n, Node::Element(c) if holds_block(c))))
}

/// Text as it is, for code.
fn raw_text(nodes: &[Node], out: &mut String) {
    for n in nodes {
        match n {
            Node::Text(t) => out.push_str(t),
            Node::Element(e) if e.tag == "br" => out.push('\n'),
            Node::Element(e) => raw_text(&e.children, out),
        }
    }
}

/// `text` with what `f` makes of it, the spaces at its ends left outside: `** a**` isn't bold.
fn around(text: &str, f: impl Fn(&str) -> String) -> String {
    let inner = text.trim();
    if inner.is_empty() {
        return text.to_string();
    }
    let start = text.len() - text.trim_start().len();
    let end = text.trim_end().len();
    format!("{}{}{}", &text[..start], f(inner), &text[end..])
}

/// Each line of `text` between two marks, unless it has them already.
fn bold(text: &str, mark: &str) -> String {
    let lines: Vec<String> = text
        .split('\n')
        .map(|l| {
            around(l, |t| match t.starts_with(mark) && t.ends_with(mark) {
                true => t.to_string(),
                false => format!("{mark}{t}{mark}"),
            })
        })
        .collect();
    lines.join("\n")
}

/// Runs of spaces and line ends as one space, as a browser shows them.
fn squeeze(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\u{200b}' | '\u{feff}' | '\u{ad}' => {}
            c if c.is_whitespace() => {
                if !out.ends_with(' ') {
                    out.push(' ');
                }
            }
            c => out.push(c),
        }
    }
    out
}

/// A run of text as lines: no spaces at their ends, none doubled, and `end` for each break.
fn tidy(text: &str, end: &str) -> String {
    let lines: Vec<String> = text.trim().split('\n').map(|l| squeeze(l.trim())).collect();
    lines.join(end).replace(&format!("\n{end}"), "\n\n")
}

/// Text with what Markdown would take for markup escaped, but for what only counts at the start of a
/// line: [`line_start`].
fn escape(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len() + 8);
    for (i, &c) in chars.iter().enumerate() {
        let before = i.checked_sub(1).map(|i| chars[i]);
        let after = chars.get(i + 1).copied();
        let twice = after == Some(c) || before == Some(c);
        let needs = match c {
            '\\' | '*' | '`' => true,
            '_' => !(before.is_some_and(char::is_alphanumeric) && after.is_some_and(char::is_alphanumeric)),
            '[' => twice || after == Some('!') || chars[i..].windows(2).any(|w| w == [']', '(']),
            '<' => after.is_some_and(|a| a.is_ascii_alphabetic() || matches!(a, '/' | '!' | '?')),
            '%' | '=' | '~' => twice,
            // `#name` is a tag.
            '#' => {
                before.is_none_or(char::is_whitespace)
                    && after.is_some_and(|a| a.is_alphanumeric() || a == '#')
            }
            _ => false,
        };
        if needs {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// A line of text that Markdown would take for a heading, a list, a quote or a rule, escaped.
fn line_start(line: &str) -> String {
    let rest = line.trim_start_matches(|c: char| c.is_ascii_digit());
    let digits = line.len() - rest.len();
    let ends = |s: &str| s.is_empty() || s.starts_with([' ', '\t']);
    if digits > 0 && digits < 10 && rest.starts_with(['.', ')']) && ends(&rest[1..]) {
        return format!("{}\\{rest}", &line[..digits]);
    }
    let rule = |c: char| line.trim_end().chars().all(|l| l == c || l == ' ');
    let taken = match line.chars().next() {
        Some('#' | '>' | '|') => true,
        Some('+') => ends(&line[1..]),
        Some('-') => ends(&line[1..]) || line[1..].starts_with(['-', '|', ':']),
        Some('=') => rule('='),
        _ => false,
    };
    match taken {
        true => format!("\\{line}"),
        false => line.to_string(),
    }
}

fn is_web(to: &str) -> bool {
    let to = to.to_ascii_lowercase();
    ["http://", "https://", "mailto:"]
        .iter()
        .any(|s| to.starts_with(s))
}

/// An address as a Markdown link can hold it.
fn web(to: &str) -> String {
    let mut out = String::with_capacity(to.len());
    for c in to.chars() {
        match c {
            ' ' => out.push_str("%20"),
            '(' => out.push_str("%28"),
            ')' => out.push_str("%29"),
            '<' => out.push_str("%3C"),
            '>' => out.push_str("%3E"),
            '|' => out.push_str("%7C"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// A page as a tree. Whatever is wrong with the HTML, all its text is in it.
fn parse(html: &str) -> Vec<Node> {
    // The elements open now, the page itself first.
    let mut open: Vec<Element> = vec![Element::default()];
    let mut rest = html;
    while !rest.is_empty() {
        let Some(at) = rest.find('<') else {
            text(&mut open, rest);
            break;
        };
        text(&mut open, &rest[..at]);
        rest = &rest[at..];
        if let Some(comment) = rest.strip_prefix("<!--") {
            rest = comment.find("-->").map_or("", |i| &comment[i + 3..]);
            continue;
        }
        if rest.starts_with("<!") || rest.starts_with("<?") {
            rest = rest.find('>').map_or("", |i| &rest[i + 1..]);
            continue;
        }
        let Some((tag, closes, after)) = read_tag(rest) else {
            // A `<` that starts no tag: `HP < 5`.
            text(&mut open, "&lt;");
            rest = &rest[1..];
            continue;
        };
        rest = after;
        if closes {
            // Closing a tag that isn't open does nothing, but `</p>` and `</br>` are a break.
            if let Some(i) = open.iter().skip(1).rposition(|e| e.tag == tag.tag) {
                close_to(&mut open, i + 1);
            }
            continue;
        }
        close_for(&mut open, &tag.tag);
        if VOID.contains(&tag.tag.as_str()) {
            push(&mut open, Node::Element(tag));
        } else if matches!(tag.tag.as_str(), "script" | "style") {
            let end = format!("</{}", tag.tag);
            let lower = rest.to_ascii_lowercase();
            rest = lower.find(&end).map_or("", |i| &rest[i..]);
        } else if open.len() <= DEEPEST {
            open.push(tag);
        } else {
            push(&mut open, Node::Element(tag));
        }
    }
    close_to(&mut open, 1);
    open.pop().map(|e| e.children).unwrap_or_default()
}

fn push(open: &mut [Element], n: Node) {
    if let Some(e) = open.last_mut() {
        e.children.push(n);
    }
}

fn text(open: &mut [Element], raw: &str) {
    if !raw.is_empty() {
        push(open, Node::Text(entities(raw)));
    }
}

/// Close elements until `keep` are open.
fn close_to(open: &mut Vec<Element>, keep: usize) {
    while open.len() > keep {
        if let Some(e) = open.pop() {
            push(open, Node::Element(e));
        }
    }
}

/// Close what a new `tag` ends without saying so: a paragraph at the next block, an item at the next.
fn close_for(open: &mut Vec<Element>, tag: &str) {
    let (ends, stops): (&[&str], &[&str]) = match tag {
        "li" => (&["li"], &["ul", "ol"]),
        "tr" => (&["tr"], &["table"]),
        "td" | "th" => (&["td", "th"], &["tr", "table"]),
        "tbody" | "thead" | "tfoot" => (&["tbody", "thead", "tfoot"], &["table"]),
        "dt" | "dd" => (&["dt", "dd"], &["dl"]),
        t if BLOCKS.contains(&t) => (
            &["p"],
            &["li", "td", "th", "blockquote", "div", "table", "section"],
        ),
        _ => return,
    };
    let found = open
        .iter()
        .skip(1)
        .rposition(|e| ends.contains(&e.tag.as_str()) || stops.contains(&e.tag.as_str()));
    if let Some(i) = found
        && ends.contains(&open[i + 1].tag.as_str())
    {
        close_to(open, i + 1);
    }
}

/// The tag at the start of `rest`, whether it is a closing one, and what follows it.
fn read_tag(rest: &str) -> Option<(Element, bool, &str)> {
    let mut at = rest.strip_prefix('<')?;
    let closes = at.starts_with('/');
    if closes {
        at = &at[1..];
    }
    let end = at
        .find(|c: char| c.is_whitespace() || matches!(c, '>' | '/'))
        .unwrap_or(at.len());
    let tag = at[..end].to_ascii_lowercase();
    if !tag.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return None;
    }
    at = &at[end..];
    let mut attributes = Vec::new();
    loop {
        at = at.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        if let Some(after) = at.strip_prefix('>') {
            let e = Element {
                tag,
                attributes,
                children: Vec::new(),
            };
            return Some((e, closes, after));
        }
        if at.is_empty() {
            // Cut off in the middle of a tag: there was no text in it.
            return Some((Element::default(), true, ""));
        }
        let end = at
            .char_indices()
            .skip(1)
            .find(|(_, c)| c.is_whitespace() || matches!(c, '=' | '>' | '/'))
            .map_or(at.len(), |(i, _)| i);
        let name = at[..end].to_ascii_lowercase();
        at = at[end..].trim_start();
        let mut value = "";
        if let Some(after) = at.strip_prefix('=') {
            at = after.trim_start();
            let quote = at.chars().next().filter(|c| matches!(c, '"' | '\''));
            let (v, after) = match quote {
                Some(q) => at[1..].split_once(q).unwrap_or((&at[1..], "")),
                None => {
                    let end = at
                        .find(|c: char| c.is_whitespace() || c == '>')
                        .unwrap_or(at.len());
                    at.split_at(end)
                }
            };
            (value, at) = (v, after);
        }
        attributes.push((name, entities(value)));
    }
}

/// `&amp;`, `&eacute;`, `&#8217;` as the characters they stand for. One nobody knows stays as it is.
pub fn entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest[1..].find(|c: char| !(c.is_ascii_alphanumeric() || c == '#'));
        let end = end.map_or(rest.len(), |i| i + 1);
        match entity(&rest[1..end]) {
            Some(c) => {
                out.push(c);
                rest = &rest[end..];
                rest = rest.strip_prefix(';').unwrap_or(rest);
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn entity(name: &str) -> Option<char> {
    if let Some(n) = name.strip_prefix('#') {
        let code = match n.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => n.parse().ok()?,
        };
        return char::from_u32(code).filter(|c| *c != '\0');
    }
    if let Some(i) = LATIN.split_whitespace().position(|n| n == name) {
        return char::from_u32(160 + i as u32);
    }
    let (_, c) = OTHERS.iter().find(|(n, _)| *n == name)?;
    Some(*c)
}

/// The names of the characters 160 to 255, in order.
const LATIN: &str = "nbsp iexcl cent pound curren yen brvbar sect uml copy ordf laquo not shy reg macr \
    deg plusmn sup2 sup3 acute micro para middot cedil sup1 ordm raquo frac14 frac12 frac34 iquest \
    Agrave Aacute Acirc Atilde Auml Aring AElig Ccedil Egrave Eacute Ecirc Euml Igrave Iacute Icirc Iuml \
    ETH Ntilde Ograve Oacute Ocirc Otilde Ouml times Oslash Ugrave Uacute Ucirc Uuml Yacute THORN szlig \
    agrave aacute acirc atilde auml aring aelig ccedil egrave eacute ecirc euml igrave iacute icirc iuml \
    eth ntilde ograve oacute ocirc otilde ouml divide oslash ugrave uacute ucirc uuml yacute thorn yuml";

const OTHERS: &[(&str, char)] = &[
    ("amp", '&'),
    ("lt", '<'),
    ("gt", '>'),
    ("quot", '"'),
    ("apos", '\''),
    ("lsquo", '‘'),
    ("rsquo", '’'),
    ("sbquo", '‚'),
    ("ldquo", '“'),
    ("rdquo", '”'),
    ("bdquo", '„'),
    ("lsaquo", '‹'),
    ("rsaquo", '›'),
    ("ndash", '–'),
    ("mdash", '—'),
    ("hellip", '…'),
    ("bull", '•'),
    ("dagger", '†'),
    ("Dagger", '‡'),
    ("permil", '‰'),
    ("prime", '′'),
    ("Prime", '″'),
    ("ensp", ' '),
    ("emsp", ' '),
    ("thinsp", ' '),
    ("zwnj", '\u{200c}'),
    ("zwj", '\u{200d}'),
    ("trade", '™'),
    ("euro", '€'),
    ("larr", '←'),
    ("uarr", '↑'),
    ("rarr", '→'),
    ("darr", '↓'),
    ("harr", '↔'),
    ("minus", '−'),
    ("infin", '∞'),
    ("ne", '≠'),
    ("le", '≤'),
    ("ge", '≥'),
    ("asymp", '≈'),
    ("deg", '°'),
    ("OElig", 'Œ'),
    ("oelig", 'œ'),
    ("Scaron", 'Š'),
    ("scaron", 'š'),
    ("Yuml", 'Ÿ'),
    ("fnof", 'ƒ'),
    ("circ", 'ˆ'),
    ("tilde", '˜'),
    ("alpha", 'α'),
    ("beta", 'β'),
    ("gamma", 'γ'),
    ("delta", 'δ'),
    ("omega", 'ω'),
    ("Omega", 'Ω'),
    ("spades", '♠'),
    ("clubs", '♣'),
    ("hearts", '♥'),
    ("diams", '♦'),
    ("check", '✓'),
];

#[cfg(test)]
#[path = "html_tests.rs"]
mod tests;
