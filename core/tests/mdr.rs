//! ZX Microdrive cartridges (`.mdr`): built with `Mdr::blank` and the
//! writes, checked byte by byte against the Interface 1 layout, copied to
//! and from other images, damaged.

use zxsn_core::copy::CopyCfg;
use zxsn_core::image::Image;
use zxsn_core::mdr::{checksum, is_mdr, Mdr, MdrFile, MdrHeader, MDR_LEN, SECTOR_LEN};
use zxsn_core::transfer::Transfer;
use zxsn_core::disk::SectorDisk;
use zxsn_core::{Error, ZxFile};

fn cfg() -> CopyCfg {
    CopyCfg::default()
}

fn code(name: &str, start: u16, data: Vec<u8>) -> MdrFile {
    MdrFile {
        name: name.as_bytes().to_vec(),
        header: Some(MdrHeader { typ: 3, length: data.len() as u16, start, prog: 0xFFFF, line: 0xFFFF }),
        data,
    }
}

/// A BASIC program with variables as TR-DOS holds it: `prog` bytes of
/// program, `vars` of variables, the `80 AA line` tail.
fn basic(prog: usize, vars: usize, line: u16) -> ZxFile {
    let mut body: Vec<u8> = (0..prog + vars).map(|i| (i % 251) as u8).collect();
    body.extend_from_slice(&[0x80, 0xAA]);
    body.extend_from_slice(&line.to_le_bytes());
    let sectors = body.len().div_ceil(256);
    body.resize(sectors * 256, 0);
    ZxFile {
        name: b"loader  ".to_vec(),
        typ: b'B',
        start: (prog + vars) as u16,
        length: prog as u16,
        sectors: sectors as u8,
        line: Some(line),
        body,
    }
}

fn trd_blank() -> Image {
    Image::from_bytes(zxsn_core::trdos::new_trd(80, b"TEST").unwrap().to_bytes(), "trd").unwrap()
}

fn sector(b: &[u8], i: usize) -> &[u8] {
    &b[i * SECTOR_LEN..(i + 1) * SECTOR_LEN]
}

#[test]
fn layout_of_a_saved_file() {
    let mut m = Mdr::blank(b"CART");
    m.save(&code("screen", 16384, vec![0xAB; 6912])).unwrap();
    let b = m.to_bytes();
    assert_eq!(b.len(), MDR_LEN);
    assert_eq!(*b.last().unwrap(), 0);
    let recs = m.entries()[0].records.clone();
    assert_eq!(recs.len(), (6912 + 9usize).div_ceil(512));
    for (k, &i) in recs.iter().enumerate() {
        let s = sector(&b, i);
        assert_eq!(s[0] & 1, 1);
        assert_eq!(&s[4..14], b"CART      ");
        assert_eq!(s[14], checksum(&s[..14]));
        let last = k + 1 == recs.len();
        assert_eq!(s[15], 4 | if last { 2 } else { 0 });
        assert_eq!(s[16] as usize, k);
        let len = u16::from_le_bytes([s[17], s[18]]) as usize;
        assert_eq!(len, if last { (6912 + 9) % 512 } else { 512 });
        assert_eq!(&s[19..29], b"screen    ");
        assert_eq!(s[29], checksum(&s[15..29]));
        assert_eq!(s[542], checksum(&s[30..542]));
    }
    let s = sector(&b, recs[0]);
    // type 3, length 6912, start 16384, then FFFF FFFF
    assert_eq!(&s[30..39], &[3, 0x00, 0x1B, 0x00, 0x40, 0xFF, 0xFF, 0xFF, 0xFF]);
    let img = Image::from_bytes(b.clone(), "").unwrap();
    assert!(matches!(img, Image::Mdr(_)));
    let e = &img.entries()[0];
    assert_eq!((e.name.as_str(), e.ext.as_str(), e.cols[0].as_str(), e.length), ("screen", "B", "16,384", 6912));
    let z = img.load(0, &cfg()).unwrap();
    assert_eq!((z.typ, z.start, z.length), (b'C', 16384, 6912));
    assert_eq!(z.data(), &vec![0xAB; 6912][..]);
}

