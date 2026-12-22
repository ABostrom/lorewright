//! Updates from GitHub releases (Velopack). Only an installed copy updates itself; a copy run from
//! an unzipped folder just runs. On Linux an AppImage is an installed copy, and replaces its own file. Checks at start and every few hours after (or when asked), downloads
//! in the background, and the top bar offers "Restart to update" when one is ready. Each check shows
//! in the bottom bar's tasks, with how it went.
//!
//! Two channels: "latest" takes every build from main (published as pre-releases), "stable" only
//! tagged releases. The setting lives in the app's config.

use std::sync::Arc;
use std::sync::atomic::{AtomicI16, Ordering};

use velopack::sources::{GithubSource, HttpSource};
use velopack::{Error, UpdateCheck, UpdateInfo, UpdateManager};

/// Where releases are published: the code repo itself, which is public. Copies from before the
/// move asked `lorewright-releases`; it stays as a read-only fallback, so a copy can still update
/// if GitHub answers for one and not the other.
const REPO: &str = "https://github.com/ABostrom/lorewright";
const OLD_RELEASES: &str = "https://github.com/ABostrom/lorewright-releases";

fn manager_for(url: &str) -> Result<UpdateManager, Error> {
    match crate::config::channel() {
        crate::config::Channel::Latest => UpdateManager::new(GithubSource::new(url, None, true), None, None),
        // GithubSource only looks among the ten newest releases, which are soon all pre-releases.
        // GitHub keeps this address on the newest tagged one.
        crate::config::Channel::Stable => UpdateManager::new(
            HttpSource::new(format!("{url}/releases/latest/download")),
            None,
            None,
        ),
    }
}

fn manager() -> Option<UpdateManager> {
    manager_for(REPO).ok()
}

/// What a check found.
pub enum Check {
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
