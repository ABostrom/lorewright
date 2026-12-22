//! The `notion` importer: a "Markdown & CSV" export from Notion. Each page is a `.md` file whose
//! name ends in the page's id, pages under it are in a folder of the same name, and a database is a
//! `.csv` beside a folder of its rows. A row's properties are lines under its title.

use std::collections::{BTreeMap, HashMap};

use lorewright_core::note::code_pieces;
use lorewright_plugin::{ImportCx, Imported, Picture};
use lorewright_source::Source;

use crate::common::{
    Names, add_field, callout, can_keep, clean_name, folder, is_list, key, known, tag, traits, wikilink,
};

pub fn import_notion(cx: &ImportCx) -> Result<Vec<Imported>, String> {
    known(cx.options, &["trait"])?;
    let source = Source::open(cx.source)?;
    read_export(cx, &source).map_err(|why| format!("{}: {why}", cx.source.display()))
}

/// Where each of the export's files is in the source. Notion's download is a zip of zips.
fn files(source: &Source) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for name in source.names() {
        let file = name.rsplit('/').next().unwrap_or(name);
        if file.starts_with("Export") && file.ends_with(".zip") {
            let inner = files(&source.within(name)?)?;
            out.extend(inner.into_iter().map(|f| format!("{name}!{f}")));
        } else {
            out.push(name.to_string());
        }
    }
    Ok(out)
}

struct Page {
    /// The folders it is in, as the export names them.
    dirs: Vec<String>,
    /// Its path without `.md`, which its own folder shares.
    stem: String,
    id: Option<String>,
    title: String,
    text: String,
    /// For a row with no page of its own: its columns.
    row: Option<Vec<(String, String)>>,
}

struct Database {
    title: String,
    head: Vec<String>,
    rows: Vec<Vec<String>>,
}

/// The id Notion ends a name with (`Aldric Vey 152bb52ee2b58053ad50ffb72303b147`), and the name.
fn split_id(name: &str) -> (&str, Option<&str>) {
    let Some(cut) = name.len().checked_sub(32).filter(|c| name.is_char_boundary(*c)) else {
        return (name, None);
    };
    let (before, id) = name.split_at(cut);
    let is_id = id
        .bytes()
        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    if !is_id || !(before.is_empty() || before.ends_with([' ', '-'])) {
        return (name, None);
    }
    (before.trim_end_matches([' ', '-']), Some(id))
}

/// The page id in an address (`https://www.notion.so/Aldric-Vey-152b...?pvs=4`).
fn id_in(address: &str) -> Option<String> {
    let last = address.split(['?', '#']).next()?.rsplit('/').next()?;
    let last = last
        .strip_suffix(".md")
        .or(last.strip_suffix(".csv"))
        .unwrap_or(last);
    split_id(last.trim_end_matches("_all")).1.map(str::to_string)
}

/// `%20` and the like read.
fn decode(path: &str) -> String {
    let bytes = path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%')
            .then(|| path.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(bytes[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Where `to`, written in a page in `dirs`, leads.
fn resolve(dirs: &[String], to: &str) -> String {
    let mut at: Vec<&str> = dirs.iter().map(String::as_str).collect();
    for part in to.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                at.pop();
            }
            p => at.push(p),
        }
    }
    at.join("/")
}

/// A CSV file's rows.
fn read_csv(text: &str) -> Vec<Vec<String>> {
    let mut rows = vec![vec![String::new()]];
    let mut quoted = false;
    let mut chars = text.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = chars.next() {
        let Some(cell) = rows.last_mut().and_then(|r| r.last_mut()) else {
            break;
        };
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                cell.push('"');
            }
            '"' => quoted = !quoted,
            ',' if !quoted => {
                if let Some(r) = rows.last_mut() {
                    r.push(String::new());
                }
            }
            '\r' if !quoted => {}
            '\n' if !quoted => rows.push(vec![String::new()]),
            c => cell.push(c),
        }
    }
    rows.retain(|r| r.iter().any(|c| !c.trim().is_empty()));
    rows
}

/// The text's title line, if it starts with one, and the rest.
fn split_title(text: &str) -> (Option<&str>, &str) {
    let text = text.trim_start_matches(['\u{feff}', '\n']);
    let (first, rest) = text.split_once('\n').unwrap_or((text, ""));
    match first.strip_prefix('#') {
        Some(t) if t.is_empty() || t.starts_with(' ') => (Some(t.trim()), rest),
        _ => (None, text),
    }
}

