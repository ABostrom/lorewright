//! The `word` importer: Word documents (`.docx`), one or a folder of them. Each document is a
//! note, or with `--opt split=2` each heading down to level 2 is.
//!
//! A `.docx` is a zip of XML. The text is in `word/document.xml`; which paragraphs are headings or
//! lists is in `word/styles.xml` and `word/numbering.xml`, and links and pictures are listed in
//! `word/_rels/document.xml.rels`.

use std::collections::{BTreeMap, HashMap};

use lorewright_plugin::{ImportCx, Imported, Picture};
use lorewright_source::Source;
use roxmltree::{Document, Node};

use crate::common::{Names, can_keep, clean_name, escape, escape_starts, folder, known, mark, table, traits};

/// Stands before a bookmark's name in a link, until it is known which note the bookmark is in.
const ANCHOR: char = '\u{1}';

pub fn import_word(cx: &ImportCx) -> Result<Vec<Imported>, String> {
    known(cx.options, &["trait", "split"])?;
    let split = match cx.options.get("split").map(String::as_str) {
        None => 0,
        Some(n) => (n.parse().ok())
            .filter(|n| (1..=6).contains(n))
            .ok_or("split is a heading level, 1 to 6: `--opt split=2`")?,
    };
    let source = Source::open(cx.source)?;
    let mut names = Names::default();
    let mut out = Vec::new();
    let mut add = |doc: &Source, inside: &str, path: &str| -> Result<(), String> {
        let (stem, _) = path.rsplit_once('.').unwrap_or((path, ""));
        let mut above: Vec<String> = stem.split('/').map(str::to_string).collect();
        let name = above.pop().unwrap_or_default();
        let pieces =
            read_document(doc, inside, &name, split, &mut names).map_err(|e| format!("{path}: {e}"))?;
        for (mut note, under) in pieces {
            let up: Vec<String> = above.iter().cloned().chain(under).collect();
            note.traits = traits(cx, &up);
            note.folder = folder(&up);
            out.push(note);
        }
        Ok(())
    };
    // A document given by itself is a zip like any other.
    if source.has("[Content_Types].xml") {
        let name = cx.source.file_name().unwrap_or_default().to_string_lossy();
        add(&source, "", &name)?;
        return Ok(out);
    }
    let ends = |name: &str, ending: &str| name.to_lowercase().ends_with(ending);
    // `~$Tale.docx` is what Word keeps beside a document while it is open.
    let mine = |name: &&str| !name.rsplit('/').next().unwrap_or(name).starts_with("~$");
    let all: Vec<&str> = source.names().filter(mine).collect();
    for name in all.iter().filter(|n| ends(n, ".docx") || ends(n, ".docm")) {
        add(&source.within(name)?, &format!("{name}!"), name)?;
    }
    if out.is_empty() {
        let old = all
            .iter()
            .find(|n| ends(n, ".doc") || ends(n, ".rtf") || ends(n, ".odt"));
        return Err(match old {
            Some(old) => format!("{old} isn't a .docx: open it in Word and save it as one"),
            None => format!(
                "{}: there are no Word documents (.docx) in it",
                cx.source.display()
            ),
        });
    }
    Ok(out)
}

#[derive(Default, Clone)]
struct Style {
    name: String,
    based_on: String,
    outline: Option<u8>,
    list: Option<(String, usize)>,
    bold: bool,
    italic: bool,
}

/// One piece of the text, in order.
#[derive(Debug)]
struct Block {
    kind: Kind,
    text: String,
    /// The bookmarks in it, which links can point at.
    marks: Vec<String>,
}

/// The headings a piece of the text is under, its own last, each with its level.
type Trail = Vec<(usize, String)>;

#[derive(Debug, PartialEq, Clone, Copy)]
enum Kind {
    Heading(usize),
    Item { level: usize, marker: Marker, list: u32 },
    Quote,
    Code,
    Table,
    Text,
}

/// What stands before a list's item at one level.
#[derive(Debug, PartialEq, Clone, Copy)]
enum Marker {
    Bullet,
    Number,
    /// Nothing: a paragraph that goes on from the item before.
    Bare,
}

/// How a run of words looks.
#[derive(Default, Clone, PartialEq)]
struct Look {
    bold: bool,
    italic: bool,
    strike: bool,
    code: bool,
    link: Option<String>,
}

struct Reader<'a> {
    styles: HashMap<String, Style>,
    /// What marks a list's items, by list and level.
    lists: HashMap<(String, usize), Marker>,
    rels: HashMap<String, Rel>,
    parts: &'a Source,
    /// Where the document is in the source the user named, for its pictures.
    inside: &'a str,
    /// The document's name, for naming its pictures.
    name: &'a str,
    pictures: Vec<Picture>,
    /// The pictures' names by their path in the document, so one shown twice comes once.
    shown: HashMap<String, String>,
    blocks: Vec<Block>,
    /// Bookmarks seen between paragraphs, for the next one.
    waiting: Vec<String>,
    /// Footnotes in the order the text points at them.
    notes: Vec<(&'static str, String)>,
}

