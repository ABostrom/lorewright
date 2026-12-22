//! The knowledge plugin: what is true, what each person or group claims, and whether they believe
//! it. [`model`] reads claims and stances from the notes and works out the cases (lie, false
//! belief, accidental truth...). The CLI gets `claims`, `lies`, `believes`, `who-knows` and
//! `view-as`; the checker gets the knowledge rules; the app gets a Claims panel ([`panel`];
//! the gpui one it replaces is `view`, behind the `ui` feature).

use lorewright_core::check::{Cx, Finding, Level, Rule};
use lorewright_core::vault::{Target, Vault};
use lorewright_core::visibility::{Hidden, Trust, blocks};
use lorewright_knowledge_api as api;
use lorewright_plugin::contract::{Contract, Seat};
use lorewright_plugin::{
    Action, ActionCx, Callout, CheckRule, Command, CommandCx, Effect, Info, Kind, Plugin,
};
use serde_json::{Value, json};

pub mod model;
pub mod panel;
pub mod render;
#[cfg(feature = "ui")]
pub mod view;
pub mod write;

use model::{Case, Claim, Holder, Knowledge, Stance};

pub struct KnowledgePlugin;

/// The plugin, for the app's and the CLI's lists.
pub static KNOWLEDGE: KnowledgePlugin = KnowledgePlugin;

/// Claim tools: the right-click actions that turn selected words into a claim. Experimental and
/// off until a vault switches it on (Plugins page, or `lorewright plugins --on claim-tools`).
pub struct ClaimTools;

pub static CLAIM_TOOLS: ClaimTools = ClaimTools;

impl Plugin for ClaimTools {
    fn info(&self) -> Info {
        Info {
            id: "claim-tools",
            name: "Claim tools (experimental)",
            about: "Right-click selected words to make them a false claim, a secret truth or an open question",
            kind: Kind::Tool,
            on_by_default: false,
            experimental: true,
        }
    }

    /// Right-click on selected text: make it a false claim, a secret truth or an open question.
    fn actions(&self) -> Vec<Action> {
        let one = |id, label: &str, about| Action {
            id,
            label: label.to_string(),
            about,
            when: &lorewright_core::action::with_selection,
            run: &claim_from_selection,
        };
        vec![
            one(
                "claim-false",
                "Make it a false claim",
                "The selected words become a [!claim] callout with truth:: false, ready for who tells it",
            ),
            one(
                "claim-secret",
                "Make it a secret truth",
                "The selected words become a [!truth] callout, kept from the players",
            ),
            one(
                "claim-open",
                "Make it an open question",
                "The selected words become a [!claim] callout with truth:: open, never settled",
            ),
        ]
    }
}

impl Plugin for KnowledgePlugin {
    fn info(&self) -> Info {
        Info {
            id: "knowledge",
            name: "Knowledge",
            about: "Claims, truth and who believes what: lies and false beliefs worked out",
            kind: Kind::Tool,
            on_by_default: true,
            experimental: false,
        }
    }

    fn panels(&self) -> Vec<lorewright_panel::PanelSpec> {
        vec![panel::spec()]
    }

    fn contracts(&self) -> Vec<Contract> {
        vec![contract()]
    }

