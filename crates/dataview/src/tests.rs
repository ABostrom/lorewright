use std::path::PathBuf;

use lorewright_core::note::Note;

use super::*;

const NOTES: &[(&str, &str)] = &[
    (
        "Languages/Orcish.md",
        "---\ntags:\n  - language\n  - spoken/orc\nlanguage-family: \"[[Nettlish]]\"\nspoken-by:\n  - \"[[Orc]]\"\n  - \"[[Goblin]]\"\nage: 900\ncreated: '2023-06-18'\nscript: ''\n---\n\n# Orcish\n\nRitual tongue. See [[Orc]].\n",
    ),
    (
        "Languages/Roots/Nettlish.md",
        "---\ntags: [language]\nspoken-by: []\nage: 2000\ncreated: 2024-01-05\n---\nThe old one. #ancient\n",
    ),
    (
        "People/Orc.md",
        "---\ncomponents: [race]\naliases: [Green | Folk]\n---\n**Home Town**:: [[Pelmoor]]\n%% secret:: [[Nettlish]] %%\nLives long [lifespan:: 60] years.\n",
    ),
    (
        "Story/Session.md",
        "# Session\n\n## Prep\n- [ ] Draw the map [due:: 2026-12-20]\n    - [x] Find paper\n- [x] Read notes\n- just a line\n\n```\n- [ ] not a task\n```\n## After\n- [ ] Pay the piper 📅 2026-12-24\n",
    ),
];

fn vault() -> Vault {
    // The disk gives them in any order; a query answers by path.
    let notes = [0, 3, 2, 1]
        .iter()
        .map(|&i| &NOTES[i])
        .map(|(rel, text)| Note::parse(rel.to_string(), text))
        .collect();
    Vault::assemble(PathBuf::from("/v"), PathBuf::from("/v/docs"), notes, vec![])
}

/// What a query on the page `Orcish` answers, on 22 December 2026.
fn ask(q: &str) -> String {
    let v = vault();
    let now = Date::read("2026-12-22T18:30").unwrap();
    let world = World::new(&v, crate::pages::Read::new(&v), Some(0), now);
    match lang::query(q).and_then(|q| run::run(&q, &world)) {
        Ok(t) => t,
        Err(e) => format!("ERR {e}"),
    }
}

/// One expression's value, on the same page.
fn value(e: &str) -> String {
    let v = vault();
    let world = World::new(
        &v,
        crate::pages::Read::new(&v),
        Some(0),
        Date::read("2026-12-22T18:30").unwrap(),
    );
    let row = Row {
        page: Some(0),
        ..Default::default()
    };
    match lang::expression(e).and_then(|e| eval::Env::new(&world, &row).eval(&e)) {
        Ok(v) => v.text(&world),
        Err(e) => format!("ERR {e}"),
    }
}

#[test]
fn the_languages_table() {
    // A query from a real vault, spaces and all.
    let t = ask(
        " TABLE WITHOUT ID file.link as Language, spoken-by, language-family, script, nothing FROM #language ",
    );
    assert_eq!(
        t,
        "| Language | spoken-by | language-family | script | nothing |\n\
         | --- | --- | --- | --- | --- |\n\
         | [[Orcish]] | [[Orc]], [[Goblin]] | [[Nettlish]] |  | - |\n\
         | [[Nettlish]] |  | - | - | - |"
    );
}

#[test]
fn tables_sort_filter_and_count() {
    let t = ask(
        "TABLE age AS \"How | old\"\nFROM \"Languages\"\nWHERE age > 100 AND created < date(2024-06-01)\nSORT age DESC\nLIMIT 1",
    );
    assert_eq!(
        t,
        "| File (1) | How \\| old |\n| --- | --- |\n| [[Nettlish]] | 2000 |"
    );
    assert_eq!(ask("table age where age > 5000"), "*No results for this query.*");
}

#[test]
fn sources() {
    let l = |from: &str| {
        ask(&format!("LIST FROM {from}"))
            .replace("- ", "")
            .replace('\n', " ")
    };
    assert_eq!(l("#spoken"), "[[Orcish]]");
    assert_eq!(l("#spoke"), "*No results for this query.*");
    assert_eq!(l("#language and -#ancient"), "[[Orcish]]");
    assert_eq!(l("\"docs/People\" or #ancient"), "[[Nettlish]] [[Orc]]");
    assert_eq!(l("\"People/Orc\""), "[[Orc]]");
    // A link inside a comment doesn't count.
    assert_eq!(l("[[Nettlish]]"), "[[Orcish]]");
    assert_eq!(l("[[Orc]] and !\"Story\""), "[[Orcish]]");
    assert_eq!(l("outgoing([[Orcish]])"), "[[Nettlish]] [[Orc]]");
    assert_eq!(l("outgoing([[]])"), "[[Nettlish]] [[Orc]]");
}

