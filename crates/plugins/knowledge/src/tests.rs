use std::path::PathBuf;

use lorewright_core::vault::Vault;
use lorewright_plugin::CommandCx;

use super::*;
use crate::model::{Belief, Case, Form, Holder, Knowledge, Truth};

/// A small world: Kip betrayed or didn't, the Council lies about it, scholars believe them.
fn world(tag: &str) -> (Vault, PathBuf) {
    let root = std::env::temp_dir().join(format!("lw-knowledge-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let notes: &[(&str, &str, &str)] = &[
        (
            "Kip",
            "components: [character]\nliving_status: alive",
            "Kip was a general.\n\n\
             > [!truth] The blade corrupted him ^kip-turned\n\
             > Velda reforged the blade; it turned him.\n\n\
             > [!claim] Kip chose betrayal freely ^kip-chose\n\
             > truth:: false\n\
             > told_by:: [[Council]] (lie), [[Mira]]\n\
             > believed_by:: [[Scholars]]\n\
             > The court says Kip sought the throne.\n\n\
             > [!account] As the court tells it\n\
             > told_by:: [[Empire]] (lie)\n\
             > believed_by:: [[Lowlanders]]\n\
             > living_status:: deceased\n\
             > retells:: History\n\
             > Kip fell in battle, loyal to the last.\n\
             ^court\n\n\
             ## History\n\nKip vanished into the east.\n",
        ),
        ("Council", "components: [faction]", ""),
        ("Scholars", "components: [faction]", ""),
        ("Empire", "components: [faction]", ""),
        ("Lowlanders", "components: [culture]", ""),
        (
            "Mira",
            "components: [character]\nknows_false:\n  - \"[[Kip#^kip-chose]]\"",
            "",
        ),
        (
            "Ovid",
            "components: [character]\naffiliation:\n  - \"[[Scholars]]\"\ntells:\n  - \"[[Kip#^kip-turned]] (deceives)\"\n  - \"[[Kip#^nope]]\"",
            "",
        ),
        ("Tib", "components: [character]\nculture: \"[[Lowlanders]]\"", ""),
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

fn cx<'a>(v: &'a Vault, root: &'a std::path::Path, json: bool) -> CommandCx<'a> {
    CommandCx::new(root, v, None, "").json(json)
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
    let kip = v.index_of("Kip.md").unwrap();
    let on = k.on(kip);
    assert_eq!(on.len(), 3);
    let turned = k.find(&v, "Kip#^kip-turned").unwrap();
    let chose = k.find(&v, "Kip#^kip-chose").unwrap();
    let court = k.find(&v, "Kip#^court").unwrap();
    assert_eq!(k.claims[turned].form, Form::Truth);
    assert!(k.claims[turned].secret());
    assert_eq!(k.claims[chose].truth, Truth::False);
    assert_eq!(k.claims[court].truth, Truth::False);
    assert_eq!(k.claims[court].field("living_status"), Some("deceased"));
    assert_eq!(k.find(&v, "^kip-chose"), Some(chose));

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
    assert!(lies.contains("Kip#^kip-chose"), "{lies}");
    assert!(lies.contains("told by Council"), "{lies}");
    assert!(lies.contains("believed by Scholars"), "{lies}");
    let by = cmd_lies(&cx(&v, &root, true), &["--by".into(), "Empire".into()]).unwrap();
    assert!(by.contains("Kip#^court") && !by.contains("kip-chose"), "{by}");
    let tib = cmd_believes(&cx(&v, &root, false), &["Tib".into(), "--false".into()]).unwrap();
    assert!(
        tib.contains("Kip#^court (false belief, as Lowlanders teaches)"),
        "{tib}"
    );
    let who = cmd_who_knows(&cx(&v, &root, false), &["Kip#^kip-chose".into()]).unwrap();
    assert!(who.contains("Ovid: false belief (as Scholars teaches)"), "{who}");
    let claims = cmd_claims(&cx(&v, &root, false), &["Ovid".into()]).unwrap();
    assert!(
        claims.contains("Kip#^kip-turned: tells to deceive, believes -> deceptive truth"),
        "{claims}"
    );
}

#[test]
fn view_as_hides_and_retells() {
    let (v, root) = world("view");
    let gm_free = cmd_view_as(&cx(&v, &root, false), &["Tib".into(), "Kip".into()]).unwrap();
    assert!(gm_free.contains("living_status: deceased"), "{gm_free}");
    assert!(gm_free.contains("Kip fell in battle"), "{gm_free}");
    assert!(!gm_free.contains("vanished into the east"), "{gm_free}");
    assert!(!gm_free.contains("Velda"), "{gm_free}");
    assert!(!gm_free.contains("[!"), "{gm_free}");
    let scholar = cmd_view_as(&cx(&v, &root, false), &["Scholars".into(), "Kip".into()]).unwrap();
    assert!(
        scholar.contains("The court says Kip sought the throne."),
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
    assert!(msgs[2].contains("[[Kip#^nope]]"));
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
    use lorewright_core::visibility::{Trust, cut_with};
    let md = "A.\n> [!truth] What happened ^t\n> The mill was burned.\n\nB.\n> [!truth] Known\n> secret:: false\n> Everyone knows.\n\n> [!claim] An accident ^c\n> truth:: false\n> told_by:: [[Aren]] (lie)\n> It was an accident.\n\n> [!claim] Hushed\n> secret:: true\n> Nobody says it.\n\nC.";
    let s = cut_with(md, Trust::Public, &hidden(md));
    assert!(!s.contains("mill was burned"), "{s}");
    assert!(s.contains("Everyone knows.") && !s.contains("secret::"), "{s}");
    assert!(
        s.contains("It was an accident.") && !s.contains("(lie)") && !s.contains("truth::"),
        "{s}"
    );
    assert!(!s.contains("Nobody says it"), "{s}");
    assert!(s.contains("A.") && s.contains("C."), "{s}");
    assert_eq!(cut_with(md, Trust::Full, &hidden(md)), md);
}

#[test]
fn the_contract_tells_only_who_may_know() {
    use lorewright_knowledge_api::{CLAIMS, Fields, Of, SECRET_LINKS, SecretLink};
    use lorewright_plugin::contract::{Problem, Seat};
    use lorewright_plugin::{Plugins, Trust};

    let mut v = Vault::empty();
    v.put_many([
        ("People/Cato.md", Some("Plain.\n")),
        (
            "People/Kai.md",
            Some(
                "> [!truth] His real father ^father\n> parents:: [[Cato]]\n> told_by:: [[Cato]]\n\n\
                 > [!claim] Kai is a king\n> truth:: false\n> parents:: [[Cato]]\n> Or so he says.\n",
            ),
        ),
        ("Town.md", Some("> [!claim] It never rains\n> truth:: open\n")),
    ]);
    let seat = |reader| Seat::new(&v, None).reader(reader);
    let kin = Fields {
        fields: vec!["parents".into()],
    };
    let every = Of::default();
    assert_eq!(CLAIMS.ask(&seat(Trust::Full), &every), Err(Problem::Unavailable));

    let installed = Plugins::new(vec![&KNOWLEDGE])
        .installed(&Default::default(), None)
        .into_snapshot();
    let _pinned = lorewright_core::snapshot::pin(installed.settled());
    let full = seat(Trust::Full);
    let all = CLAIMS.ask(&full, &every).unwrap();
    let said: Vec<_> = all
        .iter()
        .map(|c| (c.title.as_str(), c.truth.as_str(), c.secret))
        .collect();
    assert_eq!(
        said,
        [
            ("His real father", "true", true),
            ("Kai is a king", "false", false),
            ("It never rains", "open", false),
        ]
    );
    assert_eq!(
        (all[0].note.as_str(), all[0].holders[0].holder.as_str()),
        ("People/Kai.md", "Cato")
    );
    assert_eq!(all[1].text, "Or so he says.");
    let of = |rel: &str| Of {
        note: Some(rel.into()),
    };
    assert_eq!(CLAIMS.ask(&full, &of("Town.md")).unwrap(), all[2..]);
    assert!(CLAIMS.ask(&full, &of("People/Cato.md")).unwrap().is_empty());
    assert!(matches!(
        CLAIMS.ask(&full, &of("Gone.md")),
        Err(Problem::Failed(_))
    ));
    assert_eq!(
        SECRET_LINKS.ask(&full, &kin).unwrap(),
        [SecretLink {
            note: "People/Kai.md".into(),
            field: "parents".into(),
            to: "People/Cato.md".into(),
        }]
    );
    for reader in [Trust::Shared, Trust::Public] {
        assert!(CLAIMS.ask(&seat(reader), &every).unwrap().is_empty());
        assert!(SECRET_LINKS.ask(&seat(reader), &kin).unwrap().is_empty());
    }
}

#[test]
fn what_somebody_holds_comes_with_the_group_they_have_it_from() {
    let (v, root) = world("holds");
    let plugins = lorewright_plugin::Plugins::new(vec![&KNOWLEDGE]);
    plugins.installed(&Default::default(), None).with(|| {
        let ask = |name: &str, reader| {
            let seat = Seat::new(&v, None).reader(reader);
            let whom = api::Whom { name: name.into() };
            api::HOLDS.ask(&seat, &whom).unwrap()
        };
        let one = |held: Vec<api::Held>, claim: &str| {
            let h = held.into_iter().find(|h| h.claim == claim).unwrap();
            (h.belief, h.via)
        };
        // His own, and what his faction teaches; by path as well as by name.
        assert_eq!(
            one(ask("Ovid.md", Trust::Full), "Kip#^kip-chose"),
            ("believes".into(), Some("Scholars".into()))
        );
        assert_eq!(
            one(ask("Council", Trust::Full), "Kip#^kip-chose"),
            ("knows false".into(), None)
        );
        assert!(ask("Nobody", Trust::Full).is_empty());
        assert!(ask("Council", Trust::Shared).is_empty());
    });
    let _ = std::fs::remove_dir_all(root);
}
