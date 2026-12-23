//! Updates from GitHub releases (Velopack). Only an installed copy updates itself; a copy run from
//! an unzipped folder just runs. On Linux an AppImage is an installed copy, and replaces its own file. Checks at start and every few hours after (or when asked), downloads
//! in the background, and the top bar offers "Restart to update" when one is ready. Each check shows
//! in the bottom bar's tasks, with how it went.
//!
//! Two channels: "latest" takes every build from main (published as pre-releases), "stable" only
//! tagged releases. The setting lives in the app's config.
//!
//! A copy from the Microsoft Store is the Store's to update, and never asks GitHub.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicI16, Ordering};

use velopack::locator::VelopackLocatorConfig;
use velopack::sources::{GithubSource, HttpSource};
use velopack::{Error, UpdateCheck, UpdateInfo, UpdateManager};

/// Where releases are published: the code repo itself, which is public. Copies from before the
/// move asked `lorewright-releases`; it stays as a read-only fallback, so a copy can still update
/// if GitHub answers for one and not the other.
const REPO: &str = "https://github.com/ABostrom/lorewright";
const OLD_RELEASES: &str = "https://github.com/ABostrom/lorewright-releases";

/// Where this copy keeps its updates, if not where Velopack does by itself.
///
/// On Linux that is a folder in `/var/tmp`, which anyone with an account on the computer can make
/// first and put an "update" in, so it is one in the user's own cache instead.
#[cfg(target_os = "linux")]
fn place() -> Option<VelopackLocatorConfig> {
    use velopack::locator::{LocationContext, auto_locate_app_manifest};
    let at = auto_locate_app_manifest(LocationContext::FromCurrentExe).ok()?;
    let bin = at.get_current_bin_dir();
    Some(VelopackLocatorConfig {
        RootAppDir: at.get_appimage_path(),
        UpdateExePath: at.get_update_path(),
        PackagesDir: dirs::cache_dir()?.join("lorewright").join("updates"),
        ManifestPath: bin.join("sq.version"),
        CurrentBinaryDir: bin,
        IsPortable: true,
    })
}

#[cfg(not(target_os = "linux"))]
fn place() -> Option<VelopackLocatorConfig> {
    None
}

/// Whether `exe` is from the zip, which has an empty `.portable` beside the folder the program is in.
/// Velopack would update such a copy too, but whoever unzips one has chosen its version and its place,
/// and the manual and PRIVACY.md say that it asks nobody.
fn unzipped(exe: &Path) -> bool {
    exe.ancestors()
        .skip(1)
        .take(2)
        .any(|dir| dir.join(".portable").is_file())
}

fn is_unzipped() -> bool {
    std::env::current_exe().is_ok_and(|exe| unzipped(&exe))
}

/// Must run before anything else: Velopack's install and update hooks call the program and expect it
/// to exit quickly, and an update already downloaded is applied.
pub fn start() {
    if is_unzipped() {
        return;
    }
    let mut app = velopack::VelopackApp::build();
    if let Some(at) = place() {
        app = app.set_locator(at);
    }
    app.run();
}

fn manager_for(url: &str) -> Result<UpdateManager, Error> {
    match crate::config::channel() {
        crate::config::Channel::Latest => {
            UpdateManager::new(GithubSource::new(url, None, true), None, place())
        }
        // GithubSource only looks among the ten newest releases, which are soon all pre-releases.
        // GitHub keeps this address on the newest tagged one.
        crate::config::Channel::Stable => UpdateManager::new(
            HttpSource::new(format!("{url}/releases/latest/download")),
            None,
            place(),
        ),
    }
}

fn manager() -> Option<UpdateManager> {
    manager_for(REPO).ok()
}

/// Whether this copy came from the Microsoft Store: it runs as an installed package.
#[cfg(windows)]
pub fn from_store() -> bool {
    use windows_sys::Win32::Foundation::APPMODEL_ERROR_NO_PACKAGE;
    use windows_sys::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
    let mut len = 0;
    // SAFETY: with a length of 0 it only says how long the name is, and writes no name.
    let r = unsafe { GetCurrentPackageFullName(&mut len, std::ptr::null_mut()) };
    r != APPMODEL_ERROR_NO_PACKAGE
}

#[cfg(not(windows))]
pub fn from_store() -> bool {
    false
}

/// What a check found.
pub enum Check {
    /// From the Microsoft Store, which updates it.
    Store,
    /// Run from an unzipped folder: nothing to update.
    NotInstalled,
    /// This version is the newest on its channel.
    UpToDate(String),
    /// A newer one, ready to download.
    Available(Box<UpdateManager>, Box<UpdateInfo>),
    /// GitHub couldn't be asked.
    Failed(String),
}

/// Blocking: ask GitHub whether there's a newer version.
pub fn check() -> Check {
    if from_store() {
        return Check::Store;
    }
    if is_unzipped() {
        return Check::NotInstalled;
    }
    let um = match manager_for(REPO) {
        Ok(um) => um,
        Err(Error::NotInstalled(_)) => return Check::NotInstalled,
        Err(e) => return Check::Failed(e.to_string()),
    };
    let current = um.get_current_version_as_string();
    let (um, check) = match um.check_for_updates() {
        Ok(c) => (um, Ok(c)),
        Err(e) => {
            log::info!("releases not reachable ({e}); trying the old releases repo");
            match manager_for(OLD_RELEASES) {
                Ok(um) => {
                    let c = um.check_for_updates();
                    (um, c)
                }
                Err(_) => return Check::Failed(e.to_string()),
            }
        }
    };
    match check {
        Ok(UpdateCheck::UpdateAvailable(info)) => Check::Available(Box::new(um), info),
        Ok(_) => Check::UpToDate(current),
        Err(e) => {
            log::info!("no update check: {e}");
            Check::Failed(e.to_string())
        }
    }
}

/// Blocking: download a found update, keeping `percent` (0 to 100) up to date as it goes.
/// Returns the new version once it's ready to apply.
pub fn download(um: &UpdateManager, info: &UpdateInfo, percent: Arc<AtomicI16>) -> Result<String, String> {
    let (tx, rx) = std::sync::mpsc::channel::<i16>();
    let watch = std::thread::spawn(move || {
        for p in rx {
            percent.store(p, Ordering::Relaxed);
        }
    });
    let r = um.download_updates(info, Some(tx));
    let _ = watch.join();
    match r {
        Ok(()) => Ok(info.TargetFullRelease.Version.clone()),
        Err(e) => {
            log::warn!("update download failed: {e}");
            Err(e.to_string())
        }
    }
}

/// The version a found update would bring.
pub fn version_of(info: &UpdateInfo) -> String {
    info.TargetFullRelease.Version.clone()
}

/// Apply the downloaded update and restart into it.
pub fn restart() {
    let Some(um) = manager() else { return };
    if let Some(asset) = um.get_update_pending_restart()
        && let Err(e) = um.apply_updates_and_restart(asset)
    {
        log::warn!("couldn't apply the update: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_from_the_zip_is_left_as_it_is() {
        let root = std::env::temp_dir().join(format!("lw-unzipped-{}", std::process::id()));
        let exe = root.join("current").join("Lorewright.exe");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        // An installed copy has the same folders without the mark.
        assert!(!unzipped(&exe));
        std::fs::write(root.join(".portable"), "").unwrap();
        assert!(unzipped(&exe));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
