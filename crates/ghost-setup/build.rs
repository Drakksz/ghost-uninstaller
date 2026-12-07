use std::env;
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;

fn main() {
    println!("cargo::rustc-check-cfg=cfg(has_embedded_payload)");

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .unwrap()
        .to_path_buf();
    let release_exe = workspace_root.join(r"target\release\ghost-uninstaller.exe");
    println!("cargo:rerun-if-changed={}", release_exe.display());

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let payload_out = out_dir.join("ghost_payload.zlib");

    if release_exe.is_file() {
        let raw = fs::read(&release_exe).expect("failed to read release ghost-uninstaller.exe");
        let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
        encoder.write_all(&raw).expect("failed to compress payload");
        let compressed = encoder.finish().expect("failed to finish payload compression");
        let mut f = File::create(&payload_out).expect("failed to write compressed payload");
        f.write_all(&compressed).expect("failed to write payload bytes");
        println!("cargo:rustc-cfg=has_embedded_payload");
    } else {
        fs::write(&payload_out, []).expect("failed to create placeholder payload");
    }

    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../ghost-ui/assets/ghost.ico");
        res.set("ProductName", "Ghost Uninstaller Setup");
        res.set(
            "FileDescription",
            "Ghost Uninstaller — Native Windows 11 Setup Installer",
        );
        res.set(
            "LegalCopyright",
            "Copyright (c) 2026 Drakksz & Ghost Uninstaller Contributors (MIT License)",
        );
        if let Err(e) = res.compile() {
            println!("cargo:warning=Could not compile setup icon resource: {e}");
        }
    }
}