    fn check_rules(&self) -> Vec<&'static dyn CheckRule> {
        vec![&BadTruth, &MixedStance, &UnknownClaim]
    }

    fn types(&self) -> Vec<&'static str> {
        vec![
            include_str!("../types/claim.toml"),
            include_str!("../types/account.toml"),
        ]
    }

    fn commands(&self) -> Vec<Command> {
        vec![
            Command {
                name: "claims",
                about: "<note>: its claims, their truth, and who tells, believes or doubts them",
                help: concat!(
                    "Arguments:\n",
                    "  <note>      a note holding claims, or a person or group who holds some\n",
                    "The claims written in the note ([!truth], [!claim], [!account] callouts), whether each is true,\n",
                    "and each holder's stance (tells, believes, doubts, lie...). Format: docs/Knowledge.md.\n",
                    "Example:\n",
                    "  lorewright claims \"Fall of Ashford\" --json"
                ),
                effect: Effect::Reads,
                group: "",
                args: None,
                run: &cmd_claims,
            },
            Command {
                name: "lies",
                about: "[--by <holder>]: lies, who tells them and who believes them",
                help: concat!(
                    "Options:\n",
                    "  --by <holder>   only lies this person or group tells\n",
                    "Example:\n",
                    "  lorewright lies --by \"Lord Ashen\""
                ),
                effect: Effect::Reads,
                group: "",
                args: None,
                run: &cmd_lies,
            },
            Command {
                name: "believes",
                about: "<holder> [--false]: what a holder believes, with their groups' common beliefs",
                help: concat!(
                    "Arguments:\n",
                    "  <holder>    a person or group\n",
                    "Options:\n",
                    "  --false     only beliefs that are false\n",
                    "Includes what their faction, race or culture teaches them.\n",
                    "Example:\n",
                    "  lorewright believes \"Aldric Vey\" --false"
                ),
                effect: Effect::Reads,
                group: "",
                args: None,
                run: &cmd_believes,
            },
            Command {
                name: "who-knows",
                about: "<Note#^id>: every holder's stance on one claim",
                help: concat!(
                    "Arguments:\n",
                    "  <Note#^id>  one claim, by its note and block id\n",
                    "Every stance on the claim, then who holds it through their groups.\n",
                    "Example:\n",
                    "  lorewright who-knows \"Fall of Ashford#^fall\" --json"
                ),
                effect: Effect::Reads,
                group: "",
                args: None,
                run: &cmd_who_knows,
            },
            Command {
                name: "view-as",
                about: "<holder> <note>: the note as that holder would read it",
                help: concat!(
                    "Arguments:\n",
                    "  <holder>    a person or group\n",
                    "  <note>      the note to read\n",
                    "The note as the holder would read it: claims they hold as plain text, secrets and claims they've\n",
                    "never heard left out, accounts they believe told their way.\n",
                    "Example:\n",
                    "  lorewright view-as \"Aldric Vey\" \"Fall of Ashford\""
                ),
                effect: Effect::Reads,
                group: "",
                args: None,
                run: &cmd_view_as,
            },
        ]
    }

    fn callouts(&self) -> Vec<Callout> {
        vec![
            Callout {
                name: "truth",
                label: "Secret truth",
                about: "What really happened; kept from the players unless it says secret:: false",
                colour: "#3F8F5A",
                icon: "eye-off",
            },
            Callout {
                name: "claim",
                label: "Claim",
                about: "Something said about the world, with its truth and who tells or believes it",
                colour: "#C98A1B",
                icon: "message-circle-question-mark",
            },
            Callout {
                name: "account",
                label: "Account",
                about: "Another telling of the note, by someone who tells it differently",
                colour: "#7A6FB0",
                icon: "scroll-text",
            },
        ]
    }

    fn hides(&self) -> Option<lorewright_plugin::Hides> {
        Some(&hidden)
    }
}

/// For the players: a secret claim (a `[!truth]`, or any claim marked `secret:: true`) goes
/// whole; of the rest, the `key:: value` lines go, since they say who lies and who is fooled.
/// The claim's own words stay.
fn hidden(body: &str) -> Vec<Hidden> {
    let mut out = Vec::new();
    for b in blocks(body) {
        let kind = match b.callout() {
            Some(k @ ("truth" | "claim" | "account")) => k.to_string(),
            _ => continue,
        };
        let fields = b.fields(body);
        let secret = match fields.iter().find(|(_, k, _)| k.eq_ignore_ascii_case("secret")) {
            Some((_, _, v)) => matches!(v.to_lowercase().as_str(), "true" | "yes"),
            None => kind == "truth",
        };
        if secret {
            out.push(Hidden {
                lines: b.lines,
                from: Trust::Shared,
            });
        } else {
            out.extend(fields.into_iter().map(|(i, _, _)| Hidden {
                lines: i..i + 1,
                from: Trust::Shared,
            }));
        }
    }
    out
}

