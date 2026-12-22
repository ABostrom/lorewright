//! `lorewright handout` and `lorewright handouts`.

use std::path::{Path, PathBuf};

use lorewright_plugin::clap::{self, CommandFactory, Parser};
use lorewright_plugin::{Args, Command, CommandCx, Effect};
use serde_json::json;

use crate::export::{self, Kind};
use crate::{Handout, export_one, is_handout, linked_handouts, page, refusal, some, titled};

pub fn commands() -> Vec<Command> {
    vec![
        Command {
            name: "handout",
            about: "<note> [--style S] [--paper A4|Letter] [--title|--no-title] [--out FILE.pdf|.png|.html] [--pdf|--png|--html] [--check] [--allow-unhidden]: write a handout for the players",
            help: "",
            effect: Effect::Files,
            group: "",
            args: Some(Args {
                clap: &HandoutArgs::command,
                effects: &[],
            }),
            run: &run_handout,
        },
        Command {
            name: "handouts",
            about: "[--campaign C] [--from NOTE] [--export pdf|png|html]: the vault's handout notes (or a campaign's, or the ones a session links to), and write them all",
            help: "",
            effect: Effect::FilesWith("--export"),
            group: "",
            args: Some(Args {
                clap: &HandoutsArgs::command,
                effects: &[],
            }),
            run: &run_handouts,
        },
    ]
}

/// Write a handout for the players
///
/// It holds the "For the players" callout and what follows it, with the GM's parts kept off. PDFs and
/// pictures need the Print plugin, and Chrome or Edge.
#[derive(Parser)]
#[command(
    name = "handout",
    after_help = "Examples:\n  lorewright handout \"The Reeve's Summons\" --check --json\n  lorewright handout \"The Reeve's Summons\" --out summons.pdf"
)]
struct HandoutArgs {
    /// A handout note (or any note: then its whole public text)
    note: String,
    /// Page style (default from the note's format; extra styles in .lorewright/handouts/)
    #[arg(long, value_name = "S")]
    style: Option<String>,
    /// Paper size: A4 or Letter (default from the vault's settings)
    #[arg(long, value_name = "SIZE")]
    paper: Option<String>,
    /// Print the note's name as a title
    #[arg(long, conflicts_with = "no_title")]
    title: bool,
    /// Leave the title off
    #[arg(long)]
    no_title: bool,
    /// Where to write; the extension picks PDF, PNG or HTML
    #[arg(long, value_name = "FILE")]
    out: Option<PathBuf>,
    /// A PDF (what it is without --out: written to exports/handouts/ in the vault, kept out of git)
    #[arg(long, conflicts_with_all = ["png", "html"])]
    pdf: bool,
    /// A picture of the first page
    #[arg(long, conflicts_with = "html")]
    png: bool,
    /// The page itself
    #[arg(long)]
    html: bool,
    /// Write nothing; report names the players aren't meant to see yet, missing pictures
    #[arg(long)]
    check: bool,
    /// Write it even though a switched-off plugin (GM notes, Knowledge) would have kept part of it back
    #[arg(long)]
    allow_unhidden: bool,
}

/// List the vault's handout notes, and with --export write each one.
#[derive(Parser)]
#[command(
    name = "handouts",
    after_help = "Examples:\n  lorewright handouts --json\n  lorewright handouts --from \"Session 3\" --export pdf"
)]
struct HandoutsArgs {
    /// Only this campaign's handouts
    #[arg(long, value_name = "C")]
    campaign: Option<String>,
    /// Only the handouts this note (a session) links to
    #[arg(long, value_name = "NOTE")]
    from: Option<String>,
    /// Also write each one, to exports/handouts/
    #[arg(long, value_name = "KIND", ignore_case = true)]
    export: Option<Kind>,
}

