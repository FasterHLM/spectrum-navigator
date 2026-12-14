use zxsn_core::cart::{self, Cart, RowKind};
use zxsn_core::catalog;
use zxsn_core::copy::{export_bytes, CopyCfg};
use zxsn_core::image::Image;
use zxsn_core::transfer::Transfer;
use zxsn_core::Error;

/// 16384 bytes: byte i is i mod 251.
fn if2_rom() -> Vec<u8> {
    (0..cart::ROM_LEN).map(|i| (i % 251) as u8).collect()
}

#[test]
fn if2_detection() {
    let b = if2_rom();
    assert!(cart::is_if2(b.len(), "rom"));
    assert!(cart::is_if2(b.len(), "ROM"));
    assert!(!cart::is_if2(b.len(), "bin"));
    assert!(!cart::is_if2(8192, "rom"));
    assert!(!cart::is_if2(32768, "rom"));
    assert!(catalog::may_be_image(&b, "rom"));
    assert!(!catalog::may_be_image(&b[..8192], "rom"));
    // Another size or extension is a plain file.
    assert!(Image::from_bytes(vec![0xFF; 32768], "rom").is_err());
    assert!(Image::from_bytes(vec![0xFF; 8192], "rom").is_err());
    assert!(!matches!(Image::from_bytes(b.clone(), "bin"), Ok(Image::Cart(_))));
    assert!(Cart::parse(b[..100].to_vec(), "rom").is_err());
    assert!(Cart::parse(b, "bin").is_err());
}

#[test]
fn if2_opens_as_read_only_image() {
    let b = if2_rom();
    let mut img = Image::from_bytes(b.clone(), "rom").unwrap();
    let Image::Cart(c) = &img else { panic!("not a cartridge") };
    assert_eq!(c.rows.len(), 1);
    assert_eq!(c.rows[0].kind, RowKind::Rom);
    assert_eq!(c.data(0).unwrap(), &b[..]);
    assert!(c.data(1).is_none() && c.part(1).is_none() && c.row_lines(1).is_none());
    let text = c.info_lines().join("\n");
    assert!(text.contains("Interface 2 cartridge, 16,384 bytes, mapped at #0000"), "{text}");
    assert_eq!(c.row_lines(0).unwrap(), c.info_lines());
    let e = img.entries();
    assert_eq!(e.len(), 1);
    assert_eq!(e[0].name, "rom");
    assert_eq!(e[0].length, 16384);
    assert_eq!(e[0].cols, ["0".to_string(), "16,384".to_string(), "#0000 ROM".to_string()]);
    assert_eq!(img.file_count(), 1);
    assert_eq!(img.to_bytes(), b);
    let cfg = CopyCfg::default();
    assert!(matches!(img.delete(&[0], &cfg), Err(Error::ReadOnly)));
    assert!(matches!(img.rename(0, b"x", None), Err(Error::ReadOnly)));
    let f = zxsn_core::ZxFile { name: b"x".to_vec(), typ: b'C', start: 0, length: 1, sectors: 1, line: None, body: vec![0; 256] };
    assert!(matches!(img.save(&f), Err(Error::ReadOnly)));
    assert!(matches!(img.accept(Transfer::Zx(f.clone()), &cfg), Err(Error::ReadOnly)));
    assert!(matches!(img.check_room(&[Transfer::Zx(f.clone())]), Err(Error::ReadOnly)));
    assert!(matches!(img.save_transfer(&Transfer::Zx(f)), Err(Error::ReadOnly)));
    // To the PC: the 16384 bytes as they are, F5 and Alt+F5 alike.
    for raw in [false, true] {
        let t = img.load_transfer(0, &cfg).unwrap();
        assert_eq!(t.display_name(), "rom");
        assert_eq!(export_bytes(&t, raw, &cfg).unwrap().unwrap(), ("cart.rom".to_string(), b.clone()));
    }
    assert!(img.load_transfer(1, &cfg).is_err());
}

#[test]
fn if2_goes_into_spectrum_images_as_code_at_0() {
    let b = if2_rom();
    let img = Image::from_bytes(b.clone(), "rom").unwrap();
    let cfg = CopyCfg::default();
    let scl = Image::Scl(zxsn_core::scl::Scl::new());
    let t = img.load_transfer_to(0, &scl, &cfg).unwrap();
    let Some(Transfer::Zx(f)) = scl.accept(t, &cfg).unwrap() else { panic!() };
    assert_eq!((f.typ, f.start, f.length, f.sectors, f.name8()), (b'C', 0, 16384, 64, *b"rom     "));
    assert_eq!(&f.body[..], &b[..]);
    let f = img.load(0, &cfg).unwrap();
    assert_eq!(f.start, 0);
}

