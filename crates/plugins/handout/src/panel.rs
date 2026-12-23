//! The Handout panel, as plain data (docs/Panels.md). On a handout note: a sketch of what the players
//! get, the GM's note on how the prop looks, what the text gives away, a style picker, and Export PDF,
//! Export image and Open in browser. On any other note: make a handout from it, for a campaign, and
//! export the handouts it links to.

use lorewright_core::Vault;
use lorewright_core::vault::Target;
use lorewright_panel::{
    Answer, Click, Cx, Dock, Event, Node, Panel, PanelSpec, Request, Value, button, card, column, divider,
    nothing, row, scroll, space, switch, text,
};

use crate::export::Kind;
use crate::handout::{Handout, is_handout};
use crate::jobs::{self, Export, Linked};
use crate::page;

pub fn spec() -> PanelSpec {
    PanelSpec::new("handout", "Handout", Dock::Centre, &|cx, _| {
        Box::new(HandoutPanel {
            styles: page::styles(&cx.vault.root),
            ..Default::default()
        })
    })
    .tip("The open handout as the players will get it: print it, or export a PDF or a picture")
    .icon("scroll-text")
    .was(&["HandoutView"])
}

/// The job running: there is one at a time.
const JOB: &str = "job";
const MADE: &str = "made";

#[derive(Default)]
struct HandoutPanel {
    /// The styles the vault can pick, its own among them.
    styles: Vec<String>,
    /// The style picked by hand, and for which note (its path); otherwise it follows `format:`.
    style: Option<(String, String)>,
    /// Whether to print the note's name at the top, and for which note; otherwise it follows the style.
    title: Option<(String, bool)>,
    /// What the last export or change did, and on which note.
    status: Option<(String, String)>,
    /// A job is writing.
    busy: bool,
    /// Show the page once it is written.
    then_open: bool,
    /// The name of the handout being made.
    making: String,
}

impl Panel for HandoutPanel {
    fn view(&mut self, cx: &Cx) -> Node {
        let Some(note) = cx.note else {
            return nothing("Open a handout note to see it as the players will.");
        };
        let Some(i) = cx.vault.index_of(&note.rel) else {
            return nothing("Open a handout note to see it as the players will.");
        };
        if !is_handout(note) {
            return self.offer(cx.vault, i);
        }
        let h = Handout::read(cx.vault, i);
        let style = self.style_of(&note.rel, &h);
        let titled = self.title_of(&note.rel, &style);
        let mut top = vec![self.toolbar(&style, titled), divider()];
        let said = for_the_gm(&h);
        if !said.is_empty() {
            top.push(column(said).gap(2.).prop("pad-x", 8).prop("pad-y", 4));
        }
        top.extend(self.status_line(&note.rel));
        // On its own ground, in the middle.
        let desk = row([sheet(&h, &style, titled).grow()]).prop("justify", "center");
        top.push(
            scroll("sheet", [desk.align("start").pad(14.)])
                .background("surface")
                .grow(),
        );
        column(top).gap(0.)
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        match event {
            Event::Clicked(click) => self.clicked(&click, cx),
            Event::Changed { key, value, .. } if key == "title" => {
                if let (Some(n), Value::Flag(on)) = (cx.note, value) {
                    self.title = Some((n.rel.clone(), on));
                }
            }
            Event::NoteOpened | Event::VaultChanged => self.styles = page::styles(&cx.vault.root),
            Event::Progress { key, line, .. } if key == JOB => {
                if let Some((_, status)) = &mut self.status {
                    *status = format!("Writing {line}…");
                }
            }
            Event::Done { key, result, .. } if key == JOB => self.written(result, cx),
            Event::Done { key, result, .. } if key == MADE => self.made(result.err(), cx),
            _ => cx.same(),
        }
    }
}

impl HandoutPanel {
    fn style_of(&self, note: &str, h: &Handout) -> String {
        match &self.style {
            Some((n, s)) if n == note => s.clone(),
            _ => page::style_for(&h.format).to_string(),
        }
    }

    fn title_of(&self, note: &str, style: &str) -> bool {
        match &self.title {
            Some((n, on)) if n == note => *on,
            _ => crate::titled(style),
        }
    }

