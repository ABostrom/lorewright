//! Lore rules: checks a lore vault gains from, beyond the structural ones (vault-rules). Each is a
//! warning by default; a vault can raise, lower or switch off any of them in
//! `.lorewright/rules.toml` (`alias-clash = "error"`), or switch the whole pack off in
//! `.lorewright/plugins.toml` (`lore-rules = false`).

use std::collections::BTreeMap;

use lorewright_core::check::{Cx, Finding, Fix, Level, Rule};
use lorewright_core::fm::is_list;
use lorewright_core::note::{links, scalar};
use lorewright_core::vault::Target;
use lorewright_plugin::{CheckRule, Info, Kind, Plugin};

pub struct LoreRules;

/// The plugin, for the app's and the CLI's lists.
pub static LORE_RULES: LoreRules = LoreRules;

impl Plugin for LoreRules {
    fn info(&self) -> Info {
        Info::new(
            "lore-rules",
            "Lore rules",
            "Checks beyond the structural ones: names given twice as aliases, notes that link to themselves",
            Kind::Rules,
        )
    }

    fn check_rules(&self) -> Vec<&'static dyn CheckRule> {
        vec![&AliasClash, &SelfLink]
    }
}

/// A note's aliases, as written.
fn aliases(n: &lorewright_core::Note) -> Vec<String> {
    let all = n.values("aliases").into_iter();
    all.map(|a| scalar(&a).trim().to_string())
        .filter(|a| !a.is_empty())
        .collect()
}

/// An alias that is another note's name, or one alias on two notes: a link by that name
/// can't tell which note is meant.
pub struct AliasClash;

impl Rule for AliasClash {
    fn kind(&self) -> &'static str {
        "alias clash"
    }
    fn default_level(&self) -> Level {
        Level::Warning
    }
    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        let notes = &cx.vault.notes;
        let mut by_name: BTreeMap<String, usize> = BTreeMap::new();
        for (i, n) in notes.iter().enumerate() {
            by_name.entry(n.stem.to_lowercase()).or_insert(i);
        }
        let mut by_alias: BTreeMap<String, Vec<(usize, String)>> = BTreeMap::new();
        for (i, n) in notes.iter().enumerate() {
            for a in aliases(n) {
                let key = a.to_lowercase();
                if key == n.stem.to_lowercase() {
                    continue;
                }
                if let Some(&j) = by_name.get(&key)
                    && j != i
                {
                    let why = format!("alias '{a}' is the name of {}", notes[j].rel);
                    out.push(drop_alias(Finding::new(&n.rel, why), &a));
                }
                by_alias.entry(key).or_default().push((i, a));
            }
        }
        for list in by_alias.values().filter(|l| l.len() > 1) {
            for (i, a) in list {
                let others: Vec<&str> = list
                    .iter()
                    .filter(|(j, _)| j != i)
                    .map(|(j, _)| notes[*j].rel.as_str())
                    .collect();
                let why = format!("alias '{a}' is also an alias of {}", others.join(", "));
                out.push(drop_alias(Finding::new(&notes[*i].rel, why), a));
            }
        }
    }
}

/// The alias may be wanted on the other note instead, so this waits for someone to pick it.
fn drop_alias(f: Finding, alias: &str) -> Finding {
    let fix = Fix::new("drop-alias", &f.rel, "remove", "aliases", alias);
    f.fix(fix).guess()
}

/// A frontmatter field that links the note to itself (`province:` naming the province).
pub struct SelfLink;