#[test]
fn catalog_of_an_if2_cartridge() {
    let b = if2_rom();
    let (lines, header) = catalog::catalog_parts(&b, "rom").unwrap();
    let text = lines.join("\n");
    assert!(text.starts_with("Interface 2 cartridge"), "{text}");
    assert!(lines[header - 1].contains("Offset") && lines[header - 1].contains("Addr"), "{text}");
    assert!(lines[header].starts_with("rom") && lines[header].contains("#0000 ROM"), "{text}");
    assert!(catalog::catalog(&b, "bin").is_none());
    assert!(catalog::catalog(&b[..1000], "rom").is_none());
}

/// Files under `ZX Spectrum` of the zxart folder `ZXSN_SOFT` with extension `ext`.
fn sample_files(ext: &str) -> Option<Vec<std::path::PathBuf>> {
    let Some(root) = std::env::var_os("ZXSN_SOFT") else {
        eprintln!("ZXSN_SOFT not set, skipped");
        return None;
    };
    let mut files = Vec::new();
    let mut stack = vec![std::path::Path::new(&root).join("ZX Spectrum")];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case(ext)) {
                files.push(p);
            }
        }
    }
    files.sort();
    Some(files)
}

/// Real files: `ZXSN_SOFT` = the zxart folder (holding `ZX Spectrum`). Every
/// `.rom` (copied to a temporary folder first) is opened: the 16384-byte ones
/// must be cartridges (row read, catalog built), the others plain files.
#[test]
#[ignore]
fn sample_zxart_rom() {
    let Some(files) = sample_files("rom") else { return };
    let tmp = tempfile::tempdir().unwrap();
    let (mut carts, mut failed, mut plain) = (0, 0, 0);
    let cfg = CopyCfg::default();
    for (i, p) in files.iter().enumerate() {
        let copy = tmp.path().join(format!("{i}.rom"));
        std::fs::copy(p, &copy).unwrap();
        let bytes = std::fs::read(&copy).unwrap();
        match Image::open(&copy) {
            Ok(Image::Cart(c)) => {
                assert_eq!(bytes.len(), cart::ROM_LEN);
                carts += 1;
                assert_eq!(c.data(0).unwrap(), &bytes[..]);
                let _ = c.row_lines(0);
                let img = Image::Cart(c);
                let t = img.load_transfer(0, &cfg).unwrap();
                assert_eq!(export_bytes(&t, false, &cfg).unwrap().unwrap().1, bytes);
                assert!(catalog::catalog(&bytes, "rom").is_some());
            }
            Ok(_) if bytes.len() == cart::ROM_LEN => {
                failed += 1;
                eprintln!("FAILED {}: opened as another image", p.display());
            }
            Ok(_) => plain += 1,
            Err(e) if bytes.len() == cart::ROM_LEN => {
                failed += 1;
                eprintln!("FAILED {}: {e}", p.display());
            }
            Err(_) => plain += 1,
        }
    }
    eprintln!("rom files: {}, cartridges {carts}, failed {failed}, other sizes (plain files) {plain}", files.len());
    assert_eq!(failed, 0);
}

/// A DCK block: bank id, the eight chunk types; a chunk with data is filled
/// with `bank ^ index`.
fn dck_block(bank: u8, types: [u8; 8]) -> Vec<u8> {
    let mut b = vec![bank];
    b.extend_from_slice(&types);
    for (i, &t) in types.iter().enumerate() {
        if t == 2 || t == 3 {
            b.extend(std::iter::repeat_n(bank ^ i as u8, cart::CHUNK_LEN));
        }
    }
    b
}

/// As on zxart: DOCK all RAM without data, EXROM the same, HOME two ROM chunks.
fn dck_three() -> Vec<u8> {
    let mut b = dck_block(0, [1; 8]);
    b.extend(dck_block(254, [1; 8]));
    b.extend(dck_block(255, [2, 2, 1, 1, 1, 1, 1, 1]));
    b
}

