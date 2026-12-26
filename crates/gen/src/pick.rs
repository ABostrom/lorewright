//! Small helpers the pickers share: switch-case matching, number tests, weights, ordering.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;
use toml::Value as T;

use crate::*;

pub(crate) fn title_case(s: &str) -> String {
    s.split_whitespace()
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Pickers in an order where each comes after the fields it reads (`{age}`, `on = "{profession}"`),
/// otherwise as written. A loop is left as it is.
pub(crate) fn in_order(pickers: Vec<(String, T)>) -> Vec<(String, T)> {
    // `{age}`, `{age:last}`, `{origin.continent}`: the field each reads first.
    let re = Regex::new(r"\{([A-Za-z_][A-Za-z0-9_]*)[.:}]").unwrap();
    let names: BTreeSet<String> = pickers.iter().map(|(k, _)| k.clone()).collect();
    let deps: Vec<BTreeSet<String>> = pickers
        .iter()
        .map(|(k, v)| {
            re.captures_iter(&v.to_string())
                .map(|c| c[1].to_string())
                .filter(|n| n != k && names.contains(n))
                .collect()
        })
        .collect();
    let mut done: BTreeSet<String> = BTreeSet::new();
    let mut out = Vec::new();
    let mut left: Vec<usize> = (0..pickers.len()).collect();
    while !left.is_empty() {
        let ready = left
            .iter()
            .position(|&i| deps[i].iter().all(|d| done.contains(d)))
            .unwrap_or(0);
        let i = left.remove(ready);
        done.insert(pickers[i].0.clone());
        out.push(pickers[i].clone());
    }
    out
}

/// The case a value picks: an exact match (`"miner"`, or one of `"smith|mason"`, case ignored), then
/// a number test (`">60"`, `"<16"`, `"20-30"`, `">20 <30"`, commas for any of), then `_`.
pub(crate) fn pick_case<'c>(cases: &'c toml::Table, vals: &[String]) -> Option<&'c T> {
    let norm = |s: &str| s.trim().to_lowercase();
    for (k, v) in cases {
        if k == "_" || is_number_test(k) {
            continue;
        }
        if k.split('|')
            .any(|alt| vals.iter().any(|x| glob(&norm(alt), &norm(x))))
        {
            return Some(v);
        }
    }
    for (k, v) in cases {
        if k != "_" && is_number_test(k) && vals.iter().any(|x| number_matches(k, x)) {
            return Some(v);
        }
    }
    cases.get("_")
}

/// `*` matches any run of characters; without one, the whole value must match.
pub(crate) fn glob(pat: &str, v: &str) -> bool {
    if !pat.contains('*') {
        return pat == v;
    }
    let re = format!(
        "^{}$",
        pat.split('*').map(regex::escape).collect::<Vec<_>>().join(".*")
    );
    Regex::new(&re).is_ok_and(|r| r.is_match(v))
}

pub(crate) fn is_number_test(k: &str) -> bool {
    let k = k.trim();
    k.starts_with('<')
        || k.starts_with('>')
        || Regex::new(r"^-?\d+(\.\d+)?\s*-\s*-?\d+(\.\d+)?$")
            .unwrap()
            .is_match(k)
}

/// `>60`, `>=60`, `<16`, `20-30`, `>20 <30`; commas mean any of.
pub fn number_matches(test: &str, value: &str) -> bool {
    let Ok(x) = value.trim().parse::<f64>() else {
        return false;
    };
    test.split(',').any(|alt| {
        let alt = alt.trim();
        if alt.is_empty() {
            return false;
        }
        if let Some((a, b)) = alt
            .split_once('-')
            .filter(|(a, _)| !a.trim().is_empty() && !a.contains(['<', '>']))
            && let (Ok(a), Ok(b)) = (a.trim().parse::<f64>(), b.trim().parse::<f64>())
        {
            return x >= a && x <= b;
        }
        alt.split_whitespace().all(|t| {
            let (op, n) = if let Some(n) = t.strip_prefix(">=") {
                (">=", n)
            } else if let Some(n) = t.strip_prefix("<=") {
                ("<=", n)
            } else if let Some(n) = t.strip_prefix('>') {
                (">", n)
            } else if let Some(n) = t.strip_prefix('<') {
                ("<", n)
            } else {
                ("=", t)
            };
            let Ok(n) = n.trim().parse::<f64>() else {
                return false;
            };
            match op {
                ">=" => x >= n,
                "<=" => x <= n,
                ">" => x > n,
                "<" => x < n,
                _ => x == n,
            }
        })
    })
}

