use zxsn_core::catalog;
use zxsn_core::copy::{export_bytes, CopyCfg};
use zxsn_core::image::Image;
use zxsn_core::nex::{self, Nex, PartKind, ScreenKind};
use zxsn_core::transfer::Transfer;
use zxsn_core::Error;

/// A NEX file: `version` ("V1.2"), the banks in the file, screen flags,
/// the blocks between the header and the banks, the extra bytes after them.
/// Bank `b` is filled with `b`, header fields as noted.
fn build(version: &str, banks: &[u8], flags: u8, pre: &[u8], extra: &[u8]) -> Vec<u8> {
    let mut h = vec![0u8; 512];
    h[..4].copy_from_slice(b"Next");
    h[4..8].copy_from_slice(version.as_bytes());
    h[9] = banks.len() as u8;
    h[10] = flags;
    h[11] = 3;
    h[12..14].copy_from_slice(&0xFFFEu16.to_le_bytes());
    h[14..16].copy_from_slice(&0x8000u16.to_le_bytes());
    for &b in banks {
        h[18 + b as usize] = 1;
    }
    h[135..138].copy_from_slice(&[3, 1, 10]);
    h[139] = 7;
    let mut out = h;
    out.extend_from_slice(pre);
    for b in nex::BANK_ORDER {
        if banks.contains(&b) {
            out.extend(std::iter::repeat_n(b, nex::BANK_LEN));
        }
    }
    out.extend_from_slice(extra);
    out
}

fn names(n: &Nex) -> Vec<String> {
    n.parts.iter().map(|p| p.kind.name()).collect()
}

#[test]
fn bank_order_and_rows() {
    let bytes = build("V1.1", &[0, 2, 5, 9], 0, &[], b"tail");
    let n = Nex::parse(bytes.clone()).unwrap();
    assert_eq!(n.header.version, "V1.1");
    assert_eq!(names(&n), ["header", "bank 5", "bank 2", "bank 0", "bank 9", "extra"]);
    assert_eq!(n.data(0).unwrap(), &bytes[..512]);
    assert!(n.data(1).unwrap().iter().all(|&b| b == 5));
    assert_eq!(n.data(1).unwrap().len(), 16384);
    assert!(n.data(4).unwrap().iter().all(|&b| b == 9));
    assert_eq!(n.data(5).unwrap(), b"tail");
    assert_eq!(n.parts[2].offset, 512 + 16384);
    assert!(n.notes.is_empty(), "{:?}", n.notes);
    assert_eq!(n.header.pc, 0x8000);
    assert_eq!(n.header.sp, 0xFFFE);
    assert_eq!(n.header.entry_bank, 7);
}

#[test]
fn screens_and_palette() {
    // Layer 2 with a palette, then ULA: palette, L2, ULA in this order.
    let mut pre = vec![0xAA; 512];
    pre.extend(vec![1u8; 49152]);
    pre.extend(vec![2u8; 6912]);
    let n = Nex::parse(build("V1.2", &[5], 0x01 | 0x02, &pre, &[])).unwrap();
    assert_eq!(names(&n), ["header", "palette", "screen L2", "screen ULA", "bank 5"]);
    assert_eq!(n.data(2).unwrap().len(), 49152);
    assert!(n.data(3).unwrap().iter().all(|&b| b == 2));
    // No palette flag: no palette block.
    let pre = vec![1u8; 49152];
    let n = Nex::parse(build("V1.2", &[5], 0x81, &pre, &[])).unwrap();
    assert_eq!(names(&n), ["header", "screen L2", "bank 5"]);
    // ULA alone has no palette even without the flag.
    let n = Nex::parse(build("V1.2", &[], 0x02, &[0; 6912], &[])).unwrap();
    assert_eq!(names(&n), ["header", "screen ULA"]);
    // LoRes takes a palette; HiRes and HiCol do not.
    let mut pre = vec![0; 512];
    pre.extend(vec![0; 12288 * 3]);
    let n = Nex::parse(build("V1.2", &[], 0x04 | 0x08 | 0x10, &pre, &[])).unwrap();
    assert_eq!(names(&n), ["header", "palette", "screen LoRes", "screen HiRes", "screen HiCol"]);
    assert_eq!(n.parts[2].kind, PartKind::Screen(ScreenKind::LoRes));
}

