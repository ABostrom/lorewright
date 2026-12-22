//! The model is too big for git: say how to get it, rather than that a file is missing.

fn main() {
    println!("cargo::rerun-if-changed=model.bin");
    if !std::path::Path::new("model.bin").exists() {
        println!(
            "cargo::error=the language model isn't here yet: run `python3 fetch.py` in the plugin's folder"
        );
    }
}
