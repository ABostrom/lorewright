//! Updates from GitHub releases (Velopack). Only an installed copy updates itself; a copy run from
//! an unzipped folder just runs. Checks once at start, downloads in the background, and the top bar
//! offers "Restart to update" when one is ready.

use velopack::sources::GithubSource;
use velopack::{UpdateCheck, UpdateManager};

const REPO: &str = "https://github.com/ABostrom/lorewright";

fn manager() -> Option<UpdateManager> {
    // A token lets a private repo's releases be read; public releases need none.
    let token = std::env::var("LOREWRIGHT_GITHUB_TOKEN").ok();
    UpdateManager::new(GithubSource::new(REPO, token, true), None, None).ok()
}

/// Blocking: check and download. Returns the new version once it's ready to apply.
pub fn fetch() -> Option<String> {
    let um = manager()?;
    match um.check_for_updates() {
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
