//! `cargo run -p lorewright-plugin-host --example pack -- <crate or workspace> <where to>`

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [from, to] = args.as_slice() else {
        return Err("give the crate and where its package goes".into());
    };
    for m in lorewright_plugin_host::pack::build(from.as_ref(), to.as_ref())? {
        println!("{} {}: {}", m.id, m.version, m.about);
    }
    Ok(())
}
