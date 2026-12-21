//! Writing aids: an experimental plugin, off by default, and the first to use the renderer and
//! completion hooks.
//!
//! - A ```` ```dice ```` block becomes a roll table. The first line may name the die and the
//!   table (`d20 Who's on the road`); each other line is one entry, and the die's faces are
//!   shared out between them in order.
//! - Typing `> [!` offers the callout types the switched-on plugins know.

use lorewright_core::complete::{CompleteCx, Completer, Completion};
use lorewright_core::render::Renderer;
use lorewright_plugin::{Info, Kind, Plugin};

pub struct WritingAids;

pub static WRITING_AIDS: WritingAids = WritingAids;

impl Plugin for WritingAids {
    fn info(&self) -> Info {
        Info {
            id: "writing-aids",
            name: "Writing aids",
            about: "dice tables from ```dice blocks, and callout types offered as you type `> [!`",
            kind: Kind::Tool,
            on_by_default: false,
            experimental: true,
        }
    }

    fn renderers(&self) -> Vec<Renderer> {
        vec![Renderer {
            lang: "dice",
            about: "a roll table: `d20 Title` on the first line, then one entry per line",
            run: &dice,
        }]
    }

    fn completions(&self) -> Vec<Completer> {
        vec![Completer {
            name: "callout types",
            run: &callout_types,
        }]
    }
}

/// A ```dice block as a Markdown table.
pub fn dice(_: &str, code: &str) -> Result<String, String> {
    let mut lines: Vec<&str> = code.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let mut faces = None;
    let mut title = "Result";
    if let Some(first) = lines.first()
        && let Some(rest) = first.strip_prefix('d').or_else(|| first.strip_prefix('D'))
    {
        let (n, t) = rest.split_once(' ').unwrap_or((rest, ""));
        if let Ok(n) = n.parse::<usize>() {
            faces = Some(n);
            if !t.trim().is_empty() {
                title = t.trim();
            }
            lines.remove(0);
        }
    }
    if lines.is_empty() {
        return Err("no entries to roll for".into());
    }
    let n = faces.unwrap_or(lines.len());
    if n < lines.len() {
        return Err(format!("a d{n} can't roll {} entries", lines.len()));
    }
    let mut out = format!("| d{n} | {title} |\n|---|---|\n");
    let (each, extra) = (n / lines.len(), n % lines.len());
    let mut at = 1;
    for (i, entry) in lines.iter().enumerate() {
        let size = each + usize::from(i < extra);
        let roll = if size == 1 {
            at.to_string()
        } else {
            format!("{at}–{}", at + size - 1)
        };
        out.push_str(&format!("| {roll} | {} |\n", entry.replace('|', "\\|")));
        at += size;
    }
    Ok(out.trim_end().to_string())
}

/// After `> [!`, the known callout types.
fn callout_types(cx: &CompleteCx) -> Vec<Completion> {
    let Some(open) = cx.line.rfind("[!") else {
        return Vec::new();
    };
    if !cx.line[..open].trim_start().starts_with('>') {
        return Vec::new();
    }
    let typed = &cx.line[open + 2..];
    if typed.contains(']') {
        return Vec::new();
    }
    let q = typed.to_lowercase();
    lorewright_plugin::callouts()
        .into_iter()
        .filter(|c| c.name.starts_with(&q))
        .map(|c| Completion {
            label: format!("{} ({})", c.name, c.label),
            insert: format!("{}] ", c.name),
            replace: typed.len(),
            detail: c.about.to_string(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rolls_share_out_the_faces() {
        assert_eq!(
            dice("dice", "d6 On the road\nWolves\nBandits\nA lost child\n").unwrap(),
            "| d6 | On the road |\n|---|---|\n| 1–2 | Wolves |\n| 3–4 | Bandits |\n| 5–6 | A lost child |"
        );
        assert_eq!(
            dice("dice", "a | b\nc").unwrap(),
            "| d2 | Result |\n|---|---|\n| 1 | a \\| b |\n| 2 | c |"
        );
        assert!(dice("dice", "d2\na\nb\nc").is_err());
        assert!(dice("dice", "d4").is_err());
    }

    #[test]
    fn offers_callouts_after_the_bang() {
        let cx = |line| CompleteCx {
            plugin: "writing-aids",
            vault: None,
            schema: None,
            note: None,
            line,
            frontmatter: false,
        };
        // No plugin callouts installed here: nothing to offer, and nothing outside a quote.
        assert!(callout_types(&cx("[!no")).is_empty());
        assert!(callout_types(&cx("> [!tip] done")).is_empty());
    }
}
