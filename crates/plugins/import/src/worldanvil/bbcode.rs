//! World Anvil's text (BBCode) as Markdown.
//!
//! What only the author sees there (`[secret:…]`, `[subcontainer:…]`, `/* comments */`) never stays
//! in the running text: it is lifted into [`Converter::hidden`], for a "Behind the screen" section
//! at the end of the note. A callout in the middle of a table cell or a list couldn't be hidden.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

use super::World;

/// Tags deeper than this are left out, so that a broken text can't exhaust the stack.
const DEEPEST: usize = 60;

/// Every tag World Anvil has, as far as is known. Anything else in square brackets is the
/// author's own words (`[sic]`) and stays.
const TAGS: &[&str] = &[
    // Words
    "b",
    "i",
    "u",
    "s",
    "small",
    "sup",
    "sub",
    "dc",
    "mark",
    "color",
    "redacted",
    "noparse",
    "tooltip",
    // Blocks
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "p",
    "br",
    "hr",
    "quote",
    "aloud",
    "code",
    "spoiler",
    "ul",
    "ol",
    "li",
    "list",
    "table",
    "tr",
    "th",
    "td",
    "row",
    "col",
    "concol",
    "in",
    "left",
    "center",
    "right",
    "justify",
    "rtl",
    "container",
    "section",
    "marquee",
    "anchor",
    // Links and embeds
    "url",
    "img",
    "imgblock",
    "category",
    "timeline",
    "history",
    "world",
    "articleblock",
    "user",
    "author",
    "map",
    "block",
    "blocklink",
    "book",
    "calendar",
    "familytree",
    "bloodline",
    "diplomacy",
    "whiteboard",
    "manuscript",
    "worldmeta",
    "currentdate",
    "tagged",
    "taggedblocks",
    "pdf",
    "spotify",
    "youtube",
    "soundcloud",
    "sketchfab",
    "discord",
    "libsyn",
    "bandcamp",
    "podbean",
    "kuula",
    "anchorfm",
    "substack",
    "roll",
    // Page furniture
    "articletoc",
    "toc",
    "breadcrumb",
    "follow",
    "follower",
    "usercard",
    "badge",
    "licence",
    "pin",
    "pf",
    "genesysdice",
    // Who may read
    "secret",
    "subcontainer",
    "subgroup",
    "userstate",
];

/// Converts the texts of one note. Links and pictures are looked up in the world; what is secret
/// gathers in `hidden`.
pub(super) struct Converter<'a> {
    world: &'a World,
    pub hidden: Vec<String>,
    /// Secrets already told in this note, so each comes once and none tells itself.
    told: HashSet<String>,
}

enum Node {
    Text(String),
    /// `@[Words](type:id)`
    Mention(String, String),
    /// A tag and what is inside it; `None` for one with no closing tag.
    Tag(String, String, Option<Vec<Node>>),
    /// `/* … */`
    Comment(String),
}

impl<'a> Converter<'a> {
    pub fn new(world: &'a World) -> Self {
        Converter {
            world,
            hidden: Vec::new(),
            told: HashSet::new(),
        }
    }

    /// `text` as Markdown. Its headings go `under` levels down, to sit below the heading the text
    /// is put under.
    pub fn text(&mut self, text: &str, under: usize) -> String {
        let nodes = parse(&text.replace("\r\n", "\n").replace('\r', "\n"));
        tidy(&self.nodes(&nodes, under))
    }

    /// `text` as Markdown for the hidden part of the note.
    pub fn hide(&mut self, title: &str, text: &str) {
        let md = self.text(text, 3);
        self.keep_hidden(title, &md);
    }

    /// Tell a secret in the hidden part, once.
    pub fn secret(&mut self, id: &str) {
        let id = id.trim().to_lowercase();
        if !self.told.insert(id.clone()) {
            return;
        }
        match self.world.secrets.get(&id) {
            Some((title, text)) => self.hide(title, text),
            None => self
                .hidden
                .push(format!("A World Anvil secret that isn't in the export ({id}).")),
        }
    }

    fn keep_hidden(&mut self, title: &str, md: &str) {
        if md.trim().is_empty() {
            return;
        }
        // Nothing in here may end the section it is hidden in.
        let safe: Vec<String> = md
            .lines()
            .map(|l| {
                let t = l.trim();
                if t.starts_with('#') && !t.starts_with("###") {
                    format!("\\{t}")
                } else if !t.is_empty() && (t.bytes().all(|b| b == b'-') || t.bytes().all(|b| b == b'=')) {
                    "\n***\n".to_string()
                } else {
                    l.to_string()
                }
            })
            .collect();
        let safe = safe.join("\n");
        self.hidden.push(if title.is_empty() {
            safe
        } else {
            format!("### {}\n\n{safe}", title.replace('\n', " ").trim())
        });
    }