/// An element's attribute, whatever its namespace.
fn attr<'n>(node: Node<'n, '_>, name: &str) -> Option<&'n str> {
    node.attributes().find(|a| a.name() == name).map(|a| a.value())
}

fn child<'n, 'i>(node: Node<'n, 'i>, name: &str) -> Option<Node<'n, 'i>> {
    node.children().find(|c| c.tag_name().name() == name)
}

/// The value of `<name val="...">` under `node`.
fn val<'n>(node: Node<'n, '_>, name: &str) -> Option<&'n str> {
    child(node, name).and_then(|c| attr(c, "val"))
}

/// Whether a switch such as `<b/>` is on: there, and not `val="0"`. None when it isn't said.
fn on(node: Node, name: &str) -> Option<bool> {
    let c = child(node, name)?;
    Some(!matches!(attr(c, "val"), Some("0" | "false" | "none")))
}

/// Where a link or picture leads, and what kind of thing it is.
struct Rel {
    kind: String,
    target: String,
}

fn text_of(parts: &Source, path: &str) -> Option<String> {
    let bytes = parts.read(path).ok()?;
    // Word writes UTF-8; some other programs write UTF-16.
    let wide = |of: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = bytes[2..].as_chunks::<2>().0.iter().map(|b| of(*b)).collect();
        String::from_utf16_lossy(&units)
    };
    Some(match bytes.as_slice() {
        [0xff, 0xfe, ..] => wide(u16::from_le_bytes),
        [0xfe, 0xff, ..] => wide(u16::from_be_bytes),
        _ => String::from_utf8_lossy(&bytes)
            .trim_start_matches('\u{feff}')
            .to_string(),
    })
}

fn list_of(props: Node) -> Option<(String, usize)> {
    let num = child(props, "numPr")?;
    let level = val(num, "ilvl").and_then(|l| l.parse().ok()).unwrap_or(0);
    Some((val(num, "numId").unwrap_or_default().to_string(), level))
}

fn read_styles(xml: &str) -> HashMap<String, Style> {
    let Ok(doc) = Document::parse(xml) else {
        return HashMap::new();
    };
    let mut out = HashMap::new();
    for s in doc
        .root_element()
        .children()
        .filter(|n| n.tag_name().name() == "style")
    {
        let mut style = Style {
            name: val(s, "name").unwrap_or_default().to_lowercase(),
            based_on: val(s, "basedOn").unwrap_or_default().to_string(),
            ..Style::default()
        };
        if let Some(p) = child(s, "pPr") {
            style.outline = val(p, "outlineLvl").and_then(|l| l.parse().ok());
            style.list = list_of(p);
        }
        if let Some(r) = child(s, "rPr").filter(|_| attr(s, "type") == Some("character")) {
            style.bold = on(r, "b").unwrap_or(false);
            style.italic = on(r, "i").unwrap_or(false);
        }
        out.insert(attr(s, "styleId").unwrap_or_default().to_string(), style);
    }
    out
}

fn read_numbering(xml: &str) -> HashMap<(String, usize), Marker> {
    let Ok(doc) = Document::parse(xml) else {
        return HashMap::new();
    };
    let root = doc.root_element();
    let mut kinds: HashMap<&str, Vec<(usize, Marker)>> = HashMap::new();
    for a in root.children().filter(|n| n.tag_name().name() == "abstractNum") {
        let levels = a.children().filter(|n| n.tag_name().name() == "lvl").map(|l| {
            let level = attr(l, "ilvl").and_then(|v| v.parse().ok()).unwrap_or(0);
            let blank = val(l, "lvlText").is_none_or(|t| t.trim().is_empty());
            let marker = match val(l, "numFmt") {
                Some("none") => Marker::Bare,
                Some("bullet") if blank => Marker::Bare,
                Some("bullet") => Marker::Bullet,
                _ => Marker::Number,
            };
            (level, marker)
        });
        kinds.insert(attr(a, "abstractNumId").unwrap_or_default(), levels.collect());
    }
    let mut out = HashMap::new();
    for n in root.children().filter(|n| n.tag_name().name() == "num") {
        let id = attr(n, "numId").unwrap_or_default();
        for (level, marker) in val(n, "abstractNumId")
            .and_then(|a| kinds.get(a))
            .into_iter()
            .flatten()
        {
            out.insert((id.to_string(), *level), *marker);
        }
    }
    out
}

