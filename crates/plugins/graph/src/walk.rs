//! Walking the link graph to find things: who refers to a note (and who refers to them), what lies
//! within a few steps of it, and the chains of links that join two notes.
//!
//! The panel and the CLI both use these, so what Claude reads from `lorewright refs` is what the
//! person sees in the Graph panel's References tab.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use lorewright_core::fm::list_items;
use lorewright_core::note::{folded, links, plain_links, shorten};
use lorewright_core::vault::{Target, Vault};

use crate::{BODY, Links};

/// A note linked from more than this many others joins everything to everything (the realm, a
/// continent): walks go round it unless asked to go through.
pub fn hub_size(v: &Vault) -> usize {
    (v.notes.len() / 8).max(40)
}

/// Which links a walk may follow.
#[derive(Clone, Debug, Default)]
pub struct Walk {
    /// Only these frontmatter fields (and `text` for links in the text, when `text` is on).
    pub fields: Option<BTreeSet<String>>,
    /// Follow links that are only in the text, not in a field.
    pub text: bool,
    /// Walk through notes wider than [`hub_size`].
    pub through_hubs: bool,
    /// Never walk through these notes.
    pub avoid: BTreeSet<usize>,
}

impl Walk {
    /// Every link, round the hubs.
    pub fn all() -> Self {
        Walk {
            text: true,
            ..Walk::default()
        }
    }

    /// May the walk step between `a` and `b` (either way)?
    pub fn step(&self, l: &Links, a: usize, b: usize) -> bool {
        l.linked_by(a, b, |f| {
            if f == BODY {
                self.text
                    && self
                        .fields
                        .as_ref()
                        .is_none_or(|w| w.contains("text") || w.contains("body"))
            } else {
                self.fields.as_ref().is_none_or(|w| w.contains(f))
            }
        })
    }

    /// May the walk go on from `i` (not a hub, not avoided)?
    fn through(&self, l: &Links, i: usize, wide: usize) -> bool {
        !self.avoid.contains(&i) && (self.through_hubs || l.width(i) <= wide)
    }
}

/// Find a note by name, `[[link]]` or alias, ignoring case.
pub fn find(v: &Vault, name: &str) -> Option<usize> {
    let t = links(name)
        .first()
        .cloned()
        .unwrap_or_else(|| name.trim().to_string());
    if let Some(Target::Note(i)) = v.resolve(&t) {
        return Some(i);
    }
    let want = folded(&t);
    v.notes.iter().position(|n| {
        n.field("aliases")
            .is_some_and(|a| list_items(a).iter().any(|x| folded(x.trim()) == want))
    })
}

/// One step of a chain, with the fields it goes through each way.
#[derive(Clone, Debug, PartialEq)]
pub struct Hop {
    pub from: usize,
    pub to: usize,
    /// Fields on `from` that link to `to` ([`BODY`] for the text).
    pub fwd: Vec<String>,
    /// Fields on `to` that link back to `from`.
    pub back: Vec<String>,
}

impl Hop {
    pub fn of(l: &Links, from: usize, to: usize) -> Hop {
        let get = |a: usize, b: usize| l.through(a, b).map(str::to_string).collect::<Vec<_>>();
        Hop {
            from,
            to,
            fwd: get(from, to),
            back: get(to, from),
        }
    }

    /// Only a mention in the text, no field either way.
    pub fn text_only(&self) -> bool {
        self.fwd.iter().chain(&self.back).all(|f| f == BODY)
    }

    /// `-province->`, `<-settlements-`, `-text->`: the way to write the step in a line.
    pub fn arrow(&self) -> String {
        let name = |fs: &[String]| {
            let typed: Vec<&str> = fs.iter().map(String::as_str).filter(|f| *f != BODY).collect();
            if typed.is_empty() {
                "text".to_string()
            } else {
                typed.join(",")
            }
        };
        let typed = |fs: &[String]| fs.iter().any(|f| f != BODY);
        // A field beats a mention; the forward side reads first when both have the same weight.
        if !self.fwd.is_empty() && (typed(&self.fwd) || !typed(&self.back)) {
            format!("-{}->", name(&self.fwd))
        } else {
            format!("<-{}-", name(&self.back))
        }
    }
}