    fn nodes(&mut self, nodes: &[Node], under: usize) -> String {
        nodes.iter().map(|n| self.node(n, under)).collect()
    }

    fn node(&mut self, node: &Node, under: usize) -> String {
        match node {
            Node::Text(t) => plain(t),
            Node::Mention(words, id) => self.world.link(id, words),
            Node::Comment(c) => {
                let c = tidy(&plain(c));
                self.keep_hidden("", &c);
                String::new()
            }
            Node::Tag(name, arg, None) => self.single(name, arg),
            Node::Tag(name, arg, Some(kids)) => self.pair(name, arg, kids, under),
        }
    }

    /// A tag that stands alone.
    fn single(&mut self, name: &str, arg: &str) -> String {
        let first = arg.split('|').next().unwrap_or("").trim();
        match name {
            "br" => "\n".into(),
            "hr" => "\n\n---\n\n".into(),
            "li" => "\n- ".into(),
            "img" | "imgblock" => self.world.picture(first),
            "secret" => {
                self.secret(first);
                String::new()
            }
            "roll" => first.into(),
            "user" | "author" => first.into(),
            "redacted" => "█".repeat(first.parse::<usize>().unwrap_or(4).clamp(1, 40)),
            "category" | "timeline" | "history" | "articleblock" | "map" | "world" | "block"
            | "blocklink" | "calendar" | "book" => self.world.link(first, ""),
            "pdf" | "spotify" | "youtube" | "soundcloud" | "sketchfab" | "podbean" | "anchorfm"
            | "discord"
                if web(first) =>
            {
                format!("[{name}]({})", address(first))
            }
            _ => String::new(),
        }
    }

    /// A tag with something inside it.
    fn pair(&mut self, name: &str, arg: &str, kids: &[Node], under: usize) -> String {
        if name == "subcontainer" {
            let md = tidy(&self.nodes(kids, under.max(3)));
            self.keep_hidden("", &md);
            return String::new();
        }
        if name == "table" {
            return self.table(kids, under);
        }
        if name == "code" {
            let code = raw(kids);
            let fence = "`".repeat(longest_run(&code, '`').max(2) + 1);
            return format!("\n\n{fence}\n{}\n{fence}\n\n", code.trim_matches('\n'));
        }
        if name == "noparse" {
            return plain(&raw(kids));
        }
        if matches!(name, "img" | "secret") {
            return self.single(name, &raw(kids));
        }
        let inner = self.nodes(kids, under);
        match name {
            "b" => marked(&inner, "**", "**"),
            "i" => marked(&inner, "*", "*"),
            "s" => marked(&inner, "~~", "~~"),
            "mark" => marked(&inner, "==", "=="),
            "u" => marked(&inner, "<u>", "</u>"),
            "sup" => marked(&inner, "<sup>", "</sup>"),
            "sub" => marked(&inner, "<sub>", "</sub>"),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                let words = inner.split_whitespace().collect::<Vec<_>>().join(" ");
                if words.is_empty() {
                    return String::new();
                }
                let level = name[1..].parse::<usize>().unwrap_or(1);
                format!("\n\n{} {words}\n\n", "#".repeat((level + under).min(6)))
            }
            "p" | "left" | "center" | "right" | "justify" | "rtl" | "in" | "row" | "col" | "concol"
            | "container" | "marquee" | "userstate" => format!("\n\n{inner}\n\n"),
            "quote" => {
                let (words, by) = last_bar(&inner);
                let by = by.map(|b| format!("\n\n— {b}")).unwrap_or_default();
                quoted("", &format!("{}{by}", tidy(words)))
            }
            "aloud" => quoted("[!quote] Read aloud", &tidy(&inner)),
            "spoiler" => {
                let (words, label) = last_bar(&inner);
                quoted(&format!("[!note]- {}", label.unwrap_or("Spoiler")), &tidy(words))
            }
            "tooltip" if !arg.trim().is_empty() => format!("{inner} ({})", plain(arg.trim())),
            "ul" | "list" => list(&inner, false),
            "ol" => list(&inner, true),
            // One item, on lines of its own: the list it is in puts its marks right.
            "li" => {
                let item = tidy(&inner);
                format!("\n{ITEM}{}\n", item.replace('\n', &format!("\n{MORE}")))
            }
            "url" => {
                let to = arg.split('|').next().unwrap_or("").trim();
                let to = if to.is_empty() { inner.trim() } else { to };
                match web(to) {
                    true if arg.trim().is_empty() => format!("<{}>", address(to)),
                    true => format!("[{}]({})", inner.trim(), address(to)),
                    false => inner,
                }
            }
            "category" | "timeline" | "history" | "world" | "blocklink" => {
                self.world.link(arg.split('|').next().unwrap_or(""), &inner)
            }
            _ => inner,
        }
    }

    fn table(&mut self, kids: &[Node], under: usize) -> String {
        let mut rows: Vec<(bool, Vec<String>)> = Vec::new();
        let mut before = String::new();
        for row in kids {
            let Node::Tag(name, _, Some(cells)) = row else {
                before.push_str(&self.node(row, under));
                continue;
            };
            if name != "tr" {
                before.push_str(&self.node(row, under));
                continue;
            }
            let mut head = false;
            let mut out = Vec::new();
            for cell in cells {
                match cell {
                    Node::Tag(n, _, Some(inside)) if n == "td" || n == "th" => {
                        head |= n == "th";
                        let md = tidy(&self.nodes(inside, under));
                        let lines: Vec<&str> = md.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
                        out.push(lines.join("<br>").replace('|', "\\|"));
                    }
                    other => before.push_str(&self.node(other, under)),
                }
            }
            if !out.is_empty() {
                rows.push((head, out));
            }
        }
        let before = tidy(&before);
        let wide = rows.iter().map(|r| r.1.len()).max().unwrap_or(0);
        if wide == 0 {
            return format!("\n\n{before}\n\n");
        }
        let line = |cells: &[String]| {
            let cell = |i: usize| cells.get(i).map(String::as_str).unwrap_or("");
            let all: Vec<&str> = (0..wide).map(cell).collect();
            format!("| {} |\n", all.join(" | "))
        };
        let headed = rows[0].0;
        let mut out = line(if headed { &rows[0].1 } else { &[] });
        out.push_str(&format!("|{}\n", " --- |".repeat(wide)));
        for (_, cells) in rows.iter().skip(usize::from(headed)) {
            out.push_str(&line(cells));
        }
        format!("\n\n{before}\n\n{out}\n\n")
    }
}

