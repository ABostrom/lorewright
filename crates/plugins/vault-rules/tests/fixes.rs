//! What the structural rules offer to mend what they find, and that each offer mends it.

use lorewright_core::action::{self, Pick};
use lorewright_core::check::{Finding, check_errors, run};
use lorewright_core::ops::Ops;
use lorewright_core::{Schema, Vault};
use lorewright_vault_rules::RULES;

struct Made {
    _dir: tempfile::TempDir,
    vault: Vault,
    schema: Schema,
}

fn made(notes: &[(&str, &str)]) -> Made {
    let dir = tempfile::tempdir().unwrap();
    let write = |rel: &str, text: &str| {
        let path = dir.path().join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        ".types/town.toml",
        "name = \"town\"\n[fields.region]\ntype = \"link\"\nto = [\"region\"]\n[fields.ruler]\ntype = \"link\"\nto = [\"person\", \"house\"]\n[relations]\nregion = { inverse = \"region.towns\" }\n",
    );
    write(
        ".types/region.toml",
        "name = \"region\"\n[fields.towns]\ntype = \"list<link>\"\nto = [\"town\"]\n",
    );
    write(".types/person.toml", "name = \"person\"\n");
    write(".types/house.toml", "name = \"house\"\n");
    for (rel, text) in notes {
        write(&format!("docs/{rel}"), text);
    }
    Made {
        vault: Vault::open(dir.path()).unwrap(),
        schema: Schema::load(&dir.path().join(".types")).unwrap(),
        _dir: dir,
    }
}

impl Made {
    fn found(&self, kind: &str) -> Vec<Finding> {
        let all = run(RULES, &Default::default(), &self.vault, &self.schema);
        all.get(kind).cloned().unwrap_or_default()
    }

    /// The one finding of a kind.
    fn one(&self, kind: &str) -> Finding {
        let mut found = self.found(kind);
        assert_eq!(found.len(), 1, "{kind}: {found:?}");
        found.remove(0)
    }

    /// Mend it and give the notes as they then are, once sure that it is gone and nothing else is wrong.
    fn mended(&self, kind: &str, fix: &str) -> Vault {
        let f = self.one(kind);
        let mut ops = Ops::new(&self.vault, Some(&self.schema), "t");
        Pick::named(&f, fix).unwrap().run(&mut ops).unwrap();
        let now = ops.so_far().into_owned();
        let left = run(RULES, &Default::default(), &now, &self.schema);
        assert!(left.is_empty(), "{fix}: {left:?}");
        assert!(check_errors(&now, &self.schema).is_empty());
        now
    }
}

fn offers(f: &Finding) -> Vec<String> {
    let all = action::for_finding(f).into_iter();
    all.map(|a| format!("{}: {}", a.id, a.label)).collect()
}

fn body<'v>(v: &'v Vault, rel: &str) -> &'v str {
    v.notes[v.index_of(rel).unwrap()].body.trim()
}

fn field(v: &Vault, rel: &str, name: &str) -> Vec<String> {
    v.notes[v.index_of(rel).unwrap()].values(name)
}

const VALE: (&str, &str) = (
    "Regions/Greyvale.md",
    "---\ncomponents: [region]\ntowns: []\n---\nHills.\n",
);

#[test]
fn a_link_in_the_text_that_leads_nowhere() {
    let v = made(&[
        VALE,
        (
            "Edda.md",
            "---\ncomponents: [person]\n---\nBorn in [[Grey Vale]].\n",
        ),
    ]);
    let kind = "broken link (body)";
    let f = v.one(kind);
    assert_eq!(
        offers(&f),
        [
            "link-to: Link to Greyvale instead",
            "write-it: Write the note Grey Vale",
            "take-off: Remove the link and keep the text",
        ]
    );
    assert!(action::sure(&f).is_none(), "someone has to pick");
    let text = |fix: &str| body(&v.mended(kind, fix), "Edda.md").to_string();
    assert_eq!(text("link-to"), "Born in [[Greyvale|Grey Vale]].");
    assert_eq!(text("take-off"), "Born in Grey Vale.");

    // What kind of note it is, only the user knows.
    let why = Pick::named(&f, "write-it").unwrap_err();
    assert!(why.contains("write-it:<trait>"), "{why}");
    let now = v.mended(kind, "write-it:region");
    assert!(now.index_of("Regions/Grey Vale.md").is_some(), "beside its kind");
    assert!(
        Pick::named(&f, "nope")
            .unwrap_err()
            .contains("link-to, write-it, take-off")
    );
}

#[test]
fn a_field_that_leads_nowhere_is_offered_the_right_kind_of_note() {
    let town = "---\ncomponents: [town]\nregion: \"[[Greyvlae]]\"\n---\nA mill.\n";
    // A person of nearly the same name can't be a region.
    let near = ("Greyvla.md", "---\ncomponents: [person]\n---\nx\n");
    let v = made(&[VALE, near, ("Millford.md", town)]);
    let kind = "broken link (frontmatter)";
    assert_eq!(
        offers(&v.one(kind)),
        [
            "link-to: Link to Greyvale instead",
            "write-it: Write the note Greyvlae, a region",
            "take-off: Empty region on Millford",
        ]
    );
    let now = v.mended(kind, "link-to");
    assert_eq!(field(&now, "Millford.md", "region"), ["[[Greyvale]]"]);
    assert_eq!(field(&now, "Regions/Greyvale.md", "towns"), ["[[Millford]]"]);
    let now = v.mended(kind, "write-it");
    assert_eq!(field(&now, "Regions/Greyvlae.md", "towns"), ["[[Millford]]"]);
    assert!(field(&v.mended(kind, "take-off"), "Millford.md", "region").is_empty());
}

