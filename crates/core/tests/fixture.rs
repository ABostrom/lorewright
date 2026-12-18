use std::path::Path;

use lorewright_core::{Schema, Vault, check};

#[test]
fn fixture_vault_findings() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests-fixture");
    let schema = Schema::load(&root.join(".types")).unwrap();
    let vault = Vault::open(&root).unwrap();
    assert_eq!(vault.notes.len(), 3);
    let f = check(&vault, &schema);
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
