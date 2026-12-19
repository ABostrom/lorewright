//! The handout plugin: a handout note (the `handout` component) laid out as a page to give the
//! players, and written out as HTML, PDF or a picture. [`handout`] picks what goes on the paper
//! and keeps the GM's parts off it, [`page`] lays it out, [`export`] writes it. The CLI gets
//! `lorewright handout` and `lorewright handouts`; the app gets the Handout panel ([`view`],
//! behind the `ui` feature).

pub mod export;
pub mod handout;
pub mod page;
#[cfg(feature = "ui")]
pub mod view;

use lorewright_core::{Vault, vault::Target};
use lorewright_plugin::{Command, CommandCx, Info, Kind, Plugin};

pub use handout::{Handout, is_handout};

pub struct HandoutPlugin;

/// The plugin, for the app's and the CLI's lists.
pub static HANDOUT: HandoutPlugin = HandoutPlugin;

impl Plugin for HandoutPlugin {
    fn info(&self) -> Info {
        Info {
            id: "handout",
            name: "Handouts",
            about: "Handout notes as pages for the players: printed, as a PDF or as a picture, with the GM's parts kept off",
            kind: Kind::View,
            on_by_default: true,
        }
    }

    fn commands(&self) -> Vec<Command> {
        vec![
            Command {
                name: "handout",
                about: "handout <note> [--style S] [--title|--no-title] [--out FILE.pdf|.png|.html] [--check]: write a handout for the players",
                run: run_handout,
            },
            Command {
                name: "handouts",
                about: "handouts: the vault's handout notes, with their campaign and style",
                run: run_list,
            },
        ]
    }
}

#[cfg(feature = "ui")]
impl lorewright_plugin_ui::UiPlugin for HandoutPlugin {
    fn views(&self) -> Vec<lorewright_plugin_ui::ViewSpec> {
        vec![lorewright_plugin_ui::ViewSpec {
            panel: "HandoutView",
            label: "Handout",
            tooltip: "The open handout as the players will get it: print it, or export a PDF or a picture",
            home: lorewright_plugin_ui::DockPlacement::Center,
            make: view::make,
        }]
    }
}

/// Whether a style prints the note's name at the top unless told otherwise.
pub fn titled(style: &str) -> bool {
    style == "guide"
}