/// A heading's words, without links and marks.
pub fn title(h: &lorewright_core::note::Heading) -> String {
    plain_links(&h.title()).replace("**", "").replace("__", "")
}

/// The sentence in `from`'s text that links to `to`, with the heading it sits under:
/// `History: …fled into the Aurora Forest…`.
pub fn quote(v: &Vault, from: usize, to: usize) -> Option<String> {
    let mut heading = String::new();
    let mut fence = false;
    let body = &v.notes[from].body;
    let mut heads = lorewright_core::note::headings(body).into_iter().peekable();
    let mut below = 0;
    for (k, line) in body.lines().enumerate() {
        let t = line.trim();
        if t.starts_with("```") {
            fence = !fence;
            continue;
        }
        if fence || t.starts_with("%%") {
            continue;
        }
        if let Some(h) = heads.next_if(|h| h.line <= k) {
            below = h.line + h.lines;
            heading = title(&h);
            if h.text.lines().any(|t| !hits(v, from, t, to).is_empty()) {
                return Some(format!("heading: {heading}"));
            }
        }
        if k < below {
            continue;
        }
        if let Some(&at) = hits(v, from, line, to).first() {
            let s = sentence(line, at);
            // Plain words: links as their text, no bold or code marks.
            let s = plain_links(&s)
                .replace("**", "")
                .replace("__", "")
                .replace('`', "");
            let s = s
                .trim()
                .trim_start_matches(['>', '-', '*', '|', ' '])
                .replace(" | ", " · ")
                .trim_end_matches(['|', ' '])
                .to_string();
            let s = shorten(&s, 220);
            return Some(if heading.is_empty() {
                s
            } else {
                format!("{heading}: {s}")
            });
        }
    }
    None
}

/// Byte offsets of the start of each link in `line` that leads to `to`.
fn hits(v: &Vault, from: usize, line: &str, to: usize) -> Vec<usize> {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(off) = line[i..].find("[[") {
        let at = i + off;
        let end = line[at..].find("]]").map(|e| at + e + 2).unwrap_or(line.len());
        if let Some(t) = links(&line[at..end]).first()
            && v.resolve_from(from, t) == Some(Target::Note(to))
        {
            out.push(at);
        }
        i = at + 2;
    }
    let md = lorewright_core::mdlink::md_links(line);
    out.extend(
        md.iter()
            .filter(|l| v.led_to(from, l) == Some(to))
            .map(|l| l.range.start),
    );
    out.sort_unstable();
    out
}

/// The sentence of `line` round byte `at`.
pub(crate) fn sentence(line: &str, at: usize) -> String {
    // A full stop (or ! ?) followed by a space, or at the end of the line, ends a sentence.
    let stop = |k: usize, c: char| {
        let after = k + c.len_utf8();
        (matches!(c, '.' | '!' | '?')
            && (after == line.len() || line[after..].starts_with(char::is_whitespace)))
        .then_some(after)
    };
    let start = line[..at]
        .char_indices()
        .rev()
        .find_map(|(k, c)| stop(k, c))
        .unwrap_or(0);
    let ends = if line[at..].starts_with("[[") { "]]" } else { ")" };
    let close = line[at..].find(ends).map_or(at, |e| at + e + ends.len());
    let end = line[close..]
        .char_indices()
        .find_map(|(k, c)| stop(close + k, c))
        .unwrap_or(line.len());
    line[start..end].trim().to_string()
}

/// A note that links to the one asked about.
#[derive(Clone, Debug)]
pub struct Ref {
    /// The other note: the one linking here ([`refs`]) or linked to ([`links_out`]).
    pub from: usize,
    /// The frontmatter fields it links through (none when only in the text).
    pub fields: Vec<String>,
    /// The sentence that mentions it, when it does in the text.
    pub quote: Option<String>,
}

/// Every note that links to `to`, field links first, each with its sentence when in the text.
pub fn refs(v: &Vault, l: &Links, to: usize) -> Vec<Ref> {
    let all = l.inc(to).map(|from| (from, l.through(from, to), (from, to)));
    listed(v, all)
}

