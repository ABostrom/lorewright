//! What each reader may read of a note, by how far they are trusted. Plugins say which lines of a
//! body are hidden from whom, as data; the core cuts them. The site, handouts and exports all ask
//! here, so a secret is kept the same way everywhere, and a plugin can add a kind
//! of secret without any of them knowing its markup.
//!
//! [`blocks`] finds a body's callouts and sections as a Markdown app reads them (inside quotes, not
//! inside code), so a plugin only says which ones are secret.

use std::ops::Range;
use std::sync::{Arc, LazyLock, RwLock};

use regex::Regex;

use crate::mdlink::{MdLink, md_links};
use crate::vault::{Target, Vault};

/// How far a reader is trusted, least first. What is hidden from one level is hidden from every
/// level before it too. Who they are is the vault's business: in a game, `Shared` is the players and
/// `Full` the GM.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Trust {
    /// Anyone: the public site, a public export.
    Public,
    /// The people the vault is shared with: handouts.
    Shared,
    /// Its keeper: everything.
    Full,
}

/// Lines of a body (0-based, `split('\n')`, end excluded) readers at a level of trust, and every
/// level below it, mustn't read.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Hidden {
    pub lines: Range<usize>,
    pub from: Trust,
}

impl Hidden {
    /// These lines are for readers trusted more than `from`.
    pub const fn new(lines: Range<usize>, from: Trust) -> Hidden {
        Hidden { lines, from }
    }
}

/// A plugin's say on what to hide. Data only: it never edits the text.
pub trait Hider: Send + Sync {
    fn hidden(&self, body: &str) -> Vec<Hidden>;

    /// The plugin it speaks for, if any.
    fn plugin(&self) -> &str {
        ""
    }
}

/// Every installed hider's ranges for one body, in the order the hiders gave them.
pub fn hidden(body: &str) -> Vec<Hidden> {
    let now = crate::snapshot::current();
    now.hiders.iter().flat_map(|h| h.hidden(body)).collect()
}

/// Whether a note is for anyone but the vault's keeper: not under `Story/`, and not `publish: false`.
pub fn is_published(rel: &str, publish: Option<&str>) -> bool {
    let p = publish.map(|v| v.trim().trim_matches(['\'', '"']).to_lowercase());
    !rel.starts_with("Story/") && !matches!(p.as_deref(), Some("false" | "no"))
}

/// A body without its `%% comments %%`, which no reader is shown. In a Mermaid block a comment takes a
/// line and has no end mark.
pub fn without_comments(md: &str) -> String {
    static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)%%.*?%%").unwrap());
    if !md.contains("%%") {
        return md.to_string();
    }
    COMMENT
        .replace_all(&without_diagram_comments(md), "")
        .into_owned()
}

/// A body as somebody trusted this far reads it: without its `%% comments %%`, and for anyone but the
/// vault's keeper without its `<!-- comments -->`, which a page doesn't show but its source does.
pub fn without_comments_for(md: &str, trust: Trust) -> String {
    let md = without_comments(md);
    match trust {
        Trust::Full => md,
        _ => without_html_comments(&md),
    }
}

/// A body without its `<!-- comments -->`. In code they are an example, and stay. One without an end
/// runs on as far as a browser would take it: to the end of the note where it starts as HTML, and
/// nowhere in the middle of a sentence, where it is only text.
pub fn without_html_comments(md: &str) -> String {
    use pulldown_cmark::{Event, Options, Parser, Tag};
    let reads = Options::ENABLE_TABLES | Options::ENABLE_FOOTNOTES;
    const OPEN: &str = "<!--";
    const CLOSE: &str = "-->";
    let mut text = md.to_string();
    let mut from = 0;
    // Read again after each: what a comment held (a fence, say) may have changed how the rest was read.
    while text[from..].contains(OPEN) {
        let (mut code, mut html) = (Vec::new(), Vec::new());
        for (event, range) in Parser::new_ext(&text, reads).into_offset_iter() {
            match event {
                Event::Code(_) | Event::Start(Tag::CodeBlock(_)) => code.push(range),
                Event::Html(_) | Event::InlineHtml(_) => html.push(range),
                _ => {}
            }
        }
        let within = |ranges: &[Range<usize>], at: usize| {
            let after = ranges.partition_point(|r| r.start <= at);
            after > 0 && ranges[after - 1].contains(&at)
        };
        let escaped = |at: usize| (text[..at].bytes().rev().take_while(|b| *b == b'\\').count()) % 2 == 1;
        let found = (text[from..].match_indices(OPEN)).find_map(|(at, _)| {
            let start = from + at;
            if within(&code, start) {
                return None;
            }
            let inside = start + OPEN.len();
            // `<!-->` and `<!--->` are whole.
            if let Some(short) = [">", "->"].iter().find(|s| text[inside..].starts_with(**s)) {
                return Some(start..inside + short.len());
            }
            let mut ends = (text[inside..].match_indices(CLOSE)).map(|(i, _)| inside + i);
            let end = if within(&html, start) {
                ends.next().map_or(text.len(), |e| e + CLOSE.len())
            } else {
                if escaped(start) {
                    return None;
                }
                ends.find(|e| !within(&code, *e))? + CLOSE.len()
            };
            Some(start..end)
        });
        let Some(found) = found else { break };
        from = found.start;
        text.replace_range(found, "");
    }
    text
}

