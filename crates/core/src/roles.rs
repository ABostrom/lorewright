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
//! The title reads "<word> of <role_of>" ("Reeve of Old Ashstead", "Head of House Vadalis").

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

use crate::note::{Note, links, scalar};
use crate::query;
use crate::vault::{Target, Vault};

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
}

impl Roles {
    pub fn load(root: &Path) -> Result<Roles, String> {
        let p = root.join(".lorewright").join("roles.toml");
        if !p.exists() {
            return Ok(Roles::default());
        }
        let text = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        let roles: BTreeMap<String, Wording> =
            toml::from_str(&text).map_err(|e| format!("{}: {e}", p.display()))?;
        Ok(Roles { roles })
    }

    /// The word for `role` held by someone of `culture` and `gender`, over a thing with `traits`.
    pub fn word(&self, role: &str, culture: &str, gender: &str, traits: &[String]) -> String {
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
        if let Some(c) = find(top, culture) {
            for t in traits {
                if let Some(ct) = find(&c, t) {
                    chain.push(ct);
                }
            }
            chain.push(c);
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
        let culture = one("culture");
        let gender = one("gender");
        let of_raw = one("role_of");
        let of = links(&of_raw).first().cloned().unwrap_or(of_raw);
        let traits: Vec<String> = match vault.resolve(&of) {
            Some(Target::Note(i)) => vault.notes[i].components.clone(),
            _ => Vec::new(),
        };
        query::values(n, "role")
            .iter()
            .map(|r| scalar(r).trim().to_string())
            .filter(|r| !r.is_empty())
            .map(|r| {
                let w = self.word(&r, &culture, &gender, &traits);
                if of.trim().is_empty() {
                    w
                } else {
                    format!("{w} of {of}")
                }
            })
            .collect()
    }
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
        let r = Roles { roles };
        let s = vec!["settlement".to_string()];
        let f = vec!["faction".to_string()];
        assert_eq!(r.word("head", "Imperial", "female", &s), "Reeve");
        assert_eq!(r.word("head", "Thraysian", "female", &s), "Headwoman");
        assert_eq!(r.word("head", "", "", &["house".to_string()]), "Head");
        assert_eq!(r.word("ruler", "Thraysian", "female", &f), "Sultana");
        assert_eq!(r.word("ruler", "Imperial", "male", &f), "Ruler");
        assert_eq!(r.word("smith", "", "", &[]), "Smith");
    }
}
