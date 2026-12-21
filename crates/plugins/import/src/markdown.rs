//! The `markdown` importer: a folder of plain `.md` files (an Obsidian vault, a notes folder), or
//! one file. Each file is a note named by its file name, keeping its frontmatter fields and its
//! folder under the source.

use lorewright_core::fm::list_items;
use lorewright_core::note::{Note, scalar};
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
        let walker = walkdir::WalkDir::new(cx.source).into_iter().filter_entry(|e| {
            let n = e.file_name().to_string_lossy();
            e.depth() == 0 || !(n.starts_with('.') || (e.file_type().is_dir() && SKIP.contains(&n.as_ref())))
        });
        for entry in walker {
            let entry = entry.map_err(|e| e.to_string())?;
            let p = entry.path();
            if entry.file_type().is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("md")) {
                let rel = p
                    .strip_prefix(cx.source)
                    .unwrap_or(p)
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join("/");
                files.push((rel, p.to_path_buf()));
            }
        }
    }
    files.sort();
    let mut out = Vec::new();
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
        let traits = if note.components.is_empty() {
            trait_.iter().cloned().collect()
        } else {
            note.components.clone()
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
        out.push(Imported {
            name: note.stem,
            traits,
            folder,
            fields,
            // What follows the frontmatter's closing line.
            body: note.body.strip_prefix('\n').unwrap_or(&note.body).to_string(),
        });
    }
    Ok(out)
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
