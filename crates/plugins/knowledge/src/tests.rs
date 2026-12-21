use std::path::PathBuf;

use lorewright_core::vault::Vault;
use lorewright_plugin::CommandCx;

use super::*;
use crate::model::{Belief, Case, Form, Holder, Knowledge, Truth};

/// A small world: Kas betrayed or didn't, the Council lies about it, scholars believe them.
fn world(tag: &str) -> (Vault, PathBuf) {
    let root = std::env::temp_dir().join(format!("lw-knowledge-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let notes: &[(&str, &str, &str)] = &[
        (
            "Kas",
            "components: [character]\nliving_status: alive",
            "Kas was a general.\n\n\
             > [!truth] The blade corrupted him ^kas-turned\n\
             > Vecna reforged the blade; it turned him.\n\n\
             > [!claim] Kas chose betrayal freely ^kas-chose\n\
             > truth:: false\n\
             > told_by:: [[Council]] (lie), [[Mira]]\n\
             > believed_by:: [[Scholars]]\n\
             > The court says Kas sought the throne.\n\n\
             > [!account] As the court tells it\n\
             > told_by:: [[Empire]] (lie)\n\
             > believed_by:: [[Imperials]]\n\
             > living_status:: deceased\n\
             > retells:: History\n\
             > Kas fell in battle, loyal to the last.\n\
             ^court\n\n\
             ## History\n\nKas vanished into the east.\n",
        ),
        ("Council", "components: [faction]", ""),
        ("Scholars", "components: [faction]", ""),
        ("Empire", "components: [faction]", ""),
        ("Imperials", "components: [culture]", ""),
        (
            "Mira",
            "components: [character]\nknows_false:\n  - \"[[Kas#^kas-chose]]\"",
            "",
        ),
        (
            "Ovid",
            "components: [character]\naffiliation:\n  - \"[[Scholars]]\"\ntells:\n  - \"[[Kas#^kas-turned]] (deceives)\"\n  - \"[[Kas#^nope]]\"",
            "",
        ),
        ("Tib", "components: [character]\nculture: \"[[Imperials]]\"", ""),
        (
            "Omen",
            "components: [claim]\ntruth: maybe\ntold_by:\n  - \"[[Council]]\"",
            "",
        ),
    ];
    for (name, fm, body) in notes {
        std::fs::write(root.join(format!("{name}.md")), format!("---\n{fm}\n---\n{body}")).unwrap();
    }
    (Vault::open(&root).unwrap(), root)
}

fn cx<'a>(v: &'a Vault, root: &'a PathBuf, json: bool) -> CommandCx<'a> {
    CommandCx {
        root,
        vault: v,
        schema: None,
        json,
        dry_run: false,
        force: false,
        quiet: false,
        command: "",
        exit: Default::default(),
    }
}

fn h(v: &Vault, name: &str) -> Holder {
    match v.resolve(name) {
        Some(lorewright_core::vault::Target::Note(i)) => Holder::Note(i),
        _ => panic!("{name}"),
    }
}

#[test]
fn reads_claims_and_works_out_cases() {
    let (v, _root) = world("cases");
    let k = Knowledge::of(&v);
    let kas = v.index_of("Kas.md").unwrap();
    let on = k.on(kas);
    assert_eq!(on.len(), 3);
    let turned = k.find(&v, "Kas#^kas-turned").unwrap();
    let chose = k.find(&v, "Kas#^kas-chose").unwrap();
    let court = k.find(&v, "Kas#^court").unwrap();
    assert_eq!(k.claims[turned].form, Form::Truth);
    assert!(k.claims[turned].secret());
    assert_eq!(k.claims[chose].truth, Truth::False);
    assert_eq!(k.claims[court].truth, Truth::False);
    assert_eq!(k.claims[court].field("living_status"), Some("deceased"));
    assert_eq!(k.find(&v, "^kas-chose"), Some(chose));

    let case = |who: &str, c: usize| Case::of(k.claims[c].truth, k.stance_of(&v, &h(&v, who), c).0);
    assert_eq!(case("Council", chose), Case::Lie);
    assert_eq!(case("Scholars", chose), Case::FalseBelief);
    assert_eq!(case("Empire", court), Case::Lie);
    assert_eq!(case("Ovid", turned), Case::DeceptiveTruth);
    // Ovid takes the scholars' belief, but doesn't become a teller.
    let (s, via) = k.stance_of(&v, &h(&v, "Ovid"), chose);
    assert_eq!(
        (s.belief, s.tells, via),
        (Belief::Believes, false, Some(v.index_of("Scholars.md").unwrap()))
    );
    assert_eq!(case("Tib", court), Case::FalseBelief);
    assert_eq!(case("Tib", turned), Case::Unaware);
    // Mira tells it in one place and knows it false in another: a mixed stance, not a guess.
    assert_eq!(k.stances(chose).1, vec![h(&v, "Mira")]);
    assert_eq!(k.dangling.len(), 1);
}

#[test]
fn changing_the_truth_relabels() {
    use crate::model::Stance;
    let lie = Stance::UNAWARE.with_word("lie").unwrap();
    assert_eq!(Case::of(Truth::False, lie), Case::Lie);
    assert_eq!(Case::of(Truth::True, lie), Case::AccidentalTruth);
    assert_eq!(Case::of(Truth::Open, lie), Case::Account);
    let sincere = Stance::UNAWARE.with_word("believes").unwrap();
    assert_eq!(Case::of(Truth::False, sincere), Case::FalseBelief);
    assert_eq!(Case::of(Truth::True, sincere), Case::Truth);
}

#[test]
fn commands_answer() {
    let (v, root) = world("cmds");
    let lies = cmd_lies(&cx(&v, &root, false), &[]).unwrap();
    assert!(lies.contains("Kas#^kas-chose"), "{lies}");
    assert!(lies.contains("told by Council"), "{lies}");
    assert!(lies.contains("believed by Scholars"), "{lies}");
    let by = cmd_lies(&cx(&v, &root, true), &["--by".into(), "Empire".into()]).unwrap();
    assert!(by.contains("Kas#^court") && !by.contains("kas-chose"), "{by}");
    let tib = cmd_believes(&cx(&v, &root, false), &["Tib".into(), "--false".into()]).unwrap();
    assert!(
        tib.contains("Kas#^court (false belief, as Imperials teaches)"),
        "{tib}"
    );
    let who = cmd_who_knows(&cx(&v, &root, false), &["Kas#^kas-chose".into()]).unwrap();
    assert!(who.contains("Ovid: false belief (as Scholars teaches)"), "{who}");
    let claims = cmd_claims(&cx(&v, &root, false), &["Ovid".into()]).unwrap();
    assert!(
        claims.contains("Kas#^kas-turned: tells to deceive, believes -> deceptive truth"),
        "{claims}"
    );
}

#[test]
fn view_as_hides_and_retells() {
    let (v, root) = world("view");
    let gm_free = cmd_view_as(&cx(&v, &root, false), &["Tib".into(), "Kas".into()]).unwrap();
    assert!(gm_free.contains("living_status: deceased"), "{gm_free}");
    assert!(gm_free.contains("Kas fell in battle"), "{gm_free}");
    assert!(!gm_free.contains("vanished into the east"), "{gm_free}");
    assert!(!gm_free.contains("Vecna"), "{gm_free}");
    assert!(!gm_free.contains("[!"), "{gm_free}");
    let scholar = cmd_view_as(&cx(&v, &root, false), &["Scholars".into(), "Kas".into()]).unwrap();
    assert!(
        scholar.contains("The court says Kas sought the throne."),
        "{scholar}"
    );
    assert!(scholar.contains("vanished into the east"), "{scholar}");
    assert!(scholar.contains("living_status: alive"), "{scholar}");
}

#[test]
fn checks_find_problems() {
    let (v, _root) = world("check");
    let schema = lorewright_core::Schema::default();
    let cx = lorewright_core::check::Cx::new(&v, &schema);
    let mut out = Vec::new();
    BadTruth.check(&cx, &mut out);
    MixedStance.check(&cx, &mut out);
    UnknownClaim.check(&cx, &mut out);
    let msgs: Vec<&str> = out.iter().map(|f| f.message.as_str()).collect();
    assert_eq!(msgs.len(), 3, "{msgs:?}");
    assert!(msgs[0].contains("truth 'maybe'"));
    assert!(msgs[1].contains("Mira both believes"));
    assert!(msgs[2].contains("[[Kas#^nope]]"));
}

#[test]
fn brings_claim_and_account_traits() {
    let (_v, root) = world("types");
    let types = root.join(".types");
    std::fs::create_dir_all(&types).unwrap();
    // The vault's own account trait wins over the plugin's.
    std::fs::write(
        types.join("account.toml"),
        "name = \"account\"\n[fields]\nmine = { type = \"text\" }\n",
    )
    .unwrap();
    let installed = lorewright_core::snapshot::Snapshot {
        types: KNOWLEDGE.types(),
        ..Default::default()
    };
    let _pinned = lorewright_core::snapshot::pin(installed.settled());
    let s = lorewright_core::Schema::load(&types).unwrap();
    assert!(s.traits["claim"].fields.contains_key("truth"));
    assert!(s.traits["account"].fields.contains_key("mine"));
    assert!(!s.traits["account"].fields.contains_key("about"));
}

/// What the site's test checked before the hook: secrets go, stance lines go, the claim's words stay.
#[test]
fn secrets_and_stances_are_hidden_from_the_public() {
    use lorewright_core::visibility::{Audience, cut_with};
    let md = "A.\n> [!truth] What happened ^t\n> The mill was burned.\n\nB.\n> [!truth] Known\n> secret:: false\n> Everyone knows.\n\n> [!claim] An accident ^c\n> truth:: false\n> told_by:: [[Aren]] (lie)\n> It was an accident.\n\n> [!claim] Hushed\n> secret:: true\n> Nobody says it.\n\nC.";
    let s = cut_with(md, Audience::Public, &KNOWLEDGE.visibility(md));
    assert!(!s.contains("mill was burned"), "{s}");
    assert!(s.contains("Everyone knows.") && !s.contains("secret::"), "{s}");
    assert!(
        s.contains("It was an accident.") && !s.contains("(lie)") && !s.contains("truth::"),
        "{s}"
    );
    assert!(!s.contains("Nobody says it"), "{s}");
    assert!(s.contains("A.") && s.contains("C."), "{s}");
    assert_eq!(cut_with(md, Audience::Gm, &KNOWLEDGE.visibility(md)), md);
}
