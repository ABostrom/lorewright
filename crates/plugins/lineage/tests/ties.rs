//! Where Lineage gets its ties: from the vault's provider of `lorewright.ties`, whoever that is.

use lorewright_core::Vault;
use lorewright_lineage::LINEAGE;
use lorewright_lineage_api::{KIN, Of};
use lorewright_plugin::contract::{Contract, Seat};
use lorewright_plugin::{Info, Kind, Plugin, Plugins, Settings};
use lorewright_ties::TIES;
use lorewright_ties_api as ties;

/// A provider that reads kinship from a field of its own, or fails.
struct Clans(&'static str);

impl Plugin for Clans {
    fn info(&self) -> Info {
        Info {
            id: self.0,
            name: self.0,
            about: "",
            kind: Kind::Tool,
            on_by_default: true,
            experimental: false,
        }
    }

    fn contracts(&self) -> Vec<Contract> {
        let broken = self.0 == "broken";
        let kin = move |seat: &Seat, _: ties::Everything| {
            assert!(!broken, "on purpose");
            let v = seat.vault;
            let sworn = |i: usize| v.linked(i, "sworn_to").into_iter().map(move |j| (i, j));
            let parents = (0..v.notes.len()).flat_map(sworn).map(|(i, j)| ties::Parent {
                parent: v.notes[j].rel.clone(),
                child: v.notes[i].rel.clone(),
            });
            Ok(ties::Kin {
                parents: parents.collect(),
                ..Default::default()
            })
        };
        vec![Contract::new(ties::NAME, "1.0", "").answer(&ties::KIN, kin)]
    }
}
static CLANS: Clans = Clans("clans");
static BROKEN: Clans = Clans("broken");

#[test]
fn any_plugin_may_say_who_is_whose_kin() {
    let root = std::env::temp_dir().join(format!("lw-lineage-ties-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    for (name, field) in [
        ("Ada", ""),
        ("Bram", "parents: \"[[Ada]]\"\n"),
        ("Cole", "sworn_to: \"[[Bram]]\"\n"),
    ] {
        let text = format!("---\ncomponents: [character]\n{field}---\n");
        std::fs::write(root.join(format!("{name}.md")), text).unwrap();
    }
    let vault = Vault::open(&root).unwrap();
    let _ = std::fs::remove_dir_all(&root);
    let told = |plugins: Vec<&'static dyn Plugin>, settings: &Settings| -> Vec<String> {
        let seat = Seat::new(&vault, None);
        let of = Of {
            notes: None,
            steps: 2,
        };
        let all = Plugins::new(plugins)
            .installed(settings, None)
            .with(|| KIN.ask(&seat, &of));
        let line = |k: &lorewright_lineage_api::Kinfolk| {
            let kin = k.kin.iter().map(|r| format!("{} {}", r.note, r.word));
            format!("{}: {}", k.note, kin.collect::<Vec<_>>().join(", "))
        };
        // The notes come in the vault's order, which is the disk's.
        let mut lines: Vec<String> = all.unwrap().iter().map(line).collect();
        lines.sort();
        lines
    };

    let usual = ["Ada.md: Bram.md child", "Bram.md: Ada.md parent"];
    let clans = ["Bram.md: Cole.md child", "Cole.md: Bram.md parent"];
    let mut s = Settings::default();
    assert_eq!(told(vec![&TIES, &LINEAGE], &s), usual);
    assert_eq!(
        told(vec![&TIES, &CLANS, &LINEAGE], &s),
        usual,
        "the first is asked"
    );
    s.contracts.insert(ties::NAME.into(), "clans".into());
    assert_eq!(told(vec![&TIES, &CLANS, &LINEAGE], &s), clans, "the vault chose");
    // With nobody to ask, or one that fails, it reads the usual fields itself.
    let s = Settings::default();
    assert_eq!(told(vec![&LINEAGE], &s), usual);
    assert_eq!(told(vec![&BROKEN, &LINEAGE], &s), usual);
}
