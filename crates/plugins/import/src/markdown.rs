//! The `markdown` importer: a folder of plain `.md` files (an Obsidian vault, a notes folder), or
//! one file. Each file is a note named by its file name, keeping its frontmatter fields and its
//! folder under the source.

use std::collections::HashMap;

use lorewright_core::fm::list_items;
use lorewright_core::mdlink;
use lorewright_core::note::{Note, scalar};
use lorewright_core::walk;
use lorewright_plugin::{ImportCx, Imported};

use crate::yes;

/// Folders an editor keeps its own files in, never notes.
const SKIP: &[&str] = &["node_modules", "__pycache__"];

pub fn import_markdown(cx: &ImportCx) -> Result<Vec<Imported>, String> {
    let trait_ = cx
        .options
        .get("trait")
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty());
    let flat = yes(cx.options, "flat");
    let mut files: Vec<(String, std::path::PathBuf)> = Vec::new();
    if cx.source.is_file() {
        let name = cx
            .source
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        files.push((name, cx.source.to_path_buf()));
    } else {
        let found = walk::files(cx.source, |p, folder| {
            let n = p.file_name().unwrap_or_default().to_string_lossy();
            !(n.starts_with('.') || (folder && SKIP.contains(&n.as_ref())))
        });
        for p in found.map_err(|e| format!("{}: {e}", cx.source.display()))? {
            if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("md")) {
                let rel = p
                    .strip_prefix(cx.source)
                    .unwrap_or(&p)
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join("/");
                files.push((rel, p));
            }
        }
    }
    files.sort();
    let mut out: Vec<Imported> = Vec::new();
    for (rel, path) in files {
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
        let rel = format!(
            "{}.md",
            rel.strip_suffix(".md")
                .or(rel.strip_suffix(".MD"))
                .unwrap_or(&rel)
        );
        let note = Note::parse(rel.clone(), &text);
        let traits = if note.traits.is_empty() {
            trait_.iter().cloned().collect()
        } else {
            note.traits.clone()
        };
        let folder = match rel.rsplit_once('/') {
            Some((dir, _)) if !flat => dir.to_string(),
            _ => String::new(),
        };
        let fields = note
            .meta
            .iter()
            .filter(|(k, _)| k != "components")
            .map(|(k, raw)| (k.clone(), values(raw)))
            .collect();
        let mut read = Imported::new(note.stem);
        read.traits = traits;
        read.folder = folder;
        read.fields = fields;
        // What follows the frontmatter's closing line.
        read.body = note.body.strip_prefix('\n').unwrap_or(&note.body).to_string();
        out.push(read);
    }
    if yes(cx.options, "wikilinks") {
        wikilinks(&mut out);
    }
    Ok(out)
}

/// Write the notes' Markdown links to each other as `[[links]]`. GitHub's name for a heading
/// (`#second-part`) goes back to its words.
fn wikilinks(notes: &mut [Imported]) {
    let headings: HashMap<String, Vec<String>> = notes
        .iter()
        .map(|n| {
            let all = lorewright_core::ops::headings(&n.body);
            (n.name.to_lowercase(), all.into_iter().map(|h| h.1).collect())
        })
        .collect();
    let heading = |note: &str, anchor: &str| {
        let there = headings.get(&note.to_lowercase())?;
        there.iter().find(|h| mdlink::is_heading(anchor, h)).cloned()
    };
    for n in notes {
        n.body = mdlink::to_wikilinks(&n.body, heading);
    }
}

/// A raw frontmatter value as items: a list's items, or a scalar as one (none if empty).
pub(crate) fn values(raw: &str) -> Vec<String> {
    let raw = raw.trim();
    let is_list =
        (raw.starts_with('[') && !raw.starts_with("[[")) || raw.starts_with('-') || raw.contains('\n');
    if is_list {
        list_items(raw)
    } else {
        let v = scalar(raw);
        if v.is_empty() {
            Vec::new()
        } else {
            vec![v.to_string()]
        }
    }
}
