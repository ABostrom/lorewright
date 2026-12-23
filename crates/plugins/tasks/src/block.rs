//! A board inside a note: a ` ```board ` block, or one that every note of a kind carries. It is written
//! as a table's block is (`lorewright-note-block`), and shows tasks unless it says otherwise:
//!
//! ````markdown
//! ```board
//! via: about
//! where: priority == high
//! columns: To do, Doing
//! ```
//! ````

use std::collections::HashMap;

use lorewright_core::{Schema, Vault};
use lorewright_fields::name_in_link;
use lorewright_note_block::{Spec, words};
use lorewright_tasks_api::day;

use crate::board::{Board, Card, TASK};
use crate::{names, title_case};

/// The language of a board's block.
pub const LANG: &str = "board";
/// The keys a board has besides the ones every block has: which columns to show, and how many cards at
/// most where it is only read.
const KEYS: &[&str] = &["columns", "limit"];
/// The most cards written out where the block sets no limit, as for a table.
const MOST: usize = 500;

pub struct InNote {
    /// The note it is in, by path.
    pub this: Option<String>,
    pub spec: Spec,
    /// Why it can't be shown.
    pub problem: Option<String>,
}

/// What every task shown has, by the query, besides its column: a new one gets it too, so that it shows.
pub fn settled(spec: &Spec) -> Vec<(String, Vec<String>)> {
    let mut given = spec.settled();
    given.retain(|(f, _)| f != "status");
    given
}

fn read(text: &str) -> Result<Spec, String> {
    let mut spec = Spec::read(text, KEYS)?;
    if !spec.group.is_empty() {
        return Err("a board has no “group”: its columns are the status of its tasks".into());
    }
    if spec.from.is_empty() {
        spec.from = vec![TASK.into()];
    }
    Ok(spec)
}

impl InNote {
    pub fn new(text: &str, this: Option<String>) -> InNote {
        let (spec, problem) = match read(text) {
            Ok(spec) => (spec, None),
            Err(why) => (Spec::default(), Some(why)),
        };
        InNote { this, spec, problem }
    }

    /// The tasks it shows, by their notes' places in the vault, each with where it comes in the
    /// block's order.
    pub fn picked(&self, vault: &Vault, schema: Option<&Schema>) -> Result<HashMap<usize, usize>, String> {
        if let Some(why) = &self.problem {
            return Err(why.clone());
        }
        let this = self.this.as_ref().and_then(|t| vault.index_of(t));
        let picked = self.spec.pick(vault, schema, this)?;
        Ok(picked.notes().enumerate().map(|(at, i)| (i, at)).collect())
    }

    /// The board's cards that it shows, in its order.
    pub fn cards<'b>(
        &self,
        board: &'b Board,
        vault: &Vault,
        schema: Option<&Schema>,
    ) -> Result<Vec<&'b Card>, String> {
        let picked = self.picked(vault, schema)?;
        let mut cards: Vec<&Card> = (board.cards.iter())
            .filter(|c| picked.contains_key(&c.index))
            .collect();
        if self.spec.sort.is_some() {
            cards.sort_by_key(|c| (c.column, picked[&c.index]));
        }
        Ok(cards)
    }

    /// Which of the board's columns it shows: all of them, unless it names some.
    pub fn columns(&self, board: &Board) -> Result<Vec<usize>, String> {
        let named = words(self.spec.own("columns"));
        match named.is_empty() {
            true => Ok((0..board.columns.len()).collect()),
            false => named.iter().map(|n| board.named(n)).collect(),
        }
    }

    /// The same as a query, for the board in its own tab.
    pub fn query(&self, vault: &Vault) -> String {
        let this = self.this.as_ref().map(|t| name_in_link(vault, t));
        self.spec.ask(this.as_deref())
    }

    /// What a task made here has from the start, so that it shows here: a link to the note, and what
    /// `where` asks of them all.
    pub fn given(&self, vault: &Vault) -> Vec<(String, Vec<String>)> {
        let mut given = settled(&self.spec);
        if let (Some(via), Some(this)) = (self.spec.via.first(), &self.this) {
            given.retain(|(f, _)| f != via);
            given.push((via.clone(), vec![format!("[[{}]]", name_in_link(vault, this))]));
        }
        given
    }
}

/// The block as plain Markdown, for the website, exports and handouts: a list for each column. Nothing
/// at all when it has no tasks that the reader may see.
pub fn draw(
    text: &str,
    vault: &Vault,
    schema: Option<&Schema>,
    this: Option<String>,
) -> Result<String, String> {
    let here = InNote::new(text, this);
    let board = Board::read(vault, schema);
    let cards = here.cards(&board, vault, schema)?;
    let mut left = here.spec.own("limit").parse().unwrap_or(MOST);
    let mut more = 0;
    let mut out = String::new();
    for at in here.columns(&board)? {
        let inside: Vec<_> = cards.iter().filter(|c| c.column == at).collect();
        let shown = &inside[..left.min(inside.len())];
        left -= shown.len();
        more += inside.len() - shown.len();
        if shown.is_empty() {
            continue;
        }
        out.push_str(&format!("**{}**\n\n", board.columns[at]));
        out.extend(shown.iter().map(|c| line(vault, c)));
        out.push('\n');
    }
    if more > 0 {
        out.push_str(&format!("*{more} more.*\n\n"));
    }
    match here.spec.title.as_str() {
        title if !title.is_empty() && !out.is_empty() => Ok(format!("### {title}\n\n{out}")),
        _ => Ok(out),
    }
}

fn line(vault: &Vault, c: &Card) -> String {
    let t = &c.task;
    let link = match name_in_link(vault, &t.note) {
        same if same == t.name => format!("[[{same}]]"),
        path => format!("[[{path}|{}]]", t.name),
    };
    let mut about = Vec::new();
    if !t.done && t.priority != "normal" {
        about.push(title_case(&t.priority));
    }
    if !t.owner.is_empty() {
        about.push(t.owner.clone());
    }
    match t.done {
        true if !t.finished.is_empty() => about.push(day(&t.finished)),
        false if !t.due.is_empty() => about.push(format!("due {}", day(&t.due))),
        _ => {}
    }
    if !t.done && !t.waiting_for.is_empty() {
        about.push(format!("waits for {}", names(&t.waiting_for)));
    }
    let about = match about.is_empty() {
        true => String::new(),
        false => format!(" ({})", about.join(", ")),
    };
    let mark = if t.done { "x" } else { " " };
    format!("- [{mark}] {link}{about}\n")
}