#[test]
fn detection_by_size_and_extension() {
    let b = Mdr::blank(b"X").to_bytes();
    assert!(is_mdr(&b));
    // without the write-protect byte, as some emulators save it
    assert!(is_mdr(&b[..b.len() - 1]));
    let m = Mdr::parse(&b[..b.len() - 1]).unwrap();
    assert_eq!(m.to_bytes().len(), MDR_LEN - 1);
    assert!(!m.write_protected());
    // fewer sectors (FUSE takes 10 to 254)
    assert!(is_mdr(&b[..180 * SECTOR_LEN + 1]));
    assert!(!is_mdr(&b[..9 * SECTOR_LEN]));
    assert!(!is_mdr(&b[..b.len() - 2]));
    assert!(!is_mdr(&vec![0u8; MDR_LEN]));
    assert!(matches!(Image::from_bytes(b[..180 * SECTOR_LEN].to_vec(), "").unwrap(), Image::Mdr(_)));
    // a wrong size with the extension: an error that says so
    let e = Image::from_bytes(vec![0u8; 1000], "mdr").err().unwrap();
    assert!(e.to_string().contains("Microdrive"), "{e}");
}

#[test]
fn basic_copy_trd_to_mdr_and_back_keeps_autostart_and_variables() {
    let mut trd = trd_blank();
    trd.save(&basic(700, 300, 9000)).unwrap();
    let mut mdr = Image::Mdr(Mdr::blank(b"BASIC"));
    let t = trd.load_transfer(0, &cfg()).unwrap();
    let t = mdr.accept(t, &cfg()).unwrap().unwrap();
    mdr.check_room(std::slice::from_ref(&t)).unwrap();
    mdr.save_transfer(&t).unwrap();
    let Image::Mdr(m) = &mdr else { unreachable!() };
    let h = m.entries()[0].header.unwrap();
    assert_eq!((h.typ, h.length, h.prog, h.line, h.start), (0, 1000, 700, 9000, 23755));
    let e = &mdr.entries()[0];
    assert_eq!((e.ext.as_str(), e.cols[2].as_str(), e.length), ("P", "9000", 1000));
    // and back to a fresh TR-DOS disk
    let mut trd2 = trd_blank();
    let t = mdr.load_transfer(0, &cfg()).unwrap();
    let t = trd2.accept(t, &cfg()).unwrap().unwrap();
    trd2.save_transfer(&t).unwrap();
    let a = trd.load(0, &cfg()).unwrap();
    let b = trd2.load(0, &cfg()).unwrap();
    assert_eq!((b.typ, b.start, b.length, b.data()), (a.typ, a.start, a.length, a.data()));
    assert_eq!(zxsn_core::tap::basic_line(&b), 9000);
    // MDR -> TAP: a Program header with the program length and line
    let mut tap = Image::Tap(zxsn_core::tap::Tap::new());
    let t = tap.accept(mdr.load_transfer(0, &cfg()).unwrap(), &cfg()).unwrap().unwrap();
    tap.save_transfer(&t).unwrap();
    let Image::Tap(tp) = &tap else { unreachable!() };
    let th = tp.blocks[0].header().unwrap();
    assert_eq!((th.typ, th.data_len, th.param1, th.param2), (0, 1000, 9000, 700));
}