/// The Markdown without the comments in its Mermaid blocks alone. They are notes to whoever wrote it,
/// and in a block nothing draws they would be there to read.
pub fn without_diagram_comments(md: &str) -> String {
    if !md.contains("mermaid") {
        return md.to_string();
    }
    // The fence of the Mermaid block we are in, or of any other code.
    let mut fence: Option<(String, bool)> = None;
    let kept = md.split('\n').filter(|line| {
        let (_, inner) = unquote(line);
        let t = inner.trim();
        let mark = t.chars().next().filter(|c| matches!(c, '`' | '~')).unwrap_or(' ');
        let marks = t.len() - t.trim_start_matches(mark).len();
        match &fence {
            Some((f, _)) if t.starts_with(f.as_str()) && marks == t.len() => fence = None,
            Some((_, mermaid)) => return !(*mermaid && t.starts_with("%%")),
            None if marks >= 3 => {
                let lang = t[marks..].split_whitespace().next().unwrap_or_default();
                fence = Some((t[..marks].to_string(), lang.eq_ignore_ascii_case("mermaid")));
            }
            None => {}
        }
        true
    });
    kept.collect::<Vec<_>>().join("\n")
}

/// The field that lists a note's fields only the vault's keeper may read: `hidden_fields: [curse, location]`.
pub const HIDDEN_FIELDS: &str = "hidden_fields";

/// The names of the fields a note keeps for the vault's keeper ([`HIDDEN_FIELDS`]), as written.
pub fn hidden_fields(n: &crate::Note) -> Vec<String> {
    // However the key's own capitals fell: a slip there mustn't let a secret out.
    let lists = (n.meta.iter()).filter(|(k, _)| k.eq_ignore_ascii_case(HIDDEN_FIELDS));
    lists
        .flat_map(|(_, raw)| match crate::fm::is_list(raw) {
            true => crate::fm::list_items(raw),
            false => crate::note::scalar(raw).split(',').map(str::to_string).collect(),
        })
        .map(|name| crate::note::scalar(&name).trim().to_string())
        .filter(|name| !name.is_empty())
        .collect()
}

/// Whether note `j` is kept from readers trusted this far.
fn kept_back(vault: &Vault, j: usize, trust: Trust) -> bool {
    let n = &vault.notes[j];
    trust != Trust::Full && !is_published(&n.rel, n.field("publish"))
}

/// Whether a Markdown link in note `i` leads to a note kept from this reader. One whose path is wrong
/// still says the note's name.
fn leads_to_hidden(vault: &Vault, i: usize, link: &MdLink, trust: Trust) -> bool {
    let to = vault.led_to(i, link).or_else(|| match vault.resolve(&link.name) {
        Some(Target::Note(j)) => Some(j),
        _ => None,
    });
    to.is_some_and(|j| kept_back(vault, j, trust))
}

/// Whether text in note `i` links to a note kept from this reader, either way of writing a link.
fn names_hidden(vault: &Vault, i: usize, text: &str, trust: Trust) -> bool {
    let mut hidden = false;
    crate::note::each_wikilink(text, |t| {
        hidden |= matches!(vault.resolve_from(i, t), Some(Target::Note(j)) if kept_back(vault, j, trust));
    });
    hidden || (md_links(text).iter()).any(|l| leads_to_hidden(vault, i, l, trust))
}

