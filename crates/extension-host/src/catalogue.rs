//! The catalogue, for extensions: which are installed, installing one and packing one. The index, the
//! downloads and the archives are the same as for packages: see [`lorewright_plugin_host::catalogue`].

use std::path::{Path, PathBuf};

use crate::manifest::Manifest;
use crate::store::{self, Source};

pub use lorewright_plugin_host::catalogue::{Entry, Index, Status, cached, fetch, index_source, newer};
use lorewright_plugin_host::catalogue::{download, publish, unpack};

/// Whether this host can run an extension.
pub fn runs_here(entry: &Entry) -> bool {
    entry.api_version.is_empty() || crate::API_VERSIONS.contains(&entry.api_version.as_str())
}

pub fn status(entry: &Entry) -> Status {
    let Some(i) = store::installed().into_iter().find(|i| i.id == entry.id) else {
        return Status::NotInstalled;
    };
    if i.source == Source::Dev {
        return Status::Dev;
    }
    match Manifest::load(&i.dir) {
        Ok(m) if newer(&entry.version, &m.version) => Status::UpdateAvailable { installed: m.version },
        Ok(_) => Status::Installed,
        Err(_) => Status::UpdateAvailable {
            installed: "?".into(),
        },
    }
}

/// Download an entry's archive (from beside `index_src` when it is a relative path), check it,
/// and install it, replacing an older version.
pub fn install(entry: &Entry, index_src: &str) -> Result<Manifest, String> {
    if !runs_here(entry) {
        return Err(format!(
            "{} is built for extension API {}; this Lorewright runs {}. Update the app.",
            entry.name,
            entry.api_version,
            crate::API_VERSIONS.join(", ")
        ));
    }
    install_archive(&download(entry, index_src)?, Some(entry))
}

/// Unpack an archive and install it. With `entry`, the manifest inside must match it.
pub fn install_archive(bytes: &[u8], entry: Option<&Entry>) -> Result<Manifest, String> {
    let root = store::extensions_dir();
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let tmp = tempdir_in(&root)?;
    let r = (|| {
        unpack(bytes, &tmp)?;
        let m = Manifest::load(&tmp)?;
        if let Some(e) = entry
            && (m.id != e.id || m.version != e.version)
        {
            return Err(format!(
                "the archive holds {} {}, not {} {}",
                m.id, m.version, e.id, e.version
            ));
        }
        store::install_built(&tmp)
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    r
}

fn tempdir_in(root: &Path) -> Result<PathBuf, String> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    let d = root.join(format!(
        ".unpack-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    Ok(d)
}

/// What a manifest says it brings, in a few words each.
pub fn provides(m: &Manifest, dir: &Path) -> Vec<String> {
    let n = |k: usize, one: &str, many: &str| format!("{k} {}", if k == 1 { one } else { many });
    let mut out = Vec::new();
    if !m.checks.is_empty() {
        out.push(n(m.checks.len(), "check", "checks"));
    }
    if !m.commands.is_empty() {
        out.push(n(m.commands.len(), "command", "commands"));
    }
    if !m.exporters.is_empty() {
        out.push(n(m.exporters.len(), "export format", "export formats"));
    }
    let types = m.types(dir).len();
    if types > 0 {
        out.push(n(types, "type", "types"));
    }
    out
}

/// Pack a built extension folder as `<out>/<id>-<version>.tar.gz` and add it to (or replace it
/// in) `<out>/index.json`: what the catalogue's CI runs for each extension. Builds the folder's
/// Rust code first when it has any.
pub fn pack(dir: &Path, out: &Path) -> Result<Entry, String> {
    store::build(dir)?;
    let m = Manifest::load(dir)?;
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    for f in ["extension.toml", "extension.wasm", "README.md", "LICENSE"] {
        if dir.join(f).is_file() {
            files.push((f.to_string(), dir.join(f)));
        }
    }
    if let Ok(rd) = std::fs::read_dir(dir.join("types")) {
        let mut types: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
        types.sort();
        for p in types {
            let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            files.push((format!("types/{name}"), p));
        }
    }
    let entry = Entry {
        id: m.id.clone(),
        name: m.name.clone(),
        version: m.version.clone(),
        description: m.description.clone(),
        authors: m.authors.clone(),
        repository: m.repository.clone(),
        kind: m.kind.clone(),
        api_version: crate::API_VERSIONS
            .last()
            .copied()
            .unwrap_or_default()
            .to_string(),
        provides: provides(&m, dir),
        capabilities: m.capabilities.clone(),
        archive: String::new(),
        sha256: String::new(),
    };
    publish(entry, &files, out, |i| &mut i.extensions)
}
