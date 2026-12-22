//! The Claims panel, as plain data: for the open note, every claim written in it (its truth, and
//! who tells, believes or doubts it, marked lie, false belief or truth), then the claims elsewhere
//! that the note's person or group holds. "See as" shows the note as one of its holders would tell
//! it, "Every claim" lists the whole vault's, and "Add" writes a new one into the open note.

use std::collections::BTreeMap;

use lorewright_core::Vault;
use lorewright_panel::*;

use crate::model::{Case, Claim, Holder, Knowledge, Stance, Truth};
use crate::write::{NewClaim, with_claim};

pub fn spec() -> PanelSpec {
    PanelSpec {
        role: "claims",
        title: "Claims",
        tip: "The open note's claims: what is true, and who lies or is fooled",
        icon: "scale",
        home: Dock::Right,
        slots: vec![Slot {
            workspace: "Everything".into(),
            dock: Dock::Right,
            stack: 1,
            order: 2,
            height: Some(300.),
        }],
        takes: None,
        keys: &[],
        was: &["ClaimsView"],
        make: &make,
    }
}

pub fn make(_: &Cx, saved: Saved) -> Box<dyn Panel> {
    Box::new(Claims {
        all: saved.shared.text("mode") == Some("all"),
        draft: saved.own,
        ..Default::default()
    })
}

#[derive(Default)]
struct Claims {
    /// Worked out when first needed, and again once the vault has changed.
    knowledge: Option<Knowledge>,
    /// Showing a note as one of its holders tells it: the note's path, and [`holder_key`].
    see_as: Option<(String, String)>,
    /// Showing every claim in the vault, not just the open note's.
    all: bool,
    /// What a new claim says, typed before picking what kind it is.
    draft: String,
    /// The claim being written into the note, until that is done.
    adding: Option<String>,
    /// How the last "Add" went.
    said: String,
}

/// What each kind of new claim is called: its key, button and tooltip.
const KINDS: &[(NewClaim, &str, &str, &str)] = &[
    (
        NewClaim::False,
        "add-false",
        "Lie or rumour",
        "A claim that isn't true (truth:: false)",
    ),
    (
        NewClaim::Secret,
        "add-secret",
        "Secret",
        "A true thing only the GM knows ([!truth])",
    ),
    (
        NewClaim::Open,
        "add-open",
        "Open question",
        "Not settled either way (truth:: open)",
    ),
];

/// Names a holder for as long as it is the same one, whatever its index becomes.
fn holder_key(v: &Vault, h: &Holder) -> String {
    match h {
        Holder::Note(i) => format!("note:{}", v.notes[*i].rel),
        Holder::Name(n) => format!("name:{n}"),
    }
}

fn case_colour(c: Case) -> &'static str {
    match c {
        Case::Lie => "danger",
        Case::FalseBelief | Case::Partly => "warning",
        Case::Truth | Case::SeesThrough | Case::AccidentalTruth | Case::DeceptiveTruth => "success",
        Case::Doubted => "accent",
        Case::Account | Case::Unaware => "muted",
    }
}

fn truth_colour(t: Truth) -> &'static str {
    match t {
        Truth::True => "success",
        Truth::False => "danger",
        Truth::Partly => "warning",
        Truth::Open => "muted",
    }
}

fn small(t: impl Into<String>) -> Node {
    text(t).style("small")
}

/// What a claim says, or how a link names it.
fn title(v: &Vault, c: &Claim) -> String {
    if c.title.is_empty() {
        c.key(v)
    } else {
        c.title.clone()
    }
}

/// A claim's first line: what it says, then its marks.
fn head(said: Node, marks: impl IntoIterator<Item = Node>) -> Node {
    row([said.grow()]).children(marks).gap(8.).align("center")
}

/// Whether it is secret, and its truth.
fn marks(c: &Claim) -> Vec<Node> {
    let mut out = Vec::new();
    if c.secret() {
        out.push(badge("secret").colour("muted"));
    }
    out.push(badge(c.truth.word()).colour(truth_colour(c.truth)));
    out
}

fn case_mark(c: Case) -> Node {
    badge(c.word()).colour(case_colour(c))
}

/// Everyone with a stance on a claim in note `n`, each once.
fn holders(k: &Knowledge, n: usize) -> Vec<Holder> {
    let mut out: Vec<Holder> = Vec::new();
    for ci in k.on(n) {
        for h in k.stances(ci).0.into_keys() {
            if !out.contains(&h) {
                out.push(h);
            }
        }
    }
    out
}