#[cfg(feature = "ui")]
impl lorewright_plugin_ui::UiPlugin for KnowledgePlugin {
    fn views(&self) -> Vec<lorewright_plugin_ui::ViewSpec> {
        vec![lorewright_plugin_ui::ViewSpec {
            panel: "ClaimsView",
            label: "Claims",
            tooltip: "The open note's claims: what is true, and who lies or is fooled",
            home: lorewright_plugin_ui::DockPlacement::Right,
            slots: const {
                &[lorewright_plugin_ui::Slot::new(
                    lorewright_plugin_ui::workspace::EVERYTHING,
                    lorewright_plugin_ui::DockPlacement::Right,
                )
                .under(300.)
                .order(2)]
            },
            takes: None,
            make: view::make,
        }]
    }
}

/// The right-click actions' run: wrap the selection in the open note's body.
fn claim_from_selection(cx: &ActionCx, ops: &mut lorewright_core::ops::Ops) -> Result<String, String> {
    let kind = match cx.action {
        "claim-false" => write::NewClaim::False,
        "claim-secret" => write::NewClaim::Secret,
        "claim-open" => write::NewClaim::Open,
        other => return Err(format!("no claim action called '{other}'")),
    };
    let n = cx.note.ok_or("open a note first")?;
    let sel = cx
        .selection
        .clone()
        .ok_or("select the words that are claimed first")?;
    let note = &cx.vault.notes[n];
    let body = write::wrap_selection(&note.body, sel, kind)?;
    ops.set_body(&note.stem, &body)?;
    Ok(match kind {
        write::NewClaim::False => "Made a false claim. Add who tells it: told_by:: [[Name]] (lie)",
        write::NewClaim::Secret => "Made a secret truth: kept from the players",
        write::NewClaim::Open => "Made an open question",
    }
    .to_string())
}

fn note(v: &Vault, name: &str) -> Result<usize, String> {
    match v.resolve(model::split_target(name).0) {
        Some(Target::Note(i)) => Ok(i),
        _ => Err(format!("no note called '{name}'")),
    }
}

fn holder(v: &Vault, name: &str) -> Holder {
    match v.resolve(name) {
        Some(Target::Note(i)) => Holder::Note(i),
        _ => Holder::Name(name.to_string()),
    }
}

/// `--flag value` taken out of the words, if given.
fn take_opt(args: &mut Vec<String>, flag: &str) -> Result<Option<String>, String> {
    match args.iter().position(|a| a == flag) {
        None => Ok(None),
        Some(i) if i + 1 < args.len() => {
            let v = args.remove(i + 1);
            args.remove(i);
            Ok(Some(v))
        }
        Some(_) => Err(format!("{flag} needs a value")),
    }
}

fn take_flag(args: &mut Vec<String>, flag: &str) -> bool {
    let had = args.iter().any(|a| a == flag);
    args.retain(|a| a != flag);
    had
}

/// What `lorewright.claims` answers. Claims say what is true and who lies, so only a reader of the whole
/// vault is told any: from a cut one, what was left would read as the truth.
fn contract() -> Contract {
    let open = |seat: &Seat| seat.reader == Trust::Full;
    Contract::new(
        api::NAME,
        api::VERSION,
        "What is true, what is only claimed, and who tells or believes it",
    )
    .answer(&api::CLAIMS, move |seat, of| {
        if !open(seat) {
            return Ok(Vec::new());
        }
        let v = seat.vault;
        let only = match &of.note {
            Some(rel) => Some(v.index_of(rel).ok_or_else(|| format!("no note at '{rel}'"))?),
            None => None,
        };
        let k = Knowledge::of(v);
        Ok((0..v.notes.len())
            .filter(|n| only.is_none_or(|o| o == *n))
            .flat_map(|n| k.on(n))
            .map(|c| claim_of(v, &k, c))
            .collect())
    })
    .answer(&api::SECRET_LINKS, move |seat, ask| {
        if !open(seat) {
            return Ok(Vec::new());
        }
        let v = seat.vault;
        let fields: Vec<&str> = ask.fields.iter().map(String::as_str).collect();
        let path = |i: usize| v.notes[i].rel.clone();
        Ok(Knowledge::of(v)
            .secret_links(v, &fields)
            .into_iter()
            .map(|(note, field, to)| api::SecretLink {
                note: path(note),
                field,
                to: path(to),
            })
            .collect())
    })
}

