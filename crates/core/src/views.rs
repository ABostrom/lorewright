//! Saved views: a named query, and the browser state that made it when it came from the browser.
//! Kept with the vault in `.lorewright/queries.toml`, so the app, the site, the CLI and Claude all
//! read the same ones and they travel with the repo.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::browse::State;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct View {
    pub name: String,
    pub query: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<State>,
}

#[derive(Serialize, Deserialize, Default)]
struct File {
    #[serde(default, rename = "query")]
    views: Vec<View>,
}

pub fn path(root: &Path) -> std::path::PathBuf {
    root.join(".lorewright/queries.toml")
}

pub fn load(root: &Path) -> Vec<View> {
    std::fs::read_to_string(path(root))
        .ok()
        .and_then(|t| toml::from_str::<File>(&t).ok())
        .map(|f| f.views)
        .unwrap_or_default()
}

pub fn save(root: &Path, views: &[View]) -> Result<(), String> {
    let text = toml::to_string(&File {
        views: views.to_vec(),
    })
    .map_err(|e| e.to_string())?;
    let p = path(root);
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&p, text).map_err(|e| format!("{}: {e}", p.display()))
}

/// A name not yet used: `name`, else `name 2`, `name 3`...
pub fn free_name(views: &[View], name: &str) -> String {
    if !views.iter().any(|v| v.name == name) {
        return name.to_string();
    }
    (2..)
        .map(|k| format!("{name} {k}"))
        .find(|n| !views.iter().any(|v| &v.name == n))
        .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let dir = std::env::temp_dir().join(format!("lw-views-{}", std::process::id()));
        let mut s = State::default();
        s.traits.push("character".into());
        s.set("age", ">25");
        let views = vec![
            View {
                name: "Old".into(),
                query: "character && age > 25".into(),
                state: Some(s),
            },
            View {
                name: "Towns".into(),
                query: "settlement".into(),
                state: None,
            },
        ];
        save(&dir, &views).unwrap();
        assert_eq!(load(&dir), views);
        assert_eq!(free_name(&views, "Old"), "Old 2");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
