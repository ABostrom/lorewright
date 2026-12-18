// Build the browser app with the core as WebAssembly when web/pkg holds it (CI builds it first).
fn main() {
    println!("cargo::rustc-check-cfg=cfg(lorewright_wasm)");
    println!("cargo::rerun-if-changed=web/pkg/lorewright_web_bg.wasm");
    if std::path::Path::new("web/pkg/lorewright_web_bg.wasm").exists() {
        println!("cargo::rustc-cfg=lorewright_wasm");
    }
}