/// Text of note `i` with its Markdown links to notes kept from this reader as the words they show, since
/// their paths name the note. A link's address may also stand on a line of its own (`[ref]: Note.md`).
/// Links written `[[Note]]` are left for whoever writes the page, who has to know them anyway.
pub fn unlinked(vault: &Vault, i: usize, text: &str, trust: Trust) -> String {
    static ADDRESS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?m)^ {0,3}\[([^\[\]\n]+)\]:[ \t]*(\S.*)$\n?").unwrap());
    let mut text = text.to_string();
    if trust == Trust::Full {
        return text;
    }
    // One at a time: a link may show a picture that is a link itself.
    while let Some(l) = (md_links(&text).into_iter()).find(|l| leads_to_hidden(vault, i, l, trust)) {
        let shown = text[l.text.clone()].to_string();
        text.replace_range(l.range, &shown);
    }
    if !text.contains("]:") {
        return text;
    }
    let mut gone: Vec<String> = Vec::new();
    let text = crate::note::map_outside_code(
        &text,
        |prose| {
            let kept = ADDRESS.replace_all(prose, |c: &regex::Captures| {
                let link = md_links(&format!("[x]({})", c[2].trim()));
                match link.first().is_some_and(|l| leads_to_hidden(vault, i, l, trust)) {
                    true => {
                        gone.push(regex::escape(&c[1]));
                        String::new()
                    }
                    false => c[0].to_string(),
                }
            });
            kept.into_owned()
        },
        str::to_string,
    );
    if gone.is_empty() {
        return text;
    }
    // `[words][ref]` and `[ref][]`.
    let gone = gone.join("|");
    let uses = Regex::new(&format!(r"(?i)\[([^\[\]]+)\]\[(?:{gone})\]|\[({gone})\]\[\]"));
    let Ok(uses) = uses else { return text };
    let words = |c: &regex::Captures| c.get(1).or(c.get(2)).map_or("", |m| m.as_str()).to_string();
    crate::note::map_outside_code(
        &text,
        |prose| uses.replace_all(prose, words).into_owned(),
        str::to_string,
    )
}

/// The fields of note `i`, as written, without those the note keeps for the vault's keeper
/// ([`HIDDEN_FIELDS`]) and without what links to a note kept from this reader: a list loses the item, and
/// a field that was only that goes. The list of hidden fields goes too, since it says there is a secret.
pub fn fields(vault: &Vault, i: usize, trust: Trust) -> Vec<(String, String)> {
    let meta = &vault.notes[i].meta;
    if trust == Trust::Full {
        return meta.clone();
    }
    let mut secret = hidden_fields(&vault.notes[i]);
    secret.push(HIDDEN_FIELDS.to_string());
    let hidden = |text: &str| names_hidden(vault, i, text, trust);
    let left = |raw: &String| -> Option<String> {
        if !hidden(raw) {
            return Some(raw.clone());
        }
        let raw = raw.trim_end();
        if raw.starts_with('[') && !raw.starts_with("[[") {
            let mut items = in_a_row(&raw[1..raw.len().saturating_sub(1)]);
            items.retain(|item| !hidden(item));
            return Some(format!("[{}]", items.join(", ")));
        }
        if !raw.starts_with('\n') {
            return None;
        }
        // An item takes the lines set further in below it with it.
        let mut under: Option<usize> = None;
        let kept: Vec<&str> = (raw.split('\n'))
            .filter(|line| {
                let depth = line.len() - line.trim_start().len();
                if under.is_some_and(|d| depth > d && !line.trim().is_empty()) {
                    return false;
                }
                under = hidden(line).then_some(depth);
                under.is_none()
            })
            .collect();
        if kept.iter().any(|l| !l.trim().is_empty()) {
            return Some(kept.join("\n"));
        }
        crate::fm::bullet(raw.trim_start()).map(|_| "[]".to_string())
    };
    let open = (meta.iter()).filter(|(k, _)| !secret.iter().any(|s| s.eq_ignore_ascii_case(k)));
    open.filter_map(|(k, raw)| Some((k.clone(), left(raw)?)))
        .collect()
}