#[test]
fn v13_fields() {
    // Layer 2 320x256 with a palette, copper, banks offset and a CRC.
    let mut pre = vec![0; 512];
    pre.extend(vec![7u8; 81920]);
    pre.extend(vec![9u8; 2048]);
    let mut b = build("V1.3", &[5, 2], 0x40, &pre, &[]);
    b[152] = 1;
    b[153] = 1;
    let off = (512 + pre.len()) as u32;
    b[144..148].copy_from_slice(&off.to_le_bytes());
    b[143] = 1;
    let mut crc_data = b[512..].to_vec();
    crc_data.extend_from_slice(&b[..508]);
    let crc = nex::crc32c(&crc_data);
    b[508..512].copy_from_slice(&crc.to_le_bytes());
    let n = Nex::parse(b.clone()).unwrap();
    assert_eq!(names(&n), ["header", "palette", "screen L2 320", "copper", "bank 5", "bank 2"]);
    assert_eq!(n.crc_ok(), Some(true));
    assert!(n.notes.is_empty(), "{:?}", n.notes);
    let text = n.header_lines().join("\n");
    assert!(text.contains("CRC-32C:        ok"), "{text}");
    assert!(text.contains("Copper:"), "{text}");
    // A broken CRC is reported, the file still opens.
    b[600] ^= 1;
    let n = Nex::parse(b).unwrap();
    assert_eq!(n.crc_ok(), Some(false));
    assert!(n.header_lines().join("\n").contains("CRC-32C:        bad"));
    // 640x256 and tilemap (whose screen lives in bank 5: no block of its own).
    let mut pre = vec![0; 512];
    pre.extend(vec![0; 81920]);
    let mut b = build("V1.3", &[5], 0x40, &pre, &[]);
    b[152] = 2;
    assert_eq!(names(&Nex::parse(b).unwrap()), ["header", "palette", "screen L2 640", "bank 5"]);
    let mut b = build("V1.3", &[5], 0x40, &[0; 512], &[]);
    b[152] = 3;
    b[154..158].copy_from_slice(&[0xA1, 0, 0x6C, 0x2C]);
    let n = Nex::parse(b).unwrap();
    assert_eq!(names(&n), ["header", "palette", "bank 5"]);
    assert!(n.header_lines().join("\n").contains("Tilemap"));
}

#[test]
fn v12_ignores_v13_fields() {
    // A V1.2 file with junk where V1.3 has copper and screen2: no copper block.
    let mut b = build("V1.2", &[5], 0, &[], &[]);
    b[153] = 1;
    b[152] = 1;
    let n = Nex::parse(b).unwrap();
    assert_eq!(names(&n), ["header", "bank 5"]);
}

#[test]
fn header_text() {
    let mut b = build("V1.2", &[5, 2, 0], 0x02, &[0; 6912], &[]);
    b[8] = 1;
    b[140..142].copy_from_slice(&0x5B00u16.to_le_bytes());
    let n = Nex::parse(b).unwrap();
    let t = n.header_lines().join("\n");
    for s in ["NEX V1.2", "1792K", "5 2 0", "PC #8000", "SP #FFFE", "entry bank 7", "Border colour:  3", "3.1.10", "ULA", "#5B00"] {
        assert!(t.contains(s), "{s} in\n{t}");
    }
    // PC 0: load only; file handle 1: in BC.
    let mut b = build("V1.0", &[], 0, &[], &[]);
    b[14] = 0;
    b[15] = 0;
    b[140] = 1;
    let t = Nex::parse(b).unwrap().header_lines().join("\n");
    assert!(t.contains("load only"), "{t}");
    assert!(t.contains("in BC"), "{t}");
}