/// Marks for a list item's first line and the lines after it, until [`list`] writes them, and for a
/// line it has written, so that a list around it only moves it in.
const ITEM: char = '\u{e000}';
const MORE: char = '\u{e001}';
const DONE: char = '\u{e002}';

/// A list's inside as Markdown items. World Anvil writes them as `[li]` or as lines starting `-`,
/// `--`, `---`, each dash a level.
fn list(inner: &str, numbered: bool) -> String {
    let mark = if numbered { "1. " } else { "- " };
    let step = " ".repeat(mark.len());
    let mut out = String::new();
    for line in inner.lines() {
        let written = if let Some(item) = line.strip_prefix(ITEM) {
            format!("{mark}{item}")
        } else if let Some(more) = line.strip_prefix([MORE, DONE]) {
            format!("{step}{more}")
        } else {
            let t = line.trim();
            let words = t.trim_start_matches('-');
            let dashes = t.len() - words.len();
            if words.trim().is_empty() {
                continue;
            }
            format!("{}{mark}{}", step.repeat(dashes.saturating_sub(1)), words.trim())
        };
        out.push_str(&format!("{DONE}{written}\n"));
    }
    format!("\n\n{out}\n\n")
}

/// Marks around each line's words, past any list, quote or heading mark, since Markdown's bold and
/// italics don't run over a paragraph's end.
fn marked(inner: &str, open: &str, close: &str) -> String {
    static LEAD: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^(?:\s|[\x{e000}-\x{e002}]|[->]+\s|\d+\.\s|#{1,6}\s)*").unwrap());
    let line = |l: &str| {
        let start = LEAD.find(l).map(|m| m.end()).unwrap_or(0);
        let words = l[start..].trim_end();
        if words.is_empty() || words.bytes().all(|b| b == b'-') {
            return l.to_string();
        }
        let end = start + words.len();
        format!("{}{open}{words}{close}{}", &l[..start], &l[end..])
    };
    inner.split('\n').map(line).collect::<Vec<_>>().join("\n")
}

/// `text` as a quote, or a callout when it has a title line.
fn quoted(title: &str, text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    let lines = (!title.is_empty())
        .then_some(title)
        .into_iter()
        .chain(text.lines());
    let lines: Vec<String> = lines.map(|l| format!("> {l}").trim_end().to_string()).collect();
    format!("\n\n{}\n\n", lines.join("\n"))
}

/// `Words|Author` in two, unless the bar belongs to a `[[Link|words]]`.
fn last_bar(s: &str) -> (&str, Option<&str>) {
    match s.rsplit_once('|') {
        Some((words, last))
            if !last.contains("]]") && !last.trim().is_empty() && !last.trim().contains('\n') =>
        {
            (words, Some(last.trim()))
        }
        _ => (s, None),
    }
}

fn web(to: &str) -> bool {
    let to = to.to_lowercase();
    (to.starts_with("https://") || to.starts_with("http://")) && !to.contains(char::is_whitespace)
}

/// A web address safe to put in a Markdown link.
pub(super) fn address(to: &str) -> String {
    to.trim()
        .replace(' ', "%20")
        .replace('(', "%28")
        .replace(')', "%29")
        .replace('<', "%3C")
        .replace('>', "%3E")
}

fn longest_run(s: &str, c: char) -> usize {
    s.split(|x| x != c).map(str::len).max().unwrap_or(0)
}

/// The author's own words. Marks that would open a comment or a code block, and swallow the
/// rest of the note with it, are broken up.
fn plain(t: &str) -> String {
    t.replace("%%", "% %")
        .replace("```", "'''")
        .replace("~~~", "~ ~ ~")
        .replace([ITEM, MORE, DONE], "")
}

/// Tidy lines: `--Label::Words--` as a labelled item, no indents that would make a code block, and
/// at most one blank line in a row.
fn tidy(md: &str) -> String {
    static PAIR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^--([^\s:-].*?)::(.*?)--$").unwrap());
    let mut out: Vec<String> = Vec::new();
    let mut fence: Option<String> = None;
    for line in md.lines() {
        let t = line.trim();
        if let Some(f) = &fence {
            if t == f {
                fence = None;
            }
            out.push(line.to_string());
            continue;
        }
        if t.starts_with("```") {
            fence = Some(t.to_string());
            out.push(t.to_string());
            continue;
        }
        if t.is_empty() {
            if out.last().is_some_and(|l| !l.is_empty()) {
                out.push(String::new());
            }
            continue;
        }
        if let Some(listed) = line.strip_prefix(DONE) {
            out.push(listed.trim_end().to_string());
        } else if let Some(item) = line.strip_prefix(ITEM) {
            out.push(format!("- {}", item.trim()));
        } else if let Some(more) = line.strip_prefix(MORE) {
            out.push(format!("  {}", more.trim_end()));
        } else if let Some(p) = PAIR.captures(t) {
            out.push(format!("- **{}:** {}", p[1].trim(), p[2].trim()));
        } else {
            out.push(t.to_string());
        }
    }
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out.join("\n")
}

/// Nodes back as they were written, for text that isn't BBCode after all (code).
fn raw(nodes: &[Node]) -> String {
    let mut out = String::new();
    for n in nodes {
        match n {
            Node::Text(t) => out.push_str(t),
            Node::Mention(words, id) => out.push_str(&format!("@[{words}]({id})")),
            Node::Comment(c) => out.push_str(&format!("/*{c}*/")),
            Node::Tag(name, arg, kids) => {
                let sep = if arg.is_empty() { "" } else { ":" };
                out.push_str(&format!("[{name}{sep}{arg}]"));
                if let Some(kids) = kids {
                    out.push_str(&format!("{}[/{name}]", raw(kids)));
                }
            }
        }
    }
    out
}

/// A tag being read: its name, its setting, and what has been read inside it.
struct Open {
    name: String,
    arg: String,
    kids: Vec<Node>,
}

fn parse(text: &str) -> Vec<Node> {
    let mut stack: Vec<Open> = vec![Open {
        name: String::new(),
        arg: String::new(),
        kids: Vec::new(),
    }];
    let mut words = String::new();
    let mut at = 0;
    while let Some(c) = text[at..].chars().next() {
        let rest = &text[at..];
        if rest.starts_with("/*")
            && let Some(end) = rest[2..].find("*/")
        {
            push_words(&mut stack, &mut words);
            top(&mut stack).push(Node::Comment(rest[2..2 + end].to_string()));
            at += end + 4;
            continue;
        }
        if let Some((title, id, len)) = mention(rest) {
            push_words(&mut stack, &mut words);
            top(&mut stack).push(Node::Mention(title, id));
            at += len;
            continue;
        }
        if let Some((closing, name, arg, len)) = tag(rest) {
            push_words(&mut stack, &mut words);
            at += len;
            if closing {
                close(&mut stack, &name);
            } else if matches!(name.as_str(), "noparse" | "code")
                && let Some(end) = find_close(&text[at..], &name)
            {
                // Nothing inside is BBCode.
                let inside = vec![Node::Text(text[at..at + end].to_string())];
                top(&mut stack).push(Node::Tag(name.clone(), arg, Some(inside)));
                at += end + name.len() + 3;
            } else if stack.len() < DEEPEST {
                stack.push(Open {
                    name,
                    arg,
                    kids: Vec::new(),
                });
            } else if name == "subcontainer" {
                // Too deep to follow, and secret: the rest is kept hidden.
                let rest = vec![Node::Text(text[at..].to_string())];
                top(&mut stack).push(Node::Tag(name, arg, Some(rest)));
                break;
            }
            continue;
        }
        words.push(c);
        at += c.len_utf8();
    }
    push_words(&mut stack, &mut words);
    while stack.len() > 1 {
        fold(&mut stack);
    }
    stack.pop().map(|o| o.kids).unwrap_or_default()
}

fn top(stack: &mut [Open]) -> &mut Vec<Node> {
    &mut stack.last_mut().expect("the text itself is always open").kids
}

fn push_words(stack: &mut [Open], words: &mut String) {
    if !words.is_empty() {
        top(stack).push(Node::Text(std::mem::take(words)));
    }
}

/// Close the nearest open `name`. The tags opened since had no end of their own. One that has no
/// opening is dropped, as is one that would reach out of a hidden part.
fn close(stack: &mut Vec<Open>, name: &str) {
    let mut found = None;
    for (i, o) in stack.iter().enumerate().skip(1).rev() {
        if o.name == name {
            found = Some(i);
            break;
        }
        if o.name == "subcontainer" {
            break;
        }
    }
    let Some(i) = found else { return };
    while stack.len() > i + 1 {
        fold(stack);
    }
    if let Some(o) = stack.pop() {
        top(stack).push(Node::Tag(o.name, o.arg, Some(o.kids)));
    }
}

/// Take the last open tag as one that is never closed: it stands alone, and what followed it is its
/// parent's. A hidden part left open hides everything after it.
fn fold(stack: &mut Vec<Open>) {
    let Some(o) = stack.pop() else { return };
    if o.name == "subcontainer" {
        top(stack).push(Node::Tag(o.name, o.arg, Some(o.kids)));
    } else {
        let into = top(stack);
        into.push(Node::Tag(o.name, o.arg, None));
        into.extend(o.kids);
    }
}

/// Where `[/name]` starts, in any case.
fn find_close(text: &str, name: &str) -> Option<usize> {
    let end = format!("[/{name}]");
    text.char_indices()
        .filter(|(_, c)| *c == '[')
        .map(|(i, _)| i)
        .find(|&i| {
            text.get(i..i + end.len())
                .is_some_and(|t| t.eq_ignore_ascii_case(&end))
        })
}

/// `@[Words](type:id)` at the start of `s`: the words, the id, and its length.
fn mention(s: &str) -> Option<(String, String, usize)> {
    let inside = s.strip_prefix("@[")?;
    let (words, after) = inside.split_once("](")?;
    if words.contains('\n') {
        return None;
    }
    let end = after.find([')', '\n']).filter(|&e| after[e..].starts_with(')'))?;
    let to = &after[..end];
    let id = to.rsplit_once(':').map(|(_, id)| id).unwrap_or(to);
    Some((
        words.to_string(),
        id.trim().to_string(),
        2 + words.len() + 2 + end + 1,
    ))
}

/// A tag at the start of `s`: whether it closes, its name, its setting, and its length.
fn tag(s: &str) -> Option<(bool, String, String, usize)> {
    let inside = s.strip_prefix('[')?;
    let end = inside
        .find([']', '\n', '['])
        .filter(|&e| inside[e..].starts_with(']'))?;
    let inside = &inside[..end];
    let (closing, inside) = match inside.strip_prefix('/') {
        Some(rest) => (true, rest),
        None => (false, inside),
    };
    if inside == "*" {
        return Some((false, "li".into(), String::new(), end + 2));
    }
    let cut = inside.find([':', '|', '=']).unwrap_or(inside.len());
    let mut name = inside[..cut].trim().to_ascii_lowercase();
    // `[col3]…[/col]`
    if name
        .strip_prefix("col")
        .is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit())
    {
        name = "col".into();
    }
    let arg = inside.get(cut + 1..).unwrap_or("").trim().to_string();
    TAGS.contains(&name.as_str())
        .then_some((closing, name, arg, end + 2))
}