/// The items of a `[a, "b, c"]` list as they are written, quotes and all.
fn in_a_row(inside: &str) -> Vec<&str> {
    let (mut out, mut from, mut depth) = (Vec::new(), 0, 0);
    let mut quote = None;
    for (at, c) in inside.char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') if inside[from..at].trim().is_empty() => quote = Some(c),
            (None, '[' | '{') => depth += 1,
            (None, ']' | '}') => depth -= 1,
            (None, ',') if depth == 0 => {
                out.push(inside[from..at].trim());
                from = at + 1;
            }
            _ => {}
        }
    }
    out.push(inside[from..].trim());
    out
}

/// The names of the files the notes link or show, lowercase.
fn files_named(notes: &[crate::Note]) -> std::collections::HashSet<String> {
    let name = |target: &str| {
        let path = target.split(['#', '|']).next().unwrap_or(target);
        crate::note::folded(path.rsplit('/').next().unwrap_or(path).trim())
    };
    let mut out = std::collections::HashSet::new();
    for n in notes {
        for text in n.meta.iter().map(|(_, v)| v.as_str()).chain([n.body.as_str()]) {
            out.extend(crate::note::links(text).iter().map(|t| name(t)));
            // `![](images/a.png)`, and a field that is just a path.
            for (_, rest) in text.match_indices("](").map(|(i, m)| text.split_at(i + m.len())) {
                if let Some((path, _)) = rest.split_once([')', '\n']) {
                    out.insert(name(&path.replace("%20", " ")));
                }
            }
        }
        out.extend(n.meta.iter().map(|(_, v)| name(v.trim_matches(['\'', '"']))));
    }
    out
}

/// The vault as a reader trusted this far may see it: the notes that are published
/// ([`is_published`]) without the fields' links to the others, every body cut and without its comments,
/// and of the other files' names only those the notes left mention. The same value for the same vault and plugins, so what is worked out from it can be kept.
pub fn for_reader(vault: &Vault, trust: Trust) -> std::borrow::Cow<'_, Vault> {
    use std::borrow::Cow;
    use std::sync::{Arc, Mutex};
    type Cut = (u64, Trust, Arc<crate::snapshot::Snapshot>, Arc<Vault>);
    static LAST: Mutex<Vec<Cut>> = Mutex::new(Vec::new());
    if trust == Trust::Full {
        return Cow::Borrowed(vault);
    }
    let now = crate::snapshot::current();
    let known = LAST
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .find_map(|(stamp, t, s, v)| {
            (*stamp == vault.stamp() && *t == trust && Arc::ptr_eq(s, &now)).then(|| v.clone())
        });
    if let Some(v) = known {
        return Cow::Owned((*v).clone());
    }
    let (seen, hidden): (Vec<usize>, Vec<usize>) =
        (0..vault.notes.len()).partition(|&i| !kept_back(vault, i, trust));
    let kept_back: Vec<String> = hidden.iter().map(|&i| vault.notes[i].rel.clone()).collect();
    let changed: Vec<_> = seen
        .into_iter()
        .filter_map(|i| {
            let n = &vault.notes[i];
            let body = cut(&without_comments_for(&n.body, trust), trust);
            let meta = fields(vault, i, trust);
            (body != n.body || meta != n.meta).then(|| crate::Note {
                body,
                meta,
                ..n.clone()
            })
        })
        .collect();
    let mut out = vault.clone();
    out.sync(changed, &kept_back);
    let named = files_named(&out.notes);
    let mut files = out.files();
    files.retain(|f| named.contains(&crate::note::folded(f.rsplit('/').next().unwrap_or(f))));
    out.set_files(files);
    // The text of files a planned change holds is uncut, so none of it goes along.
    out.set_planned([]);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last.len() >= 4 {
        last.remove(0);
    }
    last.push((vault.stamp(), trust, now, Arc::new(out.clone())));
    Cow::Owned(out)
}

/// The body without the lines hidden from readers trusted this far.
pub fn cut(body: &str, trust: Trust) -> String {
    cut_with(body, trust, &hidden(body))
}

