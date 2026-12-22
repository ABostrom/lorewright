//! The code of all of a release's packages in one file.
//!
//! Every plugin has much of the same code in it (the vault, the panels, Rust's own library), so
//! packed one by one they take about four times what they do together. A release has their
//! `plugin.wasm` and `plugin.cwasm` in `code-<hash>.tar.zst`, beside the folders with each one's
//! `plugin.toml`. The first start unpacks it into the user's cache, where the later ones find it.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use crate::engine::{COMPILED, cache};

const BEFORE: &str = "code-";
const AFTER: &str = ".tar.zst";
/// How far back the same code is looked for: past everything the packages have. Unpacking needs as
/// much memory for a moment.
const WINDOW: u32 = 28;
/// How many releases' code to keep unpacked: this one's, and that of another copy of Lorewright (the
/// app and a command line tool downloaded on its own, say).
const KEEP: usize = 2;

pub(crate) struct Together {
    file: PathBuf,
    /// Of what is in it, from its name.
    hash: String,
}

impl Together {
    /// The file with the code of the package in `dir`, if there is one.
    pub fn of(dir: &Path) -> Option<Self> {
        std::fs::read_dir(dir.parent()?).ok()?.flatten().find_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let hash = name.strip_prefix(BEFORE)?.strip_suffix(AFTER)?;
            Some(Together {
                file: e.path(),
                hash: hash.to_string(),
            })
        })
    }

    fn open(&self) -> std::io::Result<tar::Archive<impl Read + use<>>> {
        let mut z = zstd::Decoder::new(std::fs::File::open(&self.file)?)?;
        z.window_log_max(WINDOW)?;
        Ok(tar::Archive::new(z))
    }

    /// The folder it is unpacked in, a folder for each package, unpacking it if this is the first
    /// time. `None` if that can't be done.
    pub fn unpacked(&self) -> Option<PathBuf> {
        static DONE: OnceLock<Mutex<HashMap<String, Option<PathBuf>>>> = OnceLock::new();
        // Held while unpacking, so that plugins starting at once unpack it once.
        let mut done = DONE
            .get_or_init(Default::default)
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        done.entry(self.hash.clone())
            .or_insert_with(|| self.unpack(&cache()?.join("shipped")).ok())
            .clone()
    }

    fn unpack(&self, all: &Path) -> std::io::Result<PathBuf> {
        let to = all.join(&self.hash);
        if to.is_dir() {
            return Ok(to);
        }
        std::fs::create_dir_all(all)?;
        // Into place by renaming, so that one stopped halfway, or by another Lorewright starting at
        // the same time, is never taken for the whole.
        let new = tempfile::Builder::new().prefix(".new-").tempdir_in(all)?;
        self.open()?.unpack(new.path())?;
        match std::fs::rename(new.path(), &to) {
            Err(e) if !to.is_dir() => return Err(e),
            _ => tidy(all, &to),
        }
        Ok(to)
    }

    /// One package's file, straight from the archive.
    pub fn read(&self, dir: &Path, name: &str) -> Result<Vec<u8>, String> {
        let why = |e: std::io::Error| format!("can't read {}: {e}", self.file.display());
        let want = Path::new(dir.file_name().unwrap_or_default()).join(name);
        let mut archive = self.open().map_err(why)?;
        for entry in archive.entries().map_err(why)? {
            let mut entry = entry.map_err(why)?;
            if entry.path().map_err(why)? == want {
                let mut bytes = Vec::new();
                entry.read_to_end(&mut bytes).map_err(why)?;
                return Ok(bytes);
            }
        }
        Err(format!("{} has no {}", self.file.display(), want.display()))
    }
}

/// Remove what older releases unpacked, best effort. A folder is moved aside first: on Windows that
/// fails while a Lorewright is running from it, which leaves it whole.
fn tidy(all: &Path, newest: &Path) {
    let mut old: Vec<_> = std::fs::read_dir(all)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path() != newest && !e.file_name().to_string_lossy().starts_with('.'))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    old.sort();
    let extra = old.len().saturating_sub(KEEP - 1);
    for (_, dir) in old.into_iter().take(extra) {
        if let Ok(aside) = tempfile::Builder::new().prefix(".old-").tempdir_in(all) {
            let _ = std::fs::rename(&dir, aside.path().join("code"));
        }
    }
}

/// Put the code of the packages in `packages` together in one file there, instead of in each.
pub fn put_together(packages: &Path) -> Result<PathBuf, String> {
    use sha2::{Digest, Sha256};
    let why = |e: std::io::Error| format!("{}: {e}", packages.display());
    let mut dirs: Vec<_> = std::fs::read_dir(packages)
        .map_err(why)?
        .flatten()
        .map(|e| e.path())
        .collect();
    dirs.sort();
    let mut tar = tar::Builder::new(Vec::new());
    let mut packed = Vec::new();
    // What is alike side by side.
    for name in [COMPILED, "plugin.wasm"] {
        for dir in &dirs {
            let file = dir.join(name);
            if !file.is_file() {
                continue;
            }
            let bytes = std::fs::read(&file).map_err(why)?;
            let mut head = tar::Header::new_gnu();
            head.set_size(bytes.len() as u64);
            head.set_mode(0o644);
            let at = Path::new(dir.file_name().unwrap_or_default()).join(name);
            tar.append_data(&mut head, at, bytes.as_slice()).map_err(why)?;
            packed.push(file);
        }
    }
    let tar = tar.into_inner().map_err(why)?;
    let mut z = zstd::Encoder::new(Vec::new(), 19).map_err(why)?;
    z.window_log(WINDOW).map_err(why)?;
    z.long_distance_matching(true).map_err(why)?;
    std::io::Write::write_all(&mut z, &tar).map_err(why)?;
    let bytes = z.finish().map_err(why)?;
    let hash = format!("{:x}", Sha256::digest(&bytes));
    for e in std::fs::read_dir(packages).map_err(why)?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with(BEFORE) && name.ends_with(AFTER) {
            std::fs::remove_file(e.path()).map_err(why)?;
        }
    }
    let to = packages.join(format!("{BEFORE}{}{AFTER}", &hash[..16]));
    std::fs::write(&to, bytes).map_err(why)?;
    for file in packed {
        std::fs::remove_file(file).map_err(why)?;
    }
    Ok(to)
}
