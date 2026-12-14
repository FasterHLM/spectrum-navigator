//! Build-script helper: embeds the icon from `icon.rs` into the executable when
//! the target is Windows-gnu. The `.res` file is written by Rust and converted to a
//! COFF object by `windres` (MinGW binutils; `build.ps1` copies it into `gnu-tools`).
//! Without windres the build goes on with a warning and the exe has no icon.

use std::path::PathBuf;
use std::process::Command;

pub fn embed() {
    println!("cargo:rerun-if-changed=../assets/icon.rs");
    println!("cargo:rerun-if-changed=../assets/embed_icon.rs");
    println!("cargo:rerun-if-env-changed=WINDRES");
    let windows_gnu = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu");
    if !windows_gnu {
        return;
    }
    // A windres that appears on PATH later must be picked up.
    println!("cargo:rerun-if-env-changed=PATH");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    let res = out.join("sn-icon.res");
    let obj = out.join("sn-icon.o");
    if let Err(e) = std::fs::write(&res, super::icon::res()) {
        println!("cargo:warning=icon: cannot write {}: {e}; building without the icon", res.display());
        return;
    }
    let windres = std::env::var("WINDRES").unwrap_or_else(|_| "windres".into());
    let result = Command::new(&windres)
        .args(["-J", "res", "-O", "coff", "-i"])
        .arg(&res)
        .arg("-o")
        .arg(&obj)
        .output();
    match result {
        Ok(o) if o.status.success() => println!("cargo:rustc-link-arg-bins={}", obj.display()),
        Ok(o) => println!(
            "cargo:warning=icon: {windres} failed ({}): {}; building without the icon",
            o.status,
            String::from_utf8_lossy(&o.stderr).trim()
        ),
        Err(e) => println!("cargo:warning=icon: {windres} not found ({e}); building without the icon"),
    }
}
