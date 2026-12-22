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
use lorewright_handout_api as api;
use lorewright_plugin::contract::Contract;
use lorewright_plugin::{Command, CommandCx, Effect, Info, Kind, Plugin};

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
            experimental: false,
        }
    }

    fn services(&self) -> Vec<lorewright_plugin::Service> {
        vec![lorewright_handout_api::PAGES.offer(&PAGES)]
    }

    fn uses(&self) -> Vec<lorewright_plugin::contract::Use> {
        vec![lorewright_map_api::places::PICTURE.used("The map on a map handout")]
    }

    fn contracts(&self) -> Vec<Contract> {
        vec![
            Contract::new(api::NAME, api::VERSION, "Handout notes as pages to print")
                .answer(&api::ALL_PAGES, |seat, _| Ok(every_page(seat.vault))),
        ]
    }

    fn commands(&self) -> Vec<Command> {
        vec![
            Command {
                name: "handout",
                about: "<note> [--style S] [--paper A4|Letter] [--title|--no-title] [--out FILE.pdf|.png|.html] [--pdf|--png|--html] [--check] [--allow-unhidden]: write a handout for the players",
                help: concat!(
                    "Arguments:\n",
                    "  <note>            a handout note (or any note: then its whole public text)\n",
                    "Options:\n",
                    "  --style S         page style (default from the note's format; extra styles in .lorewright/handouts/)\n",
                    "  --paper A4|Letter paper size (default from the vault's settings)\n",
                    "  --title, --no-title  print the note's name as a title, or not\n",
                    "  --out FILE        where to write; the extension picks PDF, PNG or HTML\n",
                    "  --pdf|--png|--html  the kind, when --out is left out (default PDF, written beside the vault, kept out of git)\n",
                    "  --check           write nothing; report names the players aren't meant to see yet, missing pictures\n",
                    "  --allow-unhidden  write it even though a switched-off plugin (GM notes, Knowledge) would have kept part of it back\n",
                    "Needs Chrome or Edge for PDF and PNG. The players' part is the \"For the players\" callout.\n",
                    "Examples:\n",
                    "  lorewright handout \"The Reeve's Summons\" --check --json\n",
                    "  lorewright handout \"The Reeve's Summons\" --out summons.pdf"
                ),
                effect: Effect::Files,
                group: "",
                args: None,
                run: &run_handout,
            },
            Command {
                name: "handouts",
                about: "[--campaign C] [--from NOTE] [--export pdf|png|html]: the vault's handout notes (or a campaign's, or the ones a session links to), and write them all",
                help: concat!(
                    "Options:\n",
                    "  --campaign C        only this campaign's handouts\n",
                    "  --from NOTE         only the handouts this note (a session) links to\n",
                    "  --export pdf|png|html  also write each one\n",
                    "Examples:\n",
                    "  lorewright handouts --json\n",
                    "  lorewright handouts --from \"Session 3\" --export pdf"
                ),
                effect: Effect::FilesWith("--export"),
                group: "",
                args: None,
                run: &run_list,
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
            slots: &[],
            takes: None,
            make: view::make,
        }]
    }
}

/// The service other plugins read (`handout.pages`).
static PAGES: lorewright_handout_api::PageService = lorewright_handout_api::PageService {
    is_handout,
    html: |v, i| own_page(v, &Handout::read(v, i)),
};

/// What the contract `lorewright.handouts` answers.
fn every_page(vault: &Vault) -> Vec<api::Page> {
    (vault.notes.iter().enumerate())
        .filter(|(_, n)| is_handout(n))
        .map(|(i, n)| api::Page {
            note: n.rel.clone(),
            html: own_page(vault, &Handout::read(vault, i)),
        })
        .collect()
}

/// A handout as its page: its own style, titled as that style is, on the vault's paper.
fn own_page(vault: &Vault, h: &Handout) -> String {
    let style = page::style_for(&h.format);
    page::html(vault, h, style, titled(style), page::paper(&vault.root))
}

/// Whether a style prints the note's name at the top unless told otherwise: notices, guides and
/// plain pages do; letters and maps don't (their note's name is the GM's label, not written on them).
pub fn titled(style: &str) -> bool {
    matches!(style, "notice" | "guide" | "plain")
}

/// The handout notes note `i` links to in its text, in order: a session plan's handouts.
pub fn linked_handouts(vault: &Vault, i: usize) -> Vec<usize> {
    let mut out = Vec::new();
    for t in lorewright_core::note::links(&vault.notes[i].body) {
        let t = t.split('#').next().unwrap_or(&t).trim().to_string();
        if let Some(Target::Note(k)) = vault.resolve(&t)
            && k != i
            && is_handout(&vault.notes[k])
            && !out.contains(&k)
        {
            out.push(k);
        }
    }
    out
}

