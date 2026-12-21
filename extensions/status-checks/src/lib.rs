//! An example Lorewright extension: two checker rules about `status:`, an action that mends one
//! of them, and one command.

use lorewright_extension_api::{self as lw, ActionContext, ActionResult, Edit, Extension, Finding, vault};

/// Words of text a note needs before it stops counting as empty.
const ENOUGH_WORDS: usize = 40;

struct StatusChecks;

fn status(note: &str) -> String {
    vault::field_values(note, "status")
        .into_iter()
        .next()
        .unwrap_or_default()
        .to_lowercase()
}

/// Words of prose in the body, leaving out headings, callout markers and the map block.
fn words(note: &str) -> usize {
    let body = vault::body(note).unwrap_or_default();
    let mut in_block = false;
    body.lines()
        .filter(|l| {
            let t = l.trim();
            if t.starts_with("%%") {
                in_block = !in_block || t.ends_with("end %%");
                return false;
            }
            !in_block && !t.starts_with('#') && !t.starts_with("> [!")
        })
        .map(|l| l.split_whitespace().count())
        .sum()
}

impl Extension for StatusChecks {
    fn new() -> Self {
        StatusChecks
    }

    fn run_check(&self, check: &str) -> Result<Vec<Finding>, String> {
        let notes = vault::note_names();
        let found = match check {
            "empty-canon" => notes
                .into_iter()
                .filter(|n| status(n) == "canon" && words(n) == 0)
                .map(|n| Finding::new(n, "marked canon but has no text yet"))
                .collect(),
            "grown-stub" => notes
                .into_iter()
                .filter_map(|n| {
                    let w = words(&n);
                    (status(&n) == "stub" && w >= ENOUGH_WORDS)
                        .then(|| {
                            Finding::new(n, format!("marked as a stub but has {w} words: draft?"))
                                .with_action("mark-draft")
                        })
                })
                .collect(),
            _ => return Err(format!("no check called '{check}'")),
        };
        Ok(found)
    }

    fn run_action(&self, action: &str, cx: &ActionContext) -> Result<ActionResult, String> {
        if action != "mark-draft" {
            return Err(format!("no action called '{action}'"));
        }
        // On the open note, or on the note of the finding it mends.
        let note = cx
            .note
            .clone()
            .or_else(|| cx.finding.as_ref().map(|f| f.note.clone()))
            .ok_or("open a note first")?;
        Ok(ActionResult::new(
            format!("{note} is now a draft"),
            vec![Edit::set(&note, "status", &["draft"])],
        ))
    }

    fn run_command(&self, command: &str, args: &[String], json: bool) -> Result<String, String> {
        if command != "stubs" {
            return Err(format!("no command called '{command}'"));
        }
        let mut stubs: Vec<String> = vault::note_names()
            .into_iter()
            .filter(|n| status(n) == "stub")
            .filter(|n| args.first().is_none_or(|c| vault::has_component(n, c)))
            .collect();
        stubs.sort();
        lw::log(&format!("status-checks: {} stubs", stubs.len()));
        if json {
            let items: Vec<String> = stubs
                .iter()
                .map(|s| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"")))
                .collect();
            return Ok(format!("{{\"stubs\":[{}]}}", items.join(",")));
        }
        if stubs.is_empty() {
            return Ok("No stubs.".into());
        }
        Ok(format!("{} stubs\n{}", stubs.len(), stubs.join("\n")))
    }
}

lw::register_extension!(StatusChecks);
