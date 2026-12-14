//! Env-driven sweep over a sample tree: `SN_SWEEP_DIR=<dir> cargo test -p
//! zxsn-core --test disk_sweep -- --ignored --nocapture`. Every FDI, D80, D40
//! and DSK file under the tree is read (never written) and opened from memory;
//! the counts per format and the errors grouped by message are printed.
//! `SN_SWEEP_OUT=<file>` also writes one `ext<TAB>result<TAB>path` line per file.
//! `SN_SWEEP_EXTS=all` (or a list, `trd,scl`) takes other formats too.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use zxsn_core::copy::CopyCfg;
use zxsn_core::image::Image;

const EXTS: [&str; 4] = ["fdi", "d80", "d40", "dsk"];
/// Every image format SN opens (`SN_SWEEP_EXTS=all`).
const ALL: &[&str] = &[
    "trd", "scl", "fdi", "fdd", "tap", "tzx", "dsk", "d80", "d40", "mbd", "mbh", "mgt", "sad", "img", "mdv", "win",
    "nex", "mdr", "spg", "rom", "dck", "p", "z81", "o", "z80", "sna", "snx", "szx", "opd", "kdi", "udi", "td0",
];

fn exts() -> Vec<String> {
    match std::env::var("SN_SWEEP_EXTS").as_deref() {
        Ok("all") => ALL.iter().map(|s| s.to_string()).collect(),
        Ok(list) if !list.is_empty() => list.split(',').map(|s| s.trim().to_ascii_lowercase()).collect(),
        _ => EXTS.iter().map(|s| s.to_string()).collect(),
    }
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let exts = exts();
    walk_in(dir, &exts, out);
}

fn walk_in(dir: &Path, exts: &[String], out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk_in(&p, exts, out);
        } else if p
            .extension()
            .and_then(|x| x.to_str())
            .is_some_and(|x| exts.iter().any(|e| x.eq_ignore_ascii_case(e)))
        {
            out.push(p);
        }
    }
}

/// The error text with digits folded, so one cause groups as one line.
fn group(msg: &str) -> String {
    msg.chars().map(|c| if c.is_ascii_digit() { '#' } else { c }).collect()
}

fn kind(img: &Image) -> &'static str {
    match img {
        Image::Trd(_) => "TRD",
        Image::Fdi(_) => "FDI",
        Image::Fdd(_) => "FDD",
        Image::Sec(_) => "UDI/TD0",
        Image::Scl(_) => "SCL",
        Image::Tap(_) => "TAP",
        Image::Dsk(_) => "+3DOS",
        Image::Tzx(_) => "TZX",
        Image::Mdos(_) => "MDOS",
        Image::Bsdos(_) => "BS-DOS",
        Image::Mgt(_) => "MGT",
        Image::Qdos(_) => "QDOS",
        Image::Isdos(_) => "IS-DOS",
        Image::Opus(_) => "Opus",
        Image::Kdi(_) => "KDI",
        Image::Snap(_) => "Snapshot",
        Image::Prog(_) => "Program",
        _ => "other",
    }
}

#[test]
#[ignore]
fn sweep_disk_images() {
    let Ok(dir) = std::env::var("SN_SWEEP_DIR") else {
        eprintln!("SN_SWEEP_DIR not set");
        return;
    };
    let mut files = Vec::new();
    walk(Path::new(&dir), &mut files);
    files.sort();
    let mut totals: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut kinds: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    let mut causes: BTreeMap<(String, String), (usize, String)> = BTreeMap::new();
    let mut lines = String::new();
    for p in &files {
        let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
        let Ok(bytes) = std::fs::read(p) else { continue };
        let t = totals.entry(ext.clone()).or_default();
        t.0 += 1;
        let res = match Image::from_bytes(bytes, &ext) {
            Ok(img) => {
                let k = kind(&img).to_string();
                *kinds.entry(ext.clone()).or_default().entry(k.clone()).or_default() += 1;
                let e = img.entries();
                let cfg = CopyCfg::default();
                let loads = (0..e.len()).filter(|&i| img.load_transfer(i, &cfg).is_ok()).count();
                let crc = match &img {
                    Image::Sec(t) if !t.disk.crc_ok() => " crc=bad",
                    Image::Isdos(d) if d.crc_error() => " crc=bad",
                    _ => "",
                };
                if !crc.is_empty() {
                    *kinds.entry(ext.clone()).or_default().entry("CRC error".into()).or_default() += 1;
                }
                let names: Vec<String> = e.iter().take(4).map(|x| x.name.trim_end().to_string()).collect();
                format!("ok {k}{crc} files={} loads={loads} [{}]", e.len(), names.join("|"))
            }
            Err(e) => {
                t.1 += 1;
                let g = group(&e.to_string());
                let c = causes.entry((ext.clone(), g.clone())).or_insert((0, p.display().to_string()));
                c.0 += 1;
                format!("err {g}")
            }
        };
        lines.push_str(&format!("{ext}\t{res}\t{}\n", p.display()));
    }
    for (ext, (n, bad)) in &totals {
        println!("{ext}: {n} files, {} open, {bad} fail", n - bad);
        for (k, c) in kinds.get(ext).into_iter().flatten() {
            println!("    as {k}: {c}");
        }
    }
    let mut v: Vec<_> = causes.into_iter().collect();
    v.sort_by(|a, b| a.0 .0.cmp(&b.0 .0).then(b.1 .0.cmp(&a.1 .0)));
    for ((ext, g), (c, ex)) in v {
        println!("{ext}\t{c}\t{g}\t{ex}");
    }
    if let Ok(out) = std::env::var("SN_SWEEP_OUT") {
        std::fs::write(out, lines).unwrap();
    }
}