/// Write handout `i` in its own style, to its default place. The returned path is where it went.
pub fn export_one(
    vault: &Vault,
    root: &std::path::Path,
    i: usize,
    kind: export::Kind,
) -> Result<std::path::PathBuf, String> {
    let h = Handout::read(vault, i);
    let html = own_page(vault, &h);
    export::keep_out_of_git(root);
    export::write(
        &html,
        &export::default_out(root, &h.name, kind),
        kind,
        page::paper(root),
    )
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
    let mut allow_unhidden = false;
    let mut paper = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--style" => style = Some(it.next().ok_or("--style needs a name")?.clone()),
            "--out" => out = Some(std::path::PathBuf::from(it.next().ok_or("--out needs a file")?)),
            "--paper" => {
                let p = it.next().ok_or("--paper needs A4 or Letter")?;
                paper = Some(page::Paper::named(p).ok_or(format!("no paper '{p}': A4 or Letter"))?);
            }
            "--title" => title = Some(true),
            "--no-title" => title = Some(false),
            "--pdf" => kind = Some(export::Kind::Pdf),
            "--png" => kind = Some(export::Kind::Png),
            "--html" => kind = Some(export::Kind::Html),
            "--check" => check = true,
            "--allow-unhidden" => allow_unhidden = true,
            s if s.starts_with("--") => return Err(format!("unknown option {s}")),
            s if name.is_none() => name = Some(s.to_string()),
            s => return Err(format!("one note at a time ({s}?)")),
        }
    }
    let name = name.ok_or("which note? lorewright handout <note>")?;
    let i = find(cx.vault, &name)?;
    let h = Handout::read(cx.vault, i);
    if !allow_unhidden && !h.unkept.is_empty() && !check {
        return Err(format!(
            "refusing to write a handout: {} is off, so the players would read what it keeps back in {}.\nSwitch it back on (the Plugins page, or .lorewright/plugins.toml), or pass --allow-unhidden to print it anyway.",
            h.unkept.join(" and "),
            h.name
        ));
    }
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
                "missing_pictures": h.missing,
                "unkept": h.unkept,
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
        if !h.missing.is_empty() {
            s.push_str(&format!(
                "\n  pictures not in the vault (left off the page): {}",
                some(&h.missing)
            ));
        }
        if !h.unkept.is_empty() {
            s.push_str(&format!(
                "\n  {} is off: part of what prints is kept from the players while it is on",
                h.unkept.join(" and ")
            ));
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
    let out = out.unwrap_or_else(|| {
        export::keep_out_of_git(cx.root);
        export::default_out(cx.root, &h.name, kind)
    });
    let paper = paper.unwrap_or_else(|| page::paper(cx.root));
    let html = page::html(
        cx.vault,
        &h,
        &style,
        title.unwrap_or_else(|| titled(&style)),
        paper,
    );
    let written = export::write(&html, &out, kind, paper)?;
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

fn run_list(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let mut campaign = None;
    let mut from = None;
    let mut kind = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--campaign" => campaign = Some(it.next().ok_or("--campaign needs a name")?.clone()),
            "--from" => from = Some(it.next().ok_or("--from needs a note")?.clone()),
            "--export" => {
                let k = it.next().ok_or("--export needs pdf, png or html")?;
                kind = Some(
                    export::Kind::of(std::path::Path::new(&format!("x.{k}")))
                        .ok_or(format!("can't export as '{k}': pdf, png or html"))?,
                );
            }
            s => return Err(format!("unknown argument {s}")),
        }
    }
    let v = cx.vault;
    let field = |i: usize, k: &str| {
        v.notes[i]
            .field(k)
            .map(|x| lorewright_core::note::scalar(x).trim().to_string())
            .unwrap_or_default()
    };
    let mut list: Vec<usize> = match &from {
        Some(n) => linked_handouts(v, find(v, n)?),
        None => (0..v.notes.len()).filter(|&i| is_handout(&v.notes[i])).collect(),
    };
    if let Some(c) = &campaign {
        list.retain(|&i| field(i, "campaign").eq_ignore_ascii_case(c));
    }
    let mut rows = Vec::new();
    for &i in &list {
        let format = field(i, "format");
        let style = page::style_for(&format);
        let out = kind.map(|k| export_one(v, cx.root, i, k).map(|p| p.display().to_string()));
        rows.push((v.notes[i].stem.clone(), field(i, "campaign"), format, style, out));
    }
    if cx.json {
        return Ok(serde_json::Value::Array(
            rows.iter()
                .map(|(n, c, f, s, o)| {
                    let mut j = serde_json::json!({"note": n, "campaign": c, "format": f, "style": s});
                    match o {
                        Some(Ok(p)) => j["out"] = p.clone().into(),
                        Some(Err(e)) => j["error"] = e.clone().into(),
                        None => {}
                    }
                    j
                })
                .collect(),
        )
        .to_string());
    }
    if rows.is_empty() {
        return Ok(match from {
            Some(n) => format!("{n} links to no handout notes."),
            None => "No handout notes.".into(),
        });
    }
    Ok(rows
        .iter()
        .map(|(n, c, f, s, o)| {
            let tail = match o {
                Some(Ok(p)) => format!(" -> {p}"),
                Some(Err(e)) => format!(" FAILED: {e}"),
                None => String::new(),
            };
            format!("{n}  [{c}]  {f} -> {s}{tail}")
        })
        .collect::<Vec<_>>()
        .join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use lorewright_plugin::contract::Seat;
    use lorewright_plugin::{Plugins, Trust};

    #[test]
    fn every_handout_comes_as_a_page_without_the_gms_parts() {
        let mut vault = Vault::empty();
        let letter = "---\ncomponents: [handout]\nformat: letter\n---\n# Letter\n\nSealed.\n\n\
                      > [!quote] For the players\n> Come at once.\n\n## Behind the Screen\nA trap.\n";
        vault.put_many([
            ("Story/Letter.md", Some(letter)),
            ("Edda.md", Some("# Edda\n\nNo handout.\n")),
        ]);
        let on = Plugins::new(vec![&HANDOUT, &lorewright_gm_notes::GM_NOTES]);
        let pages = on.installed(&Default::default(), None).with(|| {
            let seat = Seat {
                vault: &vault,
                schema: None,
                reader: Trust::Full,
            };
            api::ALL_PAGES.ask(&seat, &api::Pages {}).unwrap()
        });
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].note, "Story/Letter.md");
        assert!(pages[0].html.contains("Come at once."));
        for kept in ["Sealed", "A trap"] {
            assert!(!pages[0].html.contains(kept), "{kept}");
        }
    }
}
