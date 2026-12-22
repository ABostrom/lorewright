//! Spell checking of what is typed in a note. The words come from a Hunspell dictionary (British and
//! American English come with the app); the names of the vault's notes, and the words the user adds,
//! count as known. The editor does the underlining and the right-click menu.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, LazyLock};
use std::time::SystemTime;

use gpui_kit::component::input::SpellChecker;
use gpui_kit::{App, AppContext as _, BorrowAppContext as _, Entity, Global, SharedString, WeakEntity};
use lorewright_core::Vault;
use regex::Regex;
use spellbook::Dictionary;

use crate::state::{Lore, LoreEvent};

/// Don't check at all.
pub const OFF: &str = "off";

/// The dictionaries that come with the app: what the settings call them, their rules and words.
const SHIPPED: &[(&str, &str, &str, &str)] = &[
    (
        BRITISH,
        "British English",
        include_str!("../../../assets/dictionaries/en-GB.aff"),
        include_str!("../../../assets/dictionaries/en-GB.dic"),
    ),
    (
        AMERICAN,
        "American English",
        include_str!("../../../assets/dictionaries/en-US.aff"),
        include_str!("../../../assets/dictionaries/en-US.dic"),
    ),
];
const BRITISH: &str = "en-GB";
const AMERICAN: &str = "en-US";

/// Words of the trade that everyday dictionaries leave out.
const TRADE: &str = include_str!("../../../assets/dictionaries/worldbuilding.txt");

/// How many guesses the right-click menu lists.
const GUESSES: usize = 6;

/// The app's spelling, for every note panel to follow.
#[derive(Default)]
pub struct Spelling {
    /// The checker in use; None while it is off or its dictionary is still being read.
    pub words: Option<Rc<Words>>,
    /// Why the chosen dictionary can't be used.
    pub trouble: Option<String>,
    known: Rc<RefCell<Known>>,
    /// Counts choices, so a dictionary that is ready late doesn't replace a newer one.
    turn: usize,
}

impl Global for Spelling {}

/// What counts as spelled right besides the dictionary's words. All in lower case, with `'`.
#[derive(Default)]
struct Known {
    /// Words of the vault's note names and aliases, with how they are written there.
    names: HashMap<String, String>,
    /// Words the user added, kept in the vault.
    added: BTreeSet<String>,
    root: Option<PathBuf>,
    /// When the user's words were last changed, as far as we know.
    stamp: Option<SystemTime>,
    lore: Option<WeakEntity<Lore>>,
}

/// Where a vault keeps the words added to its dictionary, one on each line.
pub fn file(root: &Path) -> PathBuf {
    root.join(".lorewright").join("words.txt")
}

/// The user's own Hunspell dictionaries: `<name>.aff` and `<name>.dic`.
pub fn folder() -> Option<PathBuf> {
    Some(crate::config::folder()?.join("dictionaries"))
}

/// Every choice for the settings, as (what is stored, what is shown).
pub fn choices() -> Vec<(String, String)> {
    let mut out = vec![(OFF.to_string(), "Off".to_string())];
    out.extend(
        SHIPPED
            .iter()
            .map(|(id, label, ..)| (id.to_string(), label.to_string())),
    );
    let mut own: Vec<String> = folder()
        .and_then(|d| std::fs::read_dir(d).ok())
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "dic") && p.with_extension("aff").is_file())
        .filter_map(|p| Some(p.file_stem()?.to_string_lossy().into_owned()))
        .filter(|n| !out.iter().any(|(id, _)| id == n))
        .collect();
    own.sort();
    out.extend(own.into_iter().map(|n| (n.clone(), n)));
    out
}

/// The dictionary in use: the user's choice, else English as the system has it. A system in another
/// language starts with none, as every word would be marked.
pub fn choice() -> String {
    crate::config::spelling().unwrap_or_else(|| for_locale(sys_locale::get_locale().as_deref()).into())
}

fn for_locale(locale: Option<&str>) -> &'static str {
    match locale.map(|l| l.replace('_', "-").to_lowercase()).as_deref() {
        // Nothing to go by: a bare Linux, say.
        None | Some("en" | "en-us" | "c" | "posix") => AMERICAN,
        Some(l) if l.starts_with("en-us") => AMERICAN,
        Some(l) if l.starts_with("en-") => BRITISH,
        Some(_) => OFF,
    }
}

