//! What other plugins add to the website's note pages: family (every site), and on a GM site (not
//! `--public`) the note's claims and, for a handout, a page to print. The public site keeps the
//! wiki's hiding rules: hidden notes never appear in a family list, by link or by name, kinship
//! known only from a secret is left out, and claims (which say who lies) and handouts (under
//! `Story/`) stay off it entirely.
//!
//! Each part comes from its plugin's service or contract, so it is simply missing while that plugin is off.

use std::collections::BTreeMap;
use std::path::Path;

use lorewright_core::Vault;
use lorewright_knowledge_api::{CLAIMS, Claim, Of};
use lorewright_plugin::Trust;
use lorewright_plugin::contract::{Problem, Seat};
use serde_json::{Value, json};

/// The extras hook for `lorewright site`, and the handout pages it links to (written into `out`).
pub fn extras(vault: &Vault, out: &Path, public: bool) -> Result<lorewright_site::Extras, String> {
    let families = lorewright_lineage_api::FAMILIES
        .get()
        .map(|s| (s.of)(vault, !public));
    // The GM's alone: never asked for on a public site.
    let gm = !public;
    let mut claims: BTreeMap<String, Vec<Claim>> = BTreeMap::new();
    if gm {
        let seat = Seat {
            vault,
            schema: None,
            reader: Trust::Full,
        };
        match CLAIMS.ask(&seat, &Of::default()) {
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
        if let Some(families) = &families {
            let kin: Vec<Value> = families
                .kin(v, i, 2)
                .into_iter()
                .filter(|k| k.names.is_none_or(|n| site(n).is_some()))
                .filter_map(|k| site(k.note).map(|at| json!([at, k.word])))
                .collect();
            if !kin.is_empty() {
                x.insert("fam".into(), json!(kin));
            }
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