#[test]
fn lists_and_groups() {
    assert_eq!(
        ask("LIST spoken-by FROM #language"),
        "- [[Orcish]]:\n    - [[Orc]]\n    - [[Goblin]]\n- [[Nettlish]]:"
    );
    assert_eq!(
        ask("LIST rows.file.link FROM \"Languages\" or \"People\" GROUP BY split(file.folder, \"/\")[0]"),
        "- Languages:\n    - [[Orcish]]\n    - [[Nettlish]]\n- People:\n    - [[Orc]]"
    );
    assert_eq!(
        ask(
            "TABLE length(rows) AS Notes, sum(rows.age) AS Years FROM #language GROUP BY split(file.folder, \"/\")[0] AS Folder"
        ),
        "| Folder (1) | Notes | Years |\n| --- | --- | --- |\n| Languages | 2 | 2900 |"
    );
    assert_eq!(
        ask("TABLE WITHOUT ID who, file.name FROM #language FLATTEN spoken-by AS who WHERE who"),
        "| who | file.name |\n| --- | --- |\n| [[Orc]] | Orcish |\n| [[Goblin]] | Orcish |"
    );
}

#[test]
fn tasks_keep_their_place() {
    assert_eq!(
        ask("TASK"),
        "**[[Session]]**\n\n- [ ] Draw the map [due:: 2026-12-20]\n    - [x] Find paper\n- [x] Read notes\n- [ ] Pay the piper 📅 2026-12-24"
    );
    assert_eq!(
        ask("TASK WHERE !completed AND due < date(today)"),
        "**[[Session]]**\n\n- [ ] Draw the map [due:: 2026-12-20]\n    - [x] Find paper"
    );
    assert_eq!(
        ask("TASK WHERE !completed GROUP BY section"),
        "**[[Session#After|Session > After]]**\n\n- [ ] Pay the piper 📅 2026-12-24\n\n\
         **[[Session#Prep|Session > Prep]]**\n\n- [ ] Draw the map [due:: 2026-12-20]\n    - [x] Find paper"
    );
    // Lines are the file's own.
    assert_eq!(
        ask("TABLE WITHOUT ID file.tasks.line FROM \"Story\""),
        "| file.tasks.line |\n| --- |\n| 4, 5, 6, 13 |"
    );
}

#[test]
fn fields_written_in_the_text() {
    assert_eq!(
        ask("TABLE home-town, lifespan, secret FROM \"People\""),
        "| File (1) | home-town | lifespan | secret |\n| --- | --- | --- | --- |\n| [[Orc]] | [[Pelmoor]] | 60 | - |"
    );
}

#[test]
fn expressions() {
    for (e, want) in [
        ("1 + 2 * 3 - 4 / 8", "6.5"),
        ("0.1 + 0.2", "0.3"),
        ("-age", "-900"),
        ("this.file.name + \"!\"", "Orcish!"),
        ("language-family.age", "2000"),
        ("[[Nettlish]] = language-family", "true"),
        ("spoken-by[0]", "[[Orc]]"),
        ("contains(spoken-by, [[Orc]])", "true"),
        ("contains(file.tags, \"#spoken\")", "true"),
        ("file.tags", "#language, #spoken, #spoken/orc"),
        ("file.etags", "#language, #spoken/orc"),
        ("file.inlinks", ""),
        ("[[Orc]].file.inlinks", "[[Orcish]]"),
        ("file.outlinks", "[[Nettlish]], [[Orc]], [[Goblin]]"),
        ("created", "June 18, 2023"),
        (
            "dateformat(created, \"yyyy-MM-dd EEE 'at' W\")",
            "2023-06-18 Sun at 24",
        ),
        ("date(today) - date(2024-12-20)", "2 years, 2 days"),
        ("(date(today) - date(2024-12-20)).days", "732"),
        ("date(2024-01-31) + dur(1 month)", "February 29, 2024"),
        ("date(eom)", "December 31, 2026"),
        ("date(sow)", "December 21, 2026"),
        ("dur(36 hours)", "1 day, 12 hours"),
        ("durationformat(dur(\"1d 3h\"), \"h 'hours'\")", "27 hours"),
        ("choice(age > 500, \"old\", \"young\")", "old"),
        ("default(nothing, \"none\")", "none"),
        (
            "join(map(spoken-by, (x) => upper(x.file.name)), \" & \")",
            "ORC &",
        ),
        ("filter([1, 2, 3], (x) => x > 1)", "2, 3"),
        ("sort([3, 1, 2])", "1, 2, 3"),
        ("round(2.456, 2)", "2.46"),
        ("max(1, 5, 2)", "5"),
        ("link(\"Orc\", \"the orcs\")", "[[Orc|the orcs]]"),
        ("regexreplace(\"a1b2\", \"[0-9]\", \"\")", "ab"),
        ("nothing + 1", "-"),
        ("true + 1", "ERR “+” can't join a boolean and a number"),
        ("[1, 2][5]", "-"),
        ("slice([1, 2, 3], -2)", "2, 3"),
        ("!nothing and script = \"\"", "true"),
    ] {
        assert_eq!(value(e), want, "{e}");
    }
}

