//! Saved queries, kept with the vault in `.lorewright/queries.toml` so they travel with the repo.

use std::path::Path;

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct File {
    #[serde(default, rename = "query")]
    queries: Vec<Entry>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Entry {
    name: String,
    query: String,
}

pub fn load(root: &Path) -> Vec<(String, String)> {
    std::fs::read_to_string(root.join(".lorewright/queries.toml"))
        .ok()
        .and_then(|t| toml::from_str::<File>(&t).ok())
        .map(|f| f.queries.into_iter().map(|e| (e.name, e.query)).collect())
        .unwrap_or_default()
}

pub fn save(root: &Path, queries: &[(String, String)]) {
    let f = File {
        queries: queries
            .iter()
            .map(|(n, q)| Entry {
                name: n.clone(),
                query: q.clone(),
            })
            .collect(),
    };
    let dir = root.join(".lorewright");
    if let Ok(text) = toml::to_string(&f) {
        let _ = std::fs::create_dir_all(&dir);
        if let Err(e) = std::fs::write(dir.join("queries.toml"), text) {
            log::warn!("couldn't save queries: {e}");
        }
    }
}
