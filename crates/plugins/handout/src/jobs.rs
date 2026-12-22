//! The panel's long work: writing handouts out, which for a PDF or a picture waits on a browser.

use std::path::Path;

use lorewright_panel::Answer;
use lorewright_plugin::{Job, JobCx};
use serde::{Deserialize, Serialize};

use crate::export::{self, Kind};
use crate::{Handout, page};

pub const EXPORT: &str = "export";
pub const EXPORT_LINKED: &str = "export-linked";

/// What [`EXPORT`] is asked. It answers with the file's path in the vault as its JSON.
#[derive(Debug, Serialize, Deserialize)]
pub struct Export {
    /// The handout, by path.
    pub note: String,
    pub style: String,
    /// Print the note's name at the top.
    pub title: bool,
    pub kind: Kind,
}

/// What [`EXPORT_LINKED`] is asked: write every handout this note links to, as PDFs.
#[derive(Debug, Serialize, Deserialize)]
pub struct Linked {
    pub note: String,
}

pub fn jobs() -> Vec<Job> {
    vec![
        Job {
            name: EXPORT,
            about: "Writing a handout",
            run: &|cx, json| export_note(cx, &read(json)?),
        },
        Job {
            name: EXPORT_LINKED,
            about: "Writing handout PDFs",
            run: &|cx, json| export_linked(cx, &read(json)?),
        },
    ]
}

fn read<'a, T: Deserialize<'a>>(json: &'a str) -> Result<T, String> {
    serde_json::from_str(json).map_err(|e| e.to_string())
}

fn find(cx: &JobCx, note: &str) -> Result<usize, String> {
    cx.vault
        .index_of(note)
        .ok_or_else(|| format!("there is no note '{note}' now"))
}

fn export_note(cx: &JobCx, e: &Export) -> Result<Answer, String> {
    let h = Handout::read(cx.vault, find(cx, &e.note)?);
    cx.progress(&h.name, None)?;
    let root = &cx.vault.root;
    let paper = page::paper(root);
    let html = page::html(cx.vault, &h, &e.style, e.title, paper);
    let out = export::write_in_vault(&html, root, &h.name, e.kind, paper)?;
    Ok(Answer {
        line: format!("Wrote {}", out.display()),
        json: Some(serde_json::json!(inside(&out, root)).to_string()),
    })
}

/// A file's path in the vault, as `Request::OpenFile` takes it.
fn inside(file: &Path, root: &Path) -> String {
    let path = file.strip_prefix(root).unwrap_or(file);
    path.to_string_lossy().replace('\\', "/")
}

fn export_linked(cx: &JobCx, l: &Linked) -> Result<Answer, String> {
    let list = crate::linked_handouts(cx.vault, find(cx, &l.note)?);
    let n = list.len();
    let mut errors = Vec::new();
    for (k, i) in list.into_iter().enumerate() {
        let line = format!("{} of {n}: {}", k + 1, cx.vault.notes[i].stem);
        cx.progress(&line, Some(k as f32 / n as f32))?;
        errors.extend(crate::export_one(cx.vault, i, Kind::Pdf).err());
    }
    match errors.first() {
        Some(first) => Err(format!("{} of {n} failed: {first}", errors.len())),
        None => Ok(Answer {
            line: format!("Wrote {n} PDFs to {}", export::folder(&cx.vault.root).display()),
            json: None,
        }),
    }
}