/// Every note `from` links to, field links first, each with its sentence when in the text: what
/// the note says about each.
pub fn links_out(v: &Vault, l: &Links, from: usize) -> Vec<Ref> {
    let all = l.out(from).map(|to| (to, l.through(from, to), (from, to)));
    listed(v, all)
}

/// Each note with its fields, and the ends of the link that a sentence may be quoted for.
fn listed<'l>(
    v: &Vault,
    all: impl Iterator<Item = (usize, impl Iterator<Item = &'l str>, (usize, usize))>,
) -> Vec<Ref> {
    let mut out: Vec<Ref> = all
        .map(|(other, through, (from, to))| {
            let (text, fields): (Vec<&str>, Vec<&str>) = through.partition(|f| *f == BODY);
            Ref {
                from: other,
                fields: fields.into_iter().map(str::to_string).collect(),
                quote: if text.is_empty() { None } else { quote(v, from, to) },
            }
        })
        .collect();
    out.sort_by_cached_key(|r| {
        (
            r.fields.is_empty(),
            r.fields.first().cloned().unwrap_or_default(),
            crate::first_trait(v, r.from),
            v.notes[r.from].stem.to_lowercase(),
        )
    });
    out
}

/// A note reached by a walk, and how.
#[derive(Clone, Debug)]
pub struct Reach {
    pub i: usize,
    /// Steps from where the walk began.
    pub dist: usize,
    /// The note one step nearer that led here.
    pub via: usize,
    /// A hub or avoided note: reached, but not walked on from.
    pub stop: bool,
    /// Reached along frontmatter fields only, every step of the way. A note reached through a
    /// link in some note's text is a looser tie: "mentioned near", not "belongs to".
    pub by_fields: bool,
}

/// Reference chains: the notes that link to `to`, the notes that link to those, and so on, `depth`
/// deep. Each note once, at its nearest. Hubs are listed but not followed.
pub fn ref_chains(v: &Vault, l: &Links, to: usize, depth: usize, walk: &Walk) -> Vec<Reach> {
    spread(v, l, to, depth, walk, |x| l.inc(x).collect())
}

/// Everything within `depth` steps of `c`, either way along each link.
pub fn around(v: &Vault, l: &Links, c: usize, depth: usize, walk: &Walk) -> Vec<Reach> {
    spread(v, l, c, depth, walk, |x| l.near(x).collect())
}

fn spread(
    v: &Vault,
    l: &Links,
    c: usize,
    depth: usize,
    walk: &Walk,
    next: impl Fn(usize) -> Vec<usize>,
) -> Vec<Reach> {
    let wide = hub_size(v);
    let mut seen = BTreeSet::from([c]);
    let mut out: Vec<Reach> = Vec::new();
    // Level by level, so a note reachable at the same distance both ways is credited to the
    // field route rather than to whichever text link happened to be found first.
    let mut level: Vec<(usize, bool)> = vec![(c, true)];
    for d in 0..depth {
        let mut found: BTreeMap<usize, (usize, bool)> = BTreeMap::new();
        for &(x, strong) in &level {
            if x != c && !walk.through(l, x, wide) {
                continue;
            }
            for j in next(x) {
                if seen.contains(&j) || !walk.step(l, x, j) {
                    continue;
                }
                let by_fields = strong && l.typed(x, j);
                match found.get(&j) {
                    Some(&(_, true)) => {}
                    Some(_) if !by_fields => {}
                    _ => {
                        found.insert(j, (x, by_fields));
                    }
                }
            }
        }
        let mut step: Vec<(usize, usize, bool)> = found.into_iter().map(|(j, (x, f))| (j, x, f)).collect();
        step.sort_by_cached_key(|&(j, _, f)| (!f, crate::first_trait(v, j), v.notes[j].stem.to_lowercase()));
        level.clear();
        for (j, x, f) in step {
            seen.insert(j);
            out.push(Reach {
                i: j,
                dist: d + 1,
                via: x,
                stop: !walk.through(l, j, wide),
                by_fields: f,
            });
            level.push((j, f));
        }
        if level.is_empty() {
            break;
        }
    }
    out
}

