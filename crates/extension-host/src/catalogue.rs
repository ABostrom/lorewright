//! The catalogue: extensions other people publish, to browse and install.
//!
//! As in Zed, the catalogue is a git repository of extensions (`lorewright-extensions`) whose CI
//! packs each one and publishes the archives and one `index.json` as release assets. There is no
//! server: the app reads `index.json`, and installing downloads one archive, checks its SHA-256,
//! and unpacks it into the extensions folder.
//!
//! ```json
//! { "schema": 1,
//!   "extensions": [
//!     { "id": "csv-export", "name": "CSV export", "version": "0.1.0",
//!       "description": "...", "authors": ["..."], "repository": "https://...",
//!       "kind": "tool", "api_version": "0.1.0",
//!       "archive": "csv-export-0.1.0.tar.gz", "sha256": "..." } ] }
//! ```
//!
//! `archive` is a URL, or a path next to `index.json`. `lorewright extension pack` makes both.
//! `LOREWRIGHT_EXTENSIONS_INDEX` points at another index (a URL or a file), for testing a
//! catalogue before publishing it.

use std::io::Read as _;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use crate::manifest::Manifest;
use crate::store::{self, Source};

/// Where the published catalogue's index lives.
pub const DEFAULT_INDEX: &str =
    "https://github.com/ABostrom/lorewright-extensions/releases/latest/download/index.json";

/// The index format this host reads.
pub const INDEX_SCHEMA: u32 = 1;

/// The largest archive or index this host downloads.
const MAX_DOWNLOAD: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Index {
    pub schema: u32,
    #[serde(default)]
    pub extensions: Vec<Entry>,
}

impl Default for Index {
    fn default() -> Self {
        Index {
            schema: INDEX_SCHEMA,
            extensions: Vec::new(),
        }
    }
}

/// One extension in the catalogue: its manifest's details plus where its archive is.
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
    /// The `lorewright:extension` version it was built against.
    #[serde(default)]
    pub api_version: String,
    /// What it brings, for the Plugins page: "2 checks", "1 export format"...
    #[serde(default)]
    pub provides: Vec<String>,
    /// What it may do beyond reading notes (`repo`), shown before install.
    #[serde(default)]
    pub capabilities: Vec<String>,
    pub archive: String,
    pub sha256: String,
}

impl Entry {
    /// Whether this host can run it.
    pub fn runs_here(&self) -> bool {
        self.api_version.is_empty() || crate::API_VERSIONS.contains(&self.api_version.as_str())
    }
}

/// Where the index is read from: `LOREWRIGHT_EXTENSIONS_INDEX`, else the published catalogue.
pub fn index_source() -> String {
    std::env::var("LOREWRIGHT_EXTENSIONS_INDEX")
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

fn cache_path() -> PathBuf {
    store::extensions_dir().join("catalogue.json")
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
    let _ = std::fs::create_dir_all(store::extensions_dir());
    let _ = std::fs::write(cache_path(), &bytes);
    Ok(index)
}

/// The index as last fetched, to show something at once while a fresh one comes.
pub fn cached() -> Option<Index> {
    let bytes = std::fs::read(cache_path()).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// How a catalogue entry stands on this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    NotInstalled,
    /// Installed at this version, the newest.
    Installed,
    /// Installed at an older version.
    UpdateAvailable {
        installed: String,
    },
    /// Loaded from a dev folder: the catalogue leaves it alone.
    Dev,
}

/// Whether `a` is a newer version than `b` (semver where both parse, else any difference).
pub fn newer(a: &str, b: &str) -> bool {
    match (semver::Version::parse(a), semver::Version::parse(b)) {
        (Ok(a), Ok(b)) => a > b,
        _ => a != b,
    }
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

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Download an entry's archive (from beside `index_src` when it is a relative path), check it,
/// and install it, replacing an older version.
pub fn install(entry: &Entry, index_src: &str) -> Result<Manifest, String> {
    if !entry.runs_here() {
        return Err(format!(
            "{} is built for extension API {}; this Lorewright runs {}. Update the app.",
            entry.name,
            entry.api_version,
            crate::API_VERSIONS.join(", ")
        ));
    }
    let bytes = read(&beside(index_src, &entry.archive))?;
    let got = sha256_hex(&bytes);
    if !got.eq_ignore_ascii_case(&entry.sha256) {
        return Err(format!(
            "{}'s download doesn't match the catalogue (sha256 {got}, expected {}); not installed",
            entry.id, entry.sha256
        ));
    }
    install_archive(&bytes, Some(entry))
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

/// Unpack a `.tar.gz`, taking only plain files at plain relative paths.
fn unpack(bytes: &[u8], to: &Path) -> Result<(), String> {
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
    // Same files in, same bytes out: fixed times and modes, so re-packing doesn't change a hash.
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
        Vec::new(),
        flate2::Compression::best(),
    ));
    for (name, p) in &files {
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
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let archive = format!("{}-{}.tar.gz", m.id, m.version);
    std::fs::write(out.join(&archive), &bytes).map_err(|e| e.to_string())?;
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
        archive,
        sha256: sha256_hex(&bytes),
    };
    let index_path = out.join("index.json");
    let mut index: Index = std::fs::read(&index_path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    index.extensions.retain(|e| e.id != entry.id);
    index.extensions.push(entry.clone());
    index.extensions.sort_by(|a, b| a.id.cmp(&b.id));
    let text = serde_json::to_string_pretty(&index).map_err(|e| e.to_string())?;
    std::fs::write(&index_path, text + "\n").map_err(|e| e.to_string())?;
    Ok(entry)
}
