use lorewright_extension_api::{self as lw, Extension, Finding, vault};

struct Test;

impl Extension for Test {
    fn new() -> Self {
        Test
    }

    fn run_check(&self, check: &str) -> Result<Vec<Finding>, String> {
        match check {
            "forever" => {
                let mut n: u64 = 0;
                loop {
                    n = std::hint::black_box(n.wrapping_add(1));
                }
            }
            "panics" => panic!("on purpose"),
            "linked" => Ok(vault::note_names()
                .into_iter()
                .flat_map(|n| {
                    vault::links(&n)
                        .into_iter()
                        .filter(|l| vault::note_path(l).is_none())
                        .map(move |l| Finding::new(n.clone(), format!("links to {l}, which has no note")))
                })
                .collect()),
            _ => Err(format!("no check called '{check}'")),
        }
    }

    fn run_command(&self, command: &str, args: &[String], _json: bool) -> Result<String, String> {
        if command == "repo-root" {
            // Not asked for in extension.toml: the host must refuse.
            return lw::repo::root();
        }
        if command != "echo" {
            return Err(format!("no command called '{command}'"));
        }
        let (note, field) = match args {
            [n, f] => (n, f),
            _ => return Err("usage: echo <note> <field>".into()),
        };
        lw::log(&format!("echo {note} {field}"));
        let q = vault::query("Place").unwrap_or_default();
        Ok(format!(
            "{} | {} | places: {}",
            vault::field_values(note, field).join(","),
            vault::links(note).join(","),
            q.join(",")
        ))
    }
}

lw::register_extension!(Test);