fn read_export(cx: &ImportCx, source: &Source) -> Result<Vec<Imported>, String> {
    let files = files(source)?;
    // Notion wraps the export in a folder named after its id.
    let paths: Vec<Vec<&str>> = files
        .iter()
        .map(|p| {
            let parts = p.rsplit('!').next().unwrap_or(p).split('/');
            parts
                .skip_while(|d| d.starts_with("Export-") || d.starts_with("ExportBlock-"))
                .collect()
        })
        .collect();
    let ends = |i: usize, ext: &str| paths[i].last().is_some_and(|n| n.to_lowercase().ends_with(ext));

    let mut databases: BTreeMap<String, Database> = BTreeMap::new();
    for i in (0..files.len()).filter(|i| ends(*i, ".csv")) {
        let path = paths[i].join("/");
        let stem = &path[..path.len() - ".csv".len()];
        // `_all` has every column; the other only those the view shows.
        let (stem, all) = match stem.strip_suffix("_all") {
            Some(s) => (s, true),
            None => (stem, false),
        };
        if !all && databases.contains_key(stem) {
            continue;
        }
        let mut rows = read_csv(&source.text(&files[i])?);
        if rows.is_empty() {
            continue;
        }
        let head = rows.remove(0).iter().map(|h| h.trim().to_string()).collect();
        let title = split_id(stem.rsplit('/').next().unwrap_or(stem)).0.to_string();
        databases.insert(stem.to_string(), Database { title, head, rows });
    }

    let mut pages: Vec<Page> = Vec::new();
    for i in (0..files.len()).filter(|i| ends(*i, ".md")) {
        let path = paths[i].join("/");
        let stem = path[..path.len() - ".md".len()].to_string();
        let mut dirs: Vec<String> = paths[i].iter().map(|d| d.to_string()).collect();
        let file = dirs.pop().unwrap_or_default();
        let (named, id) = split_id(&file[..file.len() - ".md".len()]);
        let text = source.text(&files[i])?;
        // The file's name is cut short and has letters taken out; the title is whole.
        let (title, rest) = split_title(&text);
        let title = title.filter(|t| !t.is_empty()).unwrap_or(named).to_string();
        let (id, text) = (id.map(str::to_string), rest.to_string());
        pages.push(Page {
            dirs,
            stem,
            id,
            title,
            text,
            row: None,
        });
    }
    if pages.is_empty() && databases.is_empty() {
        let html = (0..files.len()).any(|i| ends(i, ".html"));
        return Err(if html {
            "this is Notion's HTML export: export again and choose Markdown & CSV".into()
        } else {
            "there are no Notion pages in it (in Notion: Export, then Markdown & CSV)".into()
        });
    }

    // Newer exports leave the id off a folder's name.
    let bare = |path: &str| {
        let parts: Vec<&str> = path.split('/').map(|p| split_id(p).0).collect();
        parts.join("/")
    };
    let mut by_folder: HashMap<String, &Database> = HashMap::new();
    for (stem, db) in &databases {
        by_folder.entry(bare(stem)).or_insert(db);
    }
    for (stem, db) in &databases {
        by_folder.insert(stem.clone(), db);
    }

    // Rows nobody opened may have no page: they are in the CSV alone.
    for (stem, db) in &databases {
        let plain = bare(stem);
        let mut have: HashMap<String, usize> = HashMap::new();
        for p in &pages {
            let dir = p.dirs.join("/");
            if dir == *stem || dir == plain {
                *have.entry(p.title.trim().to_lowercase()).or_default() += 1;
            }
        }
        for row in &db.rows {
            let title = row.first().map(|t| t.trim()).unwrap_or_default();
            match have.get_mut(&title.to_lowercase()) {
                Some(n) if *n > 0 => *n -= 1,
                _ if title.is_empty() => {}
                _ => pages.push(Page {
                    dirs: stem.split('/').map(str::to_string).collect(),
                    stem: format!("{stem}/{title}"),
                    id: None,
                    title: title.to_string(),
                    text: String::new(),
                    row: Some(db.head.iter().cloned().zip(row.iter().cloned()).skip(1).collect()),
                }),
            }
        }
    }

    // What each folder is called: the page or database it belongs to.
    let mut called: HashMap<String, String> = HashMap::new();
    for (stem, db) in &by_folder {
        called.insert(stem.clone(), db.title.clone());
    }
    for p in &pages {
        called.entry(bare(&p.stem)).or_insert(p.title.clone());
        called.insert(p.stem.clone(), p.title.clone());
    }
    let above = |p: &Page| -> Vec<String> {
        (1..=p.dirs.len())
            .map(|n| {
                let name = || split_id(&p.dirs[n - 1]).0.to_string();
                called.get(&p.dirs[..n].join("/")).cloned().unwrap_or_else(name)
            })
            .collect()
    };

    pages.sort_by(|a, b| (a.dirs.len(), &a.stem).cmp(&(b.dirs.len(), &b.stem)));
    let mut names = Names::default();
    let mut book = Book::default();
    let mut named = Vec::new();
    for p in &pages {
        let up = above(p);
        let name = names.take(&p.title, up.last().map(String::as_str));
        if let Some(id) = &p.id {
            book.ids.insert(id.clone(), name.clone());
        }
        book.paths.insert(p.stem.clone(), name.clone());
        named.push((name, up));
    }
    let mut taken: HashMap<String, usize> = HashMap::new();
    for (i, path) in paths.iter().enumerate() {
        let Some(file) = path
            .last()
            .filter(|_| ![".md", ".csv", ".html"].iter().any(|x| ends(i, x)))
        else {
            continue;
        };
        // Files are found by name too, so two of a name need telling apart.
        let (stem, ext) = file.rsplit_once('.').unwrap_or((file, ""));
        let clean = clean_name(&decode(stem));
        let n = taken
            .entry(format!("{}.{ext}", clean.to_lowercase()))
            .or_default();
        *n += 1;
        let stem = if *n > 1 { format!("{clean} {n}") } else { clean };
        book.files
            .insert(path.join("/"), (files[i].clone(), format!("{stem}.{ext}")));
    }

    let mut out = Vec::new();
    for (p, (name, up)) in pages.iter().zip(named) {
        let mut note = Imported::new(name);
        note.traits = traits(cx, &up);
        note.folder = folder(&up);
        let db = by_folder.get(&p.dirs.join("/"));
        let (given, text) = match (&p.row, db) {
            (Some(row), _) => (row.clone(), ""),
            (None, Some(db)) => properties(&p.text, &db.head),
            (None, None) => (Vec::new(), p.text.as_str()),
        };
        for (label, value) in given {
            let value = value.trim();
            if value.is_empty() {
                continue;
            }
            let field = key(&label);
            let one_line = || value.split_whitespace().collect::<Vec<_>>().join(" ");
            let values = match book.pages_in(&p.dirs, value) {
                Some(links) => links,
                None if field == "tags" => value.split(',').map(tag).filter(|t| !t.is_empty()).collect(),
                None if field == "aliases" || is_list(cx, &note.traits, &field) => {
                    value.split(", ").map(|v| v.trim().to_string()).collect()
                }
                None => vec![one_line()],
            };
            add_field(&mut note.fields, field, values);
        }
        note.body = book.links(&p.dirs, &asides(text.trim()), &mut note.pictures);
        out.push(note);
    }
    Ok(out)
}

