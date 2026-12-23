//! The commands that read a vault, run as an agent runs them.

use std::process::{Command, Output};

struct Vault(tempfile::TempDir);

impl Vault {
    fn new() -> Self {
        let v = Vault(tempfile::tempdir().unwrap());
        for (rel, text) in [
            (
                ".types/settlement.toml",
                "name = \"settlement\"\n[fields]\nsize = { type = \"enum\", values = [\"hamlet\", \"village\", \"town\"] }\npeople = { type = \"number\" }\nregion = { type = \"link\" }\n",
            ),
            (
                ".types/region.toml",
                "name = \"region\"\n[fields]\nruler = { type = \"link\" }\n",
            ),
            (
                "docs/Greyvale.md",
                "---\ncomponents: [region]\nruler: \"[[Aldric Vey]]\"\n---\nHigh and wet.\n",
            ),
            (
                "docs/Millford.md",
                "---\ncomponents: [settlement]\nsize: town\npeople: 900\nregion: \"[[Greyvale]]\"\n---\nA mill, and [[Ashford]] up the road.\n",
            ),
            (
                "docs/Ashford.md",
                "---\ncomponents: [settlement]\nsize: hamlet\npeople: 80\nregion: \"[[Greyvale]]\"\n---\nSmaller than Millford. See [[Greyvale]] and [[The Old Weir]].\n",
            ),
            (
                "docs/Stoke.md",
                "---\ncomponents: [settlement]\nsize: village\n---\nNobody goes there.\n",
            ),
        ] {
            v.put(rel, text);
        }
        v
    }

    fn put(&self, rel: &str, text: &str) {
        let p = self.0.path().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn run(&self, args: &[&str]) -> Output {
        let mut c = Command::new(env!("CARGO_BIN_EXE_lorewright"));
        c.arg("--root").arg(self.0.path()).args(args).output().unwrap()
    }

    /// What it prints, once it has worked.
    fn says(&self, args: &[&str]) -> String {
        let o = self.run(args);
        assert!(o.status.success(), "{args:?}: {}", err(&o));
        String::from_utf8(o.stdout).unwrap()
    }

    fn lines(&self, args: &[&str]) -> Vec<String> {
        self.says(args).lines().map(String::from).collect()
    }
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).to_string()
}