/// The campaigns handouts can belong to: folders under `Story/` holding a note with the
/// `campaign` component, by folder name (what a handout's `campaign:` holds).
pub fn campaigns(vault: &Vault) -> Vec<String> {
    let mut out: Vec<String> = vault
        .notes
        .iter()
        .filter(|n| n.components.iter().any(|c| c == "campaign"))
        .filter_map(|n| {
            let rest = n.rel.strip_prefix("Story/")?;
            let (dir, _) = rest.split_once('/')?;
            Some(dir.to_string())
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

/// The text of a new handout drawn from note `i`: what the website would show of it (the GM's
/// parts cut), inside a "For the players" callout, for the GM to trim.
pub fn draft_body(vault: &Vault, i: usize, title: &str) -> String {
    let note = &vault.notes[i];
    let public = handout::cut_hidden(&note.body);
    let mut lines: Vec<&str> = public.split('\n').collect();
    if let Some(k) = lines.iter().position(|l| l.starts_with("# ")) {
        lines.remove(k);
    }
    let text = lines.join("\n");
    let quoted: Vec<String> = text
        .trim()
        .split('\n')
        .map(|l| {
            if l.is_empty() {
                ">".to_string()
            } else {
                format!("> {l}")
            }
        })
        .collect();
    format!(
        "# {title}\n\n> [!quote] For the players\n{}\n\n## Behind the Screen\n",
        quoted.join("\n")
    )
}

fn find(vault: &Vault, name: &str) -> Result<usize, String> {
    match vault.resolve(name) {
        Some(Target::Note(i)) => Ok(i),
        _ => Err(match vault.suggest(name) {
            Some(s) => format!("no note called '{name}' (did you mean '{s}'?)"),
            None => format!("no note called '{name}'"),
        }),
    }
}

fn run_handout(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let mut name = None;
    let mut style = None;
    let mut title = None;
    let mut out = None;
    let mut kind = None;
    let mut check = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--style" => style = Some(it.next().ok_or("--style needs a name")?.clone()),
            "--out" => out = Some(std::path::PathBuf::from(it.next().ok_or("--out needs a file")?)),
            "--title" => title = Some(true),
            "--no-title" => title = Some(false),
            "--pdf" => kind = Some(export::Kind::Pdf),
            "--png" => kind = Some(export::Kind::Png),
            "--html" => kind = Some(export::Kind::Html),
            "--check" => check = true,
            s if s.starts_with("--") => return Err(format!("unknown option {s}")),
            s if name.is_none() => name = Some(s.to_string()),
            s => return Err(format!("one note at a time ({s}?)")),
        }
    }
    let name = name.ok_or("which note? lorewright handout <note>")?;
    let i = find(cx.vault, &name)?;
    let h = Handout::read(cx.vault, i);
    let style = style.unwrap_or_else(|| page::style_for(&h.format).to_string());
    if !page::styles(cx.root).contains(&style) {
        return Err(format!(
            "no style '{style}': {} (or add .lorewright/handouts/{style}.css)",
            page::styles(cx.root).join(", ")
        ));
    }
    let report = |out: Option<&std::path::Path>| -> String {
        if cx.json {
            return serde_json::json!({
                "note": h.name,
                "style": style,
                "from_callout": h.from_callout,
                "out": out.map(|p| p.display().to_string()),
                "names": h.names,
                "unrevealed": h.unrevealed,
                "hidden": h.hidden,
                "warning": (!is_handout(&cx.vault.notes[i])).then_some("not a handout note"),
            })
            .to_string();
        }
        let mut s = match out {
            Some(p) => format!("{} ({style}) -> {}", h.name, p.display()),
            None => format!("{} ({style})", h.name),
        };
        if !is_handout(&cx.vault.notes[i]) {
            s.push_str("\n  not a handout note: printing its whole public text");
        } else if !h.from_callout {
            s.push_str("\n  no \"For the players\" callout: printing the whole note");
        }
        if !h.unrevealed.is_empty() {
            s.push_str(&format!("\n  names, not in reveals: {}", some(&h.unrevealed)));
        }
        if !h.hidden.is_empty() {
            s.push_str(&format!(
                "\n  names notes the public site hides: {}",
                some(&h.hidden)
            ));
        }
        s
    };
    if check {
        return Ok(report(None));
    }
    let kind = kind
        .or_else(|| out.as_deref().and_then(export::Kind::of))
        .unwrap_or(export::Kind::Pdf);
    let out = out.unwrap_or_else(|| export::default_out(cx.root, &h.name, kind));
    let html = page::html(cx.vault, &h, &style, title.unwrap_or_else(|| titled(&style)));
    let written = export::write(&html, &out, kind)?;
    Ok(report(Some(&written)))
}

/// A list for one line: the first few, and how many more (`--json` has them all).
pub fn some(names: &[String]) -> String {
    const SHOW: usize = 8;
    if names.len() <= SHOW {
        return names.join(", ");
    }
    format!("{} and {} more", names[..SHOW].join(", "), names.len() - SHOW)
}

fn run_list(cx: &CommandCx, _: &[String]) -> Result<String, String> {
    let rows: Vec<(String, String, String, String)> = cx
        .vault
        .notes
        .iter()
        .filter(|n| is_handout(n))
        .map(|n| {
            let f = |k: &str| {
                n.field(k)
                    .map(|v| lorewright_core::note::scalar(v).trim().to_string())
                    .unwrap_or_default()
            };
            let format = f("format");
            (
                n.stem.clone(),
                f("campaign"),
                page::style_for(&format).to_string(),
                format,
            )
        })
        .collect();
    if cx.json {
        return Ok(serde_json::Value::Array(
            rows.iter()
                .map(|(n, c, s, f)| serde_json::json!({"note": n, "campaign": c, "style": s, "format": f}))
                .collect(),
        )
        .to_string());
    }
    if rows.is_empty() {
        return Ok("No handout notes.".into());
    }
    Ok(rows
        .iter()
        .map(|(n, c, s, f)| format!("{n}  [{c}]  {f} -> {s}"))
        .collect::<Vec<_>>()
        .join("\n"))
}