/// Start checking, and follow the vault that is open.
pub fn start(lore: &Entity<Lore>, cx: &mut App) {
    let spelling = Spelling::default();
    spelling.known.borrow_mut().lore = Some(lore.downgrade());
    cx.set_global(spelling);
    cx.subscribe(lore, |lore, ev: &LoreEvent, cx| {
        if matches!(
            ev,
            LoreEvent::VaultOpened | LoreEvent::Reloaded | LoreEvent::NoteSaved { .. }
        ) && let Some(vault) = lore.read(cx).vault.clone()
        {
            follow(&vault, cx);
        }
    })
    .detach();
    use_choice(&choice(), cx);
}

/// Choose a dictionary, for this computer.
pub fn choose(id: &str, cx: &mut App) {
    crate::config::set_spelling(id);
    use_choice(id, cx);
}

fn use_choice(id: &str, cx: &mut App) {
    let turn = cx.update_global(|s: &mut Spelling, _| {
        s.turn += 1;
        s.words = None;
        s.trouble = None;
        s.turn
    });
    if id == OFF {
        return;
    }
    let id = id.to_string();
    let read = cx.background_spawn({
        let id = id.clone();
        async move { read_dictionary(&id) }
    });
    cx.spawn(async move |cx| {
        let read = read.await;
        cx.update_global(|s: &mut Spelling, _| {
            if s.turn != turn {
                return;
            }
            match read {
                Ok(dictionary) => {
                    s.words = Some(Rc::new(Words {
                        dictionary,
                        english: SHIPPED.iter().any(|(n, ..)| *n == id),
                        british: id == BRITISH,
                        known: s.known.clone(),
                        seen: Default::default(),
                    }))
                }
                Err(e) => s.trouble = Some(e),
            }
        });
    })
    .detach();
}

fn read_dictionary(id: &str) -> Result<Dictionary, String> {
    if let Some((_, _, aff, dic)) = SHIPPED.iter().find(|(n, ..)| *n == id) {
        return Dictionary::new(aff, dic).map_err(|e| e.to_string());
    }
    let dir = folder().ok_or("there is no folder for dictionaries")?;
    let read = |ending: &str| {
        let path = dir.join(format!("{id}.{ending}"));
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        // Older dictionaries aren't UTF-8; most of those are Latin-1, whose bytes are characters.
        Ok::<_, String>(
            String::from_utf8(bytes).unwrap_or_else(|e| e.as_bytes().iter().map(|&b| b as char).collect()),
        )
    };
    Dictionary::new(&read("aff")?, &read("dic")?).map_err(|e| format!("{id}: {e}"))
}

/// Take the names and the user's words from this vault. Panels check again only if any changed.
fn follow(vault: &Arc<Vault>, cx: &mut App) {
    let mut names = HashMap::new();
    for n in &vault.notes {
        let aliases = n
            .field("aliases")
            .map(lorewright_core::fm::list_items)
            .unwrap_or_default();
        for name in std::iter::once(&n.stem).chain(&aliases) {
            for w in WORD.find_iter(name) {
                names.insert(plain(w.as_str()), w.as_str().to_string());
            }
        }
    }
    let known = cx.global::<Spelling>().known.clone();
    let moved = {
        let k = known.borrow();
        k.names != names || k.root.as_ref() != Some(&vault.root)
    };
    if moved {
        let mut k = known.borrow_mut();
        k.names = names;
        k.root = Some(vault.root.clone());
        k.read_added();
        drop(k);
        again(cx);
    } else {
        look(cx);
    }
}

/// Read the user's words again if their file changed: they may be edited by hand, or come in with
/// a pull.
pub fn look(cx: &mut App) {
    let known = cx.global::<Spelling>().known.clone();
    let changed = {
        let k = known.borrow();
        k.root.as_ref().is_some_and(|r| changed_at(&file(r)) != k.stamp)
    };
    if changed {
        known.borrow_mut().read_added();
        again(cx);
    }
}