/// The body without the lines `hidden` keeps from readers trusted this far.
pub fn cut_with(body: &str, trust: Trust, hidden: &[Hidden]) -> String {
    let ranges: Vec<&Range<usize>> = hidden
        .iter()
        .filter(|h| trust <= h.from)
        .map(|h| &h.lines)
        .collect();
    if ranges.is_empty() {
        return body.to_string();
    }
    body.split('\n')
        .enumerate()
        .filter(|(i, _)| !ranges.iter().any(|r| r.contains(i)))
        .map(|(_, l)| l)
        .collect::<Vec<_>>()
        .join("\n")
}

/// A plugin built into the program but switched off in this vault, and what it would hide. While
/// it is off its secrets are not cut, so output for readers who mustn't see them is checked
/// against these first ([`unkept`]): switching off "GM notes" must not quietly put the GM's text
/// on a public site.
#[derive(Clone)]
pub struct Idle {
    pub id: &'static str,
    pub name: &'static str,
    pub hider: Arc<dyn Hider>,
}

static IDLE: LazyLock<RwLock<Vec<Idle>>> = LazyLock::new(Default::default);

/// Record which built-in plugins are switched off, with their hiders. The plugin host's caller
/// sets it each time it installs (`lorewright_registry::install`).
pub fn set_idle(list: Vec<Idle>) {
    *IDLE.write().unwrap_or_else(|e| e.into_inner()) = list;
}

/// The switched-off plugins recorded by [`set_idle`].
pub fn idle() -> Vec<Idle> {
    IDLE.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The switched-off plugins that would keep lines of `body` from readers trusted this far, where
/// nothing switched on keeps those lines back already.
pub fn unkept(body: &str, trust: Trust) -> Vec<&'static str> {
    let idle = idle();
    if idle.is_empty() {
        return Vec::new();
    }
    let on = hidden(body);
    let kept = |i: usize| on.iter().any(|h| trust <= h.from && h.lines.contains(&i));
    idle.iter()
        .filter(|p| {
            p.hider
                .hidden(body)
                .iter()
                .any(|h| trust <= h.from && h.lines.clone().any(|i| !kept(i)))
        })
        .map(|p| p.id)
        .collect()
}

/// A switched-off plugin and the notes whose secrets it would have kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unkept {
    pub id: &'static str,
    pub name: &'static str,
    pub notes: Vec<String>,
}

/// [`unkept`] over many notes, given as (name, body): one entry per plugin, notes in the order
/// given.
pub fn unkept_in<'a>(notes: impl IntoIterator<Item = (&'a str, &'a str)>, trust: Trust) -> Vec<Unkept> {
    let idle = idle();
    let mut out: Vec<Unkept> = Vec::new();
    if idle.is_empty() {
        return out;
    }
    for (name, body) in notes {
        for id in unkept(body, trust) {
            match out.iter_mut().find(|u| u.id == id) {
                Some(u) => u.notes.push(name.to_string()),
                None => out.push(Unkept {
                    id,
                    name: idle.iter().find(|p| p.id == id).map_or(id, |p| p.name),
                    notes: vec![name.to_string()],
                }),
            }
        }
    }
    out
}

/// Refuse to write `what` for readers trusted this far while a switched-off plugin would have
/// kept secrets in it. The error names the plugins and notes and says how to go on: switch them
/// back on, or pass `flag` to write it anyway.
pub fn refuse_unkept<'a>(
    notes: impl IntoIterator<Item = (&'a str, &'a str)>,
    trust: Trust,
    what: &str,
    flag: &str,
) -> Result<(), String> {
    let unkept = unkept_in(notes, trust);
    if unkept.is_empty() {
        return Ok(());
    }
    let mut msg =
        format!("refusing to write {what}: secrets would go out that a switched-off plugin keeps back.\n");
    for u in &unkept {
        let shown: Vec<&str> = u.notes.iter().take(5).map(String::as_str).collect();
        let more = u.notes.len().saturating_sub(shown.len());
        msg += &format!(
            "  {} ({}) is off, and {} note(s) hold what it hides: {}{}\n",
            u.name,
            u.id,
            u.notes.len(),
            shown.join(", "),
            if more > 0 {
                format!(" and {more} more")
            } else {
                String::new()
            }
        );
    }
    msg += &format!(
        "Switch {} back on (the Plugins page, or .lorewright/plugins.toml), or pass {flag} to write it with those secrets in.",
        if unkept.len() == 1 { "it" } else { "them" }
    );
    Err(msg)
}

