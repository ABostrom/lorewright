//! Gives the Windows executable its icon, manifest and file details.

fn main() {
    println!("cargo:rerun-if-changed=../../assets/lorewright.ico");
    println!("cargo:rerun-if-changed=../../assets/lorewright.manifest.xml");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/lorewright.ico");
        // GPUI needs Common Controls v6 and per-monitor DPI awareness; its own manifest only reaches
        // its own examples, so the app carries one.
        res.set_manifest_file("../../assets/lorewright.manifest.xml");
        res.set("FileDescription", "Lorewright");
        res.set("ProductName", "Lorewright");
        if let Err(e) = res.compile() {
            println!("cargo:warning=icon not embedded: {e}");
        }
    }
}
