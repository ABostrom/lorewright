//! What other plugins add to the website's note pages: family (every site), and on a GM site (not
//! `--public`) the note's claims and, for a handout, a page to print. The public site keeps the
//! wiki's hiding rules: hidden notes never appear in a family list, by link or by name, kinship
//! known only from a secret is left out, and claims (which say who lies) and handouts (under
//! `Story/`) stay off it entirely.
//!
//! Each part comes from another plugin, so it is simply missing while that plugin is off.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use lorewright_core::Vault;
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
    let kin: HashMap<String, Vec<families::Relative>> = match families::KIN.ask(&seat, &everyone) {
        Ok(all) => all.into_iter().map(|k| (k.note, k.kin)).collect(),
        Err(Problem::Unavailable) => HashMap::new(),
        Err(Problem::Failed(why)) => return Err(format!("the family lists: {why}")),
    };
    // The GM's alone: never asked for on a public site.
    let gm = !public;
    let mut claims: BTreeMap<String, Vec<Claim>> = BTreeMap::new();
    if gm {
        match CLAIMS.ask(&seat, &Default::default()) {
            Ok(all) => {
                for c in all {
                    claims.entry(c.note.clone()).or_default().push(c);
                }
            }
            Err(Problem::Unavailable) => {}
            Err(Problem::Failed(why)) => return Err(format!("the notes' claims: {why}")),
        }
    }
    let mut handouts = std::collections::HashSet::new();
    if let Some(pages) = gm.then(|| lorewright_handout_api::PAGES.get()).flatten() {
        for (i, n) in vault.notes.iter().enumerate() {
            if !(pages.is_handout)(n) {
                continue;
            }
            std::fs::create_dir_all(out.join("handouts")).map_err(|e| e.to_string())?;
            std::fs::write(out.join(format!("handouts/{i}.html")), (pages.html)(vault, i))
                .map_err(|e| e.to_string())?;
            handouts.insert(i);
        }
    }
    Ok(Box::new(move |v, i, site| {
        let mut x = serde_json::Map::new();
        let on_site = |rel: &str| v.index_of(rel).and_then(site);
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
