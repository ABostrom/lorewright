//! Plugins as packages: Lorewright's own, found beside the program, and the ones the user installed.
//!
//! An installed one is kept for everyone on this computer, in
//! `<data folder>/Lorewright/plugins/<id>/`, with its `plugin.toml` and `plugin.wasm`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

use lorewright_plugin::{Plugin, manifest};
use lorewright_plugin_host::catalogue::{self, Entry, Index, Status};
use lorewright_plugin_host::{Manifest, Package, pack};

/// Where Lorewright's own plugins are as packages: `$LOREWRIGHT_PACKAGES`, or `packages` beside the
/// program. A Mac app has them in its `Resources`, as only programs may be beside the program: a set for
/// each kind of processor it runs on, so that both find theirs compiled (`packages-aarch64`).
fn bundled_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("LOREWRIGHT_PACKAGES") {
        return (!dir.is_empty()).then(|| dir.into());
    }
    let exe = std::env::current_exe().ok()?;
    // The command line tool may be run through a link to it, from a folder on the PATH.
    #[cfg(unix)]
    let exe = exe.canonicalize().unwrap_or(exe);
    let beside = exe.with_file_name("packages");
    let resources = exe
        .parent()?
        .with_file_name("Resources")
        .join(format!("packages-{}", std::env::consts::ARCH));
    [beside, resources].into_iter().find(|d| d.is_dir())
}

/// The folders in `dir` with a package in them, in the order of their names.
fn folders(dir: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
    let mut out: Vec<_> = entries
        .map(|e| e.path())
        .filter(|p| p.join("plugin.toml").is_file())
        .collect();
    out.sort();
    out
}

fn load(dir: &Path, bundled: bool) -> Option<&'static Package> {
    Package::load(dir, bundled)
        .map_err(|why| eprintln!("package not loaded: {why}"))
        .ok()
}

/// The packages that came with Lorewright, by id; the same ones for as long as it runs.
pub(crate) fn bundled() -> &'static BTreeMap<&'static str, &'static Package> {
    static ALL: OnceLock<BTreeMap<&'static str, &'static Package>> = OnceLock::new();
    ALL.get_or_init(|| {
        let dirs = bundled_dir().map(|d| folders(&d)).unwrap_or_default();
        dirs.iter()
            .filter_map(|d| load(d, true))
            .map(|p| (p.info().id, p))
            .collect()
    })
}

static INSTEAD: AtomicBool = AtomicBool::new(true);

/// Whether the packages that came with Lorewright run instead of the built-in plugins they are
/// packages of, as they do unless this says otherwise. A plugin that is only a package always runs.
/// What was asked for before, such as [`crate::all`], keeps what it had.
pub fn run_instead(on: bool) {
    INSTEAD.store(on, Ordering::Relaxed);
    if !on {
        bundled().values().for_each(|p| p.stop());
    }
}

/// Whether [`run_instead`] is on.
pub(crate) fn instead() -> bool {
    INSTEAD.load(Ordering::Relaxed)
}

/// The package that came with Lorewright and runs as the plugin `id`, unless the built-in one does.
pub fn running(id: &str) -> Option<&'static Package> {
    let package = *bundled().get(id)?;
    match crate::list().iter().find(|e| e.plugin().info().id == id) {
        Some(crate::Entry::Native(_)) => None,
        Some(_) => instead().then_some(package),
        None => Some(package),
    }
}

/// The built-in plugins that a release has as packages too.
pub fn packed() -> Vec<&'static str> {
    crate::list()
        .iter()
        .filter(|e| !matches!(e, crate::Entry::Native(_)))
        .map(|e| e.plugin().info().id)
        .filter(|id| !NOT_PACKED.contains(id))
        .collect()
}

/// Those of them that aren't here.
pub fn missing() -> Vec<&'static str> {
    let mut ids = packed();
    ids.retain(|id| !bundled().contains_key(id));
    ids
}

/// The built-in plugin with no package: the gallery for people drawing panels.
const NOT_PACKED: [&str; 1] = ["widget-gallery"];

/// Where the packages the user installs are kept.
pub fn installed_dir() -> PathBuf {
    catalogue::plugins_dir()
}

/// An installed package, and when its files were written, to tell whether it has changed.
#[derive(Clone)]
struct Held {
    package: &'static Package,
    written: [Option<SystemTime>; 2],
}

static INSTALLED: Mutex<Option<Vec<Held>>> = Mutex::new(None);

fn written(dir: &Path) -> [Option<SystemTime>; 2] {
    ["plugin.toml", "plugin.wasm"].map(|f| dir.join(f).metadata().and_then(|m| m.modified()).ok())
}

/// `before`, brought up to what `dir` holds now. One that hasn't changed is kept as it was, and one
/// that changed or went is stopped.
fn look(dir: &Path, before: Vec<Held>) -> Vec<Held> {
    let now: Vec<Held> = folders(dir)
        .iter()
        .filter_map(|d| {
            let written = written(d);
            let same = |h: &&Held| h.package.dir == *d && h.written == written;
            before.iter().find(same).cloned().or_else(|| {
                Some(Held {
                    package: load(d, false)?,
                    written,
                })
            })
        })
        .collect();
    for old in before {
        if !now.iter().any(|h| std::ptr::eq(h.package, old.package)) {
            old.package.stop();
        }
    }
    now
}

