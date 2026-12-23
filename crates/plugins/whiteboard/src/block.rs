//! A board inside a note: a ` ```whiteboard ` block. It is written as a table's block is
//! (`lorewright-note-block`):
//!
//! ````markdown
//! ```whiteboard
//! board: The next chapter
//! ```
//! ````

use lorewright_core::Vault;
use lorewright_core::note::links;
use lorewright_drawing::{NOTE, still};
use lorewright_note_block::Spec;

use crate::canvas::{Board, Kind, Obj, Rect};
use crate::draw::{Hit, Moving, Scene, hit, title};
use crate::files::{self, Leads, leads};

/// The language of a board's block.
pub const LANG: &str = "whiteboard";

/// What a block asks for.
pub struct InNote {
    pub title: String,
    board: Result<String, String>,
}

impl InNote {
    pub fn new(text: &str) -> InNote {
        match Spec::read_some(text, &["title"], &["board"]) {
            Ok(spec) => InNote {
                board: match spec.own("board") {
                    "" => Err("say which board, like “board: The next chapter”".into()),
                    // As a link is well too.
                    said => Ok(links(said).into_iter().next().unwrap_or_else(|| said.into())),
                },
                title: spec.title,
            },
            Err(why) => InNote {
                title: String::new(),
                board: Err(why),
            },
        }
    }

    /// The path of the board it shows.
    pub fn find(&self, vault: &Vault) -> Result<String, String> {
        files::called(vault, self.board.as_ref().map_err(Clone::clone)?)
    }
}

/// How much of the canvas a board takes, with a little air round it.
pub fn extent(board: &Board) -> Rect {
    let r = board.bounds().unwrap_or(Rect::new(0., 0., 900., 560.));
    r.grown(30.)
}

/// The block as a picture, for exports and print.
pub fn picture(text: &str, vault: &Vault) -> Result<String, String> {
    let here = InNote::new(text);
    let path = here.find(vault)?;
    let (_, board) = files::read(vault, &path)?;
    if board.nodes.is_empty() {
        return Ok(String::new());
    }
    let scene = Scene {
        vault,
        board: &board,
        chosen: &[],
        moving: &Moving::default(),
        drawn: None,
        still: true,
    };
    let (arrows, words) = scene.arrows();
    let shapes = [scene.groups(), arrows, scene.cards(), words].concat();
    let to = |key: &str| match hit(key) {
        Hit::Card(id) => match board.node(id)?.kind() {
            Kind::File(f, _) => match leads(vault, f) {
                Leads::Note(i) => Some(format!("{NOTE}{}", vault.notes[i].stem)),
                _ => None,
            },
            Kind::Link(url) => Some(url.into()),
            _ => None,
        },
        _ => None,
    };
    let name = match here.title.as_str() {
        "" => files::name(&path),
        title => title,
    };
    let drawing = still(shapes, extent(&board).corners(), to).about(in_words(vault, name, &board));
    let said = match here.title.as_str() {
        "" => String::new(),
        title => format!("**{title}**\n\n"),
    };
    Ok(format!("{said}{}\n", drawing.markdown()))
}

/// What is on it, for those who can't see it.
fn in_words(vault: &Vault, name: &str, board: &Board) -> String {
    let called = |n: &Obj| title(vault, n);
    let cards: Vec<String> = board.cards().map(called).collect();
    let arrows = board.edges.iter().filter_map(|e| {
        let (a, b) = (board.node(e.from())?, board.node(e.to())?);
        let says = match e.text("label") {
            "" => String::new(),
            l => format!(" ({l})"),
        };
        Some(format!("{} leads to {}{says}.", called(a), called(b)))
    });
    let first = format!("The whiteboard {name}: {}.", cards.join(", "));
    std::iter::once(first).chain(arrows).collect::<Vec<_>>().join(" ")
}