static CALLOUT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*\[!(\w+)\][-+]?\s*(.*)$").unwrap());
static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(#{1,6})\s+(.*?)\s*#*\s*$").unwrap());
static FIELD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*([A-Za-z_]+)::\s*(.*)$").unwrap());

/// What a [`Block`] is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlockKind {
    /// `> [!kind] Title`: the kind lower-cased.
    Callout { kind: String, title: String },
    /// `## Title`, running to the next heading as big.
    Section { level: usize, title: String },
}

/// A callout or section in a body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub kind: BlockKind,
    /// Its lines, the first (the callout's or heading's own line) included.
    pub lines: Range<usize>,
    /// How deeply its first line is quoted: 1 for a callout at the top, 0 for a top-level section.
    pub depth: usize,
}

impl Block {
    /// Its title, either kind.
    pub fn title(&self) -> &str {
        match &self.kind {
            BlockKind::Callout { title, .. } | BlockKind::Section { title, .. } => title,
        }
    }

    /// The callout's kind (`truth`), or `None` for a section.
    pub fn callout(&self) -> Option<&str> {
        match &self.kind {
            BlockKind::Callout { kind, .. } => Some(kind),
            BlockKind::Section { .. } => None,
        }
    }

    /// The callout's own `key:: value` lines (not those of callouts inside it): line, key, value.
    pub fn fields(&self, body: &str) -> Vec<(usize, String, String)> {
        if self.callout().is_none() {
            return Vec::new();
        }
        body.split('\n')
            .enumerate()
            .skip(self.lines.start + 1)
            .take(self.lines.len().saturating_sub(1))
            .filter_map(|(i, l)| {
                let (d, inner) = unquote(l);
                let c = FIELD.captures(inner).filter(|_| d == self.depth)?;
                Some((i, c[1].to_string(), c[2].trim().to_string()))
            })
            .collect()
    }
}

/// How deeply a line is quoted (`> > x` is 2), and its text inside the quotes.
pub fn unquote(line: &str) -> (usize, &str) {
    let mut depth = 0;
    let mut rest = line;
    loop {
        let t = rest.trim_start();
        match t.strip_prefix('>') {
            Some(r) => {
                depth += 1;
                rest = r;
            }
            None => return (depth, if depth == 0 { line } else { t }),
        }
    }
}

