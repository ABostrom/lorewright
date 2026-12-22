//! The catalogue: plugins other people publish, to browse and install.
//!
//! As in Zed, the catalogue is a git repository of plugins (`lorewright-plugins`) whose CI packs
//! each one and publishes the archives and one `index.json` as release assets. There is no server:
//! Lorewright reads `index.json`, and installing downloads one archive and checks its SHA-256.
//!
//! ```json
//! { "schema": 1,
//!   "packages": [
//!     { "id": "csv-export", "name": "CSV export", "version": "1.0.0",
//!       "description": "...", "authors": ["..."], "repository": "https://...",
//!       "kind": "tool", "api_version": "2.0.0",
//!       "archive": "csv-export-1.0.0.tar.gz", "sha256": "..." } ] }
//! ```
//!
//! `archive` is a URL, or a path next to `index.json`. `lorewright package pack` makes both.
//! `LOREWRIGHT_CATALOGUE` points at another index (a URL or a file), for testing a
//! catalogue before publishing it.

use std::io::Read as _;
use std::path::{Component, Path, PathBuf};

use lorewright_plugin::manifest::{self, Manifest};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

/// Where the published catalogue's index lives.
pub const DEFAULT_INDEX: &str =
    "https://github.com/ABostrom/lorewright-plugins/releases/latest/download/index.json";

/// The index format this host reads.
pub const INDEX_SCHEMA: u32 = 1;

/// The largest archive or index this host downloads.
const MAX_DOWNLOAD: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Index {
    pub schema: u32,
    #[serde(default)]
    pub packages: Vec<Entry>,
}

impl Default for Index {
    fn default() -> Self {
        Index {
            schema: INDEX_SCHEMA,
            packages: Vec::new(),
        }
    }
}

/// One plugin in the catalogue: its manifest's details plus where its archive is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub authors: Vec<String>,
    #[serde(default)]
    pub repository: String,
    #[serde(default)]
    pub kind: Option<String>,
    /// The version of the plugin interface it was built against.
    #[serde(default)]
    pub api_version: String,
    /// What it brings, for the Plugins page: "2 checks", "1 export format"...
    #[serde(default)]
    pub provides: Vec<String>,
    /// What it may do beyond the notes, shown before install.
    #[serde(default)]
    pub capabilities: Vec<String>,
    pub archive: String,
    pub sha256: String,
}

impl Entry {
    /// A package's entry, but for who made it and where its archive is.
    pub fn of(m: &Manifest) -> Entry {
        let folders = |what: &str, list: &[String]| match list {
            [] => None,
            [all] if all == "*" => Some(format!("{what} files in any of the vault's folders")),
            _ => Some(format!("{what} files in {}", list.join(", "))),
        };
        let reads = folders("reads", &m.needs.read);
        let writes = folders("writes", &m.needs.write);
        // What Lorewright does for it with git, which no plugin can run itself.
        let git = [
            ("lorewright.repo", "reads the code repository, through git"),
            ("lorewright.history", "reads the vault's git history"),
            ("lorewright.sync", "uses the vault's git repository"),
        ];
        let used = |(name, _): &(&str, &str)| m.uses.iter().any(|u| u.name == *name);
        let git = git.into_iter().filter(used).map(|(_, does)| does.to_string());
        Entry {
            id: m.id.clone(),
            name: m.name.clone(),
            version: m.version.clone(),
            description: m.about.clone(),
            authors: Vec::new(),
            repository: String::new(),
            kind: Some(m.kind.clone()),
            api_version: m.api.clone(),
            provides: provides(m),
            capabilities: reads.into_iter().chain(writes).chain(git).collect(),
            archive: String::new(),
            sha256: String::new(),
        }
    }

    /// Whether this Lorewright can run it, for a package.
    pub fn runs_here(&self) -> bool {
        manifest::runs_here(&self.api_version)
    }
}