#[test]
fn truncated_files() {
    let b = build("V1.1", &[5, 2, 0], 0, &[], &[]);
    // In the middle of bank 2: bank 5 whole, bank 2 cut, bank 0 missing.
    let cut = b[..512 + 16384 + 100].to_vec();
    let n = Nex::parse(cut).unwrap();
    assert_eq!(names(&n), ["header", "bank 5", "bank 2"]);
    assert_eq!(n.parts[2].len, 100);
    assert!(n.parts[2].is_short());
    let notes = n.notes.join("\n");
    assert!(notes.contains("bank 2"), "{notes}");
    assert!(notes.contains("0"), "{notes}");
    // Only the header.
    let n = Nex::parse(b[..512].to_vec()).unwrap();
    assert_eq!(names(&n), ["header"]);
    assert!(!n.notes.is_empty());
    // A short header or no signature: errors.
    assert!(Nex::parse(b[..300].to_vec()).is_err());
    let mut bad = b.clone();
    bad[0] = b'X';
    assert!(Nex::parse(bad).is_err());
    // Bank count byte that disagrees with the table.
    let mut odd = b.clone();
    odd[9] = 7;
    assert!(!Nex::parse(odd).unwrap().notes.is_empty());
}

#[test]
fn no_panic_on_any_bytes() {
    let base = build("V1.3", &[5, 2], 0xFF, &[0; 4000], &[1, 2, 3]);
    let mut seed = 12345u32;
    let mut rnd = || {
        seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
        seed >> 8
    };
    for _ in 0..400 {
        let mut b = base.clone();
        for _ in 0..40 {
            let i = rnd() as usize % 600;
            b[i] = rnd() as u8;
        }
        let len = rnd() as usize % b.len();
        b.truncate(len.max(4));
        if let Ok(n) = Nex::parse(b.clone()) {
            let _ = n.header_lines();
            for i in 0..n.parts.len() + 1 {
                let _ = n.data(i);
                let _ = n.part(i);
            }
        }
        let _ = Image::from_bytes(b.clone(), "nex");
        let _ = catalog::catalog(&b, "nex");
    }
}

#[test]
fn opens_as_read_only_image() {
    let mut pre = vec![0; 6912];
    pre[6144..].fill(0x38);
    let b = build("V1.2", &[5, 2], 0x02, &pre, b"xyz");
    // By signature, whatever the extension.
    let mut img = Image::from_bytes(b.clone(), "bin").unwrap();
    assert!(matches!(img, Image::Nex(_)));
    let e = img.entries();
    let rows: Vec<&str> = e.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(rows, ["header", "screen ULA", "bank 5", "bank 2", "extra"]);
    assert_eq!(e[2].length, 16384);
    assert_eq!(img.to_bytes(), b);
    let cfg = CopyCfg::default();
    assert!(matches!(img.delete(&[1], &cfg), Err(Error::ReadOnly)));
    assert!(matches!(img.rename(1, b"x", None), Err(Error::ReadOnly)));
    let f = zxsn_core::ZxFile { name: b"x".to_vec(), typ: b'C', start: 0, length: 1, sectors: 1, line: None, body: vec![0; 256] };
    assert!(matches!(img.save(&f), Err(Error::ReadOnly)));
    assert!(matches!(img.accept(Transfer::Zx(f), &cfg), Err(Error::ReadOnly)));
    // To the PC: raw bytes under a plain name, F5 and Alt+F5 alike.
    for raw in [false, true] {
        let t = img.load_transfer(2, &cfg).unwrap();
        let (name, data) = export_bytes(&t, raw, &cfg).unwrap().unwrap();
        assert_eq!(name, "bank05.bin");
        assert_eq!(data, vec![5u8; 16384]);
        let t = img.load_transfer(1, &cfg).unwrap();
        assert_eq!(export_bytes(&t, raw, &cfg).unwrap().unwrap().0, "screen_ula.scr");
        let t = img.load_transfer(0, &cfg).unwrap();
        assert_eq!(export_bytes(&t, raw, &cfg).unwrap().unwrap(), ("header.bin".to_string(), b[..512].to_vec()));
    }
}

