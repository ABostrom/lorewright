//! The Family panel's own kinship pieces: the vault's families with secret ties added, the
//! Mermaid chart, and the Kin list's sections. The kinship itself (who is whose kin, and the
//! words for it) is [`lorewright_ties_graph::kin`], shared with the CLI's `relation`.

use std::collections::BTreeSet;

use lorewright_core::vault::Vault;
use lorewright_knowledge_api::{Fields, SECRET_LINKS};
use lorewright_lineage_api::{Kinfolk, Of, Relative};
use lorewright_plugin::contract::{Problem, Seat};
use lorewright_ties_graph::graph::{CHILDREN, PARENTS, PARTNERS};
pub use lorewright_ties_graph::kin::{Family, Step};

/// The whole vault's families, with the secret ties the Knowledge plugin finds (`parents::
/// [[X]]` inside a `[!truth]` callout) added and marked; none while that plugin is off, or for a
/// reader whose vault has the secrets cut out.
pub fn family(seat: &Seat) -> Family {
    let v = seat.vault;
    let mut f = crate::ties::family(seat);
    let fields = PARENTS.iter().chain(&CHILDREN).chain(&PARTNERS);
    let ask = Fields {
        fields: fields.map(|f| f.to_string()).collect(),
    };
    let links = SECRET_LINKS.ask(seat, &ask).unwrap_or_else(|e| {
        if let Problem::Failed(why) = e {
            lorewright_core::hook::note_trouble("lorewright.claims", "lineage", why);
        }
        Vec::new()
    });
    for l in links {
        if let (Some(note), Some(to)) = (v.index_of(&l.note), v.index_of(&l.to)) {
            f.add_secret(note, &l.field, to);
        }
    }
    f
}

/// How this plugin answers `lorewright.families`.
pub fn told(seat: &Seat, of: Of) -> Result<Vec<Kinfolk>, String> {
    let v = seat.vault;
    let f = family(seat);
    let notes: Vec<usize> = match &of.notes {
        Some(notes) => notes.iter().filter_map(|rel| v.index_of(rel)).collect(),
        None => (0..v.notes.len()).collect(),
    };
    let rel = |i: usize| v.notes[i].rel.clone();
    let relative = |(k, word): (usize, String)| {
        // "uncle Esk's wife" names Esk, a partner of hers.
        let named = |p: &usize| word.contains(&format!(" {}'s ", v.notes[*p].stem));
        let names = f.partners(k).iter().copied().find(named);
        Relative {
            note: rel(k),
            names: names.map(rel),
            word,
        }
    };
    Ok(notes
        .into_iter()
        .filter(|&i| f.has_kin(i))
        .map(|i| Kinfolk {
            note: rel(i),
            kin: f.kin_list(v, i, of.steps).into_iter().map(relative).collect(),
        })
        .collect())
}