/// Where a document's links and pictures lead, by id. A path inside the document is whole.
fn read_rels(xml: &str) -> HashMap<String, Rel> {
    let Ok(doc) = Document::parse(xml) else {
        return HashMap::new();
    };
    let rels = doc.root_element().children().filter(Node::is_element);
    rels.map(|r| {
        let target = attr(r, "Target").unwrap_or_default();
        let target = match (attr(r, "TargetMode"), target.strip_prefix('/')) {
            (Some("External"), _) => target.to_string(),
            (_, Some(whole)) => whole.to_string(),
            _ => format!("word/{target}"),
        };
        let kind = attr(r, "Type").unwrap_or_default().rsplit('/').next();
        let kind = kind.unwrap_or_default().to_string();
        (
            attr(r, "Id").unwrap_or_default().to_string(),
            Rel { kind, target },
        )
    })
    .collect()
}

impl Reader<'_> {
    /// The first thing `of` finds in a style or the ones it is based on.
    fn style<T>(&self, id: &str, of: impl Fn(&Style) -> Option<T>) -> Option<T> {
        let mut id = id;
        for _ in 0..20 {
            let s = self.styles.get(id)?;
            if let Some(found) = of(s) {
                return Some(found);
            }
            id = &s.based_on;
        }
        None
    }

    /// The parts of a body or table cell, one after another.
    fn blocks(&mut self, node: Node) {
        for c in node.children().filter(Node::is_element) {
            match c.tag_name().name() {
                "p" => self.paragraph(c),
                "tbl" => self.table(c),
                "bookmarkStart" => self.waiting.extend(attr(c, "name").map(str::to_string)),
                // A table of contents: the note's own headings do that.
                "sdt" if is_contents(c) => {}
                "sdt" => {
                    if let Some(content) = child(c, "sdtContent") {
                        self.blocks(content);
                    }
                }
                "AlternateContent" => {
                    if let Some(first) = c.children().find(Node::is_element) {
                        self.blocks(first);
                    }
                }
                "ins" | "moveTo" | "customXml" | "smartTag" => self.blocks(c),
                _ => {}
            }
        }
    }

    fn paragraph(&mut self, p: Node) {
        let props = child(p, "pPr");
        let style = props
            .and_then(|p| val(p, "pStyle"))
            .unwrap_or_default()
            .to_string();
        let name = self.style(&style, |s| Some(s.name.clone())).unwrap_or_default();
        if name.starts_with("toc ") || name == "toc heading" {
            return;
        }
        let mut line = Line::default();
        self.inline(p, &Look::default(), &mut line);
        let mut marks = std::mem::take(&mut self.waiting);
        marks.append(&mut line.marks);
        let boxed = std::mem::take(&mut line.boxes);

        let kind = self.kind(props, &style, &name);
        let text = match kind {
            Kind::Heading(_) => line.plain().split_whitespace().collect::<Vec<_>>().join(" "),
            Kind::Code => line.runs.iter().map(|(_, t)| t.as_str()).collect(),
            _ => line.markdown(),
        };
        if text.trim().is_empty() && kind != Kind::Code {
            self.waiting = marks;
        } else {
            self.blocks.push(Block { kind, text, marks });
        }
        // A text box's words follow the paragraph it is anchored to.
        self.blocks.extend(boxed);
    }

    fn kind(&self, props: Option<Node>, style: &str, name: &str) -> Kind {
        let outline = props
            .and_then(|p| val(p, "outlineLvl"))
            .and_then(|l| l.parse().ok())
            .or_else(|| self.style(style, |s| s.outline));
        // Built-in headings go by their name: some programs leave the outline level out.
        let named = self.style(style, |s| {
            s.name.strip_prefix("heading ")?.trim().parse::<u8>().ok()
        });
        if name == "title" {
            return Kind::Heading(0);
        }
        if let Some(level) = named.or(outline.filter(|l| *l < 9).map(|l| l + 1)) {
            return Kind::Heading(level.clamp(1, 6) as usize);
        }
        let list = props
            .and_then(list_of)
            .or_else(|| self.style(style, |s| s.list.clone()));
        if let Some((id, level)) = list.filter(|(id, _)| id != "0" && !id.is_empty()) {
            let list = id.parse().unwrap_or(0);
            let marker = self.lists.get(&(id, level)).copied();
            // `List Bullet 2` is a level down, and its list doesn't say so.
            let down = name
                .strip_prefix("list ")
                .and_then(|n| n.rsplit(' ').next()?.parse().ok());
            let level = level.max(down.unwrap_or(1).clamp(1, 9) - 1);
            let marker = marker.unwrap_or(Marker::Bullet);
            return Kind::Item { level, marker, list };
        }
        match name {
            "quote" | "intense quote" | "block text" => Kind::Quote,
            "source code" | "html preformatted" | "code" => Kind::Code,
            _ => Kind::Text,
        }
    }

    fn table(&mut self, t: Node) {
        let mut rows = Vec::new();
        let mut marks = std::mem::take(&mut self.waiting);
        for row in t.children().filter(|n| n.tag_name().name() == "tr") {
            let mut cells = Vec::new();
            for cell in row.children().filter(|n| n.tag_name().name() == "tc") {
                let held = std::mem::take(&mut self.blocks);
                self.blocks(cell);
                let inside = std::mem::replace(&mut self.blocks, held);
                let lines: Vec<String> = inside
                    .into_iter()
                    .map(|b| {
                        marks.extend(b.marks);
                        match b.kind {
                            Kind::Item { .. } => format!("• {}", b.text),
                            // A table can't hold a table: its rows as lines.
                            Kind::Table => (b.text.lines())
                                .filter(|l| !l.starts_with("| ---"))
                                .map(|l| l.trim_matches(['|', ' ']).replace(" | ", ", "))
                                .collect::<Vec<_>>()
                                .join("\n"),
                            _ => b.text,
                        }
                    })
                    .collect();
                cells.push(lines.join("\n"));
                let span = child(cell, "tcPr").and_then(|p| val(p, "gridSpan"));
                let span: usize = span.and_then(|s| s.parse().ok()).unwrap_or(1);
                cells.extend(vec![String::new(); span.clamp(1, 64) - 1]);
            }
            rows.push(cells);
        }
        // One cell is a box around text, not a table.
        let text = match rows.as_slice() {
            [row] if row.len() == 1 => {
                let text = row[0].clone();
                if !text.trim().is_empty() {
                    let kind = Kind::Quote;
                    self.blocks.push(Block { kind, text, marks });
                }
                return;
            }
            rows if rows.iter().flatten().all(|c| c.trim().is_empty()) => return,
            rows => table(rows),
        };
        let kind = Kind::Table;
        self.blocks.push(Block { kind, text, marks });
    }

    /// The words under `node`, added to `line`.
    fn inline(&mut self, node: Node, look: &Look, line: &mut Line) {
        for c in node.children().filter(Node::is_element) {
            match c.tag_name().name() {
                "r" => self.run(c, look, line),
                "hyperlink" => {
                    let to = attr(c, "id")
                        .and_then(|id| self.rels.get(id))
                        .map(|r| r.target.clone());
                    let place = attr(c, "anchor");
                    let link = match (to, place) {
                        (Some(to), Some(a)) if !to.contains('#') => Some(format!("{to}#{a}")),
                        (Some(to), _) => Some(to),
                        (None, Some(a)) => Some(format!("{ANCHOR}{a}")),
                        (None, None) => None,
                    };
                    let look = Look {
                        link: link.or(look.link.clone()),
                        ..look.clone()
                    };
                    self.inline(c, &look, line);
                }
                "bookmarkStart" => line.marks.extend(attr(c, "name").map(str::to_string)),
                "fldSimple" => {
                    let link = field_link(attr(c, "instr").unwrap_or_default());
                    let look = Look {
                        link: link.or(look.link.clone()),
                        ..look.clone()
                    };
                    self.inline(c, &look, line);
                }
                "sdt" => {
                    if let Some(content) = child(c, "sdtContent") {
                        self.inline(content, look, line);
                    }
                }
                "AlternateContent" => {
                    if let Some(first) = c.children().find(Node::is_element) {
                        self.inline(first, look, line);
                    }
                }
                // Word's own equations: their letters and numbers in order.
                "t" => line.push(look, c.text().unwrap_or_default()),
                "ins" | "moveTo" | "smartTag" | "customXml" | "dir" | "bdo" => self.inline(c, look, line),
                "oMath" | "oMathPara" => {
                    let words: String = c
                        .descendants()
                        .filter(|n| n.is_element() && n.tag_name().name() == "t")
                        .filter_map(|n| n.text())
                        .collect();
                    line.push(look, &words);
                }
                // Deleted and moved-away words, and what holds no words.
                _ => {}
            }
        }
    }

    fn run(&mut self, r: Node, look: &Look, line: &mut Line) {
        let mut look = look.clone();
        if let Some(p) = child(r, "rPr") {
            // Hidden text isn't on the page.
            if on(p, "vanish") == Some(true) {
                return;
            }
            let style = val(p, "rStyle").unwrap_or_default();
            let (b, i) = self
                .styles
                .get(style)
                .map_or((false, false), |s| (s.bold, s.italic));
            look.bold = on(p, "b").unwrap_or(look.bold || b);
            look.italic = on(p, "i").unwrap_or(look.italic || i);
            look.code |= matches!(
                self.styles.get(style).map(|s| s.name.as_str()),
                Some("html code" | "verbatim char" | "source code")
            );
            look.strike = on(p, "strike").or(on(p, "dstrike")).unwrap_or(look.strike);
        }
        self.run_parts(r, &look, line);
    }

    fn run_parts(&mut self, r: Node, look: &Look, line: &mut Line) {
        for c in r.children().filter(Node::is_element) {
            match c.tag_name().name() {
                "fldChar" => line.field(attr(c, "fldCharType").unwrap_or_default()),
                "instrText" => {
                    if let Some(f) = line.fields.last_mut() {
                        f.code.push_str(c.text().unwrap_or_default());
                    }
                }
                "t" => line.push(look, c.text().unwrap_or_default()),
                "tab" | "ptab" => line.push(look, " "),
                "br" if matches!(attr(c, "type"), Some("page" | "column")) => {}
                "br" | "cr" => line.push(look, "\n"),
                "noBreakHyphen" => line.push(look, "-"),
                "footnoteReference" => self.note("footnote", c, line),
                "endnoteReference" => self.note("endnote", c, line),
                "AlternateContent" => {
                    // The same thing said two ways: the first is the newer.
                    if let Some(first) = c.children().find(Node::is_element) {
                        self.run_parts(first, look, line);
                    }
                }
                "drawing" | "pict" | "object" => self.drawing(c, line),
                _ => {}
            }
        }
    }

    fn note(&mut self, kind: &'static str, at: Node, line: &mut Line) {
        if let Some(id) = attr(at, "id") {
            self.notes.push((kind, id.to_string()));
            line.raw(format!("[^{}]", self.notes.len()));
        }
    }

    /// A drawing's picture, and the words of a text box.
    fn drawing(&mut self, d: Node, line: &mut Line) {
        let alt = d
            .descendants()
            .find(|n| n.tag_name().name() == "docPr")
            .and_then(|n| attr(n, "descr"))
            .unwrap_or_default()
            .to_string();
        let pictures: Vec<&str> = d
            .descendants()
            .filter_map(|n| match n.tag_name().name() {
                "blip" => attr(n, "embed").or(attr(n, "link")),
                "imagedata" => attr(n, "id"),
                _ => None,
            })
            .collect();
        for id in pictures {
            let Some(target) = self.rels.get(id).map(|r| r.target.clone()) else {
                continue;
            };
            if target.starts_with("http://") || target.starts_with("https://") {
                line.raw(format!("![{}]({target})", alt_text(&alt)));
            } else if let Some(name) = self.picture(&target) {
                // Word's own drawing formats (EMF, WMF) show nowhere else: Lorewright says so.
                line.raw(if can_keep(&name) {
                    format!("![[{name}]]")
                } else {
                    String::new()
                });
            }
        }
        let held = std::mem::take(&mut self.blocks);
        for b in d.descendants().filter(|n| n.tag_name().name() == "txbxContent") {
            // One inside another is read with it.
            if !b
                .ancestors()
                .skip(1)
                .any(|a| a.tag_name().name() == "txbxContent")
            {
                self.blocks(b);
            }
        }
        line.boxes.append(&mut std::mem::replace(&mut self.blocks, held));
    }

    /// The name a picture in the document gets in the vault.
    fn picture(&mut self, path: &str) -> Option<String> {
        if let Some(name) = self.shown.get(path) {
            return Some(name.clone());
        }
        if !self.parts.has(path) {
            return None;
        }
        let file = path.rsplit('/').next().unwrap_or(path);
        // Word calls every document's pictures image1, image2...
        let name = format!("{} {file}", clean_name(self.name));
        let from = format!("{}{path}", self.inside);
        self.pictures.push(Picture::new(from, name.clone()));
        self.shown.insert(path.to_string(), name.clone());
        Some(name)
    }

    /// The footnotes the text points at, as Markdown.
    fn footnotes(&mut self) -> Vec<String> {
        let mut out = Vec::new();
        let mut i = 0;
        // A footnote may point at another.
        while i < self.notes.len() && i < 10_000 {
            let (kind, id) = self.notes[i].clone();
            i += 1;
            let path = part_of(&self.rels, &format!("{kind}s"));
            let words = text_of(self.parts, &path).and_then(|xml| {
                let doc = Document::parse(&xml).ok()?;
                let found = (doc.root_element().children())
                    .find(|n| n.tag_name().name() == kind && attr(*n, "id") == Some(&id))?;
                let held = std::mem::take(&mut self.blocks);
                self.blocks(found);
                let blocks = std::mem::replace(&mut self.blocks, held);
                let words: Vec<String> = blocks.into_iter().map(|b| b.text).collect();
                Some(words.join(" ").replace('\n', " "))
            });
            out.push(format!("[^{i}]: {}", words.unwrap_or_default().trim()));
        }
        out
    }
}