/// One claim, with every written stance and the case it makes.
fn claim_of(v: &Vault, k: &Knowledge, ci: usize) -> api::Claim {
    let c = &k.claims[ci];
    let (stances, clashes) = k.stances(ci);
    api::Claim {
        claim: c.key(v),
        title: c.title.clone(),
        truth: c.truth.word().into(),
        holders: stances
            .iter()
            .map(|(h, s)| api::Holding {
                holder: h.name(v),
                stance: s.words(),
                case: Case::of(c.truth, *s).word().into(),
            })
            .collect(),
        note: v.notes[c.note].rel.clone(),
        secret: c.secret(),
        text: c.text.clone(),
        mixed: clashes.iter().map(|h| h.name(v)).collect(),
    }
}

/// [`claim_of`] as JSON, for the CLI.
fn claim_json(v: &Vault, k: &Knowledge, ci: usize) -> Value {
    json!(claim_of(v, k, ci))
}

/// One claim as a few lines of text.
fn claim_text(v: &Vault, k: &Knowledge, ci: usize) -> String {
    let c = &k.claims[ci];
    let secret = if c.secret() { ", secret" } else { "" };
    let mut out = format!(
        "{} [{}{secret}]: {}\n",
        c.key(v),
        c.truth.word(),
        title_or_text(c)
    );
    let (stances, mixed) = k.stances(ci);
    for (h, s) in stances {
        if mixed.contains(&h) {
            out.push_str(&format!(
                "  {}: mixed (believes it and knows it false)\n",
                h.name(v)
            ));
            continue;
        }
        out.push_str(&format!(
            "  {}: {} -> {}\n",
            h.name(v),
            s.words(),
            Case::of(c.truth, s).word()
        ));
    }
    out
}

fn title_or_text(c: &Claim) -> String {
    if !c.title.is_empty() {
        return c.title.clone();
    }
    let first = c.text.lines().next().unwrap_or("");
    let mut s: String = first.chars().take(80).collect();
    if first.chars().count() > 80 {
        s.push('…');
    }
    s
}

fn cmd_claims(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let [name] = args else {
        return Err("usage: lorewright claims <note>".into());
    };
    let v = cx.vault;
    let n = note(v, name)?;
    let k = Knowledge::of(v);
    let on = k.on(n);
    // Claims elsewhere that this note's own fields take a stance on.
    let held: Vec<usize> = (0..k.claims.len())
        .filter(|&c| k.claims[c].note != n && k.stances(c).0.contains_key(&Holder::Note(n)))
        .collect();
    if cx.json {
        let about: Vec<Value> = on.iter().map(|&c| claim_json(v, &k, c)).collect();
        let held: Vec<Value> = held
            .iter()
            .map(|&c| {
                let s = k.stances(c).0[&Holder::Note(n)];
                json!({"claim": k.claims[c].key(v), "stance": s.words(), "case": Case::of(k.claims[c].truth, s).word()})
            })
            .collect();
        return Ok(json!({"note": v.notes[n].stem, "claims": about, "holds": held}).to_string());
    }
    let mut out = String::new();
    for c in &on {
        out.push_str(&claim_text(v, &k, *c));
    }
    if !held.is_empty() {
        out.push_str(&format!("{} holds:\n", v.notes[n].stem));
        for c in held {
            let s = k.stances(c).0[&Holder::Note(n)];
            out.push_str(&format!(
                "  {}: {} -> {}\n",
                k.claims[c].key(v),
                s.words(),
                Case::of(k.claims[c].truth, s).word()
            ));
        }
    }
    if out.is_empty() {
        out = format!(
            "{} has no claims, and holds none (plain text is true)\n",
            v.notes[n].stem
        );
    }
    Ok(out)
}

