//! What other plugins add to the website's note pages: family (every site), and on a GM site (not
//! `--public`) the note's claims and, for a handout, a page to print. The public site keeps the
//! wiki's hiding rules: hidden notes never appear in a family list, by link or by name, kinship
//! known only from a secret is left out, and claims (which say who lies) and handouts (under
//! `Story/`) stay off it entirely.
//!
//! Each part comes from another plugin, so it is simply missing while that plugin is off.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use lorewright_core::Vault;
use lorewright_handout_api::{PAGES, Pages};
use lorewright_knowledge_api::{CLAIMS, Claim};
use lorewright_lineage_api as families;
use lorewright_plugin::Trust;
use lorewright_plugin::contract::{Problem, Seat};
use serde_json::{Value, json};

/// The extras hook for `lorewright site`, and the handout pages it links to (written into `out`).
pub fn extras(vault: &Vault, out: &Path, public: bool) -> Result<lorewright_site::Extras, String> {
    // A public site's lists are worked out from the vault with the unpublished notes and the secrets
    // cut out of it.
    let seat = Seat::new(vault, None).reader(if public { Trust::Public } else { Trust::Full });
    let everyone = families::Of {
        notes: None,
        steps: 2,
    };
    let kin = asked("the family lists", families::KIN.ask(&seat, &everyone))?;
    let kin: HashMap<String, Vec<families::Relative>> = kin.into_iter().map(|k| (k.note, k.kin)).collect();
    let index: HashMap<String, usize> = (vault.notes.iter().enumerate())
        .map(|(i, n)| (n.rel.clone(), i))
        .collect();
    let mut claims: HashMap<String, Vec<Claim>> = HashMap::new();
    let mut handouts = HashSet::new();
    // The GM's alone: never asked for on a public site.
    if !public {
        for c in asked("the notes' claims", CLAIMS.ask(&seat, &Default::default()))? {
            claims.entry(c.note.clone()).or_default().push(c);
        }
        let folder = out.join("handouts");
        for page in asked("the handouts' pages", PAGES.ask(&seat, &Pages {}))? {
            let Some(&i) = index.get(&page.note) else {
                continue;
            };
            std::fs::create_dir_all(&folder)
                .and_then(|()| std::fs::write(folder.join(format!("{i}.html")), page.html))
                .map_err(|e| format!("{}: {e}", folder.display()))?;
            handouts.insert(i);
        }
    }
    Ok(Box::new(move |v, i, site| {
        let mut x = serde_json::Map::new();
        let on_site = |rel: &str| index.get(rel).and_then(|&i| site(i));
        let kin = kin.get(&v.notes[i].rel).into_iter().flatten();
        let kin: Vec<Value> = kin
            .filter(|k| k.names.as_ref().is_none_or(|n| on_site(n).is_some()))
            .filter_map(|k| on_site(&k.note).map(|at| json!([at, k.word])))
            .collect();
        if !kin.is_empty() {
            x.insert("fam".into(), json!(kin));
        }
        if let Some(claims) = claims.get(&v.notes[i].rel) {
            x.insert("claims".into(), json!(claims));
        }
        if handouts.contains(&i) {
            x.insert("handout".into(), json!(format!("handouts/{i}.html")));
        }
        Value::Object(x)
    }))
}

/// What a contract answered: nothing while no plugin that is on provides it.
fn asked<T>(what: &str, answer: Result<Vec<T>, Problem>) -> Result<Vec<T>, String> {
    match answer {
        Ok(all) => Ok(all),
        Err(Problem::Unavailable) => Ok(Vec::new()),
        Err(Problem::Failed(why)) => Err(format!("{what}: {why}")),
    }
}