/// Whether a content control is a table of contents.
fn is_contents(sdt: Node) -> bool {
    child(sdt, "sdtPr")
        .and_then(|p| child(p, "docPartObj"))
        .and_then(|o| val(o, "docPartGallery"))
        .is_some_and(|g| g == "Table of Contents")
}

/// Where a `HYPERLINK "https://..."` or `HYPERLINK \l "bookmark"` field leads.
fn field_link(code: &str) -> Option<String> {
    let rest = code.trim().strip_prefix("HYPERLINK")?;
    let quoted: Vec<&str> = rest.split('"').skip(1).step_by(2).collect();
    let first = quoted.first().filter(|q| !q.is_empty())?;
    if rest.trim_start().starts_with("\\l") {
        return Some(format!("{ANCHOR}{first}"));
    }
    Some(first.to_string())
}

fn alt_text(alt: &str) -> String {
    alt.replace(['[', ']', '|', '\n', '\r'], " ").trim().to_string()
}

/// A field as it is read: its code, then the words it shows.
#[derive(Default)]
struct Field {
    code: String,
    showing: bool,
}

/// A paragraph's words as they are read.
#[derive(Default)]
struct Line {
    /// Words, and how they look. A look of None is Markdown already.
    runs: Vec<(Option<Look>, String)>,
    fields: Vec<Field>,
    marks: Vec<String>,
    boxes: Vec<Block>,
}

