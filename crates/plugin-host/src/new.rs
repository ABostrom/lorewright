//! Starting a plugin: a small crate that builds, runs and has a test.

use std::path::Path;

use lorewright_plugin::manifest::is_id;

/// Where a new plugin gets the kit from, until the kit is on crates.io: a release's tag, once the interface
/// is frozen; a test says so. Not `v2.1.0`, whose kit has what interface 2.1 added and says it is 2.0.
const KIT: &str = r#"git = "https://github.com/ABostrom/lorewright", tag = "v2.0.0""#;

const FILES: [(&str, &str); 4] = [
    ("Cargo.toml", include_str!("../template/Cargo.toml.txt")),
    ("src/lib.rs", include_str!("../template/lib.rs.txt")),
    ("README.md", include_str!("../template/README.md.txt")),
    (".gitignore", "/target\n"),
];

/// Write a new plugin's crate in `dir`, which must be empty or not there yet. Its id is the folder's
/// name. With `lorewright`, a checkout of Lorewright, the kit comes from there. Gives the id.
pub fn create(dir: &Path, lorewright: Option<&Path>) -> Result<String, String> {
    let why = |e: std::io::Error| format!("{}: {e}", dir.display());
    std::fs::create_dir_all(dir).map_err(why)?;
    let full = dir.canonicalize().map_err(why)?;
    let id = full
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    // Cargo wants a crate's name to start with a letter.
    if !is_id(&id) || !id.starts_with(|c: char| c.is_ascii_lowercase()) {
        return Err(format!(
            "the folder's name is the plugin's id, so '{id}' should be lowercase letters, digits and dashes, starting with a letter"
        ));
    }
    if std::fs::read_dir(dir).map_err(why)?.next().is_some() {
        return Err(format!("{} isn't empty", dir.display()));
    }
    let kit = match lorewright {
        None => KIT.to_string(),
        Some(l) => {
            let kit = l.join("crates").join("plugin-kit");
            let kit = kit
                .canonicalize()
                .map_err(|_| format!("{} isn't a checkout of Lorewright", l.display()))?;
            // Forward slashes, and no `\\?\` in front, so that it reads as a path in TOML on Windows.
            let kit = kit.to_string_lossy().replace('\\', "/");
            format!("path = \"{}\"", kit.trim_start_matches("//?/"))
        }
    };
    std::fs::create_dir_all(dir.join("src")).map_err(why)?;
    for (name, text) in FILES {
        let text = text
            .replace("{id}", &id)
            .replace("{name}", &title(&id))
            .replace("{kit}", &kit);
        std::fs::write(dir.join(name), text).map_err(why)?;
    }
    Ok(id)
}

/// `csv-export` as `Csv export`.
fn title(id: &str) -> String {
    let words = id.replace('-', " ");
    let mut letters = words.chars();
    letters
        .next()
        .map_or(String::new(), |c| c.to_uppercase().chain(letters).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kit_is_a_release_once_the_interface_is_frozen() {
        let alpha = lorewright_plugin::manifest::API.contains('-');
        assert_eq!(alpha, KIT.contains("branch ="), "point KIT at the release's tag");
    }

    #[test]
    fn a_folder_in_use_or_badly_named_is_left_alone() {
        let d = tempfile::tempdir().unwrap();
        let used = d.path().join("used");
        std::fs::create_dir(&used).unwrap();
        std::fs::write(used.join("mine.txt"), "x").unwrap();
        assert!(create(&used, None).unwrap_err().contains("isn't empty"));
        assert!(create(&d.path().join("My Plugin"), None).is_err());
        assert_eq!(create(&d.path().join("word-count"), None).unwrap(), "word-count");
        let lib = std::fs::read_to_string(d.path().join("word-count/src/lib.rs")).unwrap();
        assert!(lib.contains("\"Word count\"") && !lib.contains("{id}"));
    }
}
