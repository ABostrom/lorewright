//! Tables: notes as rows and their fields as columns, edited like a spreadsheet. Every cell is a
//! field of a note, so what is typed is written there at once, and undone in one step.
//!
//! A table is a tab of its own, or stands inside a note as a ` ```table ` block. The website, exports and
//! handouts get the block as a plain Markdown table ([`markdown`]), of what their reader may see.
//!
//! What a block says is read by `lorewright-note-block`, and how a field is edited is
//! `lorewright-fields`; both are shared with other panels.

use lorewright_core::Schema;
use lorewright_core::browse;
use lorewright_core::vault::Vault;
use lorewright_note_block::{Picked, Spec, words};
use lorewright_plugin::contract::Contract;
use lorewright_plugin::{Info, Kind, Plugin, note_view};

pub mod grid;
pub mod markdown;
pub mod panel;

/// The language of a table's block.
pub const LANG: &str = "table";
/// The keys a table has besides the ones every block has.
pub const KEYS: &[&str] = &["columns", "limit"];

pub struct Tables;

pub static TABLES: Tables = Tables;

impl Plugin for Tables {
    fn info(&self) -> Info {
        Info::new(
            "tables",
            "Tables",
            "Notes in a table, edited like a spreadsheet: in a tab, or live inside a note",
            Kind::View,
        )
        .experimental()
    }

    fn panels(&self) -> Vec<lorewright_panel::PanelSpec> {
        vec![panel::spec()]
    }

    fn contracts(&self) -> Vec<Contract> {
        vec![
            Contract::new(
                note_view::NAME,
                note_view::VERSION,
                "Writes a table block out as Markdown, for the website and exports",
            )
            .answer(&note_view::DRAW, |seat, block| {
                let this = block.note.as_deref().and_then(|n| seat.vault.index_of(n));
                markdown::draw(&block.text, seat.vault, seat.schema, this)
            }),
        ]
    }
}

/// The fields a table shows, after the notes' names: those it names, or else the ones most often
/// filled in, without what every row has alike.
pub fn fields(spec: &Spec, vault: &Vault, schema: Option<&Schema>, rows: &Picked) -> Vec<String> {
    let named = words(spec.own("columns"));
    if !named.is_empty() {
        return named.into_iter().filter(|f| f != "name").collect();
    }
    let config = browse::Config::load(&vault.root);
    let ctx = browse::Ctx::new(&vault.notes, schema, &config);
    let state = browse::State {
        traits: spec.from.clone(),
        ..Default::default()
    };
    let all: Vec<usize> = rows.notes().collect();
    let mut fields: Vec<String> = browse::columns(&ctx, &state, &all)
        .into_iter()
        .map(|c| c.field)
        .collect();
    if fields.is_empty()
        && let Some(t) = spec.from.first().and_then(|t| schema?.traits.get(t))
    {
        // Nothing is filled in yet: what there is to fill in.
        fields = t.fields.keys().take(5).cloned().collect();
    }
    fields.retain(|f| *f != spec.group && !spec.via.contains(f));
    fields
}

/// What one of its notes is called: "member" in a note's own table of "Members", else "character", or
/// "note" when they are of several kinds.
pub fn one_of(spec: &Spec) -> String {
    let title = spec.title.to_lowercase();
    let single = title.chars().all(char::is_alphabetic) && !title.ends_with("ss");
    if let Some(one) = title.strip_suffix('s').filter(|_| single && !spec.via.is_empty()) {
        return match one.strip_suffix("ie") {
            Some(stem) => format!("{stem}y"),
            None => one.into(),
        };
    }
    match spec.from.as_slice() {
        [one] => one.replace(['_', '-'], " "),
        _ => "note".into(),
    }
}