#[test]
fn copy_to_and_from_other_images() {
    let mut src = Mdr::blank(b"SRC");
    src.save(&code("code", 30000, (0..5000u32).map(|i| i as u8).collect())).unwrap();
    src.save(&MdrFile::from_zx(&basic(100, 0, 10))).unwrap();
    let src = Image::Mdr(src);
    let targets: Vec<(Image, &str)> = vec![
        (trd_blank(), "trd"),
        (Image::Tap(zxsn_core::tap::Tap::new()), "tap"),
        (Image::from_bytes(zxsn_core::disk::DskImage::blank_plus3().to_bytes(), "dsk").unwrap(), "dsk"),
        (Image::Mdos(zxsn_core::mdos::Mdos::blank(80, b"MD").unwrap()), "d80"),
        (Image::Mgt(zxsn_core::mgt::Mgt::blank()), "mgt"),
        (Image::Mdr(Mdr::blank(b"DST")), "mdr"),
    ];
    for (mut dst, ext) in targets {
        for i in 0..src.entries().len() {
            let t = dst.accept(src.load_transfer(i, &cfg()).unwrap(), &cfg()).unwrap().unwrap();
            dst.check_room(std::slice::from_ref(&t)).unwrap();
            dst.save_transfer(&t).unwrap();
        }
        let back = Image::from_bytes(dst.to_bytes(), ext).unwrap();
        // and back into a cartridge
        let mut again = Image::Mdr(Mdr::blank(b"AGAIN"));
        for i in 0..back.entries().len() {
            let Ok(t) = back.load_transfer(i, &cfg()) else { continue };
            if let Some(t) = again.accept(t, &cfg()).unwrap() {
                again.save_transfer(&t).unwrap();
            }
        }
        let rows: Vec<(String, String, u32)> = again.entries().iter().map(|e| (e.ext.clone(), e.cols[0].clone(), e.length)).collect();
        assert!(rows.contains(&("B".into(), "30,000".into(), 5000)), "{rows:?}");
        assert!(rows.iter().any(|r| r.0 == "P" && r.2 == 100), "{rows:?}");
    }
}

#[test]
fn pc_export_and_import() {
    let mut m = Mdr::blank(b"PC");
    m.save(&code("data", 40000, vec![7; 300])).unwrap();
    let img = Image::Mdr(m);
    let t = img.load_transfer(0, &cfg()).unwrap();
    let (name, raw) = zxsn_core::copy::export_bytes(&t, true, &cfg()).unwrap().unwrap();
    assert_eq!(raw, vec![7; 300]);
    let (hname, hob) = zxsn_core::copy::export_bytes(&t, false, &cfg()).unwrap().unwrap();
    assert!(hob.len() > 300 && hname != name);
    let mut dst = Image::Mdr(Mdr::blank(b"IN"));
    for t in zxsn_core::copy::import_bytes_transfer(&hname, &hob, &dst, 255, &cfg()).unwrap() {
        let t = dst.accept(t, &cfg()).unwrap().unwrap();
        dst.save_transfer(&t).unwrap();
    }
    let e = &dst.entries()[0];
    assert_eq!((e.ext.as_str(), e.cols[0].as_str(), e.length), ("B", "40,000", 300));
    let raw_in = zxsn_core::copy::import_bytes_transfer("file.bin", &[1; 1000], &dst, 255, &cfg()).unwrap();
    for t in raw_in {
        dst.save_transfer(&t).unwrap();
    }
    assert_eq!(dst.entries().len(), 2);
}

#[test]
fn write_protected_cartridge_is_not_written() {
    let mut b = Mdr::blank(b"WP").to_bytes();
    *b.last_mut().unwrap() = 0xFF;
    let mut img = Image::from_bytes(b.clone(), "mdr").unwrap();
    let f = basic(10, 0, 1);
    let e = img.save(&f).unwrap_err();
    assert!(e.to_string().contains("write-protected"), "{e}");
    assert!(img.set_mdr_label(b"NEW").is_err());
    assert!(img.check_room(&[Transfer::Zx(f)]).is_err());
    assert_eq!(img.to_bytes(), b);
    let sum = zxsn_core::catalog::summary(&b, "mdr").unwrap();
    assert!(sum[0].contains("write-protected"), "{sum:?}");
}

#[test]
fn damaged_file_makes_it_read_only() {
    let mut m = Mdr::blank(b"D");
    m.save(&code("good", 0, vec![1; 100])).unwrap();
    m.save(&code("broken", 0, vec![2; 3000])).unwrap();
    let rec = m.entries()[0].records[2];
    let mut b = m.to_bytes();
    // record 2 of "broken" lost: its header block fails the checksum
    b[rec * SECTOR_LEN + 14] ^= 0x01;
    let mut img = Image::from_bytes(b, "").unwrap();
    let rows = img.entries();
    assert_eq!((rows[0].name.as_str(), rows[0].ext.as_str()), ("broken", "?"));
    assert_eq!(img.copy_skip(0), Some("damaged"));
    assert_eq!(img.copy_skip(1), None);
    assert!(img.load(0, &cfg()).is_err());
    assert_eq!(img.load(1, &cfg()).unwrap().data(), &[1; 100][..]);
    assert!(img.delete(&[1], &cfg()).is_err());
    assert!(img.rename(1, b"x", None).is_err());
}

