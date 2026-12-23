//! What Dataview knows of a page: its fields (frontmatter and `key:: value`), its tasks, and the
//! facts under `file`.

use std::cell::OnceCell;
use std::rc::Rc;
use std::sync::LazyLock;

use lorewright_core::note::{Note, code_pieces, headings, links, wikilinks_whole};
use lorewright_core::vault::{Target, Vault};
use regex::Regex;

use crate::value::{Date, Dur, Link, Row, Value};

static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)%%.*?%%").unwrap());
/// A list item: what is before its text, the box if it is a task, the text.
static ITEM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([\s>]*)(?:[-*+]|\d+[.)])\s+(?:\[(.)\]\s+)?(.*)$").unwrap());
/// A line that is one field: `Rank:: Captain`, `**Rank**:: Captain`, `- Rank:: Captain`.
static FIELD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[\s>]*(?:(?:[-*+]|\d+[.)])\s+)?([\p{Alphabetic}\p{So}_*][^:\[\]()`|]*?)::(?:\s+(.*))?$")
        .unwrap()
});
static DAY_IN_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d{4}-\d{2}-\d{2}").unwrap());

#[derive(Debug, Clone)]
pub struct Task {
    pub note: usize,
    pub line: usize,
    /// What is in the box; none for a plain list item.
    pub status: Option<char>,
    pub text: String,
    pub section: Option<String>,
    pub fields: Vec<(String, Value)>,
    pub children: Vec<Rc<Task>>,
    indent: usize,
}

impl Task {
    fn done(&self) -> bool {
        matches!(self.status, Some('x' | 'X'))
    }

    fn all_done(&self) -> bool {
        self.done() && self.children.iter().all(|c| c.status.is_none() || c.all_done())
    }

    /// This one, then everything under it.
    pub fn walk(self: &Rc<Task>, out: &mut Vec<Rc<Task>>) {
        out.push(self.clone());
        for c in &self.children {
            c.walk(out);
        }
    }

    pub fn get(&self, name: &str) -> Option<Value> {
        let link = || {
            let mut l = Link::to(self.note);
            l.part = self.section.clone();
            Value::Link(l)
        };
        let rows = |only_tasks: bool| {
            let kids = self.children.iter().filter(|c| !only_tasks || c.status.is_some());
            Value::List(kids.map(|c| row(c.clone())).collect())
        };
        Some(match key(name).as_str() {
            "text" => Value::str(&self.text),
            "status" => self.status.map_or(Value::Null, Value::str),
            "task" => Value::Bool(self.status.is_some()),
            "completed" => Value::Bool(self.done()),
            "fullycompleted" => Value::Bool(self.all_done()),
            "checked" => Value::Bool(self.status.is_some_and(|c| c != ' ')),
            "line" => Value::Num(self.line as f64),
            "section" | "header" | "link" => link(),
            "children" => rows(false),
            "subtasks" => rows(true),
            k => return self.fields.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()),
        })
    }
}

fn row(t: Rc<Task>) -> Value {
    Value::Row(Rc::new(Row {
        page: Some(t.note),
        task: Some(t),
        extra: Vec::new(),
    }))
}

/// How a field's name is compared: `Spoken By`, `spoken-by` and `**Spoken by**` are one field.
pub fn key(name: &str) -> String {
    let bare = name.trim().trim_matches(['*', '_', '~', '`']).to_lowercase();
    bare.split_whitespace().collect::<Vec<_>>().join("-")
}

struct Page {
    /// The body with its `%% comments %%` gone: they aren't for reading, on the page or in a query.
    note: Note,
    fields: Vec<(String, Value)>,
    items: Vec<Rc<Task>>,
}

/// The vault as one run of queries sees it. Pages are read when first asked for.
#[derive(Clone)]
pub struct World<'a> {
    pub vault: &'a Vault,
    pub this: Option<usize>,
    /// The vault with what is kept from this reader, when something may be.
    pub whole: Option<&'a Vault>,
    pub now: Date,
    read: Rc<Read>,
}

/// What has been read of a vault's pages, for every query put to the same vault.
pub struct Read {
    pages: Vec<OnceCell<Page>>,
    inlinks: OnceCell<Vec<Vec<usize>>>,
    by_path: OnceCell<Vec<usize>>,
}