#[test]
fn copies_into_spectrum_images_as_code() {
    let b = build("V1.2", &[5, 2, 0], 0x02, &[0; 6912], &[]);
    let img = Image::from_bytes(b, "nex").unwrap();
    let cfg = CopyCfg::default();
    let trd = Image::Scl(zxsn_core::scl::Scl::new());
    let starts = [(1, 16384u16, b"scr_ula "), (2, 16384, b"bank05  "), (3, 32768, b"bank02  "), (4, 49152, b"bank00  ")];
    for (idx, start, name) in starts {
        let t = img.load_transfer_to(idx, &trd, &cfg).unwrap();
        let Some(Transfer::Zx(f)) = trd.accept(t, &cfg).unwrap() else { panic!() };
        assert_eq!((f.typ, f.start, f.name8()), (b'C', start, *name));
        assert_eq!(f.length as usize, if idx == 1 { 6912 } else { 16384 });
    }
    // The header goes at the usual start.
    let t = img.load_transfer_to(0, &trd, &cfg).unwrap();
    let Some(Transfer::Zx(f)) = trd.accept(t, &cfg).unwrap() else { panic!() };
    assert_eq!((f.start, f.length), (cfg.hobeta_start_addr, 512));
}

#[test]
fn big_screen_is_too_large_for_a_spectrum_file() {
    let mut pre = vec![0; 512];
    pre.extend(vec![0; 81920]);
    let mut b = build("V1.3", &[], 0x40, &pre, &[]);
    b[152] = 1;
    let img = Image::from_bytes(b, "nex").unwrap();
    let cfg = CopyCfg::default();
    let trd = Image::Scl(zxsn_core::scl::Scl::new());
    let t = img.load_transfer_to(2, &trd, &cfg).unwrap();
    assert!(matches!(trd.accept(t, &cfg), Err(Error::TooLarge)));
}

#[test]
fn catalog_of_a_nex_file() {
    let b = build("V1.2", &[5, 2], 0, &[], &[]);
    let (lines, header) = catalog::catalog_parts(&b, "nex").unwrap();
    let text = lines.join("\n");
    assert!(text.starts_with("ZX Spectrum Next program (NEX V1.2)"), "{text}");
    assert!(lines[header - 1].contains("Offset"), "{text}");
    assert!(lines[header..].iter().any(|l| l.starts_with("bank 2")), "{text}");
    assert!(catalog::may_be_image(&b, "nex"));
    assert!(catalog::may_be_image(&b, "bin"));
    assert!(!catalog::may_be_image(b"Next time", "txt"));
}

#[test]
fn detection() {
    let b = build("V1.2", &[5], 0, &[], &[]);
    assert!(nex::is_nex(&b, "bin"));
    assert!(nex::is_nex(b"Next", "NEX"));
    assert!(!nex::is_nex(b"Next time I will", "txt"));
    assert!(!nex::is_nex(b"ZXTape!", "nex"));
}