    fn clicked(&mut self, click: &Click, cx: &mut Cx) {
        let Some(note) = cx.note else { return };
        let rel = note.rel.clone();
        let (what, rest) = click.key.split_once(':').unwrap_or((&click.key, ""));
        match what {
            "style" => self.style = Some((rel, rest.into())),
            "pdf" => self.export(Kind::Pdf, false, cx),
            "png" => self.export(Kind::Png, false, cx),
            "open" => self.export(Kind::Html, true, cx),
            "export-linked" => {
                self.start("Writing the PDFs…".into(), rel.clone(), false);
                cx.start(JOB, jobs::EXPORT_LINKED, &Linked { note: rel });
            }
            "stop" => cx.request(Request::Stop { key: JOB.into() }),
            // The button names its note: another may have been opened since it was drawn.
            "make" => match rest.strip_suffix(&rel).and_then(|c| c.strip_suffix('/')) {
                Some(campaign) => self.make(campaign, cx),
                None => cx.same(),
            },
            _ => cx.same(),
        }
    }

    fn start(&mut self, status: String, note: String, then_open: bool) {
        self.busy = true;
        self.then_open = then_open;
        self.status = Some((note, status));
    }

    /// Write the open handout as `kind` to its default place; `open` shows it after.
    fn export(&mut self, kind: Kind, open: bool, cx: &mut Cx) {
        let Some(i) = cx.note.and_then(|n| cx.vault.index_of(&n.rel)) else {
            return;
        };
        let note = cx.vault.notes[i].rel.clone();
        let style = self.style_of(&note, &Handout::read(cx.vault, i));
        let ask = Export {
            title: self.title_of(&note, &style),
            style,
            kind,
            note: note.clone(),
        };
        self.start(format!("Writing {}…", kind.ext().to_uppercase()), note, open);
        cx.start(JOB, jobs::EXPORT, &ask);
    }

    fn written(&mut self, result: Result<Answer, String>, cx: &mut Cx) {
        self.busy = false;
        let line = match result {
            Ok(a) => match a.json.filter(|_| self.then_open) {
                Some(path) => {
                    let path: String = serde_json::from_str(&path).unwrap_or_default();
                    let line = format!("Opened {path} in the browser. Print from there.");
                    cx.request(Request::OpenFile(path));
                    line
                }
                None => a.line,
            },
            Err(why) => why,
        };
        if let Some((_, status)) = &mut self.status {
            *status = line;
        }
    }

    /// A new handout note from the open one, for `campaign`.
    fn make(&mut self, campaign: &str, cx: &mut Cx) {
        let v = cx.vault;
        let Some(i) = cx.note.and_then(|n| v.index_of(&n.rel)) else {
            return;
        };
        let source = &v.notes[i].stem;
        let mut name = format!("{source} handout");
        let mut k = 2;
        while v.resolve(&name).is_some() {
            name = format!("{source} handout {k}");
            k += 1;
        }
        let body = crate::draft_body(v, i, &name);
        let asked = cx.change(MADE, &format!("Make a handout from {source}"), |ops| {
            ops.create(
                &["handout".to_string()],
                &name,
                &format!("Story/{campaign}/Handouts"),
                &[
                    ("campaign".to_string(), vec![campaign.to_string()]),
                    ("reveals".to_string(), vec![format!("[[{source}]]")]),
                ],
            )?;
            ops.set_body(&name, &body)
        });
        let line = match asked {
            Ok(()) => format!("Making {name}…"),
            Err(why) => why,
        };
        self.making = name;
        self.status = Some((v.notes[i].rel.clone(), line));
    }

    fn made(&mut self, trouble: Option<String>, cx: &mut Cx) {
        if let Some(why) = trouble {
            if let Some((_, status)) = &mut self.status {
                *status = why;
            }
            return;
        }
        let line = format!(
            "Made {}. Trim its text to what the players should see.",
            self.making
        );
        if let Some(Target::Note(n)) = cx.vault.resolve(&self.making) {
            let rel = cx.vault.notes[n].rel.clone();
            cx.open(&rel);
            self.status = Some((rel, line));
        }
    }