impl Read {
    pub fn new(vault: &Vault) -> Rc<Read> {
        Rc::new(Read {
            pages: vault.notes.iter().map(|_| OnceCell::new()).collect(),
            inlinks: OnceCell::new(),
            by_path: OnceCell::new(),
        })
    }
}

impl<'a> World<'a> {
    /// `read` is from [`Read::new`], of this same vault.
    pub fn new(vault: &'a Vault, read: Rc<Read>, this: Option<usize>, now: Date) -> World<'a> {
        World {
            vault,
            this,
            whole: None,
            now,
            read,
        }
    }

    /// Every note by its path, which is the order until a `SORT` says otherwise: the vault holds
    /// them in whatever order the disk gave.
    pub fn by_path(&self) -> &[usize] {
        self.read.by_path.get_or_init(|| {
            let mut all: Vec<usize> = (0..self.vault.notes.len()).collect();
            all.sort_by_cached_key(|&i| self.vault.notes[i].rel.to_lowercase());
            all
        })
    }

    pub fn find(&self, name: &str) -> Option<usize> {
        match self.vault.resolve(name)? {
            Target::Note(i) => Some(i),
            Target::File => None,
        }
    }

    /// Whether a link leads to a note this reader mustn't hear of.
    fn kept_back(&self, l: &Link) -> bool {
        l.note.is_none()
            && (self.whole).is_some_and(|w| matches!(w.resolve(&l.target), Some(Target::Note(_))))
    }

    /// The shortest text that links to a note: its name, or its path when another shares the name.
    pub fn name_for(&self, i: usize) -> String {
        let n = &self.vault.notes[i];
        if self.find(&n.stem) == Some(i) {
            n.stem.clone()
        } else {
            n.rel.strip_suffix(".md").unwrap_or(&n.rel).to_string()
        }
    }

    fn page(&self, i: usize) -> &Page {
        self.read.pages[i].get_or_init(|| {
            // `[[#Part]]` in a page is a part of that page, whichever note asks.
            let own = World {
                this: Some(i),
                ..self.clone()
            };
            let mut note = self.vault.notes[i].clone();
            if note.body.contains("%%") {
                // Line numbers stay as they are.
                note.body = COMMENT
                    .replace_all(&note.body, |c: &regex::Captures| {
                        "\n".repeat(c[0].matches('\n').count())
                    })
                    .into_owned();
            }
            let mut fields: Vec<(String, Value)> = note
                .meta
                .iter()
                .map(|(k, v)| (key(k), written(v, &own)))
                .collect();
            let items = own.read_body(i, &note, &mut fields);
            Page { note, fields, items }
        })
    }

    /// The body's list items, and its own fields added to `fields`.
    fn read_body(&self, i: usize, note: &Note, fields: &mut Vec<(String, Value)>) -> Vec<Rc<Task>> {
        let mut flat: Vec<Task> = Vec::new();
        let mut section = None;
        let mut line = note.body_line;
        // Code is blanked out, so what looks like a field in it isn't one.
        let mut prose = String::with_capacity(note.body.len());
        for (piece, is_code) in code_pieces(&note.body) {
            if is_code && (piece.starts_with("```") || piece.starts_with("~~~")) {
                prose.push_str(&"\n".repeat(piece.matches('\n').count()));
            } else {
                prose.push_str(piece);
            }
        }
        let mut heads = headings(&prose).into_iter().peekable();
        let mut below = 0;
        for (k, text) in prose.split('\n').enumerate() {
            let at = line;
            line += 1;
            if let Some(h) = heads.next_if(|h| h.line <= k) {
                section = Some(h.title());
                below = h.line + h.lines;
            }
            if k < below {
                continue;
            }
            let mut own = Vec::new();
            bracketed(text, &mut own, self);
            if own.is_empty()
                && let Some(c) = FIELD.captures(text)
            {
                own.push((key(&c[1]), inline(c.get(2).map_or("", |m| m.as_str()), self)));
            }
            let item = ITEM.captures(text);
            let task = item.as_ref().and_then(|c| c.get(2)).is_some();
            if !task {
                for (k, v) in &own {
                    add(fields, k, v.clone());
                }
            }
            if let Some(c) = item {
                let text = c[3].trim();
                emoji_dates(text, &mut own);
                flat.push(Task {
                    note: i,
                    line: at,
                    status: c.get(2).and_then(|m| m.as_str().chars().next()),
                    text: text.to_string(),
                    section: section.clone(),
                    fields: own,
                    children: Vec::new(),
                    indent: c[1].chars().map(|c| if c == '\t' { 4 } else { 1 }).sum(),
                });
            } else if text.trim().is_empty() {
                // A blank line may sit between two items of one list.
            } else if !text.starts_with([' ', '\t', '>']) {
                // Other text ends the list: what follows isn't under its items.
                nest(&mut flat);
            }
        }
        nest(&mut flat);
        flat.into_iter().map(Rc::new).collect()
    }

    /// The notes that link to each note.
    pub fn inlinks(&self, i: usize) -> &[usize] {
        &self.read.inlinks.get_or_init(|| {
            let mut out = vec![Vec::new(); self.vault.notes.len()];
            for &j in self.by_path() {
                for to in self.linked(j) {
                    if to != j {
                        out[to].push(j);
                    }
                }
            }
            out
        })[i]
    }

    /// The notes a note links to, in its fields or its text, each once.
    pub fn linked(&self, i: usize) -> Vec<usize> {
        let note = &self.page(i).note;
        let mut out = Vec::new();
        for text in note.meta.iter().map(|(_, v)| v).chain([&note.body]) {
            for to in links(text).iter().filter_map(|t| self.find(t)) {
                if !out.contains(&to) {
                    out.push(to);
                }
            }
        }
        out
    }

    pub fn tags(&self, i: usize) -> Vec<String> {
        self.page(i).note.tags()
    }

    /// Every list item of a page, nested ones too.
    pub fn items(&self, i: usize) -> Vec<Rc<Task>> {
        let mut out = Vec::new();
        for t in &self.page(i).items {
            t.walk(&mut out);
        }
        out
    }

    pub fn field(&self, i: usize, name: &str) -> Value {
        let k = key(name);
        if k == "file" {
            return Value::File(i);
        }
        let found = self.page(i).fields.iter().find(|(n, _)| *n == k);
        found.map_or(Value::Null, |(_, v)| v.clone())
    }

    /// A fact under `file`.
    pub fn file(&self, i: usize, name: &str) -> Value {
        let note = &self.vault.notes[i];
        let to = |list: &[usize]| Value::List(list.iter().map(|&j| Value::Link(Link::to(j))).collect());
        let disk = || std::fs::metadata(self.vault.path_of(&note.rel)).ok();
        let when = |t: std::io::Result<std::time::SystemTime>| {
            let since = t.ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
            Some(crate::here(since.as_secs() as i64))
        };
        let day = |d: Option<Date>| d.map_or(Value::Null, |d| Value::Date(d.day_only()));
        match key(name).as_str() {
            "name" => Value::str(&note.stem),
            "path" => Value::str(&note.rel),
            "folder" => Value::str(note.rel.rsplit_once('/').map_or("", |(f, _)| f)),
            "ext" => Value::str("md"),
            "link" => Value::Link(Link::to(i)),
            "tags" => {
                let mut out: Vec<String> = Vec::new();
                for t in self.tags(i) {
                    // `#place/ruin` is `#place` too.
                    let ends = t.match_indices('/').map(|(k, _)| k).chain([t.len()]);
                    for end in ends {
                        let one = format!("#{}", &t[..end]);
                        if !out.contains(&one) {
                            out.push(one);
                        }
                    }
                }
                Value::List(out.into_iter().map(Value::Str).collect())
            }
            "etags" => Value::List(self.tags(i).iter().map(|t| Value::str(format!("#{t}"))).collect()),
            "aliases" => Value::List(note.values("aliases").into_iter().map(Value::Str).collect()),
            "inlinks" => to(self.inlinks(i)),
            "outlinks" => {
                let mut out: Vec<Value> = to(&self.linked(i)).items();
                // Then the ones to notes not written yet.
                let mine = &self.page(i).note;
                let texts = mine.meta.iter().map(|(_, v)| v).chain([&mine.body]);
                for l in texts.flat_map(|t| wikilinks_whole(t)) {
                    let l = Link::read(&l, false, self);
                    if l.note.is_none() && !l.target.is_empty() && !self.kept_back(&l) {
                        let v = Value::Link(l);
                        if !out.iter().any(|o| o.same(&v, self)) {
                            out.push(v);
                        }
                    }
                }
                Value::List(out)
            }
            "tasks" => {
                let tasks = self.items(i).into_iter().filter(|t| t.status.is_some());
                Value::List(tasks.map(row).collect())
            }
            "lists" => Value::List(self.items(i).into_iter().map(row).collect()),
            "frontmatter" => Value::Object(
                (note.meta.iter())
                    .map(|(k, v)| (k.clone(), written(v, self)))
                    .collect(),
            ),
            "size" => disk().map_or(Value::Null, |m| Value::Num(m.len() as f64)),
            "mtime" => disk()
                .and_then(|m| when(m.modified()))
                .map_or(Value::Null, Value::Date),
            "mday" => day(disk().and_then(|m| when(m.modified()))),
            "ctime" => disk()
                .and_then(|m| when(m.created()))
                .map_or(Value::Null, Value::Date),
            "cday" => day(disk().and_then(|m| when(m.created()))),
            "day" => match DAY_IN_NAME.find(&note.stem).and_then(|m| Date::read(m.as_str())) {
                Some(d) => Value::Date(d),
                None => match self.field(i, "date") {
                    Value::Date(d) => Value::Date(d.day_only()),
                    _ => Value::Null,
                },
            },
            _ => Value::Null,
        }
    }
}

/// Items further in go under the one before them.
fn nest(flat: &mut Vec<Task>) {
    let Some(from) = flat
        .iter()
        .rposition(|t| t.indent == usize::MAX)
        .map(|k| k + 1)
        .or(Some(0))
    else {
        return;
    };
    let mut done: Vec<Task> = Vec::new();
    // The open items, outermost first.
    let mut open: Vec<Task> = Vec::new();
    let close = |open: &mut Vec<Task>, done: &mut Vec<Task>| {
        if let Some(mut t) = open.pop() {
            match open.last_mut() {
                Some(up) => up.children.push(Rc::new(t)),
                None => {
                    // Marks it as settled, so that the next list starts after it.
                    t.indent = usize::MAX;
                    done.push(t);
                }
            }
        }
    };
    for t in flat.drain(from..) {
        while open.last().is_some_and(|o| o.indent >= t.indent) {
            close(&mut open, &mut done);
        }
        open.push(t);
    }
    while !open.is_empty() {
        close(&mut open, &mut done);
    }
    flat.extend(done);
}

/// A second value for a field makes it a list.
fn add(fields: &mut Vec<(String, Value)>, k: &str, v: Value) {
    match fields.iter_mut().find(|(n, _)| n == k) {
        None => fields.push((k.to_string(), v)),
        Some((_, old)) => {
            let mut both = std::mem::replace(old, Value::Null).items();
            both.extend(v.items());
            *old = Value::List(both);
        }
    }
}

/// The `[key:: value]` and `(key:: value)` in a line.
fn bracketed(text: &str, out: &mut Vec<(String, Value)>, world: &World) {
    let mut from = 0;
    while let Some(off) = text[from..].find("::") {
        let colon = from + off;
        from = colon + 2;
        let Some(open) = text[..colon].rfind(['[', '(']) else {
            continue;
        };
        let name = &text[open + 1..colon];
        if name.trim().is_empty() || name.contains([']', ')', '`']) {
            continue;
        }
        let (up, down) = if text[open..].starts_with('[') {
            ('[', ']')
        } else {
            ('(', ')')
        };
        let mut depth = 1;
        let end = text[from..].char_indices().find(|&(_, c)| {
            depth += i32::from(c == up) - i32::from(c == down);
            depth == 0
        });
        if let Some((end, _)) = end {
            out.push((key(name), inline(&text[from..from + end], world)));
            from += end;
        }
    }
}

/// The dates the Tasks plugin writes as pictures: `📅 2026-12-22`.
fn emoji_dates(text: &str, out: &mut Vec<(String, Value)>) {
    let marks = [
        ('📅', "due"),
        ('🗓', "due"),
        ('✅', "completion"),
        ('➕', "created"),
        ('🛫', "start"),
        ('⏳', "scheduled"),
    ];
    for (mark, name) in marks {
        if let Some((_, after)) = text.split_once(mark) {
            let after = after.trim_start_matches('\u{fe0f}').trim_start();
            if let Some(d) = after.get(..10).and_then(Date::read) {
                out.push((name.to_string(), Value::Date(d)));
            }
        }
    }
}

/// `[[Link]]` and nothing else, by its inside.
fn whole_link(s: &str) -> Option<(&str, bool)> {
    let embed = s.starts_with("![[");
    let inner = s.trim_start_matches('!').strip_prefix("[[")?.strip_suffix("]]")?;
    (!inner.contains(['[', ']'])).then_some((inner, embed))
}

/// Words that may be a link or a date.
fn words(s: &str, world: &World) -> Value {
    if let Some((inner, embed)) = whole_link(s) {
        let link = Link::read(inner, embed, world);
        return if world.kept_back(&link) {
            Value::Null
        } else {
            Value::Link(link)
        };
    }
    Date::read(s).map_or_else(|| Value::str(s), Value::Date)
}

/// Words that may be a yes or no, or a number, too.
fn plain(s: &str, world: &World) -> Value {
    match s {
        "" | "null" | "~" => return Value::Null,
        "true" | "True" | "TRUE" => return Value::Bool(true),
        "false" | "False" | "FALSE" => return Value::Bool(false),
        _ => {}
    }
    let number = s.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '.'))
        && s.ends_with(|c: char| c.is_ascii_digit());
    match s.parse::<f64>() {
        Ok(n) if number => Value::Num(n),
        _ => words(s, world),
    }
}