#[test]
fn dck_blocks_and_rows() {
    let b = dck_block(0, [0, 0, 0, 0, 2, 2, 3, 0]);
    assert_eq!(b.len(), 24585);
    let c = Cart::parse(b.clone(), "dck").unwrap();
    assert_eq!(c.format, cart::Format::Dck);
    assert_eq!(c.blocks.len(), 1);
    assert_eq!(c.blocks[0].bank, cart::Bank::Dock);
    let names: Vec<String> = c.rows.iter().map(|r| r.kind.name()).collect();
    assert_eq!(names, ["dock 4", "dock 5", "dock 6"]);
    let addrs: Vec<u16> = c.rows.iter().map(|r| r.kind.addr()).collect();
    assert_eq!(addrs, [0x8000, 0xA000, 0xC000]);
    assert_eq!(c.rows[0].offset, 9);
    assert_eq!(c.rows[2].offset, 9 + 2 * 8192);
    assert!(c.rows[1].kind.is_rom() && !c.rows[2].kind.is_rom());
    assert!(c.data(2).unwrap().iter().all(|&v| v == 6));
    // Three headers, two chunks: 16411 bytes, HOME rows only.
    let b = dck_three();
    assert_eq!(b.len(), 16411);
    let c = Cart::parse(b, "DCK").unwrap();
    assert_eq!(c.blocks.len(), 3);
    assert_eq!(c.blocks[2].offset, 18);
    let names: Vec<String> = c.rows.iter().map(|r| r.kind.name()).collect();
    assert_eq!(names, ["home 0", "home 1"]);
    assert_eq!(c.rows[1].offset, 27 + 8192);
    assert!(c.data(1).unwrap().iter().all(|&v| v == 255 ^ 1));
    assert_eq!(c.label(), "DCK, 3 banks");
    // Only RAM without data: a cartridge without rows.
    let c = Cart::parse(dck_block(254, [0, 0, 0, 0, 1, 1, 1, 1]), "dck").unwrap();
    assert!(c.rows.is_empty());
    assert_eq!(c.blocks[0].chunks[4], cart::Chunk::Ram);
}

#[test]
fn dck_detection() {
    let b = dck_three();
    assert!(cart::is_dck(&b, "dck") && cart::is_cart(&b, "Dck"));
    assert!(!cart::is_dck(&b, "bin"));
    assert!(catalog::may_be_image(&b, "dck"));
    assert!(matches!(Image::from_bytes(b.clone(), "dck"), Ok(Image::Cart(_))));
    assert!(!matches!(Image::from_bytes(b.clone(), "bin"), Ok(Image::Cart(_))));
    // Not whole blocks: one byte more or less, a bad bank, a bad type, nothing.
    let mut more = b.clone();
    more.push(0);
    let less = &b[..b.len() - 1];
    let mut bank = b.clone();
    bank[9] = 1;
    let mut typ = b.clone();
    typ[20] = 4;
    for bad in [&more[..], less, &bank[..], &typ[..], &[][..], &b[..5]] {
        assert!(!cart::is_dck(bad, "dck"), "{} bytes", bad.len());
        assert!(cart::parse_dck(bad).is_err());
        assert!(!matches!(Image::from_bytes(bad.to_vec(), "dck"), Ok(Image::Cart(_))));
    }
    let e = cart::parse_dck(&bank).unwrap_err().to_string();
    assert!(e.contains("bank 1"), "{e}");
}

#[test]
fn dck_text() {
    let mut b = dck_block(0, [2, 3, 1, 0, 0, 0, 0, 0]);
    b.extend(dck_block(255, [2, 2, 1, 1, 1, 1, 1, 1]));
    let c = Cart::parse(b, "dck").unwrap();
    let lines = c.info_lines();
    let text = lines.join("\n");
    assert!(text.starts_with("Timex cartridge (DCK), 32,786 bytes, 2 banks, 4 chunks with data"), "{text}");
    assert!(text.contains("Bank   #0000    #2000    #4000"), "{text}");
    assert!(lines.iter().any(|l| l == "DOCK   ROM      RAM+data ram      -        -        -        -        -"), "{text}");
    assert!(lines.iter().any(|l| l == "HOME   ROM      ROM      ram      ram      ram      ram      ram      ram"), "{text}");
    let row = c.row_lines(1).unwrap().join("\n");
    assert!(row.contains("DOCK bank (id 0), chunk 1"), "{row}");
    assert!(row.contains("#2000-#3FFF, RAM with data, 8,192 bytes at offset 8,201"), "{row}");
    assert!(c.row_lines(3).unwrap().join("\n").contains("HOME bank (id 255), chunk 1"));
    assert!(c.row_lines(4).is_none());
}

