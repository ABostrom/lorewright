//! [Dataview](https://blacksmithgu.github.io/obsidian-dataview/) queries in a note, for vaults that
//! come from Obsidian with some: ` ```dataview ` blocks and `` `= this.field` ``.
//!
//! The other blocks that are views of the vault, which plugins draw (a table of notes:
//! [`lorewright_core::render::LiveBlock`]), and the views a kind of note carries
//! ([`lorewright_core::types::TypeView`]) are written out here too, by the same rules.
//!
//! A query is answered with Markdown (a table, a list, tasks) and never HTML, so the preview, the
//! website and exports all draw it as they draw the note. Nothing is ever written to the note. One
//! that can't be answered here says why, above the query as it was written.

mod eval;
mod functions;
mod lang;
mod pages;
mod run;
mod value;

use std::borrow::Cow;
use std::cell::OnceCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicI32, Ordering};

use lorewright_core::crash;
use lorewright_core::note::code_pieces;
use lorewright_core::render::{LiveBlock, live_blocks};
use lorewright_core::types::{Schema, TypeView};
use lorewright_core::vault::{Target, Vault};
use lorewright_core::visibility::{Trust, for_reader};

use pages::{Read, World};
use value::{Date, Row};

/// Seconds east of Greenwich. The programs that know the computer's own zone say so.
static ZONE: AtomicI32 = AtomicI32::new(0);

/// Say how many seconds east of Greenwich the reader is, so that `date(today)` is their day.
pub fn set_zone(seconds: i32) {
    ZONE.store(seconds, Ordering::Relaxed);
}

/// A moment, in seconds from 1970, as the reader's clock has it.
fn here(unix: i64) -> Date {
    Date::from_unix(unix + i64::from(ZONE.load(Ordering::Relaxed)))
}

/// Whether a text may have a query in it. Quick, and never wrongly no.
pub fn draws(md: &str) -> bool {
    md.contains("dataview") || md.contains("`=") || md.contains("`$=") || {
        let fenced = md.contains("```") || md.contains("~~~");
        fenced && live_blocks().iter().any(|b| md.contains(b.lang))
    }
}

/// The Markdown with every query replaced by its answer, for the vault's keeper: the whole vault
/// answers. `this` is the note it belongs to. For anyone else, see [`Reader`].
pub fn draw(md: &str, vault: &Vault, this: Option<usize>) -> String {
    Reader::new(vault, Trust::Full).draw(md, this)
}

/// Who queries are answered for. One trusted less than the vault's keeper is answered from what they
/// may read, and never told the name of a note kept from them.
pub struct Reader<'a> {
    whole: &'a Vault,
    trust: Trust,
    /// What they may read, worked out for the first query.
    readable: OnceCell<Cow<'a, Vault>>,
    /// What its queries have read of that so far. Reading it afresh for each note with a query makes a
    /// website of a few hundred such notes take minutes.
    read: OnceCell<Rc<Read>>,
    /// Whether the blocks plugins draw are left as they are written.
    leaves_live: bool,
}

