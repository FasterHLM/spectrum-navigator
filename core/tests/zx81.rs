use zxsn_core::zx81::{self, Program};

/// Real files: `ZXSN_SOFT` = the zxart folder (holding `ZX81`). Every 7th
/// `.p` (about 330 of them) and every `.z81` (copied to a temporary folder
/// first) is parsed and listed; prints how many listed cleanly, how many
/// ended with the end marker (code or junk in the program area), how many
/// were refused by the sanity check, and the `.tzx` count by block kind.
#[test]
#[ignore]
fn sample_zxart_zx81() {
    let Some(root) = std::env::var_os("ZXSN_SOFT") else {
        eprintln!("ZXSN_SOFT not set, skipped");
        return;
    };
    let dir = std::path::Path::new(&root).join("ZX81");
    let mut files = Vec::new();
    let mut stack = vec![dir];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| ["p", "z81", "tzx"].iter().any(|k| x.eq_ignore_ascii_case(k))) {
                files.push(p);
            }
        }
    }
    files.sort();
    let tmp = tempfile::tempdir().unwrap();
    let (mut p_seen, mut tzx_ids) = (0usize, std::collections::BTreeMap::<u8, usize>::new());
    // kind -> [files, listed cleanly, end marker, refused, autostart found, of them after a SAVE line]
    let mut stats: std::collections::BTreeMap<&str, [usize; 6]> = Default::default();
    let mut odd = Vec::new();
    for (n, p) in files.iter().enumerate() {
        let ext = p.extension().unwrap().to_string_lossy().to_ascii_lowercase();
        if ext == "p" {
            p_seen += 1;
            if p_seen % 7 != 0 {
                continue;
            }
        }
        let copy = tmp.path().join(format!("{n}.{ext}"));
        std::fs::copy(p, &copy).unwrap();
        let bytes = std::fs::read(&copy).unwrap();
        if ext == "tzx" {
            // ZX81 programs on tape: block 0x19 (generalized data) and the rest.
            if let Ok(t) = zxsn_core::tzx::Tzx::parse(&bytes) {
                for b in &t.blocks {
                    *tzx_ids.entry(b.id).or_default() += 1;
                }
            }
            continue;
        }
        let kind = if ext == "p" { "p" } else { "z81" };
        let s = stats.entry(kind).or_default();
        s[0] += 1;
        assert!(zx81::has_ext(&p.to_string_lossy()));
        match Program::parse(&bytes) {
            Some(pr) => {
                let (lines, _) = pr.view_lines();
                if lines.last().is_some_and(|l| l.ends_with("are not BASIC lines --")) {
                    s[2] += 1;
                    odd.push(format!("end marker after {:?}: {}", lines.get(lines.len().saturating_sub(2)).map(|l| l.chars().take(40).collect::<String>()), p.display()));
                } else {
                    s[1] += 1;
                }
                if let Some(n) = pr.autostart() {
                    s[4] += 1;
                    // evidence: the line before is the SAVE that wrote the file
                    let at = lines.iter().position(|l| l.trim_start().starts_with(&format!("{n} "))).unwrap_or(0);
                    if at > 0 && lines[at - 1].contains("SAVE") {
                        s[5] += 1;
                    } else {
                        odd.push(format!("autostart {n} without SAVE before: {}", p.display()));
                    }
                }
            }
            None => {
                s[3] += 1;
                odd.push(format!("refused ({} bytes): {}", bytes.len(), p.display()));
            }
        }
    }
    for (k, s) in &stats {
        eprintln!(
            "{k}: {} files, {} listed cleanly, {} with bytes left before D_FILE, {} refused, {} run on load ({} right after a SAVE line)",
            s[0], s[1], s[2], s[3], s[4], s[5]
        );
    }
    eprintln!("tzx blocks by id: {tzx_ids:02X?}");
    for o in odd.iter().take(40) {
        eprintln!("  {o}");
    }
}

/// A small `.p`: `10 CLS`, a collapsed display file, one variable byte.
fn p_file() -> Vec<u8> {
    let prog = [0x00, 0x0A, 0x02, 0x00, 0xFB, 0x76];
    let mut p = vec![0u8; 0x74];
    let d_file = 0x407D + prog.len() as u16;
    let (vars, e_line) = (d_file + 25, d_file + 26);
    p[3..5].copy_from_slice(&d_file.to_le_bytes());
    p[7..9].copy_from_slice(&vars.to_le_bytes());
    p[11..13].copy_from_slice(&e_line.to_le_bytes());
    p.extend_from_slice(&prog);
    p.extend_from_slice(&[0x76; 25]);
    p.push(0x80);
    p
}

#[test]
fn p_file_goes_into_spectrum_images_as_code_at_16393() {
    use zxsn_core::copy::{import_bytes_transfer, CopyCfg};
    use zxsn_core::image::Image;
    use zxsn_core::transfer::Transfer;
    let p = p_file();
    assert!(Program::parse(&p).is_some());
    let cfg = CopyCfg::default();
    let trd = || Image::Trd(zxsn_core::trdos::TrDos::open(zxsn_core::trdos::new_trd(80, b"D").unwrap()).unwrap());
    let tap = || Image::from_bytes(Vec::new(), "tap").unwrap();
    let start = |name: &str, data: &[u8], img: Image| match &import_bytes_transfer(name, data, &img, 255, &cfg).unwrap()[..] {
        [Transfer::Zx(f)] => {
            assert_eq!(f.typ, b'C');
            assert_eq!(&f.body[..f.length as usize], data, "{name}: stored whole");
            (f.start, String::from_utf8_lossy(&f.name).trim_end().to_string())
        }
        t => panic!("{name}: {t:?}"),
    };
    let (at, name) = start("GAME.P", &p, trd());
    assert_eq!(at, 16393);
    assert!(name.eq_ignore_ascii_case("game"), "{name}");
    assert_eq!(start("game.p", &p, tap()).0, 16393);
    // not a sane program, or not named .p: the usual start
    let mut bad = p.clone();
    bad[3..5].copy_from_slice(&0x1000u16.to_le_bytes());
    assert_eq!(start("bad.p", &bad, trd()).0, cfg.hobeta_start_addr);
    assert_eq!(start("game.bin", &p, trd()).0, cfg.hobeta_start_addr);
}