#[test]
fn dck_opens_as_read_only_image_and_copies() {
    let mut b = dck_block(0, [0, 0, 0, 0, 2, 2, 0, 0]);
    b.extend(dck_block(254, [3, 0, 0, 0, 0, 0, 0, 0]));
    let mut img = Image::from_bytes(b.clone(), "dck").unwrap();
    let e = img.entries();
    let rows: Vec<(&str, &str)> = e.iter().map(|e| (e.name.as_str(), e.cols[2].as_str())).collect();
    assert_eq!(rows, [("dock 4", "#8000 ROM"), ("dock 5", "#A000 ROM"), ("exrom 0", "#0000 RAM")]);
    assert_eq!(e[1].cols[0], "8,201");
    assert_eq!(e[1].length, 8192);
    assert_eq!(img.to_bytes(), b);
    let cfg = CopyCfg::default();
    assert!(matches!(img.delete(&[0], &cfg), Err(Error::ReadOnly)));
    assert!(matches!(img.rename(0, b"x", None), Err(Error::ReadOnly)));
    // To the PC: the 8192 bytes, F5 and Alt+F5 alike.
    for raw in [false, true] {
        let t = img.load_transfer(1, &cfg).unwrap();
        assert_eq!(t.display_name(), "dock 5");
        let (name, data) = export_bytes(&t, raw, &cfg).unwrap().unwrap();
        assert_eq!(name, "dock5.bin");
        assert_eq!(data, vec![5u8; 8192]);
        let t = img.load_transfer(2, &cfg).unwrap();
        assert_eq!(export_bytes(&t, raw, &cfg).unwrap().unwrap().0, "exrom0.bin");
    }
    // Into a Spectrum image: CODE at the chunk address.
    let scl = Image::Scl(zxsn_core::scl::Scl::new());
    for (idx, start, name) in [(0, 0x8000u16, b"dock4   "), (1, 0xA000, b"dock5   "), (2, 0, b"exrom0  ")] {
        let t = img.load_transfer_to(idx, &scl, &cfg).unwrap();
        let Some(Transfer::Zx(f)) = scl.accept(t, &cfg).unwrap() else { panic!() };
        assert_eq!((f.typ, f.start, f.length, f.sectors, f.name8()), (b'C', start, 8192, 32, *name));
    }
    let (lines, header) = catalog::catalog_parts(&b, "dck").unwrap();
    assert!(lines[0].starts_with("Timex cartridge (DCK)"));
    assert!(lines[header].starts_with("dock 4") && lines[header].contains("#8000 ROM"), "{lines:?}");
}

#[test]
fn no_panic_on_any_bytes() {
    let mut base = dck_block(0, [2, 3, 1, 0, 2, 0, 0, 0]);
    base.extend(dck_block(255, [2, 1, 1, 1, 1, 1, 1, 1]));
    let mut seed = 777u32;
    let mut rnd = || {
        seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
        seed >> 8
    };
    for _ in 0..400 {
        let mut b = base.clone();
        for _ in 0..6 {
            let i = rnd() as usize % b.len();
            b[i] = [0, 1, 2, 3, 254, 255, rnd() as u8][rnd() as usize % 7];
        }
        if rnd() % 3 == 0 {
            b.truncate(rnd() as usize % b.len());
        }
        for ext in ["dck", "rom"] {
            if let Ok(c) = Cart::parse(b.clone(), ext) {
                let _ = c.info_lines();
                for i in 0..c.rows.len() + 1 {
                    let _ = c.data(i);
                    let _ = c.row_lines(i);
                    if let Some(p) = c.part(i) {
                        let _ = p.to_zx();
                    }
                }
            }
            let _ = Image::from_bytes(b.clone(), ext);
            let _ = catalog::catalog(&b, ext);
        }
    }
    // Wholly random buffers: short ones and ones around 9 + 8192 * k bytes.
    for n in 0..600 {
        let len = match n % 2 {
            0 => rnd() as usize % 40,
            _ => (9 + 8192 * (rnd() as usize % 5)).saturating_add(rnd() as usize % 40).saturating_sub(20),
        };
        let b: Vec<u8> = (0..len).map(|_| rnd() as u8).collect();
        let _ = cart::parse_dck(&b);
        let _ = cart::is_cart(&b, "dck");
        let _ = catalog::may_be_image(&b, "dck");
        if let Ok(Image::Cart(c)) = Image::from_bytes(b.clone(), "dck") {
            let _ = c.info_lines();
            for i in 0..c.rows.len() + 1 {
                let _ = c.row_lines(i);
                let _ = c.part(i).map(|p| p.to_zx());
            }
        }
    }
}