/// The note as one holder tells it. Its fields are plain `field: value` lines, without the fences
/// or the components.
fn told(v: &Vault, k: &Knowledge, h: &Holder, n: usize) -> Node {
    let said = format!("{} as {} tells it", v.notes[n].stem, h.name(v)).to_uppercase();
    let mut lines = vec![head(small(said).muted(), [button("back", "Back").small()])];
    let mut fields = false;
    for (i, l) in crate::render::view_as(v, k, h, n).lines().enumerate() {
        if l == "---" && (i == 0 || fields) {
            fields = i == 0;
        } else if l.trim().is_empty() {
            lines.push(space().height(14.));
        } else if !(fields && l.starts_with("components:")) {
            lines.push(text(l).when(l.starts_with('#'), |t| t.style("strong")));
        }
    }
    column(lines).gap(2.)
}

/// The claims written in note `n`, and the ones elsewhere that it holds.
fn of_note(cx: &Cx, k: &Knowledge, n: usize) -> Vec<Node> {
    let v = cx.vault;
    let me = Holder::Note(n);
    let on = k.on(n);
    let held: Vec<(usize, Stance, Option<usize>)> = (0..k.claims.len())
        .filter(|&c| k.claims[c].note != n)
        .map(|c| {
            let (s, via) = k.stance_of(v, &me, c);
            (c, s, via)
        })
        .filter(|(_, s, _)| *s != Stance::UNAWARE)
        .collect();
    let stem = &v.notes[n].stem;
    if on.is_empty() && held.is_empty() {
        return vec![
            text(format!(
                "{stem} has no claims. Plain text is true: mark lies, false beliefs and secrets with \
                 [!claim] and [!truth] callouts."
            ))
            .muted(),
        ];
    }
    let mut out = Vec::new();
    let who = holders(k, n);
    if !who.is_empty() {
        let each = who.iter().map(|h| {
            let key = format!("see\t{}\t{}", v.notes[n].rel, holder_key(v, h));
            button(key, h.name(v)).small()
        });
        out.push(
            row([small("SEE AS").muted()])
                .children(each)
                .prop("wrap", true)
                .gap(4.)
                .align("center"),
        );
    }
    if !on.is_empty() {
        out.push(small("CLAIMS HERE").muted());
    }
    for ci in on {
        let c = &k.claims[ci];
        let (stances, mixed) = k.stances(ci);
        let each = stances.into_iter().map(|(h, s)| {
            let name = match &h {
                Holder::Note(i) => cx.link(&v.notes[*i]),
                Holder::Name(name) => text(name).muted(),
            };
            let mark = if mixed.contains(&h) {
                badge("mixed").colour("danger")
            } else {
                case_mark(Case::of(c.truth, s))
            };
            row([name, small(s.words()).muted().grow(), mark])
                .gap(8.)
                .align("center")
        });
        out.push(
            card([head(text(title(v, c)).style("strong"), marks(c))])
                .when(!c.text.is_empty(), |d| d.child(small(&c.text).muted()))
                .children(each)
                .gap(4.)
                .pad(8.),
        );
    }
    if !held.is_empty() {
        out.push(small(format!("{} HOLDS", stem.to_uppercase())).muted());
    }
    for (ci, s, via) in held {
        let c = &k.claims[ci];
        let via = via
            .map(|g| format!(" · as {} teaches", v.notes[g].stem))
            .unwrap_or_default();
        let from = &v.notes[c.note];
        out.push(
            card([
                head(text(title(v, c)), [case_mark(Case::of(c.truth, s))]),
                small(format!("{} · {}{via}", from.stem, s.words())).muted(),
            ])
            .key(format!("open\t{}\t{ci}", from.rel))
            .prop("clicks", true)
            .gap(2.)
            .pad(8.),
        );
    }
    out
}

/// Every claim in the vault, note by note: its truth, whether it's secret, and how many hold it as
/// a lie, a false belief or the truth.
fn every(v: &Vault, k: &Knowledge) -> Vec<Node> {
    if k.claims.is_empty() {
        return vec![
            text(
                "No claims in this vault yet. Plain text is true: mark lies, false beliefs and secrets \
                 with [!claim] and [!truth] callouts.",
            )
            .muted(),
        ];
    }
    let mut order: Vec<usize> = (0..k.claims.len()).collect();
    order.sort_by_key(|&c| (&v.notes[k.claims[c].note].stem, k.claims[c].line));
    let mut out = Vec::new();
    let mut last = None;
    for ci in order {
        let c = &k.claims[ci];
        let from = &v.notes[c.note];
        if last.replace(c.note) != Some(c.note) {
            out.push(small(from.stem.to_uppercase()).muted().prop("pad-y", 4));
        }
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for s in k.stances(ci).0.into_values() {
            *counts.entry(Case::of(c.truth, s).word()).or_default() += 1;
        }
        let counts: Vec<String> = counts.iter().map(|(w, n)| format!("{n} {w}")).collect();
        out.push(
            card([head(text(title(v, c)), marks(c))])
                .key(format!("open\t{}\t{ci}", from.rel))
                .when(!counts.is_empty(), |d| d.child(small(counts.join(" · ")).muted()))
                .prop("clicks", true)
                .gap(2.)
                .pad(8.),
        );
    }
    out
}