/// Real files: `ZXSN_SOFT` = the zxart folder (holding `ZX Spectrum Next`).
/// Every `.nex` (copied to a temporary folder first) is parsed, every row read
/// and its header lines built; prints how many parsed, with notes, failed, and
/// the versions, screen kinds and V1.3 fields seen.
#[test]
#[ignore]
fn sample_zxart_nex() {
    let Some(root) = std::env::var_os("ZXSN_SOFT") else {
        eprintln!("ZXSN_SOFT not set, skipped");
        return;
    };
    let dir = std::path::Path::new(&root).join("ZX Spectrum Next");
    let mut files = Vec::new();
    let mut stack = vec![dir];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("nex")) {
                files.push(p);
            }
        }
    }
    files.sort();
    let tmp = tempfile::tempdir().unwrap();
    let mut versions = std::collections::BTreeMap::<String, usize>::new();
    let mut kinds = std::collections::BTreeMap::<String, usize>::new();
    let (mut ok, mut noted, mut failed, mut extra, mut crc) = (0, 0, 0, 0, [0usize; 2]);
    let mut odd = Vec::new();
    for (i, p) in files.iter().enumerate() {
        let copy = tmp.path().join(format!("{i}.nex"));
        std::fs::copy(p, &copy).unwrap();
        let bytes = std::fs::read(&copy).unwrap();
        match Nex::parse(bytes.clone()) {
            Ok(n) => {
                ok += 1;
                *versions.entry(n.header.version.clone()).or_default() += 1;
                for (k, part) in n.parts.iter().enumerate() {
                    let d = n.data(k).unwrap();
                    assert_eq!(d.len(), part.len);
                    if !matches!(part.kind, PartKind::Bank(_)) {
                        *kinds.entry(part.kind.name()).or_default() += 1;
                    }
                    if matches!(part.kind, PartKind::Extra) {
                        extra += 1;
                    }
                }
                match n.crc_ok() {
                    Some(true) => crc[0] += 1,
                    Some(false) => crc[1] += 1,
                    None => {}
                }
                let _ = n.header_lines();
                if !n.notes.is_empty() {
                    noted += 1;
                    odd.push(format!("{}: {}", p.display(), n.notes.join("; ")));
                }
                assert!(matches!(Image::from_bytes(bytes.clone(), "nex"), Ok(Image::Nex(_))));
                assert!(catalog::catalog(&bytes, "nex").is_some());
            }
            Err(e) => {
                failed += 1;
                odd.push(format!("FAILED {}: {e}", p.display()));
            }
        }
    }
    for o in &odd {
        eprintln!("{o}");
    }
    eprintln!("nex files: {}, parsed {ok} (with notes {noted}), failed {failed}", files.len());
    eprintln!("versions: {versions:?}");
    eprintln!("blocks: {kinds:?}, extra data in {extra}, CRC ok/bad {crc:?}");
}

#[test]
fn rows_of_every_screen() {
    // Screens are rows of data (no pictures): each its block length.
    let mut pre: Vec<u8> = (0..256).flat_map(|_| [0xE0u8, 0]).collect();
    pre.extend(vec![3u8; 49152]);
    pre.extend(vec![0u8; 6912]);
    pre.extend(vec![1u8; 12288 * 3]);
    let n = Nex::parse(build("V1.2", &[], 0x1F, &pre, &[])).unwrap();
    assert_eq!(names(&n), ["header", "palette", "screen L2", "screen ULA", "screen LoRes", "screen HiRes", "screen HiCol"]);
    let lens: Vec<usize> = (2..7).map(|i| n.data(i).unwrap().len()).collect();
    assert_eq!(lens, [49152, 6912, 12288, 12288, 12288]);
    assert_eq!(n.data(2).unwrap()[0], 3);
    // V1.3 320x256 and 640x256.
    for (kind, label) in [(1u8, "screen L2 320"), (2, "screen L2 640")] {
        let mut pre = vec![0; 512];
        pre.extend(vec![0xFFu8; 81920]);
        let mut b = build("V1.3", &[], 0x40, &pre, &[]);
        b[152] = kind;
        let n = Nex::parse(b).unwrap();
        assert_eq!(names(&n)[2], label);
        assert_eq!(n.data(2).unwrap().len(), 81920);
    }
    // A cut screen: only the bytes there are.
    let n = Nex::parse(build("V1.2", &[], 0x02, &[0; 100], &[])).unwrap();
    assert!(n.data(1).is_none_or(|d| d.len() < 6912));
}