/// A row's properties, the lines under its title until a blank one, and the text after them. Only a
/// label its database has a column for starts one.
fn properties<'t>(text: &'t str, head: &[String]) -> (Vec<(String, String)>, &'t str) {
    let label = |line: &str| -> Option<(String, String)> {
        // The longest that fits: a column may have a colon in its name.
        let fits = head.iter().filter(|h| !h.is_empty());
        let fits = fits.filter_map(|h| Some((h, line.strip_prefix(h.as_str())?.strip_prefix(':')?)));
        let (h, value) = fits.max_by_key(|(h, _)| h.len())?;
        Some((h.clone(), value.trim().to_string()))
    };
    let text = text.trim_start_matches('\n');
    let mut out: Vec<(String, String)> = Vec::new();
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let said = line.trim_end();
        match (label(said), out.last_mut()) {
            _ if said.is_empty() => break,
            (Some(p), _) => out.push(p),
            (None, Some((_, value))) => value.push_str(&format!("\n{said}")),
            (None, None) => return (out, text),
        }
        at += line.len();
    }
    (out, &text[at..])
}

/// Notion's callouts, which it writes as `<aside>`, as callouts.
fn asides(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut inside: Option<(String, Vec<&str>)> = None;
    let mut fenced = false;
    for line in text.lines() {
        let said = line.trim();
        match &mut inside {
            None if !fenced && said == "<aside>" => {
                let indent = line[..line.len() - line.trim_start().len()].to_string();
                inside = Some((indent, Vec::new()));
            }
            Some((indent, lines)) if said == "</aside>" => {
                let call = callout("note", "", false, &lines.join("\n"));
                out.extend(call.lines().map(|l| format!("{indent}{l}")));
                inside = None;
            }
            Some((indent, lines)) => lines.push(line.strip_prefix(indent.as_str()).unwrap_or(line)),
            None => {
                if said.starts_with("```") {
                    fenced = !fenced;
                }
                out.push(line.to_string());
            }
        }
    }
    // One never closed stays as it was.
    if let Some((indent, lines)) = inside {
        out.push(format!("{indent}<aside>"));
        out.extend(lines.iter().map(|l| format!("{indent}{l}")));
    }
    out.join("\n")
}

