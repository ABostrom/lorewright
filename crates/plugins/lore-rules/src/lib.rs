//! Lore rules: checks a lore vault gains from, beyond the core's structural ones. Each is a
//! warning by default; a vault can raise, lower or switch off any of them in
//! `.lorewright/rules.toml` (`alias-clash = "error"`), or switch the whole pack off in
//! `.lorewright/plugins.toml` (`lore-rules = false`).

use std::collections::BTreeMap;

use lorewright_core::check::{Cx, Finding, Level, Rule};
use lorewright_core::fm::list_items;
use lorewright_core::note::{links, scalar};
use lorewright_core::vault::Target;
use lorewright_plugin::{CheckRule, Info, Kind, Plugin};

pub struct LoreRules;

/// The plugin, for the app's and the CLI's lists.
pub static LORE_RULES: LoreRules = LoreRules;

impl Plugin for LoreRules {
    fn info(&self) -> Info {
        Info {
            id: "lore-rules",
            name: "Lore rules",
            about: "Checks beyond the core's: names given twice as aliases, notes that link to themselves",
            kind: Kind::Rules,
            on_by_default: true,
        }
    }

    fn check_rules(&self) -> Vec<&'static dyn CheckRule> {
        vec![&AliasClash, &SelfLink]
    }
}

/// A note's aliases, as written.
fn aliases(n: &lorewright_core::Note) -> Vec<String> {
    n.field("aliases")
        .map(|v| {
            let items = list_items(v);
            if items.is_empty() {
                vec![v.to_string()]
            } else {
                items
            }
        })
        .unwrap_or_default()
        .into_iter()
        .map(|a| scalar(&a).trim().to_string())
        .filter(|a| !a.is_empty() && a != "[]")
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
                    out.push(Finding::new(
                        &n.rel,
                        format!("alias '{a}' is the name of {}", notes[j].rel),
                    ));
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
                out.push(Finding::new(
                    &notes[*i].rel,
                    format!("alias '{a}' is also an alias of {}", others.join(", ")),
                ));
            }
        }
    }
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
                        out.push(Finding::new(&n.rel, format!("{field}: [[{t}]] is this note")));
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
        let root = std::env::temp_dir().join(format!("lw-lore-rules-{}-{}", std::process::id(), files.len()));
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
        rule.check(
            &Cx {
                vault: v,
                schema: &schema,
            },
            &mut out,
        );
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
                "Lion's Rest",
                "---\naliases:\n  - Lions Rest\n  - The Rest\n---\n",
            ),
            ("The Rest", "---\naliases: []\n---\n"),
            ("Lions Den", "---\naliases:\n  - Lions Rest\n---\n"),
        ]);
        assert_eq!(
            found(&AliasClash, &v),
            [
                "Lion's Rest.md: alias 'Lions Rest' is also an alias of Lions Den.md",
                "Lion's Rest.md: alias 'The Rest' is the name of The Rest.md",
                "Lions Den.md: alias 'Lions Rest' is also an alias of Lion's Rest.md",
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
}