impl Rule for SelfLink {
    fn kind(&self) -> &'static str {
        "self link"
    }
    fn default_level(&self) -> Level {
        Level::Warning
    }
    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        for (i, n) in cx.vault.notes.iter().enumerate() {
            for (field, raw) in &n.meta {
                if field == "aliases" {
                    continue;
                }
                for t in links(raw) {
                    if cx.vault.resolve(&t) == Some(Target::Note(i)) {
                        let mut f = Finding::new(&n.rel, format!("{field}: [[{t}]] is this note")).guess();
                        if is_list(raw) {
                            let link = format!("[[{t}]]");
                            f = f.fix(Fix::new("take-off", &n.rel, "remove", field, link));
                        } else if links(raw).len() == 1
                            && raw.trim().trim_matches(['"', '\'']).starts_with("[[")
                        {
                            f = f.fix(Fix::new("take-off", &n.rel, "set", field, ""));
                        }
                        out.push(f);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lorewright_core::{Schema, Vault};

    fn vault(files: &[(&str, &str)]) -> (Vault, std::path::PathBuf) {
        // The tests run side by side, each in a folder of its own.
        static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let nth = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("lw-lore-rules-{}-{nth}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        for (name, text) in files {
            std::fs::write(root.join(format!("{name}.md")), text).unwrap();
        }
        (Vault::open(&root).unwrap(), root)
    }

    fn found(rule: &dyn Rule, v: &Vault) -> Vec<String> {
        let schema = Schema::default();
        let mut out = Vec::new();
        rule.check(&Cx::new(v, &schema), &mut out);
        let mut msgs: Vec<String> = out
            .into_iter()
            .map(|f| format!("{}: {}", f.rel, f.message))
            .collect();
        msgs.sort();
        msgs
    }

    #[test]
    fn alias_clashes() {
        let (v, root) = vault(&[
            (
                "Lark's Rest",
                "---\naliases:\n  - Larks Rest\n  - The Rest\n---\n",
            ),
            ("The Rest", "---\naliases: []\n---\n"),
            ("Larks Den", "---\naliases:\n  - Larks Rest\n---\n"),
        ]);
        assert_eq!(
            found(&AliasClash, &v),
            [
                "Lark's Rest.md: alias 'Larks Rest' is also an alias of Larks Den.md",
                "Lark's Rest.md: alias 'The Rest' is the name of The Rest.md",
                "Larks Den.md: alias 'Larks Rest' is also an alias of Lark's Rest.md",
            ]
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn self_links() {
        let (v, root) = vault(&[
            (
                "Vale",
                "---\nprovince: \"[[Vale]]\"\naliases:\n  - \"[[Vale]]\"\n---\nThe [[Vale]] itself.\n",
            ),
            ("Town", "---\nprovince: \"[[Vale]]\"\n---\n"),
        ]);
        assert_eq!(found(&SelfLink, &v), ["Vale.md: province: [[Vale]] is this note"]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn each_is_mended_by_its_own_fix() {
        use lorewright_core::action::Pick;
        use lorewright_core::ops::Ops;
        let (v, root) = vault(&[
            ("Rest", "---\naliases:\n  - Vale\n  - The Inn\n---\n"),
            ("Vale", "---\nprovince: \"[[Vale]]\"\n---\n"),
        ]);
        let schema = Schema::default();
        for (rule, fix) in [
            (&AliasClash as &dyn Rule, "drop-alias"),
            (&SelfLink as &dyn Rule, "take-off"),
        ] {
            let mut out = Vec::new();
            rule.check(&Cx::new(&v, &schema), &mut out);
            assert!(out[0].guess, "which one is wrong, only a person knows");
            let mut ops = Ops::new(&v, None, "t");
            Pick::named(&out[0], fix).unwrap().run(&mut ops).unwrap();
            assert!(found(rule, &ops.so_far()).is_empty(), "{fix}");
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn an_empty_line_in_a_list_is_no_alias() {
        let empty = "---\naliases:\n- \n---\n";
        let (v, root) = vault(&[
            ("Larkford", empty),
            ("Vel", empty),
            ("Rook", "---\naliases: []\n---\n"),
            ("Den", empty),
        ]);
        assert!(found(&AliasClash, &v).is_empty());
        let _ = std::fs::remove_dir_all(root);
    }
}