/// Whole-number sums: `"52 - 16"`, `"3 + 4 * 2"`, with `min(a, b)` / `max(a, b)` terms whose
/// blank arguments are skipped (`"min(40, ) - 16"` is 24: a missing spouse's age doesn't count).
/// Times and divide go before plus and minus, and a division drops what is left over. Anything else is
/// `None`.
pub fn eval_int(s: &str) -> Option<i64> {
    let mut s = s.replace(' ', "");
    let call = Regex::new(r"(min|max)\(([^()]*)\)").unwrap();
    while let Some(c) = call.captures(&s) {
        let args: Vec<i64> = c[2]
            .split(',')
            .filter(|a| !a.is_empty())
            .map(eval_int)
            .collect::<Option<Vec<i64>>>()?;
        let v = if &c[1] == "min" {
            args.iter().min()
        } else {
            args.iter().max()
        }?;
        let whole = c.get(0)?.range();
        s.replace_range(whole, &v.to_string());
    }
    // A number (with the sign it may start with, or have after `*`), then a sign and a number at a time.
    let step = Regex::new(r"^([-+*/]?)(-?\d+)").unwrap();
    let (mut total, mut term) = (0i64, None::<i64>);
    let mut rest = s.as_str();
    while !rest.is_empty() {
        let c = step.captures(rest)?;
        let n: i64 = c[2].parse().ok()?;
        term = Some(match (&c[1], term) {
            ("", None) => n,
            ("-", None) => n.checked_neg()?,
            ("+", Some(t)) => {
                total = total.checked_add(t)?;
                n
            }
            ("-", Some(t)) => {
                total = total.checked_add(t)?;
                n.checked_neg()?
            }
            ("*", Some(t)) => t.checked_mul(n)?,
            ("/", Some(t)) => t.checked_div(n)?,
            _ => return None,
        });
        rest = &rest[c[0].len()..];
    }
    total.checked_add(term?)
}

pub(crate) fn num(v: &T) -> Option<f64> {
    v.as_float().or_else(|| v.as_integer().map(|i| i as f64))
}

/// `n = 2` or `n = [2, 4]` (inclusive). Default 1.
pub(crate) fn count(v: Option<&T>, rng: &mut Rng) -> usize {
    match v {
        Some(T::Integer(i)) => (*i).max(0) as usize,
        Some(T::Array(a)) if a.len() == 2 => {
            let lo = a[0].as_integer().unwrap_or(1).max(0) as usize;
            let hi = a[1].as_integer().unwrap_or(lo as i64).max(lo as i64) as usize;
            lo + rng.below(hi - lo + 1)
        }
        _ => 1,
    }
}

/// Options from a list (`["a", "b"]`, each weight 1) or a table of weights (`{ a = 3, b = 1 }`).
pub(crate) fn weights_of(t: &T) -> Vec<(String, f64)> {
    match t {
        T::Array(a) => a
            .iter()
            .filter_map(|v| v.as_str().map(|s| (s.to_string(), 1.0)))
            .collect(),
        T::Table(m) => m
            .iter()
            .map(|(k, v)| (k.clone(), num(v).unwrap_or(1.0)))
            .collect(),
        T::String(s) => vec![(s.clone(), 1.0)],
        _ => vec![],
    }
}

/// A number an entry leaves to the dice: `{8-12}`, with `*` where the picker's `times` counts
/// (`{8-12*} sp`). No field starts with a digit, so none is taken for one.
static ROLL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\{\s*(\d{1,9})\s*(?:-\s*(\d{1,9})\s*)?(\*)?\s*\}").unwrap());

