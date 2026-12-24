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
fn get_follows_a_link_and_says_when_there_is_no_such_field() {
    let v = Vault::new();
    let names = ["get", "Millford", "--fields", "region.ruler", "--names"];
    assert_eq!(v.lines(&names), ["Aldric Vey"]);
    assert!(
        v.says(&["get", "Millford", "--fields", "region.ruler"])
            .contains("region.ruler: [[Aldric Vey]]")
    );
    let o = v.run(&["get", "Millford", "--fields", "peopel"]);
    assert!(err(&o).contains("did you mean 'people'"), "{}", err(&o));
    // Blank, but a field all the same.
    assert_eq!(err(&v.run(&["get", "Stoke", "--fields", "region"])), "");
    v.put("docs/Inn.md", "---\naddress:\n  street: High\n  no: -5\n---\n");
    let inn = v.says(&["get", "Inn", "--fields", "address,address.no", "--json"]);
    assert!(
        inn.contains(r#""street":"High""#) && inn.contains(r#""address.no":"-5""#),
        "{inn}"
    );
}

#[test]
fn a_number_goes_in_as_a_number() {
    let v = Vault::new();
    v.says(&["set", "Stoke", "people", "-5"]);
    assert_eq!(v.lines(&["query", "people < 0", "--names"]), ["Stoke"]);
    let text = std::fs::read_to_string(v.0.path().join("docs/Stoke.md")).unwrap();
    assert!(text.contains("people: -5\n"), "{text}");
}

#[test]
fn a_folder_of_projects_is_not_taken_for_a_vault() {
    let v = Vault::new();
    for p in ["one", "two"] {
        v.put(&format!("work/{p}/docs/Index.md"), "[[Setup]]\n");
    }
    let work = v.0.path().join("work");
    let run = |dir: &std::path::Path, args: &[&str]| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_lorewright"));
        c.current_dir(dir).args(args).output().unwrap()
    };
    // Inside another vault, and then on its own.
    let o = run(&work, &["missing"]);
    assert!(
        o.status.success() && err(&o).contains("inside the vault"),
        "{}",
        err(&o)
    );
    let alone = tempfile::tempdir().unwrap();
    std::fs::rename(&work, alone.path().join("work")).unwrap();
    let work = alone.path().join("work");
    let o = run(&work, &["missing"]);
    assert!(
        o.status.success() && err(&o).contains("holds 2: one, two"),
        "{}",
        err(&o)
    );
    let rename = ["rename", "Index", "Home"];
    let o = run(&work, &rename);
    assert_eq!(o.status.code(), Some(2), "{}", err(&o));
    assert!(work.join("one/docs/Index.md").exists());
    assert_eq!(err(&run(&work.join("one"), &rename)), "");
    assert!(work.join("one/docs/Home.md").exists());
    // A plain folder of notes is a vault like any other.
    std::fs::create_dir_all(alone.path().join("notes/people")).unwrap();
    std::fs::write(alone.path().join("notes/people/Ada.md"), "Hi.\n").unwrap();
    assert_eq!(
        err(&run(&alone.path().join("notes"), &["rename", "Ada", "Bea"])),
        ""
    );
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

#[test]
fn changes_made_side_by_side_are_all_kept() {
    let v = Vault::new();
    for i in 0..8 {
        v.put(&format!("docs/P{i}.md"), "x\n");
    }
    let links: String = (0..8).map(|i| format!("[[P{i}]] ")).collect();
    v.put("docs/Links.md", &links);
    std::thread::scope(|s| {
        for i in 0..8 {
            let v = &v;
            s.spawn(move || v.says(&["add", "Links", "tags", &format!("t{i}")]));
            s.spawn(move || v.says(&["rename", &format!("P{i}"), &format!("Q{i}")]));
        }
    });
    let text = std::fs::read_to_string(v.0.path().join("docs/Links.md")).unwrap();
    for i in 0..8 {
        assert!(
            text.contains(&format!("- t{i}\n")) && text.contains(&format!("[[Q{i}]]")),
            "{text}"
        );
    }
}

#[test]
fn a_script_of_the_build_may_change_notes() {
    let v = Vault::new();
    let exe = env!("CARGO_BIN_EXE_lorewright").replace('\\', "/");
    let step = format!("[[step]]\nname = \"Set\"\nrun = '\"{exe}\" set Stoke people 9'\n");
    v.put(".lorewright/build.toml", &step);
    v.says(&["build"]);
    assert_eq!(v.lines(&["query", "people == 9", "--names"]), ["Stoke"]);
}

#[test]
fn no_text_is_not_an_empty_text() {
    let v = Vault::new();
    v.put("docs/Kept.md", "Words.\n");
    let o = v.run(&["write", "Kept", "--whole", "-"]);
    assert!(
        !o.status.success() && err(&o).contains("no text came"),
        "{}",
        err(&o)
    );
    let text = || std::fs::read_to_string(v.0.path().join("docs/Kept.md")).unwrap();
    assert_eq!(text(), "Words.\n");
    v.says(&["write", "Kept", "--whole", ""]);
    assert_eq!(text().trim(), "");
}

#[test]
fn a_field_is_followed_from_note_to_note() {
    let v = Vault::new();
    v.put(
        "docs/Aldric Vey.md",
        "---\nregion: \"[[Millford]]\"\nruler: \"[[The Old King]]\"\n---\n",
    );
    let follow = |levels: &str, more: &[&str]| {
        let mut args = vec!["get", "Millford", "--fields", "region,ruler", "--follow", levels];
        args.extend(more);
        v.lines(&args)
    };
    assert_eq!(follow("1", &["--names"]), ["Greyvale"]);
    assert_eq!(follow("2", &["--names"]), ["Greyvale", "Aldric Vey"]);
    // To the end: a name nobody has written yet is one, and the way back to the start isn't.
    assert_eq!(
        follow("0", &["--names"]),
        ["Greyvale", "Aldric Vey", "The Old King"]
    );
    assert_eq!(
        follow("2", &[]),
        [
            "Millford (Millford.md)",
            "1 region: Greyvale",
            "2 ruler: Aldric Vey (from Greyvale)"
        ]
    );
    let json = v.says(&["get", "Millford", "--fields", "region", "--follow", "0", "--json"]);
    let json: serde_json::Value = serde_json::from_str(&json).unwrap();
    let first = serde_json::json!({"name": "Greyvale", "field": "region", "from": "Millford", "level": 1});
    assert_eq!(json["follow"], serde_json::json!([first]));
    assert!(!v.run(&["get", "Millford", "--follow", "2"]).status.success());
}

#[test]
fn how_far_apart_two_notes_are() {
    let v = Vault::new();
    v.put("docs/Aldric Vey.md", "He rules.\n");
    let chains = |more: &[&str]| v.lines(&[&["chains", "Millford", "Aldric Vey"][..], more].concat());
    assert_eq!(chains(&["--count"]), ["2"]);
    assert_eq!(chains(&["--names"]), ["Millford", "Greyvale", "Aldric Vey"]);
    assert_eq!(chains(&["--count", "--avoid", "Greyvale"]), ["none"]);
    assert!(chains(&["--count", "--json"])[0].contains(r#""apart":2"#));
    assert_eq!(v.lines(&["chains", "Stoke", "Millford", "--count"]), ["none"]);
    assert_eq!(v.lines(&["chains", "Stoke", "Stoke", "--count"]), ["0"]);
    assert!(v.says(&["chains", "Stoke", "Stoke"]).contains("0 steps"));
    assert!(
        v.says(&["chains", "Stoke", "Millford", "--names"])
            .trim()
            .is_empty()
    );
}

/// The real `Mill.md` next to a note named `Mill.md` (`Mill.md.md`), and Markdown links without their `.md`.
#[test]
fn markdown_links_lead_to_their_notes() {
    let v = Vault::new();
    v.put("docs/Hills/Three Oaks.md", "Trees.\n");
    v.put("docs/Mill.md", "The mill.\n");
    v.put("docs/Mill.md.md", "Notes on the file.\n");
    v.put(
        "docs/Roads.md",
        "[a](Stoke) [b](Hills/Three%20Oaks) [c](<Three Oaks>) [d](Mill.md) [e](https://x.org/Ashford) [f](Ashford.png)\n",
    );
    v.put(
        "docs/Low/Wrong.md",
        "[a](../Vales/Three%20Oaks.md) and [b](Vales/Millford)\n",
    );
    assert_eq!(v.lines(&["refs", "Stoke", "--names"]), ["Roads"]);
    assert_eq!(v.lines(&["refs", "Three Oaks", "--names"]), ["Roads"]);
    assert_eq!(v.lines(&["refs", "Mill", "--names"]), ["Roads"]);
    assert_eq!(v.lines(&["chains", "Roads", "Ashford", "--count"]), ["none"]);
    let missing = v.lines(&["missing", "--names"]);
    assert_eq!(
        missing,
        [
            "../Vales/Three Oaks",
            "Aldric Vey",
            "The Old Weir",
            "Vales/Millford"
        ]
    );
    let check = String::from_utf8(v.run(&["check"]).stdout).unwrap();
    assert!(
        check.contains("../Vales/Three Oaks: no note there (is it Hills/Three Oaks.md?)"),
        "{check}"
    );

    v.says(&["rename", "Three Oaks", "Four Oaks", "--force"]);
    v.says(&["move", "Stoke", "Hills", "--force"]);
    let read = |rel: &str| std::fs::read_to_string(v.0.path().join(rel)).unwrap();
    assert!(
        read("docs/Roads.md")
            .starts_with("[a](Hills/Stoke) [b](Hills/Four%20Oaks) [c](<Four Oaks>) [d](Mill.md)"),
        "{}",
        read("docs/Roads.md")
    );
    assert!(read("docs/Low/Wrong.md").contains("(../Vales/Three%20Oaks.md)"));
}

#[test]
fn misspelt_names_are_found_when_asked_for() {
    let v = Vault::new();
    v.put("docs/Aldric Vey.md", "The ruler.\n");
    v.put("docs/Aldric Vay.md", "Another man.\n");
    v.put("docs/One.md", "Then Aldric Vey left.\n");
    v.put("docs/Two.md", "Then Alrdic Vey left.\nThen AldricVey came.\n");
    v.put("docs/Three.md", "Then Aldric Vay left.\n");
    assert_eq!(v.lines(&["mentions", "Aldric Vey", "--names"]), ["One"]);
    assert_eq!(
        v.lines(&["mentions", "Aldric Vey", "--misspelt", "--names"]),
        ["One", "Two"]
    );
    let said = v.says(&["mentions", "Aldric Vey", "--misspelt"]);
    assert!(
        said.contains("Two:1  Then Alrdic Vey left.  [Alrdic Vey]\n"),
        "{said}"
    );
    assert!(said.ends_with("3 unlinked mentions, 2 misspelt\n"), "{said}");
    let json: serde_json::Value =
        serde_json::from_str(&v.says(&["mentions", "Aldric Vey", "--misspelt", "--first", "--json"]))
            .unwrap();
    let wrong: Vec<_> = json
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["misspelt"].as_bool().unwrap())
        .collect();
    assert_eq!(wrong, [false, true]);
    assert!(!v.says(&["mentions", "Aldric Vey", "--json"]).contains("misspelt"));
    assert!(
        !v.run(&["mentions", "Aldric Vey", "--misspelt", "--link"])
            .status
            .success()
    );
}

#[test]
fn set_without_a_value_changes_nothing() {
    let v = Vault::new();
    let before = v.says(&["get", "Stoke"]);
    for args in [
        &["set", "Stoke", "size"][..],
        &["set", "size", "--where", "settlement"],
    ] {
        let o = v.run(args);
        assert_eq!(o.status.code(), Some(2));
        assert!(err(&o).contains("lorewright remove"), "{}", err(&o));
    }
    assert_eq!(v.says(&["get", "Stoke"]), before);
    // Clearing a field is asked for.
    v.says(&["set", "Stoke", "size", ""]);
    assert_eq!(
        v.lines(&["query", "settlement && size == ''", "--names"]),
        ["Stoke"]
    );
    v.says(&["set", "Stoke", "size", "town"]);
    v.says(&["remove", "Stoke", "size"]);
    assert_eq!(
        v.lines(&["query", "settlement && size == ''", "--names"]),
        ["Stoke"]
    );
}

#[test]
fn a_new_note_holds_the_fields_it_was_given() {
    let v = Vault::new();
    let text = |name: &str| std::fs::read_to_string(v.0.path().join("docs").join(name)).unwrap();
    v.says(&["new", "settlement", "Weir", "--set", "size=town", "people="]);
    let weir = text("Weir.md");
    assert!(
        weir.contains("size: town") && weir.contains("people: ''"),
        "{weir}"
    );
    assert!(!weir.contains("region"), "{weir}");
    v.says(&["new", "settlement", "Ford", "--all-fields", "--set", "size=town"]);
    let ford = text("Ford.md");
    assert!(
        ford.contains("people: ''") && ford.contains("region: ''"),
        "{ford}"
    );
    v.put("plan.jsonl", "{\"op\":\"new\",\"traits\":[\"settlement\"],\"name\":\"Holt\",\"set\":{\"people\":\"9\"}}\n{\"op\":\"new\",\"traits\":[\"region\"],\"name\":\"Fen\",\"all_fields\":true}\n");
    v.says(&["apply", v.0.path().join("plan.jsonl").to_str().unwrap()]);
    assert_eq!(
        text("Holt.md"),
        "---\ncomponents: [settlement]\npeople: 9\n---\n# Holt\n"
    );
    assert!(text("Fen.md").contains("ruler: ''"));
    // A field left out is set like any other.
    v.says(&["set", "Holt", "region", "Greyvale"]);
    assert_eq!(v.lines(&["query", "region == [[Greyvale]]", "--names"]).len(), 3);
}
