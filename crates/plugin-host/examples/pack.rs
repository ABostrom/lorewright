//! Make packages: `cargo run --release -p lorewright-plugin-host --example pack -- <crate or workspace> <where to>`
//!
//! With `--compile <target>` (`x86_64-pc-windows-msvc`) each one's code is compiled for those
//! computers too, and put together in one file, as a release has it.

use lorewright_plugin_host::{pack, put_together};

fn main() -> Result<(), String> {
    let mut args: Vec<_> = std::env::args().skip(1).collect();
    let target = match args.iter().position(|a| a == "--compile") {
        Some(i) if i + 1 < args.len() => {
            args.remove(i);
            Some(args.remove(i))
        }
        Some(_) => return Err("--compile takes a target".into()),
        None => None,
    };
    let [from, to] = args.as_slice() else {
        return Err("give the crate and where its package goes".into());
    };
    let to = to.as_ref();
    let made = pack::build(from.as_ref(), to)?;
    if let Some(target) = target {
        pack::compile(made.iter().map(|m| to.join(&m.id)), &target)?;
        put_together(to)?;
    }
    for m in made {
        println!("{} {}: {}", m.id, m.version, m.about);
    }
    Ok(())
}