#[test]
fn delete_rename_params_label() {
    let mut img = Image::Mdr(Mdr::blank(b"OPS"));
    img.save(&basic(50, 10, 5)).unwrap();
    img.save(&ZxFile { name: b"code".to_vec(), typ: b'C', start: 32768, length: 3, sectors: 1, line: None, body: vec![1; 256] }).unwrap();
    assert!(matches!(img.save(&basic(1, 0, 1)), Err(Error::Format(s)) if s == "File exists"));
    let idx = img.entries().iter().position(|e| e.name == "loader").unwrap();
    img.set_mdr_params(idx, 0, 20, 40).unwrap();
    let e = &img.entries()[idx];
    assert_eq!((e.cols[2].as_str(), e.length), ("20", 60));
    let z = img.load(idx, &cfg()).unwrap();
    assert_eq!((z.start, z.length, zxsn_core::tap::basic_line(&z)), (60, 40, 20));
    img.rename(idx, b"newname", None).unwrap();
    assert!(img.entries().iter().any(|e| e.name == "newname"));
    img.set_mdr_label(b"LABEL2").unwrap();
    let Image::Mdr(m) = &img else { unreachable!() };
    assert_eq!(m.label(), b"LABEL2");
    let before = img.free_kb().unwrap();
    img.delete(&[0, 1], &cfg()).unwrap();
    assert_eq!(img.file_count(), 0);
    assert!(img.free_kb().unwrap() > before);
    assert_eq!(img.free_kb().unwrap(), 127);
}

#[test]
fn corruption_never_panics() {
    let mut m = Mdr::blank(b"C");
    m.save(&code("a", 0, vec![3; 9000])).unwrap();
    m.save(&MdrFile::from_zx(&basic(300, 50, 1))).unwrap();
    let base = m.to_bytes();
    let mut seed = 0x9E37_79B9u32;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    for round in 0..400 {
        let mut b = base.clone();
        for _ in 0..(next() % 64) {
            let p = next() as usize % b.len();
            b[p] = next() as u8;
        }
        if round % 7 == 0 {
            let cut = next() as usize % b.len();
            b.truncate(cut);
        }
        let Ok(mut img) = Image::from_bytes(b.clone(), "mdr") else { continue };
        for i in 0..img.entries().len() {
            let _ = img.load(i, &cfg());
            let _ = img.load_transfer(i, &cfg());
        }
        let _ = zxsn_core::catalog::catalog_parts(&b, "mdr");
        let _ = img.save(&basic(10, 0, 1));
        let _ = img.rename(0, b"q", None);
        let _ = img.set_mdr_params(0, 3, 1, 2);
        let _ = img.delete(&[0], &cfg());
        let _ = img.set_mdr_label(b"L");
    }
}