impl Claims {
    fn page(&mut self, cx: &Cx) -> Vec<Node> {
        let v = cx.vault;
        let k = self.knowledge.get_or_insert_with(|| Knowledge::of(v));
        let page = |name: &str, nodes: Vec<Node>| scroll(name, [column(nodes).gap(8.).pad(8.)]).grow();
        if self.all {
            return vec![page("every", every(v, k))];
        }
        let Some(n) = cx.note.and_then(|n| v.index_of(&n.rel)) else {
            return vec![nothing("Open a note to see its claims.")];
        };
        let rel = &v.notes[n].rel;
        let teller = self
            .see_as
            .as_ref()
            .filter(|(note, _)| note == rel)
            .and_then(|(_, h)| holders(k, n).into_iter().find(|x| holder_key(v, x) == *h));
        if let Some(h) = teller {
            return vec![page("told", vec![told(v, k, &h, n)])];
        }
        let kinds = KINDS.iter().map(|(_, key, label, tip)| {
            button(format!("{key}\t{rel}"), *label)
                .style("ghost")
                .small()
                .tip(*tip)
                .disabled(self.adding.is_some())
        });
        let mut form = column([
            input("draft", self.draft.clone())
                .prop("placeholder", "What is claimed or kept secret")
                .prop("live", true)
                .small(),
            row([small("Add as").muted()])
                .children(kinds)
                .prop("wrap", true)
                .gap(4.)
                .align("center"),
        ])
        .gap(4.)
        .pad(8.);
        if !self.said.is_empty() {
            form = form.child(small(&self.said).muted());
        }
        vec![form, page("claims", of_note(cx, k, n))]
    }

    /// Write the typed claim into the note as a callout. Who tells or believes it is filled in on
    /// the note afterwards.
    fn add(&mut self, kind: NewClaim, rel: &str, cx: &mut Cx) {
        let said = self.draft.trim().to_string();
        if said.is_empty() {
            self.said = "Type what is claimed first, then pick what it is.".into();
            return;
        }
        let Some(i) = cx.vault.index_of(rel) else {
            return;
        };
        let note = &cx.vault.notes[i];
        let body = with_claim(&note.body, kind, &said);
        let label = format!("claims: add \"{said}\" to {}", note.stem);
        match cx.change("add", &label, |ops| ops.set_body(rel, &body)) {
            Ok(()) => self.adding = Some(self.draft.clone()),
            Err(e) => self.said = format!("Not added: {e}"),
        }
    }

    fn clicked(&mut self, key: &str, cx: &mut Cx) {
        let parts: Vec<&str> = key.split('\t').collect();
        match parts.as_slice() {
            ["back"] => self.see_as = None,
            ["see", rel, h] => self.see_as = Some((rel.to_string(), h.to_string())),
            ["open", rel, _] => {
                self.all = false;
                cx.open(rel);
            }
            [add, rel] => {
                if let Some((kind, ..)) = KINDS.iter().find(|(_, k, ..)| k == add)
                    && self.adding.is_none()
                {
                    self.add(*kind, rel, cx);
                }
            }
            _ => {}
        }
    }
}

impl Panel for Claims {
    fn view(&mut self, cx: &Cx) -> Node {
        let page = self.page(cx);
        let on = if self.all { "all" } else { "note" };
        let mut show = [tab("note", "This note", []), tab("all", "Every claim", [])];
        show[usize::from(self.all)].children = vec![column(page).grow()];
        tabs("show", on, show).grow()
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        match event {
            Event::Clicked(c) => self.clicked(&c.key, cx),
            Event::Changed {
                key,
                value: Value::Text(value),
                ..
            } => match key.as_str() {
                "show" => self.all = value == "all",
                // The box shows it already.
                "draft" => {
                    self.draft = value;
                    cx.same();
                }
                _ => cx.same(),
            },
            Event::Done { key, result } if key == "add" => {
                let sent = self.adding.take();
                self.said = match result {
                    Ok(_) => {
                        // Unless more was typed meanwhile.
                        if sent.is_some_and(|s| s == self.draft) {
                            self.draft.clear();
                        }
                        "Added at the end of the note. Add who tells it there, e.g. told_by:: [[Name]] \
                         (lie). Undo takes it back."
                            .into()
                    }
                    Err(e) => format!("Not added: {e}"),
                };
            }
            Event::NoteOpened => self.said.clear(),
            Event::VaultChanged => self.knowledge = None,
            _ => cx.same(),
        }
    }

    fn save(&self) -> Saved {
        Saved {
            shared: Props::new().with("mode", if self.all { "all" } else { "note" }),
            own: self.draft.clone(),
        }
    }
}
