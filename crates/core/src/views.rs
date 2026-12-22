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

/// A vault's saved views as an app keeps them while it runs: the list, the one the content browser
/// has loaded (by name, so a rename or reload keeps it), and the last one deleted, so it can be put
/// back. The Outliner lists them and the content browser changes them; both share this one copy.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub list: Vec<View>,
    /// The view last loaded or saved in the content browser, by name.
    pub loaded: Option<String>,
    /// The last deleted view and where it was.
    pub deleted: Option<(usize, View)>,
}

/// One change to the saved views. Each says what it changes by name, so that it can be made to the
/// list as it is by then, whoever else has changed it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum Edit {
    /// Add a view under a free name near its own, below the one called `after` or at the end. It
    /// becomes the loaded one.
    Add {
        view: View,
        after: Option<String>,
    },
    /// Make the view called `name` this one, its new name included.
    Set {
        name: String,
        view: View,
    },
    Remove {
        name: String,
    },
    /// Put back the one last removed.
    PutBack,
    /// Say which one the content browser is on.
    Load {
        name: Option<String>,
    },
}

impl Saved {
    /// Make one change. One about a view that has gone does nothing.
    pub fn edit(&mut self, edit: Edit) {
        match edit {
            Edit::Add { mut view, after } => {
                let below = after.and_then(|a| self.index(&a)).map(|k| k + 1);
                view.name = free_name(&self.list, view.name.trim());
                self.loaded = Some(view.name.clone());
                self.list.insert(below.unwrap_or(self.list.len()), view);
            }
            Edit::Set { name, view } => {
                if let Some(k) = self.index(&name) {
                    self.rename(k, &view.name);
                    self.list[k].query = view.query;
                    self.list[k].state = view.state;
                }
            }
            Edit::Remove { name } => {
                if let Some(k) = self.index(&name) {
                    self.delete(k);
                }
            }
            Edit::PutBack => self.undo_delete(),
            Edit::Load { name } => self.loaded = name.filter(|n| self.index(n).is_some()),
        }
    }

    /// Fresh from the vault's file: nothing loaded, nothing to undo.
    pub fn new(list: Vec<View>) -> Self {
        Saved {
            list,
            ..Default::default()
        }
    }

    /// Take a list read again from disk (another program may have changed it), keeping the loaded
    /// view if it is still there.
    pub fn reload(&mut self, list: Vec<View>) {
        self.list = list;
        if let Some(name) = &self.loaded
            && !self.list.iter().any(|v| &v.name == name)
        {
            self.loaded = None;
        }
    }

    pub fn index(&self, name: &str) -> Option<usize> {
        self.list.iter().position(|v| v.name == name)
    }

    /// The view the browser is on, if it still exists.
    pub fn loaded(&self) -> Option<usize> {
        self.loaded.as_deref().and_then(|n| self.index(n))
    }

    /// Save a new view under a free name close to `name`; it becomes the loaded one.
    pub fn add(&mut self, mut view: View) {
        view.name = free_name(&self.list, view.name.trim());
        self.loaded = Some(view.name.clone());
        self.list.push(view);
    }

    pub fn rename(&mut self, k: usize, name: &str) {
        let name = name.trim();
        if name.is_empty() || k >= self.list.len() {
            return;
        }
        let others: Vec<_> = self
            .list
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != k)
            .map(|(_, v)| v.clone())
            .collect();
        let name = free_name(&others, name);
        if self.loaded.as_deref() == Some(self.list[k].name.as_str()) {
            self.loaded = Some(name.clone());
        }
        self.list[k].name = name;
    }

    /// Write `query` and `state` over view `k`.
    pub fn update(&mut self, k: usize, query: String, state: State) {
        if let Some(v) = self.list.get_mut(k) {
            v.query = query;
            v.state = Some(state);
        }
    }

    /// A copy just below the original, named "<name> copy"; the copy becomes the loaded one.
    pub fn duplicate(&mut self, k: usize) {
        if let Some(mut v) = self.list.get(k).cloned() {
            v.name = free_name(&self.list, &format!("{} copy", v.name));
            self.loaded = Some(v.name.clone());
            self.list.insert(k + 1, v);
        }
    }

    pub fn delete(&mut self, k: usize) {
        if k >= self.list.len() {
            return;
        }
        let v = self.list.remove(k);
        if self.loaded.as_deref() == Some(v.name.as_str()) {
            self.loaded = None;
        }
        self.deleted = Some((k, v));
    }

    pub fn undo_delete(&mut self) {
        if let Some((k, mut v)) = self.deleted.take() {
            v.name = free_name(&self.list, &v.name);
            self.list.insert(k.min(self.list.len()), v);
        }
    }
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

    #[test]
    fn saved_views_keep_the_loaded_one() {
        let v = |n: &str| View {
            name: n.into(),
            query: "x".into(),
            state: None,
        };
        let mut s = Saved::new(vec![v("A"), v("B")]);
        s.add(v("A"));
        assert_eq!(s.loaded.as_deref(), Some("A 2"));
        s.rename(2, "C");
        assert_eq!(s.loaded(), Some(2));
        s.duplicate(0);
        assert_eq!(s.list[1].name, "A copy");
        s.delete(1);
        assert_eq!(s.loaded, None);
        s.undo_delete();
        assert_eq!(s.list[1].name, "A copy");
        s.loaded = Some("B".into());
        s.reload(vec![v("A")]);
        assert_eq!(s.loaded, None);
    }
}