/// What the export's pages and files are called now.
#[derive(Default)]
struct Book {
    ids: HashMap<String, String>,
    paths: HashMap<String, String>,
    files: HashMap<String, (String, String)>,
}

impl Book {
    /// The note an address leads to, from a page in `dirs`.
    fn page(&self, dirs: &[String], address: &str) -> Option<&String> {
        let ours = !address.contains("://") || address.contains("notion.");
        if !ours {
            return None;
        }
        let path = decode(address);
        if let Some(name) = id_in(&path).and_then(|id| self.ids.get(&id)) {
            return Some(name);
        }
        let path = path.split('#').next().unwrap_or(&path);
        self.paths.get(&resolve(dirs, path.strip_suffix(".md")?))
    }

    /// A relation's pages, `Aldric Vey (Characters/Aldric%20Vey%20152b....md), Mara (...)`, as
    /// links. None when the value is anything else.
    fn pages_in(&self, dirs: &[String], value: &str) -> Option<Vec<String>> {
        let mut out = Vec::new();
        let mut rest = value.trim();
        while !rest.is_empty() {
            let (end, page) = rest.match_indices(" (").find_map(|(open, _)| {
                rest[open..].match_indices(')').find_map(|(close, _)| {
                    let page = self.page(dirs, &rest[open + 2..open + close])?;
                    Some((open + close + 1, page))
                })
            })?;
            let link = format!("[[{page}]]");
            if !out.contains(&link) {
                out.push(link);
            }
            rest = rest[end..].trim_start_matches([',', ' ', '\n']);
        }
        (!out.is_empty()).then_some(out)
    }

    /// `text` with its links to the export's pages and files as `[[links]]`.
    fn links(&self, dirs: &[String], text: &str, pictures: &mut Vec<Picture>) -> String {
        let pieces = code_pieces(text).into_iter();
        pieces
            .map(|(piece, code)| match code {
                true => piece.to_string(),
                false => self.links_in(dirs, piece, pictures),
            })
            .collect()
    }

    fn links_in(&self, dirs: &[String], text: &str, pictures: &mut Vec<Picture>) -> String {
        let mut out = String::new();
        let mut done = 0;
        let mut from = 0;
        while let Some(mid) = text[from..].find("](").map(|i| from + i) {
            from = mid + 2;
            let (Some(open), Some(close)) = (opening(&text[done..mid]), closing(&text[mid + 2..])) else {
                continue;
            };
            let (open, close) = (done + open, mid + 2 + close);
            let (shown, to) = (&text[open + 1..mid], text[mid + 2..close].trim());
            let to = to.trim_start_matches('<').trim_end_matches('>');
            let embed = text[..open].ends_with('!') && open > done;
            let path = decode(to);
            let new = if let Some((from, name)) = self.files.get(&resolve(dirs, &path)) {
                if !pictures.iter().any(|p| p.from == *from) {
                    pictures.push(Picture::new(from.clone(), name.clone()));
                }
                Some(match (embed, can_keep(name)) {
                    (true, true) => format!("[[{name}]]"),
                    (false, true) => wikilink(name, shown),
                    // Lorewright says it left the file out; the note keeps the words.
                    (_, false) => shown.to_string(),
                })
            } else if embed {
                None
            } else if let Some(page) = self.page(dirs, to) {
                Some(wikilink(page, shown))
            } else if !to.contains("://") && path.ends_with(".csv") {
                // A database is its rows' folder here, so there is no note to link to.
                Some(shown.to_string())
            } else {
                None
            };
            if let Some(new) = new {
                let row = text[..open]
                    .rsplit('\n')
                    .next()
                    .is_some_and(|l| l.trim_start().starts_with('|'));
                out.push_str(&text[done..open]);
                out.push_str(&if row { new.replace('|', "\\|") } else { new });
                done = close + 1;
            }
            from = from.max(close + 1);
        }
        out + &text[done..]
    }
}

/// Where the `[` is that a link's words, ending at the end of `text`, start with.
fn opening(text: &str) -> Option<usize> {
    let mut deep = 0;
    for (i, c) in text.char_indices().rev() {
        match c {
            ']' => deep += 1,
            '[' if deep == 0 => return Some(i),
            '[' => deep -= 1,
            '\n' if text[..i].ends_with('\n') => return None,
            _ => {}
        }
    }
    None
}

/// Where the `)` is that ends a link's address at the start of `text`. Notion leaves the brackets
/// in a page's name as they are.
fn closing(text: &str) -> Option<usize> {
    let mut deep = 0;
    for (i, c) in text.char_indices() {
        match c {
            '\n' => return None,
            '(' => deep += 1,
            ')' if deep == 0 => return Some(i),
            ')' => deep -= 1,
            _ => {}
        }
    }
    None
}