/// A list without its empty items: a link that was kept back leaves no gap.
fn some(l: Vec<Value>) -> Value {
    Value::List(l.into_iter().filter(|v| !matches!(v, Value::Null)).collect())
}

/// A field's value as the frontmatter has it.
fn written(raw: &str, world: &World) -> Value {
    let raw = raw.trim_end();
    let v = raw.trim();
    let quoted = |v: &str| {
        let q = v.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        (v.len() >= 2 && v.ends_with(q)).then(|| {
            let inner = &v[1..v.len() - 1];
            if q == '"' {
                inner.replace("\\\"", "\"")
            } else {
                inner.replace("''", "'")
            }
        })
    };
    let one = |v: &str| match quoted(v) {
        Some(s) => words(&s, world),
        None => plain(v.split(" #").next().unwrap_or(v).trim(), world),
    };
    if v.starts_with(['|', '>']) && raw.contains('\n') {
        let fold = v.starts_with('>');
        let lines: Vec<&str> = v.lines().skip(1).map(str::trim).collect();
        return Value::Str(lines.join(if fold { " " } else { "\n" }));
    }
    if lorewright_core::fm::bullet(v.lines().next().unwrap_or("")).is_some() {
        let items = v.lines().filter_map(lorewright_core::fm::bullet);
        return some(items.map(|l| one(l.trim())).collect());
    }
    if raw.starts_with('\n') && v.contains(':') {
        let pairs = v.lines().filter_map(|l| l.trim().split_once(':'));
        return Value::Object(pairs.map(|(k, v)| (k.trim().into(), one(v.trim()))).collect());
    }
    if v.starts_with('[') && !v.starts_with("[[") {
        let items = lorewright_core::fm::list_items(v);
        return some(items.iter().map(|s| plain(s, world)).collect());
    }
    one(v)
}

/// A value written after `key::`.
fn inline(raw: &str, world: &World) -> Value {
    let v = raw.trim();
    if let Some(s) = v.strip_prefix('"').and_then(|s| s.strip_suffix('"'))
        && !s.contains('"')
    {
        return Value::str(s);
    }
    // Links with commas between are a list of them.
    if v.starts_with("[[") && v.contains(',') {
        let each: Vec<_> = v.split("]],").map(str::trim).collect();
        let last = each.len() - 1;
        let links: Option<Vec<Value>> = each
            .iter()
            .enumerate()
            .map(|(k, s)| {
                let whole = if k == last {
                    s.to_string()
                } else {
                    format!("{s}]]")
                };
                whole_link(&whole).map(|_| words(&whole, world))
            })
            .collect();
        if let Some(l) = links {
            return some(l);
        }
    }
    match plain(v, world) {
        Value::Str(s) => Dur::read(&s).map_or(Value::Str(s), Value::Dur),
        v => v,
    }
}