/// Every `.mdr` under `ZXSN_SOFT`, read through temp copies: how many open
/// (and are found without the extension), files read, damaged, read-only.
#[test]
#[ignore]
fn samples_from_soft() {
    let Ok(root) = std::env::var("ZXSN_SOFT") else {
        eprintln!("ZXSN_SOFT not set, skipped");
        return;
    };
    fn walk(d: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("mdr")) {
                out.push(p);
            }
        }
    }
    let mut files = Vec::new();
    walk(std::path::Path::new(&root), &mut files);
    let tmp = tempfile::tempdir().unwrap();
    let (mut opened, mut detected, mut failed, mut read, mut damaged, mut too_large) = (0, 0, 0, 0, 0, 0);
    let (mut ro, mut wp, mut written, mut files_total, mut dmg_sectors) = (0, 0, 0, 0, 0);
    for (i, p) in files.iter().enumerate() {
        let copy = tmp.path().join(format!("{i}.mdr"));
        std::fs::copy(p, &copy).unwrap();
        let b = std::fs::read(&copy).unwrap();
        let name = p.strip_prefix(&root).unwrap_or(p).display().to_string();
        if matches!(Image::from_bytes(b.clone(), ""), Ok(Image::Mdr(_))) {
            detected += 1;
        }
        let m = match Mdr::parse(&b) {
            Ok(m) => m,
            Err(e) => {
                failed += 1;
                eprintln!("{name}: {} bytes, {e}", b.len());
                continue;
            }
        };
        opened += 1;
        let img = Image::Mdr(m.clone());
        let mut errs = Vec::new();
        files_total += m.entries().len();
        dmg_sectors += m.damaged_sectors();
        for (k, e) in m.entries().iter().enumerate() {
            match m.read(k) {
                Ok(d) => {
                    assert_eq!(d.len(), e.length as usize);
                    read += 1;
                    match img.load(k, &cfg()) {
                        Ok(_) => {}
                        Err(Error::TooLarge) => too_large += 1,
                        Err(err) => panic!("{name}: {err}"),
                    }
                }
                Err(err) => {
                    damaged += 1;
                    errs.push(format!("{}: {err}", String::from_utf8_lossy(&e.name).trim_end()));
                }
            }
        }
        if m.write_protected() {
            wp += 1;
        }
        if m.read_only() {
            ro += 1;
        }
        let _ = zxsn_core::catalog::catalog_parts(&b, "mdr").unwrap();
        eprintln!(
            "{name}: label {:?}, {} files, {} sectors, {}K free, {} damaged sectors{}{} {errs:?}",
            String::from_utf8_lossy(&m.label()),
            m.entries().len(),
            m.sectors(),
            m.free_bytes() / 1024,
            m.damaged_sectors(),
            if m.write_protected() { ", WP" } else { "" },
            if m.damaged() { ", read-only" } else { "" },
        );
        // A write on a copy (write-protect cleared) reads back.
        let mut wb = m.to_bytes();
        if wb.len() % SECTOR_LEN == 1 {
            *wb.last_mut().unwrap() = 0;
        }
        let mut w = Mdr::parse(&wb).unwrap();
        if !w.damaged() && w.save(&code("zxsn_test", 0, vec![0x42; 600])).is_ok() {
            let back = Mdr::parse(&w.to_bytes()).unwrap();
            let k = back.entries().iter().position(|x| x.name.starts_with(b"zxsn_test")).unwrap();
            assert_eq!(back.read(k).unwrap(), vec![0x42; 600]);
            assert_eq!(back.entries().len(), m.entries().len() + 1);
            written += 1;
        }
    }
    eprintln!(
        "{} cartridges: {opened} opened ({detected} found without the extension), {failed} failed; \
         {files_total} files: {read} read ({too_large} too large for a TR-DOS file), {damaged} damaged; \
         {dmg_sectors} damaged sectors; {wp} write-protected, {ro} read-only; {written} took a test write",
        files.len()
    );
    assert!(!files.is_empty());
}

#[test]
fn f5_of_a_cartridge_file_takes_its_files() {
    let mut m = Mdr::blank(b"U");
    m.save(&code("one", 1, vec![1; 10])).unwrap();
    m.save(&code("two", 2, vec![2; 20])).unwrap();
    let bytes = m.to_bytes();
    assert!(zxsn_core::copy::is_unpack_name("games.MDR"));
    let trd = trd_blank();
    let ts = zxsn_core::copy::import_bytes_unpacking("games.mdr", &bytes, &trd, 255, &cfg(), true).unwrap();
    assert_eq!(ts.len(), 2);
    assert!(matches!(&ts[1], Transfer::Zx(f) if f.start == 2 && f.data() == [2; 20]));
}

/// Descriptor and data checksums of a sector made anew (offsets 15, 30, 542).
fn seal(s: &mut [u8]) {
    s[29] = checksum(&s[15..29]);
    s[542] = checksum(&s[30..542]);
}

/// Sector `i` of `b`, mutable.
fn sector_mut(b: &mut [u8], i: usize) -> &mut [u8] {
    &mut b[i * SECTOR_LEN..(i + 1) * SECTOR_LEN]
}

/// A free sector of `m` past the ones it uses (the last of the cartridge).
fn last_free(m: &Mdr, nth: usize) -> usize {
    let used: Vec<usize> = m.entries().iter().flat_map(|e| e.records.clone()).collect();
    (0..254).rev().filter(|i| !used.contains(i)).nth(nth).unwrap()
}