/// What a package brings, in a few words each.
fn provides(m: &Manifest) -> Vec<String> {
    [
        (m.panels.len(), "panel", "panels"),
        (m.commands.len(), "command", "commands"),
        (m.rules.len(), "check", "checks"),
        (m.actions.len(), "action", "actions"),
        (m.build_steps.len(), "build step", "build steps"),
        (m.exporters.len(), "export format", "export formats"),
        (m.importers.len(), "import source", "import sources"),
        (m.types.len(), "type", "types"),
    ]
    .into_iter()
    .filter(|(n, ..)| *n > 0)
    .map(|(n, one, many)| format!("{n} {}", if n == 1 { one } else { many }))
    .collect()
}

/// Where the index is read from: `LOREWRIGHT_CATALOGUE`, else the published catalogue.
pub fn index_source() -> String {
    std::env::var("LOREWRIGHT_CATALOGUE")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_INDEX.to_string())
}

fn is_url(s: &str) -> bool {
    s.starts_with("https://") || s.starts_with("http://")
}

/// Read a URL or a file, up to [`MAX_DOWNLOAD`] bytes.
fn read(src: &str) -> Result<Vec<u8>, String> {
    if is_url(src) {
        let resp = ureq::get(src)
            .header("User-Agent", "lorewright")
            .call()
            .map_err(|e| format!("{src}: {e}"))?;
        let mut buf = Vec::new();
        resp.into_body()
            .into_reader()
            .take(MAX_DOWNLOAD + 1)
            .read_to_end(&mut buf)
            .map_err(|e| format!("{src}: {e}"))?;
        if buf.len() as u64 > MAX_DOWNLOAD {
            return Err(format!("{src}: larger than {} MB", MAX_DOWNLOAD / 1024 / 1024));
        }
        Ok(buf)
    } else {
        let p = src.strip_prefix("file://").unwrap_or(src);
        std::fs::read(p).map_err(|e| format!("{p}: {e}"))
    }
}

/// An archive's location, read beside the index when it isn't a URL of its own.
fn beside(index: &str, archive: &str) -> String {
    if is_url(archive) || Path::new(archive).is_absolute() {
        return archive.to_string();
    }
    match index.rfind('/') {
        Some(i) if is_url(index) => format!("{}/{archive}", &index[..i]),
        _ => {
            let p = index.strip_prefix("file://").unwrap_or(index);
            Path::new(p)
                .parent()
                .unwrap_or(Path::new(""))
                .join(archive)
                .to_string_lossy()
                .into_owned()
        }
    }
}

/// Where plugins the user installs live: `Lorewright/plugins` in the data folder, or
/// `$LOREWRIGHT_PLUGINS_DIR`.
pub fn plugins_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("LOREWRIGHT_PLUGINS_DIR") {
        return PathBuf::from(d);
    }
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("Lorewright")
        .join("plugins")
}

fn cache_path() -> PathBuf {
    plugins_dir().join("catalogue.json")
}

/// Read the catalogue's index, and keep a copy for [`cached`].
pub fn fetch(src: &str) -> Result<Index, String> {
    let bytes = read(src)?;
    let index: Index = serde_json::from_slice(&bytes).map_err(|e| format!("{src}: {e}"))?;
    if index.schema > INDEX_SCHEMA {
        return Err(format!(
            "the catalogue is written for a newer Lorewright (index schema {}); update the app",
            index.schema
        ));
    }
    let _ = std::fs::create_dir_all(plugins_dir());
    let _ = std::fs::write(cache_path(), &bytes);
    Ok(index)
}

/// Whether reading the index failed only because nobody has published the catalogue yet.
pub fn unpublished(src: &str, error: &str) -> bool {
    src == DEFAULT_INDEX && error.contains("404")
}

/// The index as last fetched, to show something at once while a fresh one comes.
pub fn cached() -> Option<Index> {
    let bytes = std::fs::read(cache_path()).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// How an entry stands on this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    NotInstalled,
    /// Installed at this version, the newest.
    Installed,
    /// Installed at an older version.
    UpdateAvailable {
        installed: String,
    },
}