fn cmd_lies(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let mut args = args.to_vec();
    let by = take_opt(&mut args, "--by")?;
    if !args.is_empty() {
        return Err("usage: lorewright lies [--by <holder>]".into());
    }
    let v = cx.vault;
    let k = Knowledge::of(v);
    let by = by.map(|b| holder(v, &b));
    let mut rows = Vec::new();
    for (ci, c) in k.claims.iter().enumerate() {
        let (stances, mixed) = k.stances(ci);
        let liars: Vec<&Holder> = stances
            .iter()
            .filter(|(h, s)| Case::of(c.truth, **s) == Case::Lie && by.as_ref().is_none_or(|b| b == *h))
            .map(|(h, _)| h)
            .collect();
        if liars.is_empty() {
            continue;
        }
        let fooled: Vec<String> = stances
            .iter()
            .filter(|(h, s)| Case::of(c.truth, **s).is_false_held() && !mixed.contains(h))
            .map(|(h, _)| h.name(v))
            .collect();
        rows.push((
            c.key(v),
            liars.iter().map(|h| h.name(v)).collect::<Vec<_>>(),
            fooled,
            title_or_text(c),
        ));
    }
    if cx.json {
        let rows: Vec<Value> = rows
            .into_iter()
            .map(|(claim, told_by, believed_by, title)| {
                json!({"claim": claim, "title": title, "told_by": told_by, "believed_by": believed_by})
            })
            .collect();
        return Ok(json!(rows).to_string());
    }
    if rows.is_empty() {
        return Ok("no lies found\n".into());
    }
    let mut out = String::new();
    for (claim, told, fooled, title) in rows {
        out.push_str(&format!("{claim}: {title}\n  told by {}\n", told.join(", ")));
        if !fooled.is_empty() {
            out.push_str(&format!("  believed by {}\n", fooled.join(", ")));
        }
    }
    Ok(out)
}

fn cmd_believes(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let mut args = args.to_vec();
    let only_false = take_flag(&mut args, "--false");
    let [name] = &args[..] else {
        return Err("usage: lorewright believes <holder> [--false]".into());
    };
    let v = cx.vault;
    let k = Knowledge::of(v);
    let h = holder(v, name);
    let mut rows = Vec::new();
    for (ci, s, via) in k.world_view(v, &h) {
        let c = &k.claims[ci];
        let case = Case::of(c.truth, s);
        let holds = matches!(s.belief, model::Belief::Believes)
            || (s.tells && !s.deceive && s.belief != model::Belief::KnowsFalse);
        if !holds || (only_false && !case.is_false_held()) {
            continue;
        }
        rows.push((ci, s, via, case));
    }
    if cx.json {
        let rows: Vec<Value> = rows
            .iter()
            .map(|(ci, s, via, case)| {
                let c = &k.claims[*ci];
                let mut o = json!({"claim": c.key(v), "title": title_or_text(c), "truth": c.truth.word(), "stance": s.words(), "case": case.word()});
                if let Some(g) = via {
                    o["via"] = json!(v.notes[*g].stem);
                }
                o
            })
            .collect();
        return Ok(json!({"holder": h.name(v), "believes": rows}).to_string());
    }
    if rows.is_empty() {
        let what = if only_false {
            "nothing false"
        } else {
            "nothing beyond the plain truth"
        };
        return Ok(format!("{} believes {what} in the vault\n", h.name(v)));
    }
    let mut out = String::new();
    for (ci, _, via, case) in rows {
        let c = &k.claims[ci];
        let via = via
            .map(|g| format!(", as {} teaches", v.notes[g].stem))
            .unwrap_or_default();
        out.push_str(&format!(
            "{} ({}{via}): {}\n",
            c.key(v),
            case.word(),
            title_or_text(c)
        ));
    }
    Ok(out)
}

