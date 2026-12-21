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