fn changed_at(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// What is known changed: every panel looks at its words again.
fn again(cx: &mut App) {
    cx.update_global(|s: &mut Spelling, _| {
        if let Some(w) = &s.words {
            w.seen.borrow_mut().clear();
        }
    });
}

impl Known {
    fn read_added(&mut self) {
        let Some(path) = self.root.as_deref().map(file) else {
            return;
        };
        self.stamp = changed_at(&path);
        self.added = added_in(&std::fs::read_to_string(&path).unwrap_or_default());
    }

    /// Whether `word` (as [`plain`] gives it) is one of ours, or one of ours with an ending.
    fn has(&self, word: &str) -> bool {
        let one = |w: &str| self.names.contains_key(w) || self.added.contains(w) || TRADE_WORDS.contains(w);
        one(word)
            || ["'s", "'", "s", "es"]
                .iter()
                .any(|end| word.strip_suffix(end).is_some_and(|w| w.len() > 1 && one(w)))
    }

    fn add(&mut self, word: &str) -> Result<PathBuf, String> {
        let path = file(self.root.as_deref().ok_or("No vault is open")?);
        // Someone else may have added to it since.
        self.read_added();
        self.added.insert(plain(word));
        let mut text = String::from("# Words this vault spells its own way, one on each line.\n");
        for w in &self.added {
            text.push_str(w);
            text.push('\n');
        }
        let failed = |e: std::io::Error| format!("{}: {e}", path.display());
        std::fs::create_dir_all(path.parent().unwrap_or(&path)).map_err(failed)?;
        std::fs::write(&path, text).map_err(failed)?;
        self.stamp = changed_at(&path);
        Ok(path)
    }
}

fn added_in(text: &str) -> BTreeSet<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(plain)
        .collect()
}

/// A word as it is looked up: lower case, with a plain apostrophe.
fn plain(word: &str) -> String {
    word.replace('’', "'").to_lowercase()
}

static TRADE_WORDS: LazyLock<BTreeSet<String>> = LazyLock::new(|| added_in(TRADE));
static WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\p{L}[\p{L}\p{M}]*(?:['’]\p{L}[\p{L}\p{M}]*)*").unwrap());
/// What isn't prose: comments, where links go, addresses, tags, callout types, block ids, footnote
/// marks, HTML, sums, file names. (Code is left out before this.)
static NOT_PROSE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?s:%%.*?%%)|(?s:<!--.*?-->)|(?s:\$\$.*?\$\$)",
        r"|!?\[\[[^\[\]|]*|\]\([^()\s]*(?:\([^()\s]*\))?[^()]*\)",
        r#"|(?:https?|file|mailto|obsidian):[^\s)>"]+|\bwww\.\S+|\S+@\S+\.\w+"#,
        r"|\[![\w-]+\]|\[\^[^\]\s]+\]|(?m:[ \t]\^[\w-]+$)",
        r"|(?:^|[\s(])#[\p{L}][\p{L}\w/-]*|</?[A-Za-z][^<>]*>|&\w+;",
        r"|\$[^\s$][^$\n]*[^\s$]\$|[\w-]+\.(?:md|png|jpe?g|webp|gif|svg|pdf|json|toml|css)\b",
    ))
    .unwrap()
});

/// The words of a note worth checking, with where they are.
fn prose_words(text: &str) -> Vec<(Range<usize>, &str)> {
    let body = lorewright_core::note::split_frontmatter(text).1;
    let mut at = text.len() - body.len();
    let mut out = Vec::new();
    for (piece, code) in lorewright_core::note::code_pieces(body) {
        if !code {
            let mut skips = NOT_PROSE.find_iter(piece).map(|m| m.range()).peekable();
            for w in WORD.find_iter(piece) {
                while skips.peek().is_some_and(|s| s.end <= w.start()) {
                    skips.next();
                }
                if skips.peek().is_some_and(|s| s.start < w.end()) {
                    continue;
                }
                // Part of something with digits in it (`18th`, `2d6`).
                let near = |c: Option<char>| c.is_some_and(|c| c.is_numeric() || c == '_');
                if piece[..w.start()]
                    .chars()
                    .next_back()
                    .is_some_and(char::is_numeric)
                    || near(piece[w.end()..].chars().next()) && !piece[w.end()..].starts_with('_')
                {
                    continue;
                }
                out.push((at + w.start()..at + w.end(), w.as_str()));
            }
        }
        at += piece.len();
    }
    out
}

/// The words of a dictionary, a vault and its owner.
pub struct Words {
    dictionary: Dictionary,
    /// One of the app's own, which leave out accents and the British `-ize`.
    english: bool,
    british: bool,
    known: Rc<RefCell<Known>>,
    /// Every word looked up so far, and whether it is right: a note is looked at with each key.
    seen: RefCell<HashMap<String, bool>>,
}