#[test]
fn dck_repeated_bank_rows_are_told_apart() {
    let mut b = dck_block(0, [2, 0, 0, 0, 0, 0, 0, 0]);
    b.extend(dck_block(255, [2, 0, 0, 0, 0, 0, 0, 0]));
    b.extend(dck_block(0, [2, 2, 0, 0, 0, 0, 0, 0]));
    let c = Cart::parse(b, "dck").unwrap();
    let names: Vec<String> = c.rows.iter().map(|r| r.kind.name()).collect();
    assert_eq!(names, ["dock 0/1", "home 0", "dock 0/2", "dock 1/2"]);
    let files: Vec<String> = c.rows.iter().map(|r| r.kind.file_name()).collect();
    assert_eq!(files, ["dock0b1.bin", "home0.bin", "dock0b2.bin", "dock1b2.bin"]);
    assert_eq!(c.part(2).unwrap().to_zx().unwrap().name8(), *b"dock0b2 ");
    assert_eq!(c.label(), "DCK, 2 banks in 3 blocks");
    assert!(c.info_lines()[0].contains("2 banks in 3 blocks, 4 chunks with data"), "{:?}", c.info_lines());
    assert!(c.row_lines(2).unwrap()[0].contains("DOCK bank (id 0), block 2 of this bank, chunk 0"));
}

/// Real files: every `.dck` under `ZX Spectrum` of `ZXSN_SOFT` (copied to a
/// temporary folder first) is opened, every row read and its catalog built;
/// prints how many opened, failed, and the block maps seen.
#[test]
#[ignore]
fn sample_zxart_dck() {
    let Some(files) = sample_files("dck") else { return };
    let tmp = tempfile::tempdir().unwrap();
    let (mut ok, mut failed, mut rows, mut empty) = (0, 0, 0, 0);
    let mut maps = std::collections::BTreeMap::<String, usize>::new();
    let cfg = CopyCfg::default();
    for (i, p) in files.iter().enumerate() {
        let copy = tmp.path().join(format!("{i}.dck"));
        std::fs::copy(p, &copy).unwrap();
        let bytes = std::fs::read(&copy).unwrap();
        match Image::open(&copy) {
            Ok(Image::Cart(c)) => {
                ok += 1;
                rows += c.rows.len();
                if c.rows.is_empty() {
                    empty += 1;
                }
                let map: Vec<String> = c
                    .blocks
                    .iter()
                    .map(|b| format!("{}:{}", b.bank.name(), b.chunks.iter().map(|c| c.text()).collect::<Vec<_>>().join(",")))
                    .collect();
                *maps.entry(map.join(" ")).or_default() += 1;
                let _ = c.info_lines();
                for (k, r) in c.rows.iter().enumerate() {
                    assert_eq!(c.data(k).unwrap().len(), r.len);
                    let _ = c.row_lines(k).unwrap();
                }
                let img = Image::Cart(c);
                for k in 0..img.file_count() {
                    let t = img.load_transfer(k, &cfg).unwrap();
                    assert_eq!(export_bytes(&t, false, &cfg).unwrap().unwrap().1.len(), cart::CHUNK_LEN);
                }
                assert!(catalog::catalog(&bytes, "dck").is_some());
            }
            Ok(_) => {
                failed += 1;
                eprintln!("FAILED {}: opened as another image", p.display());
            }
            Err(e) => {
                failed += 1;
                let why = cart::parse_dck(&bytes).err().map(|e| e.to_string()).unwrap_or_default();
                eprintln!("FAILED {}: {e} ({why})", p.display());
            }
        }
    }
    for (m, n) in &maps {
        eprintln!("{n:>4}  {m}");
    }
    eprintln!("dck files: {}, opened {ok} ({rows} rows, {empty} without rows), failed {failed}", files.len());
    assert_eq!(failed, 0);
}
