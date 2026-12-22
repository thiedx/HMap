use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=hmap.exe.manifest");

    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let profile = std::env::var("PROFILE").unwrap_or_default();

    // Embed the UAC + PerMonitorV2 DPI manifest into release MSVC binaries so HMap
    // runs elevated on Windows and UIPI never blocks HWND_TOPMOST or GetAsyncKeyState
    // above elevated EAC/Steam game windows.
    if target_os == "windows" && target_env == "msvc" && profile == "release" {
        let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
        let manifest = PathBuf::from(manifest_dir).join("hmap.exe.manifest");
        println!("cargo:rustc-link-arg-bin=hmap=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bin=hmap=/MANIFESTUAC:NO");
        println!(
            "cargo:rustc-link-arg-bin=hmap=/MANIFESTINPUT:{}",
            manifest.display()
        );
    }
}