fn cmd_who_knows(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let [name] = args else {
        return Err("usage: lorewright who-knows <Note#^id>".into());
    };
    let v = cx.vault;
    let k = Knowledge::of(v);
    let ci = k.find(v, name).ok_or_else(|| {
        format!("no claim '{name}' (claims are named Note#^block-id, or by a claim note's name)")
    })?;
    if cx.json {
        return Ok(claim_json(v, &k, ci).to_string());
    }
    let mut out = claim_text(v, &k, ci);
    // Members who hold it through a group, so a GM sees how far it reaches.
    let (own, _) = k.stances(ci);
    let mut inherited = Vec::new();
    for i in 0..v.notes.len() {
        let h = Holder::Note(i);
        if own.contains_key(&h) {
            continue;
        }
        if let (s, Some(g)) = k.stance_of(v, &h, ci) {
            inherited.push(format!(
                "  {}: {} (as {} teaches)",
                v.notes[i].stem,
                Case::of(k.claims[ci].truth, s).word(),
                v.notes[g].stem
            ));
        }
    }
    if !inherited.is_empty() {
        out.push_str("Through their groups:\n");
        out.push_str(&inherited.join("\n"));
        out.push('\n');
    }
    Ok(out)
}

fn cmd_view_as(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let [who, name] = args else {
        return Err("usage: lorewright view-as <holder> <note>".into());
    };
    let v = cx.vault;
    let n = note(v, name)?;
    let k = Knowledge::of(v);
    let h = holder(v, who);
    let text = render::view_as(v, &k, &h, n);
    if cx.json {
        return Ok(json!({"holder": h.name(v), "note": v.notes[n].stem, "text": text}).to_string());
    }
    Ok(text)
}

/// A `truth::` value that isn't true, false, partly or open.
pub struct BadTruth;

impl Rule for BadTruth {
    fn kind(&self) -> &'static str {
        "unknown truth"
    }
    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        let k = cx.shared(Knowledge::of);
        for c in &k.claims {
            if let Some(t) = &c.bad_truth {
                out.push(Finding::new(
                    &cx.vault.notes[c.note].rel,
                    format!(
                        "{}: truth '{t}' is not true, false, partly or open",
                        c.key(cx.vault)
                    ),
                ));
            }
        }
    }
}

/// One holder written as both believing a claim and knowing it false. Two holders believing
/// opposite things is never a problem: that's how lore works.
pub struct MixedStance;

impl Rule for MixedStance {
    fn kind(&self) -> &'static str {
        "mixed stance"
    }
    fn default_level(&self) -> Level {
        Level::Warning
    }
    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        let v = cx.vault;
        let k = cx.shared(Knowledge::of);
        for ci in 0..k.claims.len() {
            for h in k.stances(ci).1 {
                out.push(Finding::new(
                    &v.notes[k.claims[ci].note].rel,
                    format!(
                        "{}: {} both believes it and knows it false",
                        k.claims[ci].key(v),
                        h.name(v)
                    ),
                ));
            }
        }
    }
}

/// `tells:` / `believes:`... on a holder pointing at a claim that isn't there.
pub struct UnknownClaim;

impl Rule for UnknownClaim {
    fn kind(&self) -> &'static str {
        "unknown claim"
    }
    fn default_level(&self) -> Level {
        Level::Warning
    }
    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        let v = cx.vault;
        let k = cx.shared(Knowledge::of);
        for (h, field, target) in &k.dangling {
            out.push(Finding::new(
                &v.notes[*h].rel,
                format!(
                    "{field}: [[{target}]] is not a claim (a [!claim] callout with that ^id, or a claim note)"
                ),
            ));
        }
    }
}

/// The stance a holder takes on a claim, worked out, for views.
pub fn case_for(v: &Vault, k: &Knowledge, h: &Holder, ci: usize) -> (Case, Stance, Option<usize>) {
    let (s, via) = k.stance_of(v, h, ci);
    (Case::of(k.claims[ci].truth, s), s, via)
}

#[cfg(test)]
mod tests;