#[test]
fn a_query_that_cannot_run_says_why() {
    for (q, want) in [
        ("CALENDAR file.day", "CALENDAR"),
        ("LIST WHERE meta(x)", "meta()"),
        ("FROM #x", "starts with TABLE"),
        ("TABLE a FROM", "FROM needs"),
        ("TABLE a FROM csv(\"x.csv\")", "CSV"),
        ("LIST WHERE (a", "expected “)”"),
        ("LIST WHERE a b", "“b” doesn't fit"),
        ("LIST WHERE length(file.link) > 1", "length()"),
        ("LIST WHERE \"open", "never closed"),
    ] {
        let said = ask(q);
        assert!(said.starts_with("ERR") && said.contains(want), "{q}: {said}");
    }
    let deep = format!("LIST WHERE {}1", "(".repeat(5000));
    assert!(ask(&deep).contains("nested"));
}

#[test]
fn blocks_in_a_note() {
    let v = vault();
    let d = |md: &str| draw(md, &v, Some(0));
    assert_eq!(
        d("Before\n```dataview\nLIST FROM #ancient\n```\nAfter `= this.age` and `= 5` and `==`.\n"),
        "Before\n\n- [[Nettlish]]\n\nAfter 900 and `= 5` and `==`.\n"
    );
    // In a callout the answer stays in it.
    assert_eq!(
        d("> [!info] Old\n> ```dataview\n> LIST FROM #ancient\n> ```\n"),
        "> [!info] Old\n> \n> - [[Nettlish]]\n> \n"
    );
    let bad = d("```dataview\nLIST FROM nowhere\n```");
    assert!(
        bad.contains("> [!warning] This Dataview query can't be shown\n> FROM needs"),
        "{bad}"
    );
    assert!(bad.contains("```dataview\nLIST FROM nowhere\n```"), "{bad}");
    assert!(d("```dataviewjs\ndv.pages()\n```\n").contains("JavaScript"));
    // Left as written: other code, an example within a longer fence, a block with no end yet.
    for same in [
        "```rust\nlet a = `= this.age`;\n```\n",
        "````md\n```dataview\nLIST\n```\n````\n",
        "Text\n```dataview\nLIST FROM #anc",
        "``` `= dataview` ```",
    ] {
        assert_eq!(d(same), same);
    }
}

#[test]
fn a_public_page_asks_only_the_public_vault() {
    let mut v = vault();
    v.put(
        "People/Bix.md",
        Some("---\ncomponents: [character]\nknows:\n  - \"[[Orc]]\"\n  - \"[[Session]]\"\nplan: \"[[Session]]\"\n---\nSee [[Session]] and [[Nobody]].\n"),
    );
    let public = Reader::new(&v, Trust::Public);
    let task = "```dataview\nTASK\n```\n";
    assert!(draw(task, &v, None).contains("Draw the map"));
    assert!(
        !public.draw(task, None).contains("Draw the map"),
        "Story/ is the GM's"
    );
    let ask = "```dataview\nTABLE knows, plan, file.outlinks FROM \"People/Bix\"\n```\n";
    assert!(draw(ask, &v, None).contains("[[Session]]"));
    let said = public.draw(ask, None);
    assert!(
        said.contains("| [[Bix]] | [[Orc]] | - | [[Orc]], [[Nobody]] |"),
        "{said}"
    );
}

#[test]
fn dates_come_and_go() {
    for s in [
        "0412-03-01",
        "1600-02-29",
        "1969-12-31",
        "2000-12-31",
        "9999-01-01",
    ] {
        assert_eq!(Date::read(s).unwrap().format("yyyy-MM-dd"), s);
    }
    assert!(Date::read("2023-02-29").is_none() && Date::read("2023-13-01").is_none());
    assert_eq!(Date::read("2026-12-22").unwrap().weekday(), 2);
    assert_eq!(
        Date::read("2026-12-22T18:05").unwrap().format("h:mm a"),
        "6:05 PM"
    );
}

#[test]
fn one_reader_answers_each_note_as_its_own() {
    let mut v = vault();
    v.put("Inn.md", Some("door:: [[#Cellar]]\n# Cellar\n"));
    let all = Reader::new(&v, Trust::Full);
    let ask = |note: usize| all.draw("`= this.file.name` `= [[Inn]].door`", Some(note));
    let (orcish, inn) = (
        ask(v.index_of("Languages/Orcish.md").unwrap()),
        ask(v.index_of("Inn.md").unwrap()),
    );
    assert!(
        orcish.contains("Orcish") && inn.starts_with("Inn"),
        "{orcish} {inn}"
    );
    // A page's link to a part of itself is the same link, whoever asks first.
    assert_eq!(orcish.trim_start_matches("Orcish"), inn.trim_start_matches("Inn"));
}