#[test]
fn delete_and_rename_take_every_record_of_the_name() {
    let mut m = Mdr::blank(b"E");
    m.save(&code("game", 0, vec![4; 2000])).unwrap();
    let recs = m.entries()[0].records.clone();
    let mut b = m.to_bytes();
    // an identical copy of record 1 and a record 7 after the EOF one
    let (dup, extra) = (last_free(&m, 0), last_free(&m, 1));
    let rec1 = sector(&b, recs[1])[15..].to_vec();
    sector_mut(&mut b, dup)[15..].copy_from_slice(&rec1);
    {
        let s = sector_mut(&mut b, extra);
        s[15] = 4;
        s[16] = 7;
        s[17..19].copy_from_slice(&512u16.to_le_bytes());
        s[19..29].copy_from_slice(b"game      ");
        s[30..542].fill(9);
        seal(s);
    }
    let mut m = Mdr::parse(&b).unwrap();
    assert_eq!(m.entries().len(), 1);
    assert!(!m.read_only(), "{:?}", m.entries()[0].damage);
    assert_eq!(m.read(0).unwrap(), vec![4; 2000]);
    let mut r = m.clone();
    r.rename(0, b"other").unwrap();
    assert_eq!((r.entries().len(), &r.entries()[0].name), (1, b"other     "));
    assert!(!r.read_only());
    r.set_params(0, 3, 1234, 77).unwrap();
    assert!(!r.read_only(), "copies of record 0 changed together");
    m.delete(&[0]).unwrap();
    assert!(m.entries().is_empty());
    assert!(!m.read_only());
    assert_eq!(m.free_bytes(), 254 * 512);
}

#[test]
fn an_empty_eof_record_ends_a_file() {
    // CODE of 503 bytes: 512 with the header, a full record 0 and CLOSE's
    // empty EOF record 1
    for (name, header, data) in [("code", true, vec![3u8; 503]), ("print", false, vec![b'x'; 1024])] {
        let mut m = Mdr::blank(b"E");
        let f = if header { code(name, 40000, data.clone()) } else { MdrFile { name: name.into(), header: None, data: data.clone() } };
        m.save(&f).unwrap();
        let recs = m.entries()[0].records.clone();
        let last = *recs.last().unwrap();
        let empty = last_free(&m, 0);
        let mut b = m.to_bytes();
        sector_mut(&mut b, last)[15] &= !2;
        seal(sector_mut(&mut b, last));
        {
            let s = sector_mut(&mut b, empty);
            s[15] = if header { 6 } else { 2 };
            s[16] = recs.len() as u8;
            s[17..19].fill(0);
            let mut n = [b' '; 10];
            n[..name.len()].copy_from_slice(name.as_bytes());
            s[19..29].copy_from_slice(&n);
            seal(s);
        }
        let mut m = Mdr::parse(&b).unwrap();
        let e = &m.entries()[0];
        assert_eq!((e.damage.clone(), e.records.len(), e.length as usize), (None, recs.len() + 1, data.len()), "{name}");
        assert_eq!(m.read(0).unwrap(), data);
        assert_eq!(m.bad_sectors(), 0);
        assert!(!m.read_only());
        m.delete(&[0]).unwrap();
        assert_eq!((m.entries().len(), m.free_bytes()), (0, 254 * 512));
    }
    // a FORMAT bad sector (no name) is still bad, not a file
    let mut b = Mdr::blank(b"E").to_bytes();
    sector_mut(&mut b, 3)[15] = 2;
    seal(sector_mut(&mut b, 3));
    let m = Mdr::parse(&b).unwrap();
    assert_eq!((m.entries().len(), m.bad_sectors(), m.free_bytes()), (0, 1, 253 * 512));
}

#[test]
fn signature_formats_come_first() {
    // a cartridge with SCL's signature over its first sector: not taken as one
    let mut b = Mdr::blank(b"S").to_bytes();
    b[..8].copy_from_slice(b"SINCLAIR");
    assert!(is_mdr(&b));
    assert!(!matches!(Image::from_bytes(b, ""), Ok(Image::Mdr(_))));
    // a TAP of 137923 bytes named .tap is a tape
    let mut tap = Vec::new();
    for w in [65535usize, 65535, 6847] {
        tap.extend_from_slice(&(w as u16).to_le_bytes());
        tap.push(0xFF);
        tap.extend(std::iter::repeat_n(0x55, w - 2));
        tap.push(0);
    }
    assert_eq!(tap.len(), MDR_LEN);
    assert!(matches!(Image::from_bytes(tap.clone(), "tap"), Ok(Image::Tap(_))));
    assert!(!matches!(Image::from_bytes(tap, ""), Ok(Image::Mdr(_))));
}

