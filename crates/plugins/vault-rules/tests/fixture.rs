use std::path::Path;

use lorewright_core::check::run;
use lorewright_core::{Schema, Vault};
use lorewright_vault_rules::RULES;

#[test]
fn fixture_vault_findings() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests-fixture");
    let schema = Schema::load(&root.join(".types")).unwrap();
    let vault = Vault::open(&root).unwrap();
    assert_eq!(vault.notes.len(), 3);
    let f = run(RULES, &Default::default(), &vault, &schema);
    let msgs = |k: &str| {
        f.get(k)
            .map(|v| v.iter().map(|x| x.message.clone()).collect::<Vec<_>>())
            .unwrap_or_default()
    };
    assert_eq!(
        msgs("wrong target"),
        vec!["controlled_by: [[Greyvale]] is region, expected character/faction/house/organisation"]
    );
    assert_eq!(
        msgs("one-way link"),
        vec!["continent: [[Northreach]] but Northreach doesn't list it in cities"]
    );
    assert_eq!(msgs("broken link (body)"), vec!["[[Nowhere]]"]);
}

#[test]
fn body_links_are_a_todo_and_a_vault_can_raise_them() {
    use lorewright_core::check::{Level, error_count};
    let root = std::env::temp_dir().join(format!("lw-vault-rules-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("A.md"),
        "---\ncomponents: [thing]\n---\nSee [[Nowhere]].\n",
    )
    .unwrap();
    let vault = Vault::open(&root).unwrap();
    let schema = Schema::default();
    let found = run(RULES, &Default::default(), &vault, &schema);
    assert!(
        found["broken link (body)"][0].warning,
        "a body link is a warning by default"
    );
    assert_eq!(
        error_count(&found),
        1,
        "only the unknown component counts as an error"
    );
    let raised = [("broken-link-body".to_string(), Level::Error)].into();
    assert_eq!(error_count(&run(RULES, &raised, &vault, &schema)), 2);
    let _ = std::fs::remove_dir_all(&root);
}

/// The findings of one rule over a vault of these notes, as `note: message`.
fn found(tag: &str, kind: &str, notes: &[(&str, &str)]) -> Vec<String> {
    let root = std::env::temp_dir().join(format!("lw-vault-rules-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (rel, text) in notes {
        let path = root.join("docs").join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let vault = Vault::open(&root).unwrap();
    let mut all = run(RULES, &Default::default(), &vault, &Schema::default());
    let _ = std::fs::remove_dir_all(&root);
    let of_kind = all.remove(kind).unwrap_or_default();
    assert!(of_kind.iter().all(|f| f.warning));
    of_kind
        .iter()
        .map(|f| format!("{}: {}", f.rel, f.message))
        .collect()
}

#[test]
fn links_to_headings_that_are_not_there() {
    let beta = "# Beta\n\n## Second part\n\nUnderlined\n===\n\n<a id=\"spot\"></a>\n\n```\n## In code\n```\n";
    let alpha = "\
[[Beta#Second part]] [[Beta#second part|x]] [[Beta#Beta#Second part]] [[Beta#^block]] [[Beta#Underlined]]
[a](Beta.md#second-part) [b](Beta.md#spot) [[#Here]] [[Nowhere#Any]] [[pic.png#x]] `[[Beta#No]]`

## Here
[[Beta#Secnd part]] [[Beta#In code]] [c](Beta.md#gone) [[#Not here]]
";
    assert_eq!(
        found(
            "headings",
            "broken link (heading)",
            &[("Alpha.md", alpha), ("Beta.md", beta)]
        ),
        [
            "Alpha.md: [[#Not here]]: this note has no such heading",
            "Alpha.md: [[Beta#In code]]: Beta has no such heading",
            "Alpha.md: [[Beta#Secnd part]]: Beta has no such heading (did you mean 'Second part'?)",
            "Alpha.md: [[Beta#gone]]: Beta has no such heading",
        ]
    );
}

#[test]
fn markdown_links_to_notes_not_written() {
    let text = "[a](Missing.md) [b](../Missing.md) [c](../../README.md) [d](B.md) [e](https://x.org/C.md)";
    assert_eq!(
        found("md", "broken link (body)", &[("x/A.md", text), ("x/B.md", "B")]),
        ["x/A.md: [[Missing]]"]
    );
}
