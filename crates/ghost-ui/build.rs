fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/ghost.ico");
        res.set("ProductName", "Ghost Uninstaller");
        res.set("FileDescription", "Ghost Uninstaller — Obsidian Dark Windows Uninstaller & Privacy Suite");
        res.set("LegalCopyright", "Copyright (c) 2026 Drakksz & Ghost Uninstaller Contributors (MIT License)");
        if let Err(e) = res.compile() {
            println!("cargo:warning=Could not compile Windows icon resource: {e}");
        }
    }
}
