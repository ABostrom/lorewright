//! Updates from GitHub releases (Velopack). Only an installed copy updates itself; a copy run from
//! an unzipped folder just runs. Checks at start and every few hours after (or when asked), downloads
//! in the background, and the top bar offers "Restart to update" when one is ready. Each check shows
//! in the bottom bar's tasks, with how it went.
//!
//! Two channels: "latest" takes every build from main (published as pre-releases), "stable" only
//! tagged releases. The setting lives in the app's config.

use std::sync::Arc;
use std::sync::atomic::{AtomicI16, Ordering};

use velopack::sources::GithubSource;
use velopack::{Error, UpdateCheck, UpdateInfo, UpdateManager};

/// Where releases are published: the public releases-only repo first (no token needed), then the
/// code repo itself (needs a token while it is private).
const RELEASES: &str = "https://github.com/ABostrom/lorewright-releases";
const REPO: &str = "https://github.com/ABostrom/lorewright";

fn manager_for(url: &str, token: Option<String>) -> Result<UpdateManager, Error> {
    let prerelease = crate::config::channel() == crate::config::Channel::Latest;
    UpdateManager::new(GithubSource::new(url, token, prerelease), None, None)
}

fn manager() -> Option<UpdateManager> {
    manager_for(RELEASES, None).ok()
}

/// A token lets a private repo's releases be read; public releases need none. Uses
/// `LOREWRIGHT_GITHUB_TOKEN` if set, otherwise borrows the GitHub CLI's login (`gh auth token`)
/// when `gh` is installed and signed in.
fn token() -> Option<String> {
    if let Ok(t) = std::env::var("LOREWRIGHT_GITHUB_TOKEN")
        && !t.trim().is_empty()
    {
        return Some(t.trim().to_string());
    }
    let mut cmd = std::process::Command::new("gh");
    cmd.args(["auth", "token", "--hostname", "github.com"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flash
    }
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let t = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (!t.is_empty()).then_some(t)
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
    let um = match manager_for(RELEASES, None) {
        Ok(um) => um,
        Err(Error::NotInstalled(_)) => return Check::NotInstalled,
        Err(e) => return Check::Failed(e.to_string()),
    };
    let current = um.get_current_version_as_string();
    let (um, check) = match um.check_for_updates() {
        Ok(c) => (um, Ok(c)),
        Err(e) => {
            log::info!("releases repo not reachable ({e}); trying the code repo");
            match manager_for(REPO, token()) {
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
