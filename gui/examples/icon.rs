//! Writes `assets/sn.ico` (16, 32, 48, 64, 128, 256 px) and `assets/sn.png` (256 px)
//! from `assets/icon.rs`: `cargo run -p zxsn-gui --example icon`.
//! A test in `gui/src/main.rs` checks that the committed files are up to date.

#[allow(dead_code)] // res() is for the build scripts
#[path = "../../assets/icon.rs"]
mod icon;

fn main() -> std::io::Result<()> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("assets");
    std::fs::write(dir.join("sn.ico"), icon::ico())?;
    std::fs::write(dir.join("sn.png"), icon::png_rgba(&icon::app_icon(256), 256))?;
    println!("written {}", dir.display());
    Ok(())
}