/// The packages the user has installed.
pub fn installed() -> Vec<&'static Package> {
    let mut held = INSTALLED.lock().unwrap_or_else(|e| e.into_inner());
    let list = held.get_or_insert_with(|| look(&installed_dir(), Vec::new()));
    list.iter().map(|h| h.package).collect()
}

/// Look at the folder again, after an install or a removal, so that it takes effect at once.
pub fn reload() {
    let mut held = INSTALLED.lock().unwrap_or_else(|e| e.into_inner());
    let before = held.take().unwrap_or_default();
    *held = Some(look(&installed_dir(), before));
}

/// Install the package in `dir`, building it first if it is a crate. It is asked what it is, so one
/// that this Lorewright can't run is refused here and not at its first use. [`reload`] follows.
pub fn install(dir: &Path) -> Result<Manifest, String> {
    if dir.join("extension.toml").is_file() {
        return Err(format!(
            "{} was made for the plugin interface before 2.0: docs/Packages.md says how to make one now",
            dir.display()
        ));
    }
    put(|made| {
        if dir.join("plugin.wasm").is_file() {
            return pack::copy(dir, made);
        }
        let mut all = pack::build(dir, made)?;
        match all.len() {
            1 => Ok(all.remove(0)),
            n => Err(format!("{} holds {n} plugins: pick one of them", dir.display())),
        }
    })
}

/// Install the package `make` puts in the folder it is given, under its id.
fn put(make: impl FnOnce(&Path) -> Result<Manifest, String>) -> Result<Manifest, String> {
    let to = installed_dir();
    std::fs::create_dir_all(&to).map_err(|e| format!("{}: {e}", to.display()))?;
    // Made beside the others first, since its name isn't known until it is made.
    let made = tempfile::Builder::new()
        .prefix(".new-")
        .tempdir_in(&to)
        .map_err(|e| format!("{}: {e}", to.display()))?;
    let m = make(made.path())?;
    if crate::bundled().iter().any(|p| p.info().id == m.id) {
        return Err(format!("'{}' is the name of a plugin of Lorewright's own", m.id));
    }
    let (from, to) = (made.path().join(&m.id), to.join(&m.id));
    if to.exists() {
        std::fs::remove_dir_all(&to).map_err(|e| format!("{}: {e}", to.display()))?;
    }
    std::fs::rename(&from, &to).map_err(|e| format!("{}: {e}", to.display()))?;
    Ok(m)
}

/// An installed package's manifest, and what stops this Lorewright from running it, if anything does:
/// one built for another version of the interface stays here until it is updated or removed.
pub fn read(id: &str) -> Option<Result<Manifest, String>> {
    let toml = installed_dir().join(id).join("plugin.toml");
    let text = manifest::is_id(id).then(|| std::fs::read_to_string(toml).ok())??;
    Some(Manifest::parse(&text))
}

/// The ids of the packages in the folder, those that can't run here too.
pub fn ids() -> Vec<String> {
    let name = |d: PathBuf| Some(d.file_name()?.to_string_lossy().into_owned());
    folders(&installed_dir()).into_iter().filter_map(name).collect()
}

/// How a package in the catalogue stands on this computer.
pub fn status(entry: &Entry) -> Status {
    match read(&entry.id) {
        None => Status::NotInstalled,
        Some(Err(_)) => Status::UpdateAvailable {
            installed: "?".into(),
        },
        // One that stopped running gets what is there for this Lorewright, whatever its number.
        Some(Ok(m)) if catalogue::newer(&entry.version, &m.version) || !m.problems().is_empty() => {
            Status::UpdateAvailable { installed: m.version }
        }
        Some(Ok(_)) => Status::Installed,
    }
}

/// The packages in the catalogue newer than the ones installed here that this Lorewright can run.
pub fn updates(index: &Index) -> Vec<&Entry> {
    let newer = |e: &&Entry| e.runs_here() && matches!(status(e), Status::UpdateAvailable { .. });
    index.packages.iter().filter(newer).collect()
}

/// Install a package from the catalogue read from `index_src`, in the place of an older one.
/// [`reload`] follows.
pub fn get(entry: &Entry, index_src: &str) -> Result<Manifest, String> {
    if !entry.runs_here() {
        return Err(format!(
            "{} is built for version {} of the plugin interface, and this Lorewright has {}",
            entry.name,
            entry.api_version,
            manifest::API
        ));
    }
    let bytes = catalogue::download(entry, index_src)?;
    put(|made| {
        let from = made.join(".archive");
        catalogue::unpack(&bytes, &from)?;
        let m = pack::copy(&from, made)?;
        if m.id != entry.id || m.version != entry.version {
            return Err(format!(
                "the archive holds {} {}, not {} {}",
                m.id, m.version, entry.id, entry.version
            ));
        }
        Ok(m)
    })
}

/// Remove an installed package's files. [`reload`] follows.
pub fn uninstall(id: &str) -> Result<(), String> {
    read(id).ok_or(format!("no package '{id}' is installed"))?.ok();
    let dir = installed_dir().join(id);
    std::fs::remove_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))
}
