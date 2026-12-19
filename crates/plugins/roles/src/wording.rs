//! Roles and their titles. A character's `role:` holds neutral role kinds (`head`, `ruler`, `priest`),
//! and `role_of:` what the role is of (a village, a house, a nation). How that reads for this person
//! is the vault's to say, in `.lorewright/roles.toml`:
//!
//! ```toml
//! [head]
//! word = "Head"                          # the fallback for any head of anything
//! [head.settlement]
//! word = "Headman"
//! female = "Headwoman"
//! [head.Imperial.settlement]             # an Imperial head of a settlement
//! word = "Reeve"
//! [ruler.Thraysian.faction]
//! word = "Sultan"
//! female = "Sultana"
//! ```
//!
//! The most specific entry wins: role + culture + trait of what it's of, then role + culture, then
//! role + trait, then the role alone. `word` is the neutral form; `male` / `female` follow `gender:`.
//! The title reads "<word> of <role_of>" ("Reeve of Old Ashstead", "Head of House Vadalis"); a link
//! with display text names it that way (`"[[Khadiyat-e Zinnarat|Zinnarat]]"` gives "of Zinnarat").
//!
//! The culture is the person's own `culture:`, else the first one found walking up from what the role
//! is of (its `culture:`, then its `parent_faction:`, `controlled_by:`, `enclave_of:`, `province:`).
//! A note's own name also counts as a key, so `[ruler."Velkhar Dominion"]` words one realm's ruler,
//! and `[cultures]` names the notes that belong to a culture:
//!
//! ```toml
//! [cultures]
//! Imperial = ["Firebrand Empire"]
//! ```

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

use lorewright_core::note::{Note, links, scalar};
use lorewright_core::query;
use lorewright_core::vault::{Target, Vault};

#[derive(Debug, Default, Clone, Deserialize)]
pub struct Wording {
    #[serde(default)]
    pub word: Option<String>,
    #[serde(default)]
    pub male: Option<String>,
    #[serde(default)]
    pub female: Option<String>,
    /// Narrower entries: a culture or a trait name.
    #[serde(flatten)]
    pub under: BTreeMap<String, Wording>,
}

#[derive(Debug, Default, Clone)]
pub struct Roles {
    pub roles: BTreeMap<String, Wording>,
    /// Culture -> the notes (factions, regions) that count as that culture.
    pub cultures: BTreeMap<String, Vec<String>>,
}

/// Fields followed upward from what a role is of, to find whose culture it is.
const UP: [&str; 4] = ["parent_faction", "controlled_by", "enclave_of", "province"];

impl Roles {
    pub fn load(root: &Path) -> Result<Roles, String> {
        let p = root.join(".lorewright").join("roles.toml");
        if !p.exists() {
            return Ok(Roles::default());
        }
        let text = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        let mut table: toml::Table = toml::from_str(&text).map_err(|e| format!("{}: {e}", p.display()))?;
        let cultures = match table.remove("cultures") {
            Some(c) => c
                .try_into()
                .map_err(|e| format!("{}: [cultures]: {e}", p.display()))?,
            None => BTreeMap::new(),
        };
        let roles: BTreeMap<String, Wording> = toml::Value::Table(table)
            .try_into()
            .map_err(|e| format!("{}: {e}", p.display()))?;
        Ok(Roles { roles, cultures })
    }

    /// The word for `role` held by someone of `culture` and `gender`, over a thing with `traits`.
    pub fn word(&self, role: &str, culture: &str, gender: &str, traits: &[String]) -> String {
        self.word_in(role, &[culture.to_string()], gender, traits)
    }

    /// Like `word`, trying each key in `keys` (cultures, then note names) in order.
    pub fn word_in(&self, role: &str, keys: &[String], gender: &str, traits: &[String]) -> String {
        let key = role.trim().to_lowercase();
        let Some(top) = self.roles.get(&key) else {
            return title_case(role);
        };
        let find = |w: &Wording, k: &str| -> Option<Wording> {
            w.under
                .iter()
                .find(|(n, _)| n.eq_ignore_ascii_case(k))
                .map(|(_, v)| v.clone())
        };
        let mut chain: Vec<Wording> = Vec::new();
        for k in keys.iter().filter(|k| !k.trim().is_empty()) {
            if let Some(c) = find(top, k) {
                for t in traits {
                    if let Some(ct) = find(&c, t) {
                        chain.push(ct);
                    }
                }
                chain.push(c);
            }
        }
        for t in traits {
            if let Some(tw) = find(top, t) {
                chain.push(tw);
            }
        }
        chain.push(top.clone());
        let g = gender.trim().to_lowercase();
        for w in &chain {
            let gendered = match g.as_str() {
                "male" | "man" | "m" => w.male.clone(),
                "female" | "woman" | "f" => w.female.clone(),
                _ => None,
            };
            if let Some(x) = gendered.or_else(|| w.word.clone()) {
                return x;
            }
        }
        title_case(role)
    }

