//! Updates from GitHub releases (Velopack). Only an installed copy updates itself; a copy run from
//! an unzipped folder just runs. Checks once at start, downloads in the background, and the top bar
//! offers "Restart to update" when one is ready.
//!
//! Two channels: "latest" takes every build from main (published as pre-releases), "stable" only
//! tagged releases. The setting lives in the app's config.

use velopack::sources::GithubSource;
use velopack::{UpdateCheck, UpdateManager};

/// Where releases are published: the public releases-only repo first (no token needed), then the
/// code repo itself (needs a token while it is private).
const RELEASES: &str = "https://github.com/ABostrom/lorewright-releases";
const REPO: &str = "https://github.com/ABostrom/lorewright";

fn manager_for(url: &str, token: Option<String>) -> Option<UpdateManager> {
    let prerelease = crate::config::channel() == crate::config::Channel::Latest;
    UpdateManager::new(GithubSource::new(url, token, prerelease), None, None).ok()
}

fn manager() -> Option<UpdateManager> {
    manager_for(RELEASES, None)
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

/// Blocking: check and download. Returns the new version once it's ready to apply.
pub fn fetch() -> Option<String> {
    let um = manager()?;
    let (um, check) = match um.check_for_updates() {
        Ok(c) => (um, Ok(c)),
        Err(e) => {
            log::info!("releases repo not reachable ({e}); trying the code repo");
            let um = manager_for(REPO, token())?;
            let c = um.check_for_updates();
            (um, c)
        }
    };
    match check {
        Ok(UpdateCheck::UpdateAvailable(info)) => match um.download_updates(&info, None) {
            Ok(()) => Some(info.TargetFullRelease.Version.clone()),
            Err(e) => {
                log::warn!("update download failed: {e}");
                None
            }
        },
        Ok(_) => None,
        Err(e) => {
            log::info!("no update check: {e}");
            None
        }
    }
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