/// Every callout and section in a body, at any depth of quoting, outside fenced code, in order.
/// A callout runs while lines stay quoted at least as deep; a section runs to the next heading as
/// big at the same depth, or to where the quote it sits in ends.
pub fn blocks(body: &str) -> Vec<Block> {
    let lines: Vec<&str> = body.split('\n').collect();
    let mut out = Vec::new();
    let mut fenced = false;
    for (i, l) in lines.iter().enumerate() {
        let (depth, inner) = unquote(l);
        let t = inner.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        if depth > 0
            && let Some(c) = CALLOUT.captures(inner)
        {
            let mut end = i + 1;
            while end < lines.len() && unquote(lines[end]).0 >= depth {
                end += 1;
            }
            out.push(Block {
                kind: BlockKind::Callout {
                    kind: c[1].to_lowercase(),
                    title: c[2].trim().to_string(),
                },
                lines: i..end,
                depth,
            });
        } else if let Some(h) = HEADING.captures(inner) {
            let level = h[1].len();
            let mut end = i + 1;
            let mut code = false;
            while end < lines.len() {
                let (d, text) = unquote(lines[end]);
                let t = text.trim_start();
                if t.starts_with("```") || t.starts_with("~~~") {
                    code = !code;
                }
                // A `# comment` in code is not a heading, and mustn't end a hidden section.
                let heading = || HEADING.captures(text).is_some_and(|h2| h2[1].len() <= level);
                if d < depth || (d == depth && !code && heading()) {
                    break;
                }
                end += 1;
            }
            out.push(Block {
                kind: BlockKind::Section {
                    level,
                    title: h[2].to_string(),
                },
                lines: i..end,
                depth,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Secrets;
    impl Hider for Secrets {
        fn hidden(&self, body: &str) -> Vec<Hidden> {
            blocks(body)
                .into_iter()
                .filter(|b| b.callout() == Some("secret"))
                .map(|b| Hidden::new(b.lines, Trust::Shared))
                .collect()
        }
    }

    #[test]
    fn a_switched_off_keeper_stops_output_that_would_carry_its_secrets() {
        // Nothing switched on hides anything here; the keeper is off.
        let _on = crate::snapshot::pin(Default::default());
        set_idle(vec![Idle {
            id: "secrets",
            name: "Secrets",
            hider: Arc::new(Secrets),
        }]);
        let open = "Plain text.";
        let secret = "Text.\n> [!secret] Who did it\n> The butler.";
        assert!(unkept(open, Trust::Public).is_empty());
        assert_eq!(unkept(secret, Trust::Public), vec!["secrets"]);
        assert_eq!(unkept(secret, Trust::Shared), vec!["secrets"]);
        // The keeper's own readers lose nothing.
        assert!(unkept(secret, Trust::Full).is_empty());
        let err = refuse_unkept(
            [("A", open), ("B", secret)],
            Trust::Public,
            "a public site",
            "--allow-unhidden",
        )
        .unwrap_err();
        assert!(
            err.contains("Secrets (secrets) is off, and 1 note(s) hold what it hides: B"),
            "{err}"
        );
        assert!(err.contains("--allow-unhidden"), "{err}");
        assert!(refuse_unkept([("A", open)], Trust::Public, "a public site", "--x").is_ok());
        set_idle(Vec::new());
        assert!(refuse_unkept([("B", secret)], Trust::Public, "a public site", "--x").is_ok());
    }

    #[test]
    fn finds_callouts_and_sections_at_any_depth_outside_code() {
        let md = "# T\n> [!note] A\n> a\n> > [!truth] B\n> > b\n> after\n\n```\n> [!truth] code\n```\n## S\ntext\n### Sub\nmore\n## Next\nx";
        let b = blocks(md);
        let names: Vec<(&str, Range<usize>)> = b.iter().map(|b| (b.title(), b.lines.clone())).collect();
        assert_eq!(
            names,
            vec![
                ("T", 0..16),
                ("A", 1..6),
                ("B", 3..5),
                ("S", 10..14),
                ("Sub", 12..14),
                ("Next", 14..16)
            ]
        );
        assert_eq!(b[2].callout(), Some("truth"));
    }

    #[test]
    fn fields_are_the_callouts_own() {
        let md = "> [!claim] C\n> truth:: false\n> > [!note] inner\n> > x:: y\n> told_by:: [[A]] (lie)";
        let b = &blocks(md)[0];
        let f: Vec<(usize, String)> = b.fields(md).into_iter().map(|(i, k, _)| (i, k)).collect();
        assert_eq!(f, vec![(1, "truth".into()), (4, "told_by".into())]);
    }

    #[test]
    fn cut_drops_only_the_lines_kept_from_that_level() {
        let h = vec![Hidden::new(1..2, Trust::Public), Hidden::new(2..3, Trust::Shared)];
        assert_eq!(cut_with("a\nb\nc\nd", Trust::Public, &h), "a\nd");
        assert_eq!(cut_with("a\nb\nc\nd", Trust::Shared, &h), "a\nb\nd");
        assert_eq!(cut_with("a\nb\nc\nd", Trust::Full, &h), "a\nb\nc\nd");
    }

    #[test]
    fn html_comments_go_but_not_the_ones_shown_in_code() {
        for (from, to) in [
            ("a <!-- b --> c", "a  c"),
            ("<!-- a\n\nb -->\nc", "\nc"),
            ("<div>x<!-- a\n\nb --></div>", "<div>x</div>"),
            ("> <!-- a\n> b -->\n> c", "> \n> c"),
            (
                "- <!-- a -->b\n\n| a |\n|---|\n| <!-- b --> |",
                "- b\n\n| a |\n|---|\n|  |",
            ),
            // One that runs over paragraphs, and one that nothing ends.
            ("a <!-- b\n\nc --> d", "a  d"),
            ("a\n\n<!-- b\n\nc", "a\n\n"),
            ("<!--> a <!---> b", " a  b"),
            // What only looks like code around it.
            ("a[^1]\n\n[^1]: b\n\n    <!-- c -->d", "a[^1]\n\n[^1]: b\n\n    d"),
            ("<!-- ```\na\n``` --> b <!-- ` --> c `", " b  c `"),
            ("\\`<!-- a -->\\`", "\\`\\`"),
            (
                "- ```\n  <!-- a -->\n  ```\n\n<!-- b -->c",
                "- ```\n  <!-- a -->\n  ```\n\nc",
            ),
            ("> ```\n> a\n\n<!-- b -->c", "> ```\n> a\n\nc"),
            ("```\n<!-- a -->\n```\n<!-- b -->", "```\n<!-- a -->\n```\n"),
        ] {
            assert_eq!(without_html_comments(from), to, "{from:?}");
        }
        for same in [
            "`<!-- a -->`",
            "~~~html\n<!-- a -->\n~~~",
            "> ```\n> <!-- a -->\n> ```",
            "a\n\n    <!-- a -->",
            "\\<!-- a -->",
            "a <!-- b\n\n```mermaid\nA-->B\n```",
        ] {
            assert_eq!(without_html_comments(same), same);
        }
        let both = "a %% b %% <!-- c -->";
        assert_eq!(without_comments_for(both, Trust::Full), "a  <!-- c -->");
        assert_eq!(without_comments_for(both, Trust::Shared), "a  ");
    }

    /// What a plugin is handed for a reader: no field, tag or comment of the notes gives a hidden one away.
    #[test]
    fn a_readers_vault_never_names_a_hidden_note_in_a_field_or_a_comment() {
        let _on = crate::snapshot::pin(Default::default());
        let dir = tempfile::tempdir().unwrap();
        let note = "---\nin_a_row: [\"[[Hidden]]\", \"a, b\", \"[[Bram|the smith]]\", 3]\nunder:\n  - \"[[Hidden]]\"\n  - \"[[Bram]]\"\n\
                    maps:\n  - who: \"[[Hidden]]\"\n    why: debt\n  - who: \"[[Bram]]\"\n    why: work\n\
                    alone: \"[him](Hidden.md)\"\nsize: 12\n---\nOpen. %% #traitor [[Hidden]] %% <!-- #liar [[Hidden]] -->\n";
        for (name, text) in [
            ("A.md", note),
            ("Bram.md", ""),
            ("Hidden.md", "---\npublish: false\n---\n"),
        ] {
            std::fs::write(dir.path().join(name), text).unwrap();
        }
        let vault = Vault::open(dir.path()).unwrap();
        for trust in [Trust::Public, Trust::Shared] {
            let seen = for_reader(&vault, trust);
            let a = &seen.notes[seen.index_of("A.md").unwrap()];
            assert_eq!(a.field("in_a_row"), Some("[\"a, b\", \"[[Bram|the smith]]\", 3]"));
            assert_eq!(a.values("under"), ["[[Bram]]"]);
            assert_eq!(a.field("maps"), Some("\n  - who: \"[[Bram]]\"\n    why: work"));
            assert_eq!((a.field("alone"), a.field("size")), (None, Some("12")));
            assert!(a.tags().is_empty() && !a.body.contains("Hidden"), "{}", a.body);
        }
        assert_eq!(for_reader(&vault, Trust::Full).notes, vault.notes);
    }

    /// A field a note hides is gone for its readers, however the list is written, and so is the list.
    #[test]
    fn a_hidden_field_is_only_the_keepers() {
        let _on = crate::snapshot::pin(Default::default());
        for list in [
            "[curse, Location]",
            "\n  - curse\n  - \"location\"",
            "curse, location",
        ] {
            for key in ["hidden_fields", "Hidden_Fields"] {
                let dir = tempfile::tempdir().unwrap();
                let lamp =
                    format!("---\ncurse: drowns\nlocation: \"[[Vault]]\"\nkind: lamp\n{key}: {list}\n---\n");
                std::fs::write(dir.path().join("Lamp.md"), lamp).unwrap();
                std::fs::write(dir.path().join("Vault.md"), "").unwrap();
                let vault = Vault::open(dir.path()).unwrap();
                for trust in [Trust::Public, Trust::Shared] {
                    let seen = for_reader(&vault, trust);
                    let lamp = seen.index_of("Lamp.md").unwrap();
                    assert_eq!(
                        seen.notes[lamp].meta,
                        [("kind".into(), "lamp".into())],
                        "{key}: {list}"
                    );
                    assert!(seen.linked(lamp, "location").is_empty());
                }
                assert_eq!(for_reader(&vault, Trust::Full).notes, vault.notes);
            }
        }
    }
}
