//! A table block as a plain Markdown table.

use lorewright_core::browse::{self, label};
use lorewright_core::note::Note;
use lorewright_core::query::values;
use lorewright_core::{Schema, Vault};
use lorewright_fields::name_in_link;
use lorewright_note_block::Spec;

use crate::{KEYS, fields};

/// The most rows written out where the block sets no limit.
const MOST: usize = 500;

/// The block's rows; nothing at all when there are none.
pub fn draw(
    text: &str,
    vault: &Vault,
    schema: Option<&Schema>,
    this: Option<usize>,
) -> Result<String, String> {
    let spec = Spec::read(text, KEYS)?;
    let picked = spec.pick(vault, schema, this)?;
    if picked.count() == 0 {
        return Ok(String::new());
    }
    let columns = fields(&spec, vault, schema, &picked);
    let numbers = |f: &String| {
        let said = picked
            .notes()
            .flat_map(|i| browse::cell_values(&vault.notes[i], f));
        let mut said = said.peekable();
        said.peek().is_some() && said.all(|v| v.replace(',', "").parse::<f64>().is_ok())
    };
    let mut out = String::new();
    if !spec.title.is_empty() {
        out.push_str(&format!("**{}**\n\n", spec.title));
    }
    out.push_str("| Name |");
    columns
        .iter()
        .for_each(|c| out.push_str(&format!(" {} |", escaped(&label(c)))));
    out.push_str("\n| --- |");
    for c in &columns {
        out.push_str(if numbers(c) { " ---: |" } else { " --- |" });
    }
    out.push('\n');
    let limit = spec.own("limit").parse().unwrap_or(MOST);
    let mut left = limit;
    for g in &picked.groups {
        if left == 0 {
            break;
        }
        if let Some(t) = &g.title {
            let title = group_title(t, &spec.group);
            out.push_str(&format!("| **{}** ({}) |", escaped(&title), g.notes.len()));
            out.push_str(&" |".repeat(columns.len()));
            out.push('\n');
        }
        for &i in g.notes.iter().take(left) {
            let n = &vault.notes[i];
            let link = match name_in_link(vault, &n.rel) {
                same if same == n.stem => format!("[[{same}]]"),
                path => format!("[[{path}\\|{}]]", n.stem),
            };
            out.push_str(&format!("| {link} |"));
            columns
                .iter()
                .for_each(|c| out.push_str(&format!(" {} |", cell(n, c))));
            out.push('\n');
        }
        left -= left.min(g.notes.len());
    }
    if picked.count() > limit {
        out.push_str(&format!("\n*{} more.*\n", picked.count() - limit));
    }
    Ok(out)
}

/// What a group is headed: its value, or that its notes have none.
pub fn group_title(value: &str, field: &str) -> String {
    match value {
        "" => format!("No {}", label(field).to_lowercase()),
        v => sentence(&v.replace('_', " ")),
    }
}

fn sentence(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

fn cell(note: &Note, field: &str) -> String {
    let said = values(note, field).into_iter().map(|v| v.trim().to_string());
    let said: Vec<String> = said.filter(|v| !v.is_empty()).map(|v| escaped(&v)).collect();
    said.join(", ")
}

/// Text that stays in its cell.
fn escaped(s: &str) -> String {
    s.replace("\\|", "|").replace('|', "\\|").replace('\n', " ")
}
