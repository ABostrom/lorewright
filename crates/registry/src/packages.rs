//! Plugins as packages: Lorewright's own, found beside the program, and the ones the user installed.
//!
//! An installed one is kept for everyone on this computer, beside the extensions:
//! `<data folder>/Lorewright/extensions/packages/<id>/`, with its `plugin.toml` and `plugin.wasm`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

use lorewright_plugin::Plugin;
use lorewright_plugin_host::{Manifest, Package, pack};

/// Where Lorewright's own plugins are as packages: `$LOREWRIGHT_PACKAGES`, or `packages` beside the
/// program.
fn bundled_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("LOREWRIGHT_PACKAGES") {
        return (!dir.is_empty()).then(|| dir.into());
    }
    let dir = std::env::current_exe().ok()?.with_file_name("packages");
    dir.is_dir().then_some(dir)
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

/// Built-in plugins with no package that aren't Lorewright's own work either: the panels of the old
/// extensions, which go when those do, and the gallery for people drawing panels.
const NOT_PACKED: [&str; 2] = ["ext-panels", "widget-gallery"];

/// Where the packages the user installs are kept.
pub fn installed_dir() -> PathBuf {
    lorewright_extension_host::extensions_dir().join("packages")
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

/// Whether a folder holds a package, or the crate of one.
pub fn is_package(dir: &Path) -> bool {
    !dir.join("extension.toml").is_file()
        && (dir.join("plugin.wasm").is_file() || dir.join("Cargo.toml").is_file())
}

/// Install the package in `dir`, building it first if it is a crate. It is asked what it is, so one
/// that this Lorewright can't run is refused here and not at its first use. [`reload`] follows.
pub fn install(dir: &Path) -> Result<Manifest, String> {
    let to = installed_dir();
    std::fs::create_dir_all(&to).map_err(|e| format!("{}: {e}", to.display()))?;
    // Made beside the others first, since its name isn't known until it is made.
    let made = tempfile::Builder::new()
        .prefix(".new-")
        .tempdir_in(&to)
        .map_err(|e| format!("{}: {e}", to.display()))?;
    let wasm = dir.join("plugin.wasm");
    let m = if wasm.is_file() {
        pack::package(&wasm, made.path())?
    } else {
        let mut all = pack::build(dir, made.path())?;
        match all.len() {
            1 => all.remove(0),
            n => return Err(format!("{} holds {n} plugins: pick one of them", dir.display())),
        }
    };
    if crate::bundled().iter().any(|p| p.info().id == m.id) {
        return Err(format!("'{}' is the name of a plugin of Lorewright's own", m.id));
    }
    if lorewright_extension_host::all()
        .iter()
        .any(|e| e.info().id == m.id)
    {
        return Err(format!("an extension named '{}' is installed already", m.id));
    }
    let (from, to) = (made.path().join(&m.id), to.join(&m.id));
    if to.exists() {
        std::fs::remove_dir_all(&to).map_err(|e| format!("{}: {e}", to.display()))?;
    }
    std::fs::rename(&from, &to).map_err(|e| format!("{}: {e}", to.display()))?;
    Ok(m)
}

/// Remove an installed package's files. [`reload`] follows.
pub fn uninstall(id: &str) -> Result<(), String> {
    let found = installed().into_iter().find(|p| p.manifest.id == id);
    let dir = &found.ok_or(format!("no package '{id}' is installed"))?.dir;
    std::fs::remove_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))
}