fn run_handout(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let a: HandoutArgs = cx.parse(args)?;
    let i = cx.find(&a.note)?;
    let h = Handout::read(cx.vault, i);
    if let Some(why) = refusal(&h).filter(|_| !a.allow_unhidden && !a.check) {
        return Err(format!("{why}, or pass --allow-unhidden to print it anyway."));
    }
    let style = a.style.unwrap_or_else(|| page::style_for(&h.format).to_string());
    let styles = page::styles(cx.root);
    if !styles.contains(&style) {
        return Err(format!(
            "no style '{style}': {} (or add .lorewright/handouts/{style}.css)",
            styles.join(", ")
        ));
    }
    let paper = match &a.paper {
        Some(p) => page::Paper::named(p).ok_or(format!("no paper '{p}': A4 or Letter"))?,
        None => page::paper(cx.root),
    };
    let known = is_handout(&cx.vault.notes[i]);
    if a.check {
        return Ok(report(cx, &h, known, &style, None));
    }
    let kind = match (a.pdf, a.png, a.html) {
        (true, ..) => Kind::Pdf,
        (_, true, _) => Kind::Png,
        (.., true) => Kind::Html,
        _ => a.out.as_deref().and_then(Kind::of).unwrap_or(Kind::Pdf),
    };
    let title = a.title || (!a.no_title && titled(&style));
    let html = page::html(cx.vault, &h, &style, title, paper);
    let out = match a.out {
        Some(out) if cx.dry_run => out,
        None if cx.dry_run => export::default_out(cx.root, &h.name, kind),
        Some(out) => export::write(&html, &out, kind, paper)?,
        None => export::write_in_vault(&html, cx.root, &h.name, kind, paper)?,
    };
    Ok(report(cx, &h, known, &style, Some(&out)))
}

/// What was written, and what the GM should know about it. `known`: the note is a handout.
fn report(cx: &CommandCx, h: &Handout, known: bool, style: &str, out: Option<&Path>) -> String {
    if cx.json {
        let mut said = json!({
            "note": h.name,
            "style": style,
            "from_callout": h.from_callout,
            "out": out.map(|p| p.display().to_string()),
            "names": h.names,
            "unrevealed": h.unrevealed,
            "hidden": h.hidden,
            "missing_pictures": h.missing,
            "unkept": h.unkept,
            "warning": (!known).then_some("not a handout note"),
        });
        if cx.dry_run {
            said["dry_run"] = true.into();
        }
        return said.to_string();
    }
    let mut s = match out {
        Some(p) => format!("{} ({style}) -> {}", h.name, p.display()),
        None => format!("{} ({style})", h.name),
    };
    if out.is_some() && cx.dry_run {
        s.push_str(" (dry run, nothing written)");
    }
    if !known {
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
}

fn run_handouts(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let a: HandoutsArgs = cx.parse(args)?;
    let v = cx.vault;
    let field = |i: usize, k: &str| crate::handout::field(&v.notes[i], k);
    let mut list: Vec<usize> = match &a.from {
        Some(n) => linked_handouts(v, cx.find(n)?),
        None => (0..v.notes.len()).filter(|&i| is_handout(&v.notes[i])).collect(),
    };
    if let Some(c) = &a.campaign {
        list.retain(|&i| field(i, "campaign").eq_ignore_ascii_case(c));
    }
    let kind = a.export.filter(|_| !cx.dry_run);
    let mut rows = Vec::new();
    for &i in &list {
        let format = field(i, "format");
        let style = page::style_for(&format);
        let out = kind.map(|k| export_one(v, i, k).map(|p| p.display().to_string()));
        rows.push((v.notes[i].stem.clone(), field(i, "campaign"), format, style, out));
    }
    if cx.json {
        return Ok(serde_json::Value::Array(
            rows.iter()
                .map(|(n, c, f, s, o)| {
                    let mut j = json!({"note": n, "campaign": c, "format": f, "style": s});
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
        return Ok(match a.from {
            Some(n) => format!("{n} links to no handout notes."),
            None => "No handout notes.".into(),
        });
    }
    let mut lines: Vec<String> = rows
        .iter()
        .map(|(n, c, f, s, o)| {
            let tail = match o {
                Some(Ok(p)) => format!(" -> {p}"),
                Some(Err(e)) => format!(" FAILED: {e}"),
                None => String::new(),
            };
            format!("{n}  [{c}]  {f} -> {s}{tail}")
        })
        .collect();
    if a.export.is_some() && cx.dry_run {
        lines.push("(dry run, nothing written)".into());
    }
    Ok(lines.join("\n"))
}