/// A family chart in Mermaid, which Obsidian draws inside a ```` ```mermaid ```` block: everyone
/// within `steps` parent, child or partner links of `i`, couples joined at a small dot their
/// children hang from. Secret ties (from `[!truth]` callouts) are dotted and labelled. Each name
/// is a link to its note in Obsidian.
pub fn mermaid(f: &Family, v: &Vault, i: usize, steps: usize) -> String {
    // Who's in it: a walk of `steps` links out.
    let depth = f.near(i, steps);
    let label = |k: usize| v.notes[k].stem.replace('"', "#quot;");
    let mut out = String::from("flowchart TD\n");
    for &k in depth.keys() {
        out.push_str(&format!("    n{k}[\"{}\"]\n", label(k)));
    }
    // A dot for each couple: partners, and any two who share a child.
    let mut couples: BTreeSet<(usize, usize)> = BTreeSet::new();
    for &a in depth.keys() {
        for &b in f.partners(a) {
            if a < b && depth.contains_key(&b) {
                couples.insert((a, b));
            }
        }
    }
    let mut lines = Vec::new();
    for &c in depth.keys() {
        let ps: Vec<usize> = f
            .parents(c)
            .iter()
            .copied()
            .filter(|p| depth.contains_key(p))
            .collect();
        let open = ps.iter().all(|&p| !f.is_secret(p, c));
        if let ([a, b], true) = (&ps[..], open) {
            let (a, b) = (*a, *b);
            couples.insert((a.min(b), a.max(b)));
            lines.push(format!("    u{}_{} --> n{c}", a.min(b), a.max(b)));
        } else {
            for p in ps {
                // A secret parent: a dotted, labelled line.
                lines.push(if f.is_secret(p, c) {
                    format!("    n{p} -. secret .-> n{c}")
                } else {
                    format!("    n{p} --> n{c}")
                });
            }
        }
    }
    for &(a, b) in &couples {
        let tie = if f.is_secret(a, b) {
            "-. secret .-"
        } else if f.partners(a).contains(&b) {
            "---"
        } else {
            "-.-"
        };
        out.push_str(&format!(
            "    u{a}_{b}(( ))\n    n{a} {tie} u{a}_{b}\n    n{b} {tie} u{a}_{b}\n"
        ));
    }
    for l in lines {
        out.push_str(&l);
        out.push('\n');
    }
    let ids: Vec<String> = depth.keys().map(|k| format!("n{k}")).collect();
    out.push_str(&format!("    class {} internal-link\n", ids.join(",")));
    out
}

/// The Kin list's sections, in the order they are shown.
pub const KIN_GROUPS: [&str; 6] = [
    "Partners",
    "Parents and grandparents",
    "Brothers and sisters",
    "Children and grandchildren",
    "Wider family",
    "By marriage",
];

