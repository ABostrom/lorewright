//! Name echo checks: a new name must not sound like one already in the vault.

/// Collapse spaces and capitalise the first letter.
pub(crate) fn tidy(name: &str) -> String {
    let s = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => s,
    }
}

pub(crate) fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        prev = cur;
    }
    prev[b.len()]
}

/// Too close to an existing name: the same, a small edit away, or the same start and end.
pub fn echoes(name: &str, existing: &[String]) -> bool {
    echoes_with(name, existing, true)
}

/// The same; with `first_words` off, only whole names are compared, so two people may share a given
/// name (Edmund Harrow, Edmund Sarratt) as long as the whole names stay apart.
pub fn echoes_with(name: &str, existing: &[String], first_words: bool) -> bool {
    let n = name.to_lowercase();
    let first = n.split_whitespace().next().unwrap_or("").to_string();
    let close = |a: &str, b: &str| -> bool {
        if a.is_empty() || b.is_empty() {
            return false;
        }
        if a == b {
            return true;
        }
        let la = a.chars().count();
        let lb = b.chars().count();
        let limit = if la.min(lb) <= 5 { 1 } else { 2 };
        if la.abs_diff(lb) <= limit && edit_distance(a, b) <= limit {
            return true;
        }
        let ca: Vec<char> = a.chars().collect();
        let cb: Vec<char> = b.chars().collect();
        // Alike at both ends. Where they start with the same whole word ("The Grey Stone", "The Quiet
        // Stone"), that says nothing about the rest; nor does a short first word that another name's
        // starts with ("The Siege of Theravia", "Theravia").
        let word = |x: &str| x.split_whitespace().next().unwrap_or_default().to_string();
        let (wa, wb) = (word(a), word(b));
        let starts_say = if wa == wb {
            !a.contains(' ')
        } else {
            wa.chars().count() > 3 && wb.chars().count() > 3
        };
        la >= 6 && lb >= 6 && ca[..3] == cb[..3] && ca[la - 3..] == cb[lb - 3..] && starts_say
    };
    existing.iter().any(|e| {
        let efirst = e.split_whitespace().next().unwrap_or("");
        close(&n, e)
            || (first_words
                && first.chars().count() >= 4
                && efirst.chars().count() >= 4
                && close(&first, efirst))
    })
}
