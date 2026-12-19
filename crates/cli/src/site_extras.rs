//! What plugins add to the website's note pages: family (every site), and on a GM site (not
//! `--public`) the note's claims and, for a handout, a page to print. The public site keeps the
//! wiki's hiding rules: hidden notes never appear in a family list, and claims (which say who
//! lies) and handouts (under `Story/`) stay off it entirely.

use std::path::Path;

use lorewright_core::Vault;
use serde_json::{Value, json};

/// The extras hook for `lorewright site`, and the handout pages it links to (written into `out`).
pub fn extras(vault: &Vault, out: &Path, public: bool) -> Result<lorewright_site::Extras, String> {
    let family = lorewright_lineage::kin::Family::of(vault);
    let knowledge = (!public).then(|| lorewright_knowledge::model::Knowledge::of(vault));
    let mut handouts = std::collections::HashSet::new();
    if !public {
        let paper = lorewright_handout::page::paper(&vault.root);
        for (i, n) in vault.notes.iter().enumerate() {
            if !lorewright_handout::is_handout(n) {
                continue;
            }
            let h = lorewright_handout::Handout::read(vault, i);
            let style = lorewright_handout::page::style_for(&h.format);
            let html =
                lorewright_handout::page::html(vault, &h, style, lorewright_handout::titled(style), paper);
            std::fs::create_dir_all(out.join("handouts")).map_err(|e| e.to_string())?;
            std::fs::write(out.join(format!("handouts/{i}.html")), html).map_err(|e| e.to_string())?;
            handouts.insert(i);
        }
    }
    Ok(Box::new(move |v, i, site| {
        let mut x = serde_json::Map::new();
        if family.has_kin(i) {
            let kin: Vec<Value> = family
                .kin_list(v, i, 2)
                .into_iter()
                .filter_map(|(j, word)| site(j).map(|k| json!([k, word])))
                .collect();
            if !kin.is_empty() {
                x.insert("fam".into(), json!(kin));
            }
        }
        if let Some(k) = &knowledge {
            let claims: Vec<Value> = k
                .on(i)
                .into_iter()
                .map(|c| lorewright_knowledge::claim_json(v, k, c))
                .collect();
            if !claims.is_empty() {
                x.insert("claims".into(), json!(claims));
            }
        }
        if handouts.contains(&i) {
            x.insert("handout".into(), json!(format!("handouts/{i}.html")));
        }
        Value::Object(x)
    }))
}