/// Ways from `a` to `b`: the shortest chains first (those with the fewest text-only steps
/// leading), then, while fewer than `max`, longer chains that share no note with those found. No
/// chain is longer than `max_len` steps. Each chain is its notes, `a` first and `b` last.
pub fn chains(
    v: &Vault,
    l: &Links,
    a: usize,
    b: usize,
    walk: &Walk,
    max: usize,
    max_len: usize,
) -> Vec<Vec<usize>> {
    if a == b {
        return vec![vec![a]];
    }
    let wide = hub_size(v);
    let mut found: Vec<Vec<usize>> = Vec::new();
    let mut banned: BTreeSet<usize> = BTreeSet::new();
    let mut direct_used = false;
    while found.len() < max {
        // Breadth first from `a`, keeping every way into each note at its nearest.
        let mut dist: BTreeMap<usize, usize> = BTreeMap::from([(a, 0)]);
        let mut preds: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        let mut q = VecDeque::from([a]);
        while let Some(x) = q.pop_front() {
            let d = dist[&x];
            if x == b || d >= max_len {
                continue;
            }
            if x != a && (!walk.through(l, x, wide) || banned.contains(&x)) {
                continue;
            }
            for j in l.near(x) {
                if (direct_used && x == a && j == b) || !walk.step(l, x, j) {
                    continue;
                }
                match dist.get(&j) {
                    None => {
                        dist.insert(j, d + 1);
                        preds.entry(j).or_default().push(x);
                        q.push_back(j);
                    }
                    Some(&dj) if dj == d + 1 => preds.entry(j).or_default().push(x),
                    _ => {}
                }
            }
        }
        if !dist.contains_key(&b) {
            break;
        }
        // Every shortest chain, up to a few hundred, then the best of them.
        let mut paths: Vec<Vec<usize>> = Vec::new();
        let mut stack = vec![vec![b]];
        while let Some(p) = stack.pop() {
            if paths.len() >= 400 {
                break;
            }
            let last = *p.last().unwrap();
            if last == a {
                let mut p = p;
                p.reverse();
                paths.push(p);
                continue;
            }
            for &x in preds.get(&last).into_iter().flatten() {
                let mut q = p.clone();
                q.push(x);
                stack.push(q);
            }
        }
        let text_steps = |p: &Vec<usize>| {
            p.windows(2)
                .filter(|w| Hop::of(l, w[0], w[1]).text_only())
                .count()
        };
        paths.sort_by_cached_key(|p| {
            (
                text_steps(p),
                p.iter()
                    .map(|&i| v.notes[i].stem.to_lowercase())
                    .collect::<Vec<_>>(),
            )
        });
        let before = found.len();
        for p in paths {
            if found.len() >= max {
                break;
            }
            if !found.contains(&p) {
                found.push(p);
            }
        }
        if found.len() == before {
            break;
        }
        // Next round: other ways, through none of the notes used so far.
        for p in &found[before..] {
            if p.len() == 2 {
                direct_used = true;
            }
            banned.extend(p[1..p.len() - 1].iter().copied());
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vault(files: &[(&str, &str)]) -> (std::path::PathBuf, Vault) {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("lw-walk-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        for (name, text) in files {
            std::fs::write(root.join(format!("{name}.md")), text).unwrap();
        }
        let v = Vault::open(&root).unwrap();
        (root, v)
    }

    #[test]
    fn refs_quote_the_sentence() {
        let (root, v) = vault(&[
            (
                "Ash",
                "---\ncomponents: [settlement]\nprovince: \"[[Vale]]\"\n---\n",
            ),
            (
                "Bram",
                "---\ncomponents: [character]\n---\n## Youth\nBorn poor. He fled to [[Vale|the vale]] at nine. Later more.\n",
            ),
            ("Vale", "---\ncomponents: [region]\n---\n"),
        ]);
        let l = Links::of(&v);
        let ix = |n: &str| find(&v, n).unwrap();
        let r = refs(&v, &l, ix("vale"));
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].from, ix("Ash"));
        assert_eq!(r[0].fields, ["province"]);
        assert_eq!(r[1].quote.as_deref(), Some("Youth: He fled to the vale at nine."));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn around_credits_the_field_route_over_text() {
        // Centre names Aaa in its text and Keep in a field; both link Zed by field. Zed is two
        // steps out either way, and should be credited to the field route through Keep.
        let (root, v) = vault(&[
            (
                "Centre",
                "---\ncomponents: [faction]\nseats_of_power: \"[[Keep]]\"\n---\nSee [[Aaa]].\n",
            ),
            ("Aaa", "---\ncomponents: [essay]\nabout: \"[[Zed]]\"\n---\n"),
            ("Keep", "---\ncomponents: [settlement]\nruler: \"[[Zed]]\"\n---\n"),
            ("Zed", "---\ncomponents: [character]\n---\n"),
        ]);
        let l = Links::of(&v);
        let ix = |n: &str| find(&v, n).unwrap();
        let all = around(&v, &l, ix("Centre"), 2, &Walk::all());
        let zed = all.iter().find(|r| r.i == ix("Zed")).unwrap();
        assert_eq!((zed.dist, zed.via, zed.by_fields), (2, ix("Keep"), true));
        let aaa = all.iter().find(|r| r.i == ix("Aaa")).unwrap();
        assert!(!aaa.by_fields);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn chains_find_shortest_then_other_ways() {
        // A - B - D, A - C - D, A - E - F - D, and a hub H joined to all.
        let mut files = vec![
            (
                "A",
                "---\nally: \"[[B]]\"\nfriend: \"[[C]]\"\n---\nSee [[E]] and [[H]].",
            ),
            ("B", "---\nally: \"[[D]]\"\n---\n"),
            ("C", "---\n---\nKnows [[D]]."),
            ("E", "---\nnext: \"[[F]]\"\n---\n"),
            ("F", "---\nnext: \"[[D]]\"\n---\n"),
            ("D", "---\n---\n[[H]]"),
        ];
        let many: Vec<(String, String)> = (0..45)
            .map(|k| (format!("N{k}"), "---\n---\n[[H]]".to_string()))
            .collect();
        for (n, t) in &many {
            files.push((n, t));
        }
        files.push(("H", "---\n---\n"));
        let (root, v) = vault(&files);
        let l = Links::of(&v);
        let ix = |n: &str| find(&v, n).unwrap();
        let name = |p: &Vec<usize>| {
            p.iter()
                .map(|&i| v.notes[i].stem.clone())
                .collect::<Vec<_>>()
                .join(" ")
        };
        let got: Vec<String> = chains(&v, &l, ix("A"), ix("D"), &Walk::all(), 5, 6)
            .iter()
            .map(name)
            .collect();
        // Fields before text, the hub never walked through, then the longer way round.
        assert_eq!(got, ["A B D", "A C D", "A E F D"]);
        let typed = Walk {
            text: false,
            ..Walk::all()
        };
        let got: Vec<String> = chains(&v, &l, ix("A"), ix("D"), &typed, 5, 6)
            .iter()
            .map(name)
            .collect();
        assert_eq!(got, ["A B D"]);
        let hubs = Walk {
            through_hubs: true,
            ..Walk::all()
        };
        let got: Vec<String> = chains(&v, &l, ix("A"), ix("D"), &hubs, 5, 6)
            .iter()
            .map(name)
            .collect();
        assert!(got.contains(&"A H D".to_string()), "{got:?}");
        assert_eq!(Hop::of(&l, ix("A"), ix("B")).arrow(), "-ally->");
        assert_eq!(Hop::of(&l, ix("D"), ix("C")).arrow(), "<-text-");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn reference_chains_go_back_along_links() {
        let (root, v) = vault(&[
            ("T", "---\n---\n"),
            ("U", "---\nhome: \"[[T]]\"\n---\n"),
            ("W", "---\n---\nOf [[U]]."),
            ("X", "---\n---\n"),
        ]);
        let l = Links::of(&v);
        let ix = |n: &str| find(&v, n).unwrap();
        let r = ref_chains(&v, &l, ix("T"), 3, &Walk::all());
        let got: Vec<(String, usize)> = r.iter().map(|x| (v.notes[x.i].stem.clone(), x.dist)).collect();
        assert_eq!(got, [("U".to_string(), 1), ("W".to_string(), 2)]);
        let _ = std::fs::remove_dir_all(&root);
    }
}