    fn status_line(&self, note: &str) -> Option<Node> {
        let (_, line) = self.status.as_ref().filter(|(n, s)| n == note && !s.is_empty())?;
        let mut parts = vec![small(line.as_str())];
        if self.busy {
            parts.push(button("stop", "Stop").style("ghost").small());
        }
        Some(row(parts).prop("pad-x", 8).prop("pad-y", 4))
    }

    /// On a note that isn't a handout: export the ones it links to, or make one from it.
    fn offer(&self, v: &Vault, i: usize) -> Node {
        let (name, rel) = (&v.notes[i].stem, &v.notes[i].rel);
        let mut all = vec![
            text(format!(
                "{name} isn't a handout. Make one from it: a new handout note whose text is what the website shows of {name}, for you to trim, with reveals set to {name}."
            ))
            .muted(),
        ];
        let linked = crate::linked_handouts(v, i);
        if !linked.is_empty() {
            let names: Vec<&str> = linked.iter().map(|&k| v.notes[k].stem.as_str()).collect();
            let n = names.len();
            all.push(
                text(format!(
                    "{name} links to {n} handout{}: {}.",
                    if n == 1 { "" } else { "s" },
                    names.join(", ")
                ))
                .muted(),
            );
            all.push(row([button(
                "export-linked",
                format!("Export them all as PDFs ({n})"),
            )
            .style("primary")
            .disabled(self.busy)
            .tip(
                "Each in its own style, to exports/handouts/: ready to print for the session",
            )]));
        }
        let campaigns = crate::campaigns(v);
        if campaigns.is_empty() {
            all.push(small(
                "Handouts belong to a campaign: make a campaign note under Story/ first.",
            ));
        } else {
            all.push(wrapped(campaigns.iter().map(|c| {
                button(format!("make:{c}/{rel}"), format!("Make a handout for {c}"))
            })));
        }
        all.extend(self.status_line(rel));
        column(all).gap(8.).pad(12.)
    }

    fn toolbar(&self, style: &str, titled: bool) -> Node {
        let styles = self.styles.iter().map(|s| {
            let on = s == style;
            let own = "This vault's own style";
            let tip = page::STYLES.iter().find(|(n, _)| n == s).map_or(own, |(_, t)| t);
            button(format!("style:{s}"), s.as_str())
                .style(if on { "primary" } else { "ghost" })
                .small()
                .tip(tip)
        });
        let export = |key: &str, label: &str, style: &str, tip: &str| {
            button(key, label)
                .style(style)
                .small()
                .disabled(self.busy)
                .tip(tip)
        };
        wrapped(
            styles
                .chain([
                    switch("title", "Title", titled).tip("Print the note's name at the top of the page"),
                    space().grow(),
                    export(
                        "pdf",
                        "Export PDF",
                        "primary",
                        "exports/handouts/<note>.pdf, every page",
                    ),
                    export(
                        "png",
                        "Export image",
                        "plain",
                        "exports/handouts/<note>.png, the first page, for a screen or a VTT",
                    ),
                    export(
                        "open",
                        "Open in browser",
                        "ghost",
                        "See the page exactly, and print it from the browser",
                    ),
                ])
                .collect::<Vec<_>>(),
        )
        .pad(4.)
    }
}

fn small(t: impl Into<String>) -> Node {
    text(t).style("small").muted()
}

fn wrapped(children: impl IntoIterator<Item = Node>) -> Node {
    row(children).prop("wrap", true).gap(4.)
}

/// What the GM should know and the page doesn't say: how the prop looks, and what the text gives away.
fn for_the_gm(h: &Handout) -> Vec<Node> {
    let mut out = Vec::new();
    if !h.from_callout {
        out.push(small(
            "No \"For the players\" callout: the whole note prints, less its Behind the Screen parts.",
        ));
    }
    if !h.prop.is_empty() {
        out.push(small(format!("The prop (not printed): {}", plain(&h.prop))));
    }
    if !h.unrevealed.is_empty() {
        out.push(small(format!(
            "Names, not in reveals: {}",
            crate::some(&h.unrevealed)
        )));
    }
    if !h.hidden.is_empty() {
        let line = format!("Names notes the public site hides: {}", crate::some(&h.hidden));
        out.push(small(line).colour("warning"));
    }
    if !h.unkept.is_empty() {
        let line = format!(
            "{} is off, so part of this page the players shouldn't read will print. Switch it on in Plugins.",
            h.unkept.join(" and ")
        );
        out.push(small(line).colour("danger"));
    }
    if !h.missing.is_empty() {
        let line = format!(
            "Pictures not in the vault (left off the page): {}",
            crate::some(&h.missing)
        );
        out.push(small(line).colour("warning"));
    }
    out
}