#[test]
fn unformatted_cartridge_is_empty_and_read_only() {
    let b = vec![0xFFu8; MDR_LEN];
    assert!(!is_mdr(&b));
    assert!(!matches!(Image::from_bytes(b.clone(), ""), Ok(Image::Mdr(_))));
    let Image::Mdr(m) = Image::from_bytes(b.clone(), "mdr").unwrap() else { panic!("not a cartridge") };
    assert!(m.entries().is_empty() && m.read_only() && !m.formatted() && m.write_protected());
    // with the tab out: still nothing is written
    let mut nwp = b.clone();
    *nwp.last_mut().unwrap() = 0;
    let mut img = Image::from_bytes(nwp, "mdr").unwrap();
    let e = img.save(&basic(10, 0, 1)).unwrap_err();
    assert!(e.to_string().contains("not formatted"), "{e}");
    let sum = zxsn_core::catalog::summary(&b, "mdr").unwrap();
    assert!(sum[0].contains("not formatted"), "{sum:?}");
    // all damaged: an error
    let mut d = Mdr::blank(b"X").to_bytes();
    for i in 0..254 {
        d[i * SECTOR_LEN + 14] ^= 1;
    }
    assert!(Mdr::parse(&d).is_err());
}

#[test]
fn trdos_arrays_keep_their_kind() {
    let arr = |start: u16| ZxFile { name: b"arr".to_vec(), typ: b'D', start, length: 20, sectors: 1, line: None, body: vec![1; 256] };
    let mut m = Mdr::blank(b"A");
    m.save(&MdrFile::from_zx(&arr(0xC100))).unwrap();
    assert_eq!((m.entries()[0].letter(), m.entries()[0].header.unwrap().start), ('C', 0xC100));
    let back = m.load_zx(0).unwrap();
    assert_eq!((back.typ, back.start), (b'D', 0xC100));
    assert_eq!(MdrFile::from_zx(&arr(0x8100)).header.unwrap().typ, 1);
    assert_eq!(MdrFile::from_zx(&arr(0x1234)).header.unwrap().typ, 3);
}

#[test]
fn check_room_takes_the_whole_batch() {
    let mut m = Mdr::blank(b"B");
    m.save(&code("old", 0, vec![1; 10])).unwrap();
    let (a, a2, old) = (code("a", 0, vec![1; 10]), code("a", 5, vec![2; 10]), code("old", 0, vec![1; 3]));
    assert!(matches!(m.check_room(&[&a, &a2]), Err(Error::Format(s)) if s == "File exists"));
    assert!(matches!(m.check_room(&[&a, &old]), Err(Error::Format(s)) if s == "File exists"));
    let empty_print = MdrFile { name: b"p".to_vec(), header: None, data: vec![] };
    assert!(m.check_room(&[&a, &empty_print]).is_err());
    m.check_room(&[&a]).unwrap();
    // through the image: a copy of two files with one name stops before writing
    let img = Image::Mdr(m);
    let before = img.to_bytes();
    let z = |s: u16| Transfer::Zx(ZxFile { name: b"same".to_vec(), typ: b'C', start: s, length: 1, sectors: 1, line: None, body: vec![0; 256] });
    assert!(img.check_room(&[z(1), z(2)]).is_err());
    assert_eq!(img.to_bytes(), before);
}

#[test]
fn f4_keeps_the_second_parameter_of_code() {
    let mut m = Mdr::blank(b"P");
    m.save(&MdrFile {
        name: b"c".to_vec(),
        header: Some(MdrHeader { typ: 3, length: 4, start: 100, prog: 1234, line: 5 }),
        data: vec![0; 4],
    })
    .unwrap();
    m.set_params(0, 3, 200, 1234).unwrap();
    let h = m.entries()[0].header.unwrap();
    assert_eq!((h.start, h.prog, h.line), (200, 1234, 5));
}