#[test]
fn one_broken_link_of_a_list_comes_out_alone() {
    let vale = "---\ncomponents: [region]\ntowns:\n  - \"[[Millford]]\"\n  - \"[[Lost]]\"\n---\nHills.\n";
    let town = "---\ncomponents: [town]\nregion: \"[[Greyvale]]\"\n---\nA mill.\n";
    let v = made(&[("Greyvale.md", vale), ("Millford.md", town)]);
    let now = v.mended("broken link (frontmatter)", "take-off");
    assert_eq!(field(&now, "Greyvale.md", "towns"), ["[[Millford]]"]);
}

#[test]
fn a_heading_that_is_not_there() {
    let v = made(&[
        ("Greyvale.md", "---\ncomponents: [region]\n---\n## The old mill\n"),
        (
            "Edda.md",
            "---\ncomponents: [person]\n---\nSee [[Greyvale#The old mil|it]].\n",
        ),
    ]);
    let kind = "broken link (heading)";
    let now = v.mended(kind, "link-to");
    assert_eq!(body(&now, "Edda.md"), "See [[Greyvale#The old mill|it]].");
    assert_eq!(body(&v.mended(kind, "take-off"), "Edda.md"), "See it.");
}

#[test]
fn two_regions_that_claim_a_town_are_for_the_user_to_settle() {
    let claims = "---\ncomponents: [region]\ntowns:\n  - \"[[Millford]]\"\n---\nx\n";
    let town = "---\ncomponents: [town]\nregion: \"[[Greyvale]]\"\n---\nA mill.\n";
    let v = made(&[
        ("Greyvale.md", claims),
        ("Highmoor.md", claims),
        ("Millford.md", town),
    ]);
    let kind = "one-way link";
    assert!(action::sure(&v.one(kind)).is_none());
    let now = v.mended(kind, "unlist");
    assert_eq!(field(&now, "Millford.md", "region"), ["[[Greyvale]]"]);
    assert!(field(&now, "Highmoor.md", "towns").is_empty());
    let now = v.mended(kind, "move-here");
    assert_eq!(field(&now, "Millford.md", "region"), ["[[Highmoor]]"]);
    assert!(field(&now, "Greyvale.md", "towns").is_empty());
}

#[test]
fn names_and_traits() {
    let v = made(&[
        ("Lark\u{2019}s Rest.md", "---\ncomponents: [house]\n---\nx\n"),
        (
            "Edda.md",
            "---\ncomponents: [person]\n---\nAt [[Lark\u{2019}s Rest]].\n",
        ),
    ]);
    let f = v.one("file name");
    assert_eq!(action::sure(&f).unwrap().label, "Rename it to Lark's Rest");
    let now = v.mended("file name", "rename-it");
    assert_eq!(body(&now, "Edda.md"), "At [[Lark's Rest]].");

    let v = made(&[("Edda.md", "---\ncomponents: [persn]\n---\nx\n")]);
    let now = v.mended("unknown component", "use-it");
    assert_eq!(now.notes[0].traits, ["person"]);

    let house = "---\ncomponents: [house]\n---\nx\n";
    let v = made(&[
        ("Houses/Vey.md", house),
        ("Houses/Marlow.md", house),
        ("Houses/Rook.md", "Plain text.\n"),
    ]);
    let f = v.one("no components");
    assert!(f.guess);
    assert_eq!(offers(&f), ["like-its-folder: Make it a house"]);
    let now = v.mended("no components", "like-its-folder");
    assert_eq!(
        now.notes[now.index_of("Houses/Rook.md").unwrap()].traits,
        ["house"]
    );
    assert_eq!(body(&now, "Houses/Rook.md"), "Plain text.");
}

#[test]
fn many_at_once_and_one_that_cannot_be_done() {
    let town = "---\ncomponents: [town]\nregion: \"[[Greyvale]]\"\n---\nx\n";
    let v = made(&[VALE, ("Millford.md", town), ("Ashby.md", town)]);
    let mut picks: Vec<Pick> = Vec::new();
    for f in v.found("one-way link") {
        picks.push(Pick::named(&f, action::sure(&f).unwrap().id).unwrap());
    }
    picks[0].finding.fixes[0].rel = "Gone.md".into();
    picks.push(picks[1].clone());
    let mut ops = Ops::new(&v.vault, Some(&v.schema), "t");
    let (done, left) = action::mend(&picks, &mut ops);
    assert_eq!((done.len(), left.len()), (2, 1), "{done:?} {left:?}");
    assert_eq!(field(&ops.so_far(), "Regions/Greyvale.md", "towns").len(), 1);
}

#[test]
fn a_field_meant_to_be_hidden_and_still_shown_is_told() {
    let town = |hidden: &str| {
        format!("---\ncomponents: [town]\nregion: \"[[Fen]]\"\ncurse: rot\nhidden_fields: {hidden}\n---\n")
    };
    let fen = |more: &str| format!("---\ncomponents: [region]\ntowns:\n  - \"[[Mill]]\"\n{more}---\n");
    let found = |hidden: &str, more: &str| {
        let m = made(&[("Mill.md", &town(hidden)), ("Fen.md", &fen(more))]);
        let all = m.found("hidden field").into_iter();
        all.map(|f| f.message).collect::<Vec<_>>()
    };
    assert!(found("[curse]", "").is_empty());
    // One the type has and the note doesn't yet.
    assert!(found("[ruler]", "").is_empty());
    assert_eq!(
        found("[curs]", ""),
        ["hidden_fields names 'curs', which this note doesn't have (did you mean 'curse'?)"]
    );
    assert_eq!(
        found("region", ""),
        ["region is hidden, but Fen still shows it in towns: hide that too"]
    );
    assert!(found("region", "hidden_fields: [towns]\n").is_empty());
}
