//! Writing a handout out: the page as HTML, or as a PDF or a picture through the contract
//! `lorewright.print`.

use std::path::{Path, PathBuf};

use lorewright_core::Vault;
use lorewright_plugin::Trust;
use lorewright_plugin::clap::{self, ValueEnum};
use lorewright_plugin::contract::{Problem, Seat};
use lorewright_print_api as print;
use serde::{Deserialize, Serialize};

/// The vault's folder for exports.
pub const FOLDER: &str = "exports";

/// What to write.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Html,
    Pdf,
    Png,
}

impl Kind {
    pub fn ext(self) -> &'static str {
        match self {
            Kind::Html => "html",
            Kind::Pdf => "pdf",
            Kind::Png => "png",
        }
    }

    /// The kind a file name asks for, by its extension.
    pub fn of(path: &Path) -> Option<Kind> {
        match path.extension()?.to_str()?.to_lowercase().as_str() {
            "html" | "htm" => Some(Kind::Html),
            "pdf" => Some(Kind::Pdf),
            "png" => Some(Kind::Png),
            _ => None,
        }
    }
}

/// Where handouts go when no path is given.
pub fn folder(root: &Path) -> PathBuf {
    root.join(FOLDER).join("handouts")
}

/// Where an export goes when no path is given: `exports/handouts/<Note>.<ext>` in the vault.
pub fn default_out(root: &Path, name: &str, kind: Kind) -> PathBuf {
    let safe: String = name
        .chars()
        .map(|c| if "<>:\"/\\|?*".contains(c) { '_' } else { c })
        .collect();
    folder(root).join(format!("{safe}.{}", kind.ext()))
}

/// Write a handout to its default place, `exports/handouts/` in the vault. Exports are made again
/// whenever asked, so the first one also writes `exports/.gitignore`, which keeps them all out of git; a
/// vault that wants them committed can change it.
pub fn write_in_vault(
    html: &str,
    root: &Path,
    name: &str,
    kind: Kind,
    paper: crate::page::Paper,
) -> Result<PathBuf, String> {
    let ignore = root.join(FOLDER).join(".gitignore");
    if !ignore.exists() {
        let _ = std::fs::create_dir_all(root.join(FOLDER));
        let _ = std::fs::write(
            &ignore,
            "# Handouts and other exports are made again on demand: not committed.\n*\n",
        );
    }
    write(html, &default_out(root, name, kind), kind, paper)
}

/// Write `html` to `out` as `kind`. For a PDF or a picture it asks whoever provides
/// `lorewright.print`; the picture is the first sheet of `paper`.
pub fn write(html: &str, out: &Path, kind: Kind, paper: crate::page::Paper) -> Result<PathBuf, String> {
    let file = match kind {
        Kind::Html => html.as_bytes().to_vec(),
        Kind::Pdf => printed(html, print::Kind::Pdf, paper)?,
        Kind::Png => printed(html, print::Kind::Png, paper)?,
    };
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(out, file).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(out.to_path_buf())
}

fn printed(html: &str, kind: print::Kind, paper: crate::page::Paper) -> Result<Vec<u8>, String> {
    // The page holds everything it shows, so whoever prints it needs no vault.
    let nothing = Vault::empty();
    let seat = Seat {
        vault: &nothing,
        schema: None,
        reader: Trust::Full,
    };
    let page = print::Page {
        html: html.into(),
        kind,
        width_mm: paper.w_mm,
        height_mm: paper.h_mm,
    };
    match print::PAGE.ask(&seat, &page) {
        Ok(p) => p.file(),
        Err(Problem::Unavailable) => Err(
            "PDFs and pictures need the Print plugin: switch it on in Plugins (HTML works without)".into(),
        ),
        Err(Problem::Failed(why)) => Err(why),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_and_paths() {
        assert_eq!(Kind::of(Path::new("x.PDF")), Some(Kind::Pdf));
        assert_eq!(Kind::of(Path::new("x.txt")), None);
        assert!(default_out(Path::new("/v"), "A/B: c", Kind::Png).ends_with("exports/handouts/A_B_ c.png"));
    }
}
