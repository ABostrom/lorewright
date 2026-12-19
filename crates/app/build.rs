//! Gives the Windows executable its icon and file details. GPUI embeds its own manifest.
//!
//! Goes by the target, not the host, so a Windows build cross-compiled on Linux
//! (`scripts/release-local.sh`, using MinGW's `windres`) gets its icon too.

fn main() {
    println!("cargo:rerun-if-changed=../../assets/lorewright.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/lorewright.ico");
        res.set("FileDescription", "Lorewright");
        res.set("ProductName", "Lorewright");
        if let Err(e) = res.compile() {
            println!("cargo:warning=icon not embedded: {e}");
        }
    }
}