#[test]
fn a_query_sorts_counts_and_names() {
    let v = Vault::new();
    let by_people = ["query", "settlement", "--sort", "-people", "--select", "people"];
    assert_eq!(v.lines(&by_people), ["Millford\t900", "Ashford\t80", "Stoke\t"]);
    // An enum sorts in its schema's order, not by letter.
    let by_size = ["query", "settlement", "--sort", "size", "--names"];
    assert_eq!(v.lines(&by_size), ["Ashford", "Stoke", "Millford"]);
    let by_region = ["query", "settlement", "--count-by", "region"];
    assert_eq!(v.lines(&by_region), ["2\tGreyvale", "1\t(no region)"]);
    let by_trait = ["query", "--count-by", "traits"];
    assert_eq!(v.lines(&by_trait), ["3\tsettlement", "1\tregion"]);
    let json = v.says(&["query", "settlement", "--names", "--limit", "2", "--json"]);
    assert_eq!(json.trim(), r#"["Ashford","Millford"]"#);
}

#[test]
fn a_query_follows_links() {
    let v = Vault::new();
    let names = |q: &str| v.lines(&["query", q, "--names"]);
    assert_eq!(names("links_to == [[Greyvale]]"), ["Ashford", "Millford"]);
    assert_eq!(names("linked_from == [[Millford]]"), ["Ashford", "Greyvale"]);
    assert_eq!(
        names("settlement && region.ruler == [[Aldric Vey]]"),
        ["Ashford", "Millford"]
    );
    assert_eq!(names("links_in >= 2"), ["Greyvale"]);
    let ruled = ["query", "size == hamlet", "--select", "region.ruler,links_in"];
    assert_eq!(v.lines(&ruled), ["Ashford\t[[Aldric Vey]]\t1"]);
}

#[test]
fn a_slip_in_a_query_is_said() {
    let v = Vault::new();
    for (q, said) in [
        ("setlement", "did you mean 'settlement'"),
        ("settlement && size == twon", "did you mean 'town'"),
        ("settlement && size == vast", "it can be hamlet, village, town"),
        ("region == [[Grayvale]]", "Greyvale"),
    ] {
        let o = v.run(&["query", q]);
        assert!(o.status.success() && err(&o).contains(said), "{q}: {}", err(&o));
    }
    let o = v.run(&["query", "settlement && size == town && region == [[Greyvale]]"]);
    assert_eq!(err(&o), "", "nothing to say of what is there");
}

#[test]
fn names_only_is_every_name_and_nothing_else() {
    let v = Vault::new();
    assert_eq!(v.lines(&["missing", "--names"]), ["Aldric Vey", "The Old Weir"]);
    assert_eq!(v.lines(&["mentions", "Millford", "--names"]), ["Ashford"]);
    assert_eq!(v.lines(&["orphans", "--names"]), ["Millford", "Stoke"]);
    let cut = v.run(&["missing", "--names", "--limit", "1"]);
    assert_eq!(String::from_utf8_lossy(&cut.stdout), "Aldric Vey\n");
    assert!(err(&cut).contains("1 of 2"), "{}", err(&cut));
}

#[test]
fn several_notes_are_read_at_once() {
    let v = Vault::new();
    let both = v.says(&["get", "Millford", "Ashford", "--fields", "people"]);
    assert!(both.contains("900") && both.contains("80"), "{both}");
    let one = v.says(&["get", "Millford", "--fields", "people", "--json"]);
    assert!(one.starts_with('{'), "{one}");
    let two = v.says(&[
        "get",
        "Millford",
        "docs/Ashford.md",
        "--fields",
        "people",
        "--json",
    ]);
    assert!(two.starts_with('['), "{two}");
}

#[test]
fn a_name_may_begin_with_a_dash() {
    let v = Vault::new();
    v.put(
        "docs/-Vel.md",
        "---\ncomponents: [settlement]\npeople: 5\n---\nTo [[Stoke]].\n",
    );
    assert!(v.says(&["get", "-Vel"]).contains("people"));
    assert!(v.says(&["get", "-Vel", "--fields", "people"]).contains('5'));
    v.says(&["set", "-Vel", "people", "6"]);
    assert_eq!(v.lines(&["query", "people == 6", "--names"]), ["-Vel"]);
    v.says(&["refs", "--", "-Vel"]);
    assert_eq!(v.run(&["get", "-Nobody"]).status.code(), Some(2));
}

#[test]
fn a_phrase_may_come_with_its_quotes() {
    let v = Vault::new();
    assert_eq!(v.lines(&["find", "\"up the road\"", "--names"]), ["Millford"]);
    assert_eq!(v.lines(&["find", "up the road", "--names"]), ["Millford"]);
}

#[test]
fn a_name_two_notes_share_is_said() {
    let v = Vault::new();
    v.put(
        "docs/Old/Stoke.md",
        "---\ncomponents: [settlement]\n---\nThe first one.\n",
    );
    let o = v.run(&["get", "Stoke"]);
    assert!(o.status.success() && err(&o).contains("also at"), "{}", err(&o));
    let by_path = v.run(&["get", "docs/Old/Stoke.md"]);
    assert_eq!(err(&by_path), "");
    assert!(String::from_utf8_lossy(&by_path.stdout).contains("Old/Stoke.md"));
}

#[test]
fn a_command_that_isnt_there_points_to_the_one_that_is() {
    let v = Vault::new();
    for (typed, meant) in [
        ("search", "find"),
        ("backlinks", "refs"),
        ("show", "get"),
        ("qurey", "query"),
    ] {
        let o = v.run(&[typed, "Millford"]);
        assert_eq!(o.status.code(), Some(2));
        let said = err(&o);
        assert!(said.contains(&format!("`lorewright {meant}")), "{typed}: {said}");
    }
}

#[test]
fn a_group_of_commands_can_be_listed() {
    let said = Vault::new().says(&["commands", "timeline"]);
    assert!(said.contains("alive") && !said.contains("rename"), "{said}");
}
