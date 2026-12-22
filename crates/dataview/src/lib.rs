//! [Dataview](https://blacksmithgu.github.io/obsidian-dataview/) queries in a note, for vaults that
//! come from Obsidian with some: ` ```dataview ` blocks and `` `= this.field` ``.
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
use std::sync::atomic::{AtomicI32, Ordering};

use lorewright_core::note::code_pieces;
use lorewright_core::vault::Vault;
use lorewright_core::visibility::{Trust, for_reader};

use pages::World;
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
    md.contains("dataview") || md.contains("`=") || md.contains("`$=")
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
}

impl<'a> Reader<'a> {
    pub fn new(vault: &'a Vault, trust: Trust) -> Reader<'a> {
        Reader {
            whole: vault,
            trust,
            readable: OnceCell::new(),
        }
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
        let mut world = World::new(vault, this, here(now));
        world.whole = Some(self.whole).filter(|_| self.trust != Trust::Full);
        draw_at(md, &world)
    }
}

fn draw_at(md: &str, world: &World) -> String {
    let mut out = String::with_capacity(md.len());
    for piece in blocks(md) {
        match piece {
            Piece::Text(t) => out.push_str(&inline(t, world)),
            Piece::Query {
                whole,
                before,
                code,
                js,
            } => {
                let answer = if js {
                    Err("it is DataviewJS, which runs JavaScript, and only Obsidian can do that".into())
                } else {
                    lang::query(&code).and_then(|q| run::run(&q, world))
                };
                let shown = answer.unwrap_or_else(|why| trouble(&why, whole, before));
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

/// Why a query has no answer, and the query.
fn trouble(why: &str, whole: &str, before: &str) -> String {
    let query: Vec<&str> = whole
        .trim_end_matches('\n')
        .split('\n')
        .map(|l| l.strip_prefix(before).unwrap_or(l))
        .collect();
    format!(
        "> [!warning] This Dataview query can't be shown\n> {}.\n\n{}",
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
        js: bool,
    },
}

/// The text cut at its query blocks. Blocks of other languages stay in the text around them.
fn blocks(md: &str) -> Vec<Piece<'_>> {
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
        if end.is_some() && (lang == "dataview" || lang == "dataviewjs") {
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
                js: lang == "dataviewjs",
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
        let ask = Some(piece)
            .filter(|_| is_code)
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
