//! eframe opens links through `webbrowser`, which links `shlwapi`; the Rust
//! windows-gnu toolchain has no import library for it. `build.ps1` copies
//! `libshlwapi.a` from w64devkit into `gnu-tools`, searched here.
//! On Windows-gnu the application icon is also embedded (see `assets/embed_icon.rs`).

#[allow(dead_code)]
#[path = "../assets/icon.rs"]
mod icon;
#[path = "../assets/embed_icon.rs"]
mod embed_icon;

fn main() {
    let windows_gnu = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu");
    if windows_gnu {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("gnu-tools");
        println!("cargo:rustc-link-search=native={}", dir.display());
    }
    embed_icon::embed();
    println!("cargo:rerun-if-changed=build.rs");
}
