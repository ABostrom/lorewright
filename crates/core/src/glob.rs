//! Path globs, as `.gitignore` has them: `*` within a folder, `**` across folders, `?` one character.
//! For plugins whose notes name files, as a code wiki's `covers:` does.

/// Whether `path` matches `pattern`.
pub fn matches(pattern: &str, path: &str) -> bool {
    fn go(p: &[u8], s: &[u8]) -> bool {
        if p.is_empty() {
            return s.is_empty();
        }
        if p.starts_with(b"**/") {
            // No folder, or any number of whole ones.
            let mut deeper = s.iter().enumerate().filter(|&(_, &c)| c == b'/');
            return go(&p[3..], s) || deeper.any(|(i, _)| go(&p[3..], &s[i + 1..]));
        }
        if p.starts_with(b"**") {
            return (0..=s.len()).any(|i| go(&p[2..], &s[i..]));
        }
        match p[0] {
            b'*' => (0..=s.len())
                .take_while(|&i| i == 0 || s[i - 1] != b'/')
                .any(|i| go(&p[1..], &s[i..])),
            b'?' => !s.is_empty() && s[0] != b'/' && go(&p[1..], &s[1..]),
            c => !s.is_empty() && s[0] == c && go(&p[1..], &s[1..]),
        }
    }
    go(pattern.as_bytes(), path.as_bytes())
}

/// The folder a pattern can only match inside: `Source/Ball/**` gives `Source/Ball`. A pattern with
/// nothing to fill in is its own.
pub fn base(pattern: &str) -> &str {
    match pattern.find(['*', '?']) {
        None => pattern,
        Some(at) => pattern[..at].rfind('/').map_or("", |slash| &pattern[..slash]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn globs() {
        assert!(matches("A/**", "A/b/c.h"));
        assert!(matches("A/*/X.*", "A/Public/X.h"));
        assert!(!matches("A/*/X.*", "A/Public/Deep/X.h"));
        assert!(matches("A/**/X.h", "A/X.h") && matches("A/**/X.h", "A/b/c/X.h"));
        assert!(!matches("A/**/X.h", "A/bX.h"));
        assert!(!matches("Tags/*.ini", "Tags/Sub/Ball.ini"));
        assert!(matches("a?c", "abc") && !matches("a?c", "a/c"));
        assert_eq!(base("Source/Ball/**"), "Source/Ball");
        assert_eq!(base("Source/*/X.*"), "Source");
        assert_eq!(base("Config/Tags.ini"), "Config/Tags.ini");
        assert_eq!(base("*.md"), "");
    }
}