/// Which of [`KIN_GROUPS`] a relation word belongs in: "granddaughter" with the children,
/// "great-aunt" in the wider family, in-laws, step-kin and "wife's cousin" by marriage.
pub fn kin_group(word: &str) -> &'static str {
    let w = word.trim_end_matches(" (secret)").trim_start_matches("half-");
    let ends = |xs: &[&str]| xs.iter().any(|x| w.ends_with(x));
    if w.contains("-in-law")
        || w.starts_with("step")
        || w.contains("'s ")
        || w.contains(' ') && ends(&["husband", "wife", "partner"])
    {
        "By marriage"
    } else if matches!(w, "husband" | "wife" | "partner") {
        "Partners"
    } else if ends(&["parent", "father", "mother"]) {
        "Parents and grandparents"
    } else if ends(&["child", "son", "daughter"]) {
        "Children and grandchildren"
    } else if matches!(w, "sibling" | "brother" | "sister") {
        "Brothers and sisters"
    } else {
        "Wider family"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lorewright_lineage_api::KIN;
    use lorewright_plugin::Trust;

    /// A small family:
    ///
    /// ```text
    ///   Aldo + Bea          Cato
    ///      |    \\            |
    ///    Dara   Esk + Fen   Gil (Cato's, with Bea)
    ///      |          |
    ///    Hale        Ira
    /// ```
    fn family() -> (Vault, std::path::PathBuf) {
        let root = std::env::temp_dir().join(format!("lw-kin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let notes = [
            (
                "Aldo",
                "gender: male\nspouse: \"[[Bea]]\"\nchildren:\n  - \"[[Dara]]\"\n  - \"[[Esk]]\"",
            ),
            ("Bea", "gender: female"),
            ("Cato", "gender: male"),
            (
                "Dara",
                "gender: female\nparents:\n  - \"[[Aldo]]\"\n  - \"[[Bea]]\"",
            ),
            ("Esk", "gender: male\nparents:\n  - \"[[Bea]]\""),
            ("Fen", "gender: female\nspouse: \"[[Esk]]\""),
            ("Jon", "gender: male\nparents:\n  - \"[[Fen]]\""),
            ("Kai", "gender: male\nspouse: \"[[Dara]]\""),
            ("Gil", "parents:\n  - \"[[Cato]]\"\n  - \"[[Bea]]\""),
            ("Hale", "gender: male\nparents:\n  - \"[[Dara]]\""),
            (
                "Ira",
                "gender: female\nparents:\n  - \"[[Esk]]\"\n  - \"[[Fen]]\"",
            ),
        ];
        for (name, fm) in notes {
            std::fs::write(
                root.join(format!("{name}.md")),
                format!("---\ncomponents: [character]\n{fm}\n---\n"),
            )
            .unwrap();
        }
        (Vault::open(&root).unwrap(), root)
    }

    #[test]
    fn works_out_kin() {
        let (v, root) = family();
        let f = Family::of(&v);
        let ix = |n: &str| v.notes.iter().position(|x| x.stem == n).unwrap();
        let rel = |a: &str, b: &str| f.relation(&v, ix(a), ix(b)).unwrap_or_default();

        assert_eq!(
            f.parents(ix("Esk")).len(),
            2,
            "Aldo's children list counts for Esk"
        );
        let (full, half) = f.siblings(ix("Dara"));
        assert_eq!(full, [ix("Esk")]);
        assert_eq!(half, [ix("Gil")]);

        assert_eq!(rel("Dara", "Aldo"), "father");
        assert_eq!(rel("Hale", "Bea"), "grandmother");
        assert_eq!(rel("Aldo", "Hale"), "grandson");
        assert_eq!(rel("Dara", "Esk"), "brother");
        assert_eq!(rel("Dara", "Gil"), "half-sibling");
        assert_eq!(rel("Hale", "Esk"), "uncle");
        assert_eq!(rel("Esk", "Hale"), "nephew");
        assert_eq!(rel("Hale", "Ira"), "first cousin");
        assert_eq!(rel("Esk", "Fen"), "wife");
        assert_eq!(rel("Fen", "Hale"), "husband's nephew");
        assert_eq!(rel("Hale", "Fen"), "uncle Esk's wife");
        assert_eq!(rel("Hale", "Cato"), "");
        // Named in-laws and step-kin.
        assert_eq!(rel("Kai", "Aldo"), "father-in-law");
        assert_eq!(rel("Aldo", "Kai"), "son-in-law");
        assert_eq!(rel("Kai", "Esk"), "brother-in-law");
        assert_eq!(rel("Esk", "Kai"), "brother-in-law");
        assert_eq!(rel("Esk", "Jon"), "stepson");
        assert_eq!(rel("Jon", "Esk"), "stepfather");
        assert_eq!(rel("Ira", "Jon"), "half-brother");
        let kin: Vec<String> = f
            .kin_list(&v, ix("Esk"), 2)
            .into_iter()
            .map(|(k, w)| format!("{} {w}", v.notes[k].stem))
            .collect();
        assert!(kin.contains(&"Fen wife".to_string()), "{kin:?}");
        assert!(kin.contains(&"Jon stepson".to_string()), "{kin:?}");
        assert!(kin.contains(&"Dara sister".to_string()), "{kin:?}");

        let path = f.path(ix("Hale"), ix("Fen")).unwrap();
        let words: Vec<(&str, &str)> = path
            .iter()
            .map(|(s, i)| (s.word(), v.notes[*i].stem.as_str()))
            .collect();
        assert_eq!(words.len(), 4, "{words:?}");
        assert_eq!(words.last().unwrap().1, "Fen");

        // The Mermaid chart: Esk and Fen joined at a dot Ira hangs from, Hale under Dara alone.
        let m = mermaid(&f, &v, ix("Esk"), 2);
        let (esk, fen, ira, dara, hale) = (ix("Esk"), ix("Fen"), ix("Ira"), ix("Dara"), ix("Hale"));
        let (a, b) = (esk.min(fen), esk.max(fen));
        assert!(m.starts_with("flowchart TD\n"), "{m}");
        assert!(m.contains(&format!("n{esk}[\"Esk\"]")), "{m}");
        assert!(m.contains(&format!("n{a} --- u{a}_{b}")), "{m}");
        assert!(m.contains(&format!("u{a}_{b} --> n{ira}")), "{m}");
        assert!(
            !m.contains(&format!("n{hale}[")),
            "Hale is three links from Esk: {m}"
        );
        assert!(m.contains(&format!("n{dara}[")), "{m}");
        assert!(m.contains("internal-link"), "{m}");

        // A secret: Cato is Kai's father, written only in a [!truth] callout on Kai.
        std::fs::write(
            root.join("Kai.md"),
            "---\ncomponents: [character]\ngender: male\nspouse: \"[[Dara]]\"\n---\n\
             > [!truth] His real father\n> parents:: [[Cato]]\n",
        )
        .unwrap();
        let v = Vault::open(&root).unwrap();
        let plugins =
            lorewright_plugin::Plugins::new(vec![&crate::LINEAGE, &lorewright_knowledge::KNOWLEDGE]);
        let installed = plugins.installed(&Default::default(), None).into_snapshot();
        let _pinned = lorewright_core::snapshot::pin(installed.settled());
        let f = super::family(&crate::full(&v));
        let (kai, cato, gil, dara) = (ix("Kai"), ix("Cato"), ix("Gil"), ix("Dara"));
        assert!(f.parents(kai).contains(&cato));
        assert!(f.is_secret(kai, cato));
        assert!(!f.is_secret(kai, dara), "the marriage is open");
        assert_eq!(f.marked(kai, cato, "father".into()), "father (secret)");
        assert!(
            f.secret_between(kai, gil),
            "Gil is Kai's half-brother through the secret"
        );
        assert!(!f.secret_between(kai, dara));
        // The contract: a secret is told only to who may read it, and a word that names a third
        // person says who.
        let told = |reader: Trust, of: &str, steps: usize| {
            let seat = crate::full(&v).reader(reader);
            let of = Of {
                notes: Some(vec![format!("{of}.md")]),
                steps,
            };
            let mut all = KIN.ask(&seat, &of).unwrap();
            all.pop().map(|k| k.kin).unwrap_or_default()
        };
        let father = Relative {
            note: "Cato.md".into(),
            word: "father (secret)".into(),
            names: None,
        };
        assert!(told(Trust::Full, "Kai", 2).contains(&father));
        let open = told(Trust::Public, "Kai", 2);
        assert!(!open.is_empty());
        assert!(
            open.iter()
                .all(|k| k.note != father.note && !k.word.contains("secret")),
            "{open:?}"
        );
        let fen = |steps| {
            let kin = told(Trust::Public, "Hale", steps).into_iter();
            kin.filter(|k| k.note == "Fen.md").collect::<Vec<_>>()
        };
        assert!(fen(2).is_empty(), "three links away");
        let fen = fen(4);
        assert_eq!(
            (fen[0].word.as_str(), fen[0].names.as_deref()),
            ("uncle Esk's wife", Some("Esk.md"))
        );
        let m = mermaid(&f, &v, kai, 1);
        assert!(m.contains(&format!("n{cato} -. secret .-> n{kai}")), "{m}");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn kin_groups() {
        for (w, g) in [
            ("wife", "Partners"),
            ("great-grandmother", "Parents and grandparents"),
            ("half-brother", "Brothers and sisters"),
            ("granddaughter (secret)", "Children and grandchildren"),
            ("first cousin once removed", "Wider family"),
            ("great-aunt", "Wider family"),
            ("daughter-in-law", "By marriage"),
            ("stepson", "By marriage"),
            ("wife's first cousin", "By marriage"),
            ("niece Ivy's husband", "By marriage"),
        ] {
            assert_eq!(kin_group(w), g, "{w}");
        }
    }
}