/// An entry with its numbers rolled. Nothing is drawn for an entry without any.
pub(crate) fn rolled(entry: &str, times: f64, rng: &mut Rng) -> String {
    let one = |c: &regex::Captures| {
        let end = |i: usize| c.get(i).and_then(|m| m.as_str().parse::<i64>().ok());
        let a = end(1).unwrap_or_default();
        let b = end(2).unwrap_or(a);
        let (lo, hi) = (a.min(b), a.max(b));
        let n = lo + rng.below((hi - lo + 1) as usize) as i64;
        match c.get(3) {
            // Something that costs anything never comes to nothing.
            Some(_) => ((n as f64 * times).round() as i64).max(n.min(1)).to_string(),
            None => n.to_string(),
        }
    };
    ROLL.replace_all(entry, one).into_owned()
}

/// An entry as a list shows it, before anything is rolled: `{8-12*} sp` is `8-12 sp`.
pub(crate) fn unrolled(entry: &str) -> String {
    let range = |c: &regex::Captures| match c.get(2) {
        Some(hi) => format!("{}-{}", &c[1], hi.as_str()),
        None => c[1].to_string(),
    };
    ROLL.replace_all(entry, range).into_owned()
}

/// Whether `value` is this entry with its numbers rolled. `fill` fills the placeholders between them.
pub(crate) fn rolled_from(entry: &str, value: &str, fill: impl Fn(&str) -> String) -> bool {
    let between: Vec<String> = ROLL.split(entry).map(|part| regex::escape(&fill(part))).collect();
    Regex::new(&format!("^{}$", between.join(r"\d+"))).is_ok_and(|r| r.is_match(value))
}

pub(crate) fn has_roll(entry: &str) -> bool {
    ROLL.is_match(entry)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_in_an_entry() {
        let mut rng = Rng::new(1);
        for _ in 0..50 {
            let got = rolled("arrows, {20} for {8-12} sp", 9.0, &mut rng);
            let price: i64 = got["arrows, 20 for ".len()..got.len() - 3].parse().unwrap();
            assert!((8..=12).contains(&price), "{got}");
        }
        assert_eq!(rolled("{10*} gp, {3} left", 1.5, &mut rng), "15 gp, 3 left");
        assert_eq!(rolled("{1*} cp", 0.2, &mut rng), "1 cp");
        assert_eq!(rolled("{0*} cp", 3.0, &mut rng), "0 cp");
        assert_eq!(rolled("{ 7 - 7 } of {it}", 1.0, &mut rng), "7 of {it}");
        let before = rng.clone().next_u64();
        rolled("like {its.owner}", 1.0, &mut rng);
        assert_eq!(rng.next_u64(), before, "an entry without numbers draws none");
        assert_eq!(unrolled("a {2-4} lb bag, {8*} sp"), "a 2-4 lb bag, 8 sp");
        let same = |s: &str| s.to_string();
        assert!(rolled_from("nails (box), {2-4*} sp", "nails (box), 17 sp", same));
        assert!(!rolled_from("nails (box), {2-4*} sp", "nails (box), dear", same));
    }

    #[test]
    fn sums_with_min_and_max() {
        assert_eq!(eval_int("52 - 16"), Some(36));
        assert_eq!(eval_int("min(40, 30) - 16"), Some(14));
        assert_eq!(eval_int("min(40, ) - 16"), Some(24));
        assert_eq!(eval_int("max(2, min(9, 5))"), Some(5));
        assert_eq!(eval_int("min()"), None);
        assert_eq!(eval_int("-5 + 2"), Some(-3));
        assert_eq!(eval_int("3-4"), Some(-1));
        assert_eq!(eval_int("5 - -2"), Some(7));
        assert_eq!(eval_int("100 + 750 * 4 / 7 - 1"), Some(527));
        assert_eq!(eval_int("min(8, 900 / 200) * 2"), Some(8));
        for not in ["", "3 +", "* 3", "4 / 0", "9999999999999 * 9999999999999", "two"] {
            assert_eq!(eval_int(not), None, "{not}");
        }
    }
}