impl Line {
    fn field(&mut self, what: &str) {
        match what {
            "begin" => self.fields.push(Field::default()),
            "separate" => {
                if let Some(f) = self.fields.last_mut() {
                    f.showing = true;
                }
            }
            "end" => {
                self.fields.pop();
            }
            _ => {}
        }
    }

    fn push(&mut self, look: &Look, text: &str) {
        if text.is_empty() || self.fields.iter().any(|f| !f.showing) {
            return;
        }
        let mut look = look.clone();
        if look.link.is_none() {
            look.link = self.fields.iter().rev().find_map(|f| field_link(&f.code));
        }
        // Word cuts a sentence into many runs that look alike.
        match self.runs.last_mut() {
            Some((Some(l), t)) if *l == look => t.push_str(text),
            _ => self.runs.push((Some(look), text.to_string())),
        }
    }

    fn raw(&mut self, text: String) {
        self.runs.push((None, text));
    }

    /// The words alone, as a heading has them.
    fn plain(&self) -> String {
        let words = self.runs.iter().map(|(look, t)| match look {
            Some(_) => escape(t),
            None if t.starts_with('!') => String::new(),
            None => t.clone(),
        });
        words.collect()
    }

    fn markdown(&self) -> String {
        let mut out = String::new();
        let mut i = 0;
        while i < self.runs.len() {
            let (look, text) = &self.runs[i];
            let Some(look) = look else {
                out.push_str(text);
                i += 1;
                continue;
            };
            let Some(link) = &look.link else {
                out.push_str(&dress(look, text));
                i += 1;
                continue;
            };
            // A link's words may look several ways.
            let mut words = String::new();
            while let Some((l, t)) = self.runs.get(i) {
                match l {
                    Some(l) if l.link.as_ref() == Some(link) => words.push_str(&dress(l, t)),
                    _ => break,
                }
                i += 1;
            }
            out.push_str(&link_to(link, &words));
        }
        escape_starts(out.trim())
    }
}