    /// Every title a character's roles give them: "Reeve of Old Ashstead".
    pub fn titles(&self, vault: &Vault, n: &Note) -> Vec<String> {
        let one = |f: &str| {
            query::values(n, f)
                .first()
                .map(|v| scalar(v).trim().to_string())
                .unwrap_or_default()
        };
        let gender = one("gender");
        let of_raw = one("role_of");
        let of = links(&of_raw).first().cloned().unwrap_or(of_raw.clone());
        let shown = shown_as(&of_raw).unwrap_or_else(|| of.clone());
        let of_note = match vault.resolve(&of) {
            Some(Target::Note(i)) => Some(&vault.notes[i]),
            _ => None,
        };
        let traits: Vec<String> = of_note.map(|n| n.components.clone()).unwrap_or_default();
        let keys = self.keys(vault, &one("culture"), of_note);
        query::values(n, "role")
            .iter()
            .map(|r| scalar(r).trim().to_string())
            .filter(|r| !r.is_empty())
            .map(|r| {
                let w = self.word_in(&r, &keys, &gender, &traits);
                if shown.trim().is_empty() {
                    w
                } else {
                    format!("{w} of {shown}")
                }
            })
            .collect()
    }
}

impl Roles {
    /// Wording keys for a role, most specific first: the person's culture, then for each note walking
    /// up from what the role is of, its name, its `culture:` and the cultures that list it.
    fn keys(&self, vault: &Vault, own: &str, of: Option<&Note>) -> Vec<String> {
        let mut keys = Vec::new();
        if !own.is_empty() {
            keys.push(own.to_string());
        }
        let mut seen: Vec<String> = Vec::new();
        let mut here = of;
        while let Some(n) = here {
            let name = n.stem.clone();
            if seen.contains(&name) || seen.len() > 6 {
                break;
            }
            seen.push(name.clone());
            keys.push(name.clone());
            for c in query::values(n, "culture") {
                let c = scalar(&c).trim().to_string();
                keys.push(links(&c).first().cloned().unwrap_or(c));
            }
            for (culture, members) in &self.cultures {
                if members.iter().any(|m| m.eq_ignore_ascii_case(&name)) {
                    keys.push(culture.clone());
                }
            }
            here = UP.iter().find_map(|f| {
                let v = query::values(n, f);
                let first = scalar(v.first()?).to_string();
                let target = links(&first).first().cloned()?;
                match vault.resolve(&target) {
                    Some(Target::Note(i)) => Some(&vault.notes[i]),
                    _ => None,
                }
            });
        }
        keys.retain(|k| !k.trim().is_empty());
        keys
    }
}

/// The display text of a `[[target|shown]]` link.
fn shown_as(raw: &str) -> Option<String> {
    let inner = raw.trim().strip_prefix("[[")?.strip_suffix("]]")?;
    let (_, shown) = inner.split_once('|')?;
    Some(shown.trim().to_string())
}

fn title_case(s: &str) -> String {
    let mut c = s.trim().chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn most_specific_wording_wins() {
        let roles: BTreeMap<String, Wording> = toml::from_str(
            r#"
[head]
word = "Head"
[head.settlement]
word = "Headman"
female = "Headwoman"
[head.Imperial.settlement]
word = "Reeve"
[ruler.Thraysian.faction]
word = "Sultan"
female = "Sultana"
"#,
        )
        .unwrap();
        let r = Roles {
            roles,
            ..Default::default()
        };
        let s = vec!["settlement".to_string()];
        let f = vec!["faction".to_string()];
        assert_eq!(r.word("head", "Imperial", "female", &s), "Reeve");
        assert_eq!(r.word("head", "Thraysian", "female", &s), "Headwoman");
        assert_eq!(r.word("head", "", "", &["house".to_string()]), "Head");
        assert_eq!(r.word("ruler", "Thraysian", "female", &f), "Sultana");
        assert_eq!(r.word("ruler", "Imperial", "male", &f), "Ruler");
        assert_eq!(r.word("smith", "", "", &[]), "Smith");
    }

    #[test]
    fn titles_walk_up_to_find_the_culture() {
        let root = std::env::temp_dir().join(format!("lw-roles-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let w = |rel: &str, text: &str| {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        w(
            ".lorewright/roles.toml",
            "[cultures]\nThraysian = [\"Sultanate\"]\n[head]\nword = \"Head\"\n[head.Thraysian]\nword = \"Khadi\"\n[ruler]\nword = \"Ruler\"\n[ruler.\"Velkhar\"]\nfemale = \"Lady\"\n",
        );
        w("docs/Sultanate.md", "---\ncomponents: [faction]\n---\n");
        w("docs/Velkhar.md", "---\ncomponents: [faction]\n---\n");
        w(
            "docs/Khadiyat-e Zin.md",
            "---\ncomponents: [organisation]\nparent_faction: \"[[Sultanate]]\"\n---\n",
        );
        w(
            "docs/Razan.md",
            "---\ncomponents: [character]\nrole:\n  - head\nrole_of: \"[[Khadiyat-e Zin|Zin]]\"\n---\n",
        );
        w(
            "docs/Vaelira.md",
            "---\ncomponents: [character]\ngender: female\nrole:\n  - ruler\nrole_of: \"[[Velkhar]]\"\n---\n",
        );
        let v = Vault::open(&root).unwrap();
        let r = Roles::load(&root).unwrap();
        let get = |n: &str| {
            let i = v.notes.iter().position(|x| x.stem == n).unwrap();
            r.titles(&v, &v.notes[i])
        };
        assert_eq!(get("Razan"), vec!["Khadi of Zin".to_string()]);
        assert_eq!(get("Vaelira"), vec!["Lady of Velkhar".to_string()]);
    }
}