impl<'a> Reader<'a> {
    pub fn new(vault: &'a Vault, trust: Trust) -> Reader<'a> {
        Reader {
            whole: vault,
            trust,
            readable: OnceCell::new(),
            read: OnceCell::new(),
            leaves_live: false,
        }
    }

    /// Leave the blocks that plugins draw as they are written: the app puts their panels there.
    pub fn leaves_live(mut self) -> Self {
        self.leaves_live = true;
        self
    }

    /// What the note's kinds show under its text ([`Schema::views`]), each under its title; nothing
    /// for one with nothing to show, and for one that no plugin that is on can draw.
    pub fn views(&self, schema: &Schema, this: usize) -> String {
        let mut out = String::new();
        for (_, view) in schema.views(&self.whole.notes[this].traits) {
            let live = live_blocks();
            let known = |lang: &String| {
                lang.eq_ignore_ascii_case("dataview")
                    || live.iter().any(|b| b.lang.eq_ignore_ascii_case(lang))
            };
            if !view.blocks.keys().all(known) {
                continue;
            }
            if self.leaves_live
                && let Some(titled) = titled(view)
            {
                out.push_str(&format!("\n\n{titled}"));
                continue;
            }
            let drawn = self.draw(&view.markdown(), Some(this));
            let drawn = drawn.trim();
            if !drawn.is_empty() && drawn != run::NOTHING {
                out.push_str(&format!("\n\n## {}\n\n{drawn}\n", view.title));
            }
        }
        out
    }

    /// [`draw`] for them; `this` is the note's place in the whole vault. The Markdown itself is
    /// taken as cut for them already.
    pub fn draw(&self, md: &str, this: Option<usize>) -> String {
        if !draws(md) {
            return md.to_string();
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        let vault = self.readable.get_or_init(|| for_reader(self.whole, self.trust));
        let this = this.and_then(|i| vault.index_of(&self.whole.notes[i].rel));
        let read = self.read.get_or_init(|| Read::new(vault));
        let mut world = World::new(vault, read.clone(), this, here(now));
        world.whole = (self.trust != Trust::Full).then_some(self.whole);
        let live = if self.leaves_live {
            Vec::new()
        } else {
            live_blocks()
        };
        draw_at(md, &world, &live, self.trust)
    }
}

/// A view that is one block with a panel of its own, which shows the title itself.
fn titled(view: &TypeView) -> Option<String> {
    let mut view = view.clone();
    let mut blocks = view.blocks.iter_mut();
    let (Some((lang, text)), None) = (blocks.next(), blocks.next()) else {
        return None;
    };
    if lang.eq_ignore_ascii_case("dataview") {
        return None;
    }
    let says = |l: &str| l.trim_start().to_lowercase().starts_with("title:");
    if !text.lines().any(says) {
        *text = format!("title: {}\n{}", view.title, text.trim_start_matches('\n'));
    }
    Some(view.markdown())
}

/// `md`, which a plugin wrote from what this reader may see, without the names of the notes kept
/// from them: a field of a note they may read can still link to one.
fn without_kept(md: &str, world: &World) -> String {
    let Some(whole) = world.whole else {
        return md.to_string();
    };
    let mut out = String::with_capacity(md.len());
    let mut rest = md;
    while let Some((before, after)) = rest.split_once("[[") {
        let Some((inner, tail)) = after.split_once("]]") else {
            break;
        };
        out.push_str(before);
        let target = inner.split(['|', '#', '^']).next().unwrap_or("");
        let target = target.trim().trim_end_matches('\\').trim();
        let known = |v: &Vault| matches!(v.resolve(target), Some(Target::Note(_)));
        if known(world.vault) || !known(whole) {
            out.push_str(&format!("[[{inner}]]"));
        }
        rest = tail;
    }
    out + rest
}

fn draw_at(md: &str, world: &World, live: &[LiveBlock], reader: Trust) -> String {
    let mut out = String::with_capacity(md.len());
    for piece in blocks(md, live) {
        match piece {
            Piece::Text(t) => out.push_str(&inline(t, world)),
            Piece::Query {
                whole,
                before,
                code,
                lang,
            } => {
                let shown = match live.iter().find(|b| b.lang.eq_ignore_ascii_case(&lang)) {
                    Some(b) => crash::catch(|| (b.draw)(world.vault, reader, world.this, &code))
                        .unwrap_or_else(|_| Err("the plugin that draws it crashed".into()))
                        .map(|md| without_kept(&md, world))
                        .unwrap_or_else(|why| trouble(&format!("This {lang}"), &why, whole, before)),
                    None => match lang.as_str() {
                        "dataviewjs" => Err(
                            "it is DataviewJS, which runs JavaScript, and only Obsidian can do that".into(),
                        ),
                        _ => lang::query(&code).and_then(|q| run::run(&q, world)),
                    }
                    .unwrap_or_else(|why| trouble("This Dataview query", &why, whole, before)),
                };
                // Blank lines around, so that a table straight after a paragraph is a table.
                let shown = format!("\n{shown}\n");
                for line in shown.split('\n') {
                    out.push_str(before);
                    out.push_str(line);
                    out.push('\n');
                }
                if !whole.ends_with('\n') {
                    out.pop();
                }
            }
        }
    }
    out
}

/// Why a block (`what`) has no answer, and the block.
fn trouble(what: &str, why: &str, whole: &str, before: &str) -> String {
    let query: Vec<&str> = whole
        .trim_end_matches('\n')
        .split('\n')
        .map(|l| l.strip_prefix(before).unwrap_or(l))
        .collect();
    format!(
        "> [!warning] {what} can't be shown\n> {}.\n\n{}",
        capital(why),
        query.join("\n")
    )
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

enum Piece<'a> {
    Text(&'a str),
    Query {
        whole: &'a str,
        /// The quote marks or spaces each of its lines starts with.
        before: &'a str,
        code: String,
        /// Its language, in small letters.
        lang: String,
    },
}

/// The text cut at its query blocks and those in `live`. Blocks of other languages stay in the text
/// around them.
fn blocks<'a>(md: &'a str, live: &[LiveBlock]) -> Vec<Piece<'a>> {
    let lines: Vec<&str> = md.split_inclusive('\n').collect();
    let mut out = Vec::new();
    let (mut start, mut at, mut i) = (0, 0, 0);
    while i < lines.len() {
        let inner = lines[i].trim_start_matches([' ', '\t', '>']);
        let before = &lines[i][..lines[i].len() - inner.len()];
        let mark = inner.chars().next().filter(|c| matches!(c, '`' | '~'));
        let long = mark.map_or(0, |m| inner.chars().take_while(|c| *c == m).count());
        if long < 3 || inner[long..].contains('`') {
            at += lines[i].len();
            i += 1;
            continue;
        }
        let closes = |l: &str| {
            let t = l.trim_start_matches([' ', '\t', '>']).trim_end();
            t.len() >= long && t.chars().all(|c| Some(c) == mark)
        };
        let end = (i + 1..lines.len()).find(|&k| closes(lines[k]));
        let last = end.unwrap_or(lines.len() - 1);
        let len: usize = lines[i..=last].iter().map(|l| l.len()).sum();
        let lang = inner[long..]
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_lowercase();
        // One still being typed, with no end yet, is left alone.
        let asks = lang == "dataview"
            || lang == "dataviewjs"
            || live.iter().any(|b| b.lang.eq_ignore_ascii_case(&lang));
        if end.is_some() && asks {
            if start < at {
                out.push(Piece::Text(&md[start..at]));
            }
            let code = lines[i + 1..last]
                .iter()
                .map(|l| {
                    l.strip_prefix(before)
                        .unwrap_or_else(|| l.trim_start_matches(['>', ' ']))
                })
                .collect();
            out.push(Piece::Query {
                whole: &md[at..at + len],
                before,
                code,
                lang,
            });
            start = at + len;
        }
        at += len;
        i = last + 1;
    }
    if start < md.len() {
        out.push(Piece::Text(&md[start..]));
    }
    out
}

/// `` `= this.age` `` in a line. Code that only looks like one (`` `= 5` ``) stays code.
fn inline(text: &str, world: &World) -> String {
    if !text.contains("`=") {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    for (piece, is_code) in code_pieces(text) {
        let ask = is_code
            .then_some(piece)
            .and_then(|p| p.strip_prefix("`=")?.strip_suffix('`'))
            .and_then(|q| lang::expression(q).ok())
            .filter(lang::reads);
        let row = Row {
            page: world.this,
            ..Default::default()
        };
        match ask.and_then(|e| eval::Env::new(world, &row).eval(&e).ok()) {
            Some(v) => out.push_str(&v.text(world)),
            None => out.push_str(piece),
        }
    }
    out
}

#[cfg(test)]
mod tests;
