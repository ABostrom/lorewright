//! What is GitHub's own, kept apart from the plain git in [`crate::git`] and [`crate::sync`]:
//! knowing a GitHub address, and the `github` remote the panel sets up from a pasted one. Any
//! other host works through plain git: name its remote in `.lorewright/sync.toml` (`remote = "x"`)
//! or make it the branch's upstream.

use std::path::Path;

/// The remote the panel makes from a pasted GitHub address.
pub const REMOTE: &str = "github";

/// Whether a remote's address is on GitHub.
pub fn is_github(url: &str) -> bool {
    url.contains("github.com")
}

/// Among a repository's remotes, the GitHub one: the one called `github`, else one whose address
/// is on GitHub.
pub fn pick(remotes: &[(String, String)]) -> Option<&(String, String)> {
    remotes
        .iter()
        .find(|(n, _)| n == REMOTE)
        .or_else(|| remotes.iter().find(|(_, u)| is_github(u)))
}

/// Add (or repoint) the `github` remote, so publishing goes there.
pub fn connect(root: &Path, url: &str) -> Result<(), String> {
    crate::git::set_remote(root, REMOTE, url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_github_remote() {
        let r = |n: &str, u: &str| (n.to_string(), u.to_string());
        let list = vec![
            r("origin", "/home/me/engine"),
            r("mine", "https://github.com/me/lore.git"),
        ];
        assert_eq!(pick(&list).map(|x| x.0.as_str()), Some("mine"));
        let list = vec![r("origin", "https://gitlab.com/me/lore.git")];
        assert_eq!(pick(&list), None);
    }
}