/// Whether `a` is a newer version than `b` (semver where both parse, else any difference).
pub fn newer(a: &str, b: &str) -> bool {
    match (semver::Version::parse(a), semver::Version::parse(b)) {
        (Ok(a), Ok(b)) => a > b,
        _ => a != b,
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Download an entry's archive (from beside `index_src` when it is a relative path) and check it.
pub fn download(entry: &Entry, index_src: &str) -> Result<Vec<u8>, String> {
    let bytes = read(&beside(index_src, &entry.archive))?;
    let got = sha256_hex(&bytes);
    if !got.eq_ignore_ascii_case(&entry.sha256) {
        return Err(format!(
            "{}'s download doesn't match the catalogue (sha256 {got}, expected {}); not installed",
            entry.id, entry.sha256
        ));
    }
    Ok(bytes)
}

/// Unpack a `.tar.gz`, taking only plain files at plain relative paths.
pub fn unpack(bytes: &[u8], to: &Path) -> Result<(), String> {
    let mut ar = tar::Archive::new(flate2::read::GzDecoder::new(bytes));
    let mut total = 0u64;
    for f in ar.entries().map_err(|e| format!("archive: {e}"))? {
        let mut f = f.map_err(|e| format!("archive: {e}"))?;
        let kind = f.header().entry_type();
        let path = f.path().map_err(|e| format!("archive: {e}"))?.into_owned();
        if kind.is_dir() {
            continue;
        }
        let safe = path.components().all(|c| matches!(c, Component::Normal(_)));
        if !kind.is_file() || !safe {
            return Err(format!("archive: refusing {}", path.display()));
        }
        total += f.size();
        if total > MAX_DOWNLOAD * 4 {
            return Err("archive: too large once unpacked".into());
        }
        let out = to.join(&path);
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        let mut buf = Vec::new();
        f.read_to_end(&mut buf).map_err(|e| format!("archive: {e}"))?;
        std::fs::write(&out, buf).map_err(|e| format!("{}: {e}", out.display()))?;
    }
    Ok(())
}

/// A `.tar.gz` of `files`, each a name and where it is, and its SHA-256.
fn archive(files: &[(String, PathBuf)]) -> Result<(Vec<u8>, String), String> {
    // Same files in, same bytes out: fixed times and modes, so re-packing doesn't change a hash.
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
        Vec::new(),
        flate2::Compression::best(),
    ));
    for (name, p) in files {
        let data = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
        let mut h = tar::Header::new_gnu();
        h.set_size(data.len() as u64);
        h.set_mode(0o644);
        h.set_mtime(0);
        h.set_cksum();
        tar.append_data(&mut h, name, data.as_slice())
            .map_err(|e| e.to_string())?;
    }
    let bytes = tar
        .into_inner()
        .and_then(|gz| gz.finish())
        .map_err(|e| e.to_string())?;
    let sha256 = sha256_hex(&bytes);
    Ok((bytes, sha256))
}

/// Write `files` as `<out>/<id>-<version>.tar.gz` and put `entry` in `<out>/index.json`, in the place of an older one.
pub fn publish(mut entry: Entry, files: &[(String, PathBuf)], out: &Path) -> Result<Entry, String> {
    // Read first: an index that can't be read is somebody's work, not one to start over.
    let index_path = out.join("index.json");
    let mut index = match std::fs::read(&index_path) {
        Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("{}: {e}", index_path.display()))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Index::default(),
        Err(e) => return Err(format!("{}: {e}", index_path.display())),
    };
    let (bytes, sha256) = archive(files)?;
    entry.archive = format!("{}-{}.tar.gz", entry.id, entry.version);
    entry.sha256 = sha256;
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    std::fs::write(out.join(&entry.archive), &bytes).map_err(|e| e.to_string())?;
    let entries = &mut index.packages;
    entries.retain(|e| e.id != entry.id);
    entries.push(entry.clone());
    entries.sort_by(|a, b| a.id.cmp(&b.id));
    let text = serde_json::to_string_pretty(&index).map_err(|e| e.to_string())?;
    std::fs::write(&index_path, text + "\n").map_err(|e| e.to_string())?;
    Ok(entry)
}
