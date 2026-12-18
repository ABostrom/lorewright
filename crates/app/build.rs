//! Gives the Windows executable its icon and file details. GPUI embeds its own manifest.

fn main() {
    println!("cargo:rerun-if-changed=../../assets/lorewright.ico");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/lorewright.ico");
        res.set("FileDescription", "Lorewright");
        res.set("ProductName", "Lorewright");
        if let Err(e) = res.compile() {
            println!("cargo:warning=icon not embedded: {e}");
        }
    }
}
