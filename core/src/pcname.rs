//! Collision-free PC file names (SN's `CheckEx`).

use std::path::{Path, PathBuf};

/// Windows device names, lower case: no file can be called so, with or
/// without an extension.
pub(crate) const RESERVED: [&str; 25] = [
    "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1", "lpt2", "lpt3",
    "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
    "nul", "con", "aux", "prn", "conin$", "conout$", "clock$",
];

/// `name` with `_` after its part before the first dot when that part is a
/// Windows device name in any case, trailing spaces aside (`con` → `con_`,
/// `NUL.txt` → `NUL_.txt`).
pub(crate) fn not_device(name: &str) -> String {
    let stem = name.split('.').next().unwrap_or(name);
    if RESERVED.contains(&stem.trim_end().to_ascii_lowercase().as_str()) {
        format!("{stem}_{}", &name[stem.len()..])
    } else {
        name.to_string()
    }
}

fn taken(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok()
}

/// `dir/file_name` if free; otherwise characters 6-8 of the space-padded
/// 8-character base name are replaced by a 3-digit counter (000, 001, ...)
/// until the name is free. Spaces are dropped, the extension is kept.
pub fn unique(dir: &Path, file_name: &str) -> PathBuf {
    let first = dir.join(file_name);
    if !taken(&first) {
        return first;
    }
    let (base, ext) = match file_name.rfind('.') {
        Some(i) => file_name.split_at(i),
        None => (file_name, ""),
    };
    let mut padded: Vec<char> = base.chars().take(8).collect();
    padded.resize(8, ' ');
    let mut i: usize = 0;
    loop {
        let digits = format!("{i:03}");
        // Past 999 the counter takes more characters from the base.
        let keep = 8usize.saturating_sub(digits.len().max(3));
        let mut name: String = padded.iter().take(keep).collect();
        name.push_str(&digits);
        name.retain(|c| c != ' ');
        name.push_str(ext);
        let p = dir.join(name);
        if !taken(&p) {
            return p;
        }
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn console_and_clock_devices() {
        assert_eq!(not_device("CONIN$"), "CONIN$_");
        assert_eq!(not_device("conout$.txt"), "conout$_.txt");
        assert_eq!(not_device("Clock$"), "Clock$_");
        assert_eq!(not_device("clock"), "clock");
    }
}