fn link_to(link: &str, words: &str) -> String {
    if link.starts_with(ANCHOR) {
        let shown = words.replace(['[', ']', '|', '\n'], " ");
        return mark(&shown, &format!("[[{link}|"), "]]");
    }
    if words.trim() == link {
        return mark(words, "<", ">");
    }
    let to = link.replace(' ', "%20").replace('(', "%28").replace(')', "%29");
    mark(&words.replace('\n', " "), "[", &format!("]({to})"))
}

/// Words with their bold, italic and strike marks, each line by itself.
fn dress(look: &Look, text: &str) -> String {
    if look.link.as_deref() == Some(text.trim()) {
        return text.to_string();
    }
    let lines = text.split('\n').map(|t| {
        let mut t = match look.code {
            true => mark(t, "`", "`"),
            false => escape(t),
        };
        if look.strike {
            t = mark(&t, "~~", "~~");
        }
        if look.italic {
            t = mark(&t, "*", "*");
        }
        if look.bold {
            t = mark(&t, "**", "**");
        }
        t
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// Blocks as Markdown.
fn render(blocks: &[Block]) -> String {
    let mut out = String::new();
    // How far each list has counted: Word goes on counting past what stands between two items.
    let mut counts: BTreeMap<(u32, usize), usize> = BTreeMap::new();
    // How deep the next item may go: a level skipped would read as code.
    let mut deepest = 0;
    let mut before: Option<Kind> = None;
    for b in blocks {
        let (is_item, was_item) = (
            matches!(b.kind, Kind::Item { .. }),
            matches!(before, Some(Kind::Item { .. })),
        );
        let code_goes_on = b.kind == Kind::Code && before == Some(Kind::Code);
        if code_goes_on {
            out.truncate(out.len() - "```".len());
        } else if !out.is_empty() {
            out.push_str(if is_item && was_item { "\n" } else { "\n\n" });
        }
        if !is_item {
            deepest = 0;
        }
        match b.kind {
            Kind::Heading(level) => out.push_str(&format!("{} {}", "#".repeat(level.max(1)), b.text)),
            Kind::Item {
                marker: Marker::Bare, ..
            } if !was_item => {
                out.push_str(&b.text);
                before = Some(Kind::Text);
                continue;
            }
            Kind::Item {
                marker: Marker::Bare, ..
            } => {
                let indent = "    ".repeat(deepest);
                out.push_str(&format!(
                    "\n{indent}{}",
                    b.text.replace('\n', &format!("\n{indent}"))
                ));
            }
            Kind::Item { level, marker, list } => {
                counts.retain(|(l, deep), _| *l != list || *deep <= level);
                let count = counts.entry((list, level)).or_default();
                *count += 1;
                let marker = match marker {
                    Marker::Number => format!("{count}."),
                    _ => "-".into(),
                };
                let level = level.min(deepest);
                deepest = level + 1;
                let indent = "    ".repeat(level);
                let text = match b.text.chars().next() {
                    Some(c @ '☐') => format!("[ ] {}", b.text[c.len_utf8()..].trim_start()),
                    Some(c @ ('☒' | '☑')) => format!("[x] {}", b.text[c.len_utf8()..].trim_start()),
                    _ => b.text.clone(),
                };
                let text = text.replace('\n', &format!("\n{indent}    "));
                out.push_str(&format!("{indent}{marker} {text}"));
            }
            Kind::Quote => {
                let quoted: Vec<String> = b.text.lines().map(|l| format!("> {l}")).collect();
                out.push_str(&quoted.join("\n"));
            }
            Kind::Code if code_goes_on => out.push_str(&format!("{}\n```", b.text)),
            Kind::Code => out.push_str(&format!("```\n{}\n```", b.text)),
            Kind::Table | Kind::Text => out.push_str(&b.text),
        }
        before = Some(b.kind);
    }
    out
}

/// The part of a document of this kind (`styles`), as its links list it.
fn part_of(rels: &HashMap<String, Rel>, kind: &str) -> String {
    let listed = rels.values().find(|r| r.kind == kind);
    listed.map_or_else(|| format!("word/{kind}.xml"), |r| r.target.clone())
}

/// Where a document's text is. Word names it `word/document.xml`; some of its versions don't.
fn main_part(parts: &Source) -> String {
    let listed = text_of(parts, "[Content_Types].xml").and_then(|xml| {
        let doc = Document::parse(&xml).ok()?;
        let main = doc.root_element().children().find(|n| {
            attr(*n, "ContentType").is_some_and(|t| t.ends_with(".main+xml") && t.contains("word"))
        })?;
        Some(attr(main, "PartName")?.trim_start_matches('/').to_string())
    });
    listed.unwrap_or_else(|| "word/document.xml".into())
}

/// A document's notes, each with the document and headings it was under, outermost first. `split`
/// is the deepest heading that starts a note of its own (0 for none).
fn read_document(
    parts: &Source,
    inside: &str,
    name: &str,
    split: usize,
    names: &mut Names,
) -> Result<Vec<(Imported, Vec<String>)>, String> {
    let main = main_part(parts);
    let xml = text_of(parts, &main).ok_or("it isn't a Word document")?;
    let doc = Document::parse(&xml).map_err(|e| format!("its text can't be read: {e}"))?;
    let body = child(doc.root_element(), "body").ok_or("it has no text")?;
    let (dir, file) = main.rsplit_once('/').unwrap_or(("", &main));
    let rels = read_rels(&text_of(parts, &format!("{dir}/_rels/{file}.rels")).unwrap_or_default());
    let part = |kind: &str| text_of(parts, &part_of(&rels, kind)).unwrap_or_default();
    let mut reader = Reader {
        styles: read_styles(&part("styles")),
        lists: read_numbering(&part("numbering")),
        rels,
        parts,
        inside,
        name,
        pictures: Vec::new(),
        shown: HashMap::new(),
        blocks: Vec::new(),
        waiting: Vec::new(),
        notes: Vec::new(),
    };
    reader.blocks(body);
    let footnotes = reader.footnotes();
    let mut blocks = std::mem::take(&mut reader.blocks);
    // The file's name is the note's: the same words again as a title say nothing.
    let title = |b: &Block| b.kind == Kind::Heading(0) || (split == 0 && b.kind == Kind::Heading(1));
    if blocks
        .first()
        .is_some_and(|b| title(b) && clean_name(&b.text).eq_ignore_ascii_case(&clean_name(name)))
    {
        let marks = blocks.remove(0).marks;
        if let Some(first) = blocks.first_mut() {
            first.marks.extend(marks);
        }
    }

    // Cut at the headings.
    let mut cuts: Vec<(Trail, Vec<Block>)> = vec![(Vec::new(), Vec::new())];
    for b in blocks {
        match b.kind {
            Kind::Heading(level) if level > 0 && level <= split => {
                let mut trail = cuts.last().map(|c| c.0.clone()).unwrap_or_default();
                trail.retain(|(l, _)| *l < level);
                trail.push((level, b.text.clone()));
                cuts.push((trail, vec![b]));
            }
            _ => {
                if let Some(c) = cuts.last_mut() {
                    c.1.push(b);
                }
            }
        }
    }
    // A heading with nothing of its own but headings under it is their folder.
    let kept: Vec<bool> = (0..cuts.len())
        .map(|i| {
            let (trail, blocks) = &cuts[i];
            let own = blocks.len() > usize::from(!trail.is_empty());
            let next = cuts.get(i + 1).map_or(0, |c| c.0.len());
            own || (!trail.is_empty() && next <= trail.len()) || cuts.len() == 1
        })
        .collect();

    let mut places: HashMap<String, String> = HashMap::new();
    let mut pieces = Vec::new();
    for ((trail, blocks), kept) in cuts.iter().zip(kept) {
        if !kept {
            continue;
        }
        let parents: Vec<String> = trail.iter().rev().skip(1).rev().map(|t| unescape(&t.1)).collect();
        let above = parents.last().map_or(name, String::as_str);
        let named = match trail.last() {
            Some((_, heading)) => names.take(&unescape(heading), Some(above)),
            None => names.take(name, None),
        };
        let mut heading = None;
        for (i, b) in blocks.iter().enumerate() {
            let own = i == 0 && !trail.is_empty();
            if !own && matches!(b.kind, Kind::Heading(_)) {
                heading = Some(link_words(&unescape(&b.text)));
            }
            for m in &b.marks {
                let to = match &heading {
                    Some(h) if !h.is_empty() => format!("{named}#{h}"),
                    _ => named.clone(),
                };
                places.insert(m.clone(), to);
            }
        }
        let own = usize::from(!trail.is_empty());
        let mut body = render(&blocks[own..]);
        let mine: Vec<&str> = footnotes
            .iter()
            .filter(|f| f.split_once(':').is_some_and(|(mark, _)| body.contains(mark)))
            .map(String::as_str)
            .collect();
        if !mine.is_empty() {
            body.push_str("\n\n");
            body.push_str(&mine.join("\n"));
        }
        let mut folders = Vec::new();
        if !trail.is_empty() {
            folders.push(name.to_string());
            folders.extend(parents);
        }
        let mut note = Imported::new(named);
        note.body = body;
        pieces.push((note, folders));
    }
    for (note, _) in &mut pieces {
        note.body = settle(&note.body, &places);
        let shown = |p: &&Picture| note.body.contains(&format!("![[{}]]", p.name));
        note.pictures = reader.pictures.iter().filter(shown).cloned().collect();
    }
    // One that can't be shown goes with the first note, so that the import says it was left out.
    if let Some((first, _)) = pieces.first_mut() {
        let lost = reader.pictures.into_iter().filter(|p| !can_keep(&p.name));
        first.pictures.extend(lost);
    }
    Ok(pieces)
}

fn unescape(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        out.extend(if c == '\\' { chars.next() } else { Some(c) });
    }
    out
}

/// A heading's words as a link to it has them.
fn link_words(heading: &str) -> String {
    heading
        .replace(['[', ']', '|', '#', '^', '\\'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Point the links to bookmarks at the notes and headings they turned out to be in.
fn settle(body: &str, places: &HashMap<String, String>) -> String {
    let open = format!("[[{ANCHOR}");
    let mut out = String::new();
    let mut rest = body;
    while let Some(at) = rest.find(&open) {
        out.push_str(&rest[..at]);
        rest = &rest[at + open.len()..];
        let Some((link, after)) = rest.split_once("]]") else {
            break;
        };
        let (place, shown) = link.split_once('|').unwrap_or((link, ""));
        let (place, bar) = match place.strip_suffix('\\') {
            Some(p) => (p, "\\|"),
            None => (place, "|"),
        };
        match places.get(place) {
            Some(to) if to == shown => out.push_str(&format!("[[{to}]]")),
            Some(to) => out.push_str(&format!("[[{to}{bar}{shown}]]")),
            // A bookmark that isn't there: the words stay.
            None => out.push_str(shown),
        }
        rest = after;
    }
    out + rest
}
