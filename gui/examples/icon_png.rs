//! Writes the application icon as a PNG for the macOS and Linux packages:
//! `cargo run -p zxsn-gui --example icon_png -- <out.png> <side>` (pixels, 16..=1024;
//! 1024 for the macOS `.icns`). The picture is `icon::app_icon`: the pixel art on a
//! black rounded square with a soft shadow, as macOS draws app icons.

#[allow(dead_code)] // only app_icon() and png_rgba() are used here
#[path = "../../assets/icon.rs"]
mod icon;

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = args.first().map_or("sn-512.png", String::as_str);
    let side = args.get(1).and_then(|s| s.parse().ok()).filter(|s| (16..=1024).contains(s)).unwrap_or(512);
    std::fs::write(out, icon::png_rgba(&icon::app_icon(side), side as u32))?;
    println!("written {out} ({side} px)");
    Ok(())
}