impl Words {
    fn right(&self, word: &str) -> bool {
        // One letter, or letters that stand for something (`DM`, `STR`).
        if word.chars().nth(1).is_none() || !word.chars().any(char::is_lowercase) {
            return true;
        }
        if let Some(&right) = self.seen.borrow().get(word) {
            return right;
        }
        let straight = word.replace('’', "'");
        let right = self.dictionary.check(&straight)
            || self.english && bare(&straight).is_some_and(|w| self.dictionary.check(&w))
            || self.known.borrow().has(&plain(word))
            || self.british && ize(&straight).is_some_and(|w| self.dictionary.check(&w));
        self.seen.borrow_mut().insert(word.to_string(), right);
        right
    }

    /// The vault's own names nearest to `word`, for a name that was mistyped.
    fn names_near(&self, word: &str) -> Vec<String> {
        let typed: Vec<char> = plain(word).chars().collect();
        let most = match typed.len() {
            ..4 => return Vec::new(),
            4..7 => 1,
            _ => 2,
        };
        let known = self.known.borrow();
        let mut near: Vec<(usize, &String)> = known
            .names
            .iter()
            .filter(|(plain, _)| plain.chars().count().abs_diff(typed.len()) <= most)
            .map(|(plain, shown)| (steps(&typed, &plain.chars().collect::<Vec<_>>()), shown))
            .filter(|(n, _)| *n <= most)
            .collect();
        near.sort();
        near.into_iter().take(2).map(|(_, n)| n.clone()).collect()
    }
}

/// A word without its accents (`naïve`), if it has any.
fn bare(word: &str) -> Option<String> {
    let mut any = false;
    let out = word.chars().map(|c| {
        let plain = match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'ç' => 'c',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ñ' => 'n',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'É' | 'È' | 'Ê' => 'E',
            c => c,
        };
        any |= plain != c;
        plain
    });
    let out = out.collect();
    any.then_some(out)
}

/// The `-ise` spelling of a word in `-ize`: both are British, and the dictionary has only the first.
fn ize(word: &str) -> Option<String> {
    let at = word.rfind("iz")?;
    let end = &word[at + 2..];
    [
        "e", "es", "ed", "er", "ers", "ing", "ation", "ations", "able", "ation's",
    ]
    .contains(&end)
    .then(|| format!("{}is{end}", &word[..at]))
}

/// How many letters to change, add, drop or swap with their neighbour to turn `a` into `b`.
fn steps(a: &[char], b: &[char]) -> usize {
    let mut before: Vec<usize> = Vec::new();
    let mut last: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut row = vec![i];
        for j in 1..=b.len() {
            let change = usize::from(a[i - 1] != b[j - 1]);
            let mut n = (last[j] + 1).min(row[j - 1] + 1).min(last[j - 1] + change);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                n = n.min(before[j - 2] + 1);
            }
            row.push(n);
        }
        before = std::mem::replace(&mut last, row);
    }
    last[b.len()]
}

impl SpellChecker for Words {
    fn misspelled_words(&self, text: &str, _: &App) -> Vec<Range<usize>> {
        prose_words(text)
            .into_iter()
            .filter(|(_, w)| !self.right(w))
            .map(|(at, _)| at)
            .collect()
    }

    fn guesses(&self, word: &str, _: &App) -> Vec<SharedString> {
        let mut out = self.names_near(word);
        let mut more = Vec::new();
        self.dictionary.suggest(&word.replace('’', "'"), &mut more);
        for g in more {
            if !out.contains(&g) {
                out.push(g);
            }
        }
        out.truncate(GUESSES);
        out.into_iter().map(Into::into).collect()
    }

    fn learn(&self, word: &str, cx: &mut App) {
        let (added, lore) = {
            let mut k = self.known.borrow_mut();
            (k.add(word), k.lore.clone())
        };
        if let Some(lore) = lore.and_then(|l| l.upgrade()) {
            lore.update(cx, |l, cx| match added {
                Ok(path) => l.file_written(&path),
                Err(e) => cx.emit(LoreEvent::Said(format!("Couldn't add the word: {e}"))),
            });
        }
        again(cx);
    }
}

#[cfg(test)]
mod tests {
    // Rust's own, not the one `gpui_kit::*` brings in.
    use core::prelude::v1::test;

    use gpui_kit::TestAppContext;

    use super::*;