/// A sketch of the page. Its colours are the paper's own, whatever the theme.
fn sheet(h: &Handout, style: &str, titled: bool) -> Node {
    let parchment = style == "letter" || style == "notice";
    let align = if style == "notice" { "center" } else { "stretch" };
    let mut out = Vec::new();
    if titled {
        let title = text(h.name.as_str()).style("heading1");
        out.push(column([title]).align("center"));
    }
    let text_of_it = lorewright_drawing::in_words(&h.text);
    let paras: Vec<&str> = (text_of_it.split("\n\n").map(str::trim))
        .filter(|p| !p.is_empty())
        .collect();
    let last = paras.len().saturating_sub(1);
    for (k, para) in paras.into_iter().enumerate() {
        // A last paragraph all in italics is the signature: on the right in a letter.
        let sign = k == last
            && (style == "letter" || style == "aged")
            && para.lines().all(|l| {
                let t = l.trim();
                t.len() > 2 && t.starts_with('*') && t.ends_with('*')
            });
        let heads = lorewright_core::note::headings(para);
        let lines = para.lines().enumerate().filter_map(|(k, l)| {
            match heads.iter().find(|h| h.lines > 1 && h.has(k)) {
                Some(h) if h.line == k => Some(text(plain(&h.title())).style("heading3")),
                Some(_) => None,
                None => sketched(l.trim(), sign),
            }
        });
        out.push(column(lines).gap(0.).align(if sign { "end" } else { align }));
    }
    card(out)
        .gap(7.)
        // With the card's border, 28 from the paper's edge to the text.
        .pad(27.)
        .prop("max-width", 620)
        .colour("#2a2017")
        .background(if parchment { "#eeddb6" } else { "#fffdf8" })
}

/// One line of the page; none for the rule under a table's heading.
fn sketched(t: &str, sign: bool) -> Option<Node> {
    if ["|-", "| -", "|:"].iter().any(|r| t.starts_with(r)) {
        return None;
    }
    Some(if t.starts_with('#') {
        text(plain(t.trim_start_matches('#').trim())).style("heading3")
    } else if let Some(img) = t.strip_prefix("![[") {
        let name = img.trim_end_matches("]]");
        let name = name.split('|').next().unwrap_or(name);
        text(format!("[picture: {name}]"))
            .style("small")
            .prop("italic", true)
            .prop("opacity", 0.7)
    } else if let Some(b) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
        text(format!("•  {}", plain(b)))
    } else if t.starts_with('|') {
        let cells: Vec<&str> = t.trim_matches('|').split('|').map(str::trim).collect();
        text(plain(&cells.join("  ·  ")))
    } else {
        text(plain(t)).when(sign, |n| n.prop("italic", true))
    })
}

/// Markdown marks dropped, links as their words: the preview is a sketch of the page, the export
/// is the page itself.
pub(crate) fn plain(line: &str) -> String {
    let mut s = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(a) = rest.find("[[") {
        s.push_str(&rest[..a]);
        let after = &rest[a + 2..];
        match after.find("]]") {
            Some(b) => {
                let inner = &after[..b];
                let shown = inner.rsplit('|').next().unwrap_or(inner);
                s.push_str(shown.split('#').next().unwrap_or(shown));
                rest = &after[b + 2..];
            }
            None => {
                s.push_str(&rest[a..]);
                rest = "";
            }
        }
    }
    s.push_str(rest);
    s.replace("**", "").replace("__", "").replace(['*', '`'], "")
}

#[cfg(test)]
mod tests {
    #[test]
    fn plain_words() {
        assert_eq!(
            super::plain("**Bold** and [[A|the a]] and [[B#x]]"),
            "Bold and the a and B"
        );
    }
}