    fn words(id: &str, names: &[&str]) -> Words {
        let mut known = Known::default();
        for n in names {
            for w in WORD.find_iter(n) {
                known.names.insert(plain(w.as_str()), w.as_str().into());
            }
        }
        Words {
            dictionary: read_dictionary(id).unwrap(),
            english: true,
            british: id == BRITISH,
            known: Rc::new(RefCell::new(known)),
            seen: Default::default(),
        }
    }

    fn wrong<'t>(w: &Words, text: &'t str) -> Vec<&'t str> {
        let found = prose_words(text);
        for (at, word) in &found {
            assert_eq!(&text[at.clone()], *word);
        }
        found
            .into_iter()
            .map(|(_, x)| x)
            .filter(|x| !w.right(x))
            .collect()
    }

    #[test]
    fn only_prose_is_checked() {
        let w = words(AMERICAN, &[]);
        let text = "---\nsumary: teh\n---\n# Teh ford\n\n\
            A `teh` and [[Wrng Nme]], [[Wrng Nme#Prt|the brige]] ![[wrng.png|300]]\n\
            [a lnk](http://exmple.com/teh_(x) \"ttl\") https://exmple.com/teh me@exmple.com\n\
            > [!sceret]- Hidden mesage\n\n\
            %% teh\nteh %%\n```\nteh\n```\n#tgged/teh the 18th, 2d6x and STR ^blck-id\n\
            It cost $5 for teh ale. <spn clss=\"x\">Fine</spn>&nbsp;[^ntoe] naïve wrld’s";
        assert_eq!(
            wrong(&w, text),
            ["Teh", "brige", "lnk", "mesage", "teh", "wrld’s"]
        );
    }

    #[test]
    fn a_vaults_names_are_words() {
        let w = words(BRITISH, &["Lion's Rest", "Thraysia", "Khadi"]);
        let text = "Thraysia’s Khadis rode to Lion's Rest, thraysia. The dwarves' lich and two basilisks.";
        assert!(wrong(&w, text).is_empty(), "{:?}", wrong(&w, text));
        assert_eq!(wrong(&w, "Thrasyia"), ["Thrasyia"]);
        assert_eq!(w.names_near("Thrasyia"), ["Thraysia"]);
        assert!(w.names_near("the").is_empty());
    }

    #[test]
    fn british_takes_both_endings_and_american_its_own() {
        let british = words(BRITISH, &[]);
        assert_eq!(
            wrong(&british, "realise realize organizations colour color sieze"),
            ["color", "sieze"]
        );
        let american = words(AMERICAN, &[]);
        assert_eq!(
            wrong(&american, "realise realize colour color"),
            ["realise", "colour"]
        );
    }

    #[test]
    fn the_first_dictionary_follows_the_system() {
        let at = |l| for_locale(Some(l));
        assert_eq!(
            (at("en-GB"), at("en_AU"), at("en-US")),
            (BRITISH, BRITISH, AMERICAN)
        );
        assert_eq!((at("de-DE"), for_locale(None)), (OFF, AMERICAN));
    }

    /// An added word is kept in the vault, beside what others put there meanwhile, and one taken
    /// out of the file is marked again.
    #[gpui_kit::test]
    fn added_words_live_in_the_vault(cx: &mut TestAppContext) {
        let root = std::env::temp_dir().join(format!("lw-words-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".lorewright")).unwrap();
        std::fs::write(root.join("Ford.md"), "A ford.\n").unwrap();
        let vault = Arc::new(Vault::open(&root).unwrap());
        cx.update(|cx| {
            let mut w = words(AMERICAN, &[]);
            let s = Spelling::default();
            w.known = s.known.clone();
            let w = Rc::new(w);
            cx.set_global(Spelling {
                words: Some(w.clone()),
                ..s
            });
            follow(&vault, cx);
            assert_eq!(w.misspelled_words("zorp grimwald", cx), [0..4, 5..13]);
            std::fs::write(file(&root), "Grimwald\n").unwrap();
            w.learn("Zorp", cx);
            assert!(w.misspelled_words("zorp grimwald", cx).is_empty());
            let kept = std::fs::read_to_string(file(&root)).unwrap();
            assert!(kept.ends_with("\ngrimwald\nzorp\n"), "{kept}");
            std::fs::remove_file(file(&root)).unwrap();
            look(cx);
            assert_eq!(w.misspelled_words("zorp", cx).len(), 1);
        });
        let _ = std::fs::remove_dir_all(&root);
    }
}
