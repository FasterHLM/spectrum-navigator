use std::fs;
use std::path::PathBuf;

use zxsn_core::copy::{export_transfer, import_pc_transfer, CopyCfg};
use zxsn_core::disk::{DskImage, SectorDisk};
use zxsn_core::image::Image;
use zxsn_core::plus3::{header, Plus3File, Plus3Fs, Plus3Header};
use zxsn_core::tap::{Tap, TapBlock};
use zxsn_core::transfer::Transfer;
use zxsn_core::trdos::new_trd;
use zxsn_core::tzx::{Tzx, TzxBlock};
use zxsn_core::{Error, ZxFile};

fn cfg() -> CopyCfg {
    CopyCfg::default()
}

fn tmpdir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("zxsn-dsk-tzx-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn pattern(len: usize, seed: u8) -> Vec<u8> {
    (0..len).map(|i| (i as u32).wrapping_mul(7).wrapping_add(seed as u32 ^ (i as u32 >> 8)) as u8).collect()
}

fn blank_dsk() -> Image {
    Image::from_bytes(DskImage::blank_plus3().to_bytes(), "dsk").unwrap()
}

fn blank_trd() -> Image {
    Image::from_bytes(new_trd(80, b"test").unwrap().to_bytes(), "trd").unwrap()
}

fn edsk_track(cyl: u8) -> Vec<u8> {
    let mut t = vec![0u8; 0x100];
    t[..12].copy_from_slice(b"Track-Info\r\n");
    t[0x10] = cyl;
    t[0x14] = 2;
    t[0x15] = 9;
    t[0x16] = 0x2A;
    t[0x17] = 0xE5;
    for i in 0..9usize {
        let e = 0x18 + i * 8;
        t[e] = cyl;
        t[e + 2] = i as u8 + 1;
        t[e + 3] = 2;
        t[e + 6..e + 8].copy_from_slice(&512u16.to_le_bytes());
    }
    t.resize(0x100 + 9 * 512, 0xE5);
    t
}

fn edsk_bytes() -> Vec<u8> {
    let mut raw = vec![0u8; 0x100];
    raw[..0x22].copy_from_slice(b"EXTENDED CPC DSK File\r\nDisk-Info\r\n");
    raw[0x30] = 40;
    raw[0x31] = 1;
    let mut body = Vec::new();
    for c in 0..40u8 {
        let t = edsk_track(c);
        raw[0x34 + c as usize] = (t.len() / 256) as u8;
        body.extend(t);
    }
    raw.extend(body);
    raw
}

fn basic_boot() -> ZxFile {
    let prog = pattern(300, 1);
    let mut body = prog.clone();
    body.extend_from_slice(&[0x80, 0xAA, 10, 0]);
    body.resize(512, 0);
    ZxFile { name: b"boot    ".to_vec(), typ: b'B', start: 300, length: 300, sectors: 2, line: None, body }
}

fn code_screen() -> ZxFile {
    let mut body = pattern(6912, 2);
    body.resize(27 * 256, 0);
    ZxFile { name: b"screen  ".to_vec(), typ: b'C', start: 16384, length: 6912, sectors: 27, line: None, body }
}

fn hdr_block(typ: u8, name: &[u8], len: u16, p1: u16, p2: u16) -> TapBlock {
    let mut d = vec![typ];
    let mut n = [b' '; 10];
    n[..name.len()].copy_from_slice(name);
    d.extend_from_slice(&n);
    d.extend_from_slice(&len.to_le_bytes());
    d.extend_from_slice(&p1.to_le_bytes());
    d.extend_from_slice(&p2.to_le_bytes());
    TapBlock::new(0, d)
}

fn turbo() -> TzxBlock {
    let mut body = vec![0u8; 0x12];
    body[0x0F] = 3;
    body.extend_from_slice(&[1, 2, 3]);
    TzxBlock { id: 0x11, body }
}

fn jump() -> TzxBlock {
    TzxBlock { id: 0x23, body: vec![1, 0] }
}

fn copy_one(src: &Image, idx: usize, dst: &mut Image) -> zxsn_core::Result<Option<()>> {
    let t = src.load_transfer(idx, &cfg())?;
    let Some(t) = dst.accept(t, &cfg())? else { return Ok(None) };
    dst.check_room(std::slice::from_ref(&t))?;
    dst.save_transfer(&t)?;
    Ok(Some(()))
}

#[test]
fn detects_formats() {
    for ext in ["dsk", "trd", "tap", ""] {
        assert!(matches!(Image::from_bytes(DskImage::blank_plus3().to_bytes(), ext).unwrap(), Image::Dsk(_)));
        assert!(matches!(Image::from_bytes(edsk_bytes(), ext).unwrap(), Image::Dsk(_)));
        assert!(matches!(Image::from_bytes(Tzx::new().to_bytes(), ext).unwrap(), Image::Tzx(_)));
    }
    // A TRD whose first catalog entry spells the DSK signature.
    let mut trd = new_trd(80, b"test").unwrap().to_bytes();
    trd[..8].copy_from_slice(b"MV - CPC");
    assert!(matches!(Image::from_bytes(trd, "dsk").unwrap(), Image::Trd(_)));
    let mut trd = new_trd(80, b"test").unwrap().to_bytes();
    trd[..8].copy_from_slice(b"ZXTape!\x1A");
    // A custom-info block whose length runs past the end: a broken TZX.
    trd[10] = 0x35;
    trd[27..31].copy_from_slice(&[0xFF; 4]);
    assert!(matches!(Image::from_bytes(trd, "tzx").unwrap(), Image::Trd(_)));
    let d = blank_dsk();
    assert_eq!(d.free_kb(), Some(173));
    assert_eq!(d.free_sectors(), None);
    assert_eq!(d.file_count(), 0);
}

#[test]
fn trd_to_dsk_roundtrip() {
    let mut trd = blank_trd();
    trd.save(&basic_boot()).unwrap();
    trd.save(&code_screen()).unwrap();
    let mut dsk = blank_dsk();
    for i in 0..2 {
        copy_one(&trd, i, &mut dsk).unwrap().unwrap();
    }
    let dsk = Image::from_bytes(dsk.to_bytes(), "dsk").unwrap();
    let es = dsk.entries();
    assert_eq!(es[0].name, "BOOT.B");
    assert_eq!(es[0].ext, "P");
    assert_eq!(es[0].length, 300);
    assert_eq!(es[0].cols, ["300", "300", "0"]);
    assert_eq!(es[1].name, "SCREEN.C");
    assert_eq!(es[1].ext, "C");
    assert_eq!(es[1].cols, ["16384", "6,912", "0"]);
    assert_eq!(es[1].start, None);
    assert_eq!(es[1].sectors, None);
    let Image::Dsk(fs) = &dsk else { panic!() };
    assert_eq!(fs.files[0].header, Some(Plus3Header { typ: 0, length: 300, param1: 10, param2: 300 }));
    assert_eq!(fs.files[1].header, Some(Plus3Header { typ: 3, length: 6912, param1: 16384, param2: 32768 }));

    let mut back = blank_trd();
    for i in 0..2 {
        copy_one(&dsk, i, &mut back).unwrap().unwrap();
    }
    for i in 0..2 {
        let (a, b) = (trd.load(i, &cfg()).unwrap(), back.load(i, &cfg()).unwrap());
        assert!(a.name.eq_ignore_ascii_case(&b.name), "name {i}");
        assert_eq!((a.typ, a.start, a.length, a.line, &a.body), (b.typ, b.start, b.length, b.line, &b.body));
    }
}

#[test]
fn tap_to_dsk_same_fields() {
    let tap = Tap {
        blocks: vec![
            hdr_block(0, b"prog", 200, 10, 180),
            TapBlock::new(0xFF, pattern(200, 3)),
            hdr_block(3, b"code", 500, 40000, 32768),
            TapBlock::new(0xFF, pattern(500, 4)),
        ],
        flaw: None,
    };
    let tap = Image::from_bytes(tap.to_bytes(), "tap").unwrap();
    let mut dsk = blank_dsk();
    copy_one(&tap, 1, &mut dsk).unwrap().unwrap();
    copy_one(&tap, 3, &mut dsk).unwrap().unwrap();
    let Image::Dsk(fs) = &dsk else { panic!() };
    assert_eq!(fs.files[0].header, Some(Plus3Header { typ: 0, length: 200, param1: 10, param2: 180 }));
    assert_eq!(fs.files[1].header, Some(Plus3Header { typ: 3, length: 500, param1: 40000, param2: 32768 }));
    assert_eq!(fs.load(1).unwrap().data, pattern(500, 4));
}

#[test]
fn dsk_big_to_zx_too_large() {
    let mut dsk = blank_dsk();
    let h = Plus3Header { typ: 3, length: 70000u32 as u16, param1: 32768, param2: 32768 };
    let f = Plus3File { name: *b"BIG     ", ext: *b"BIN", user: 0, header: Some(h), data: pattern(70000, 5) };
    dsk.check_room(&[Transfer::Plus3(f.clone())]).unwrap();
    dsk.save_transfer(&Transfer::Plus3(f)).unwrap();
    let t = dsk.load_transfer(0, &cfg()).unwrap();
    assert!(matches!(blank_trd().accept(t.clone(), &cfg()), Err(Error::TooLarge)));
    let tap = Image::from_bytes(Vec::new(), "tap").unwrap();
    assert!(matches!(tap.accept(t.clone(), &cfg()), Err(Error::TooLarge)));
    let dir = tmpdir("big");
    let p = export_transfer(&t, &dir, true, &cfg()).unwrap().unwrap();
    assert_eq!(p.file_name().unwrap(), "BIG.BIN");
    let raw = fs::read(&p).unwrap();
    assert_eq!(raw.len(), 70128);
    assert!(raw.starts_with(b"PLUS3DOS"));
    // A second export never overwrites the first.
    let p2 = export_transfer(&t, &dir, true, &cfg()).unwrap().unwrap();
    assert_ne!(p, p2);
    assert!(matches!(export_transfer(&t, &dir, false, &cfg()), Err(Error::TooLarge)));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn pc_to_dsk() {
    let dir = tmpdir("pc");
    let small = dir.join("small.bin");
    fs::write(&small, pattern(1000, 6)).unwrap();
    let big = dir.join("big.dat");
    fs::write(&big, pattern(70000, 7)).unwrap();
    let h = Plus3Header { typ: 3, length: 300, param1: 25000, param2: 32768 };
    let mut p3 = header::build(&h, 300).to_vec();
    p3.extend(pattern(300, 8));
    let p3_path = dir.join("game.p3");
    fs::write(&p3_path, &p3).unwrap();

    let mut dsk = blank_dsk();
    for p in [&small, &big, &p3_path] {
        let ts = import_pc_transfer(p, &dsk, 255, &cfg()).unwrap();
        assert_eq!(ts.len(), 1);
        let ts: Vec<Transfer> = ts.into_iter().map(|t| dsk.accept(t, &cfg()).unwrap().unwrap()).collect();
        dsk.check_room(&ts).unwrap();
        dsk.save_transfer(&ts[0]).unwrap();
    }
    let Image::Dsk(fs) = &dsk else { panic!() };
    assert_eq!((fs.files[0].name, fs.files[0].ext), (*b"SMALL   ", *b"BIN"));
    assert_eq!(fs.files[0].header, Some(Plus3Header { typ: 3, length: 1000, param1: 32768, param2: 32768 }));
    assert_eq!(fs.load(0).unwrap().data, pattern(1000, 6));
    assert_eq!(fs.files[1].header, None);
    let data = fs.load(1).unwrap().data;
    assert_eq!(&data[..70000], &pattern(70000, 7)[..]);
    assert_eq!(data.len(), 70000usize.div_ceil(128) * 128);
    assert_eq!(fs.load(2).unwrap().to_bytes(), p3);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn tzx_raw_only_to_tzx() {
    let mut tzx = Image::from_bytes(Tzx { major: 1, minor: 20, blocks: vec![turbo(), jump()] }.to_bytes(), "tzx").unwrap();
    let t = tzx.load_transfer(0, &cfg()).unwrap();
    assert!(matches!(&t, Transfer::Raw(b) if *b == turbo()));
    assert_eq!(t.display_name(), "Turbo");
    let j = tzx.load_transfer(1, &cfg()).unwrap();
    let tap = Image::from_bytes(Vec::new(), "tap").unwrap();
    assert!(tzx.accept(t.clone(), &cfg()).unwrap().is_some());
    for img in [blank_trd(), tap, blank_dsk()] {
        assert!(img.accept(t.clone(), &cfg()).unwrap().is_none());
        assert!(img.accept(j.clone(), &cfg()).unwrap().is_none());
    }
    assert!(tzx.accept(j.clone(), &cfg()).unwrap().is_none());
    assert!(matches!(tzx.save_transfer(&Transfer::Plus3(Plus3File {
        name: *b"X       ",
        ext: *b"   ",
        user: 0,
        header: None,
        data: vec![1],
    })), Err(Error::Format(_))));

    let dir = tmpdir("tzx");
    assert_eq!(export_transfer(&j, &dir, false, &cfg()).unwrap(), None);
    let p = export_transfer(&t, &dir, false, &cfg()).unwrap().unwrap();
    assert!(p.file_name().unwrap().to_string_lossy().eq_ignore_ascii_case("turbo.tzx"));
    let mut fresh = Image::from_bytes(Tzx::new().to_bytes(), "tzx").unwrap();
    let ts = import_pc_transfer(&p, &fresh, 255, &cfg()).unwrap();
    assert_eq!(ts.len(), 1);
    for t in ts {
        let t = fresh.accept(t, &cfg()).unwrap().unwrap();
        fresh.save_transfer(&t).unwrap();
    }
    let Image::Tzx(z) = &fresh else { panic!() };
    assert_eq!(z.blocks, vec![turbo()]);
    // Deleting and renaming work on a TZX image.
    tzx.delete(&[0], &cfg()).unwrap();
    assert_eq!(tzx.file_count(), 1);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn tap_tzx_both_ways() {
    let mut src = Tap::new();
    src.save(&basic_boot()).unwrap();
    src.save(&code_screen()).unwrap();
    let orig = src.to_bytes();
    let tap = Image::from_bytes(orig.clone(), "tap").unwrap();
    let mut tzx = Image::from_bytes(Tzx::new().to_bytes(), "tzx").unwrap();
    for i in [1, 3] {
        copy_one(&tap, i, &mut tzx).unwrap().unwrap();
    }
    assert_eq!(tzx.file_count(), 4);
    let tzx = Image::from_bytes(tzx.to_bytes(), "tzx").unwrap();
    assert!(matches!(tzx.load_transfer(1, &cfg()).unwrap(), Transfer::Zx(_)));
    let mut back = Image::from_bytes(Vec::new(), "tap").unwrap();
    for i in [1, 3] {
        copy_one(&tzx, i, &mut back).unwrap().unwrap();
    }
    assert_eq!(back.to_bytes(), orig);
}

#[test]
fn dsk_rename_delete_header() {
    let mut dsk = blank_dsk();
    dsk.save(&code_screen()).unwrap();
    dsk.rename(0, b"pic.scr", None).unwrap();
    assert_eq!(dsk.entries()[0].name, "PIC.SCR");
    dsk.rename(0, b"noext", None).unwrap();
    assert_eq!(dsk.entries()[0].name, "NOEXT");
    let h = Plus3Header { typ: 3, length: 6912, param1: 30000, param2: 0 };
    dsk.set_plus3_header(0, h).unwrap();
    assert_eq!(dsk.entries()[0].cols[0], "30000");
    assert_eq!(dsk.load(0, &cfg()).unwrap().start, 30000);
    assert!(matches!(dsk.compact(), Err(Error::Format(_))));
    dsk.delete(&[0], &cfg()).unwrap();
    assert_eq!(dsk.file_count(), 0);
    let Image::Dsk(fs) = &dsk else { panic!() };
    let _: &Plus3Fs = fs;
}

#[test]
fn headerless_plus3_hobeta_uses_cfg_start() {
    let f = Plus3File { name: *b"RAW     ", ext: *b"BIN", user: 0, header: None, data: pattern(1000, 9) };
    let c = CopyCfg { hobeta_start_addr: 25000, ..cfg() };
    let dir = tmpdir("hobstart");
    let p = export_transfer(&Transfer::Plus3(f), &dir, false, &c).unwrap().unwrap();
    let h = zxsn_core::hobeta::parse(&fs::read(&p).unwrap()).unwrap();
    assert_eq!((h.typ, h.start, h.length), (b'C', 25000, 1000));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn tzx_oversized_standard_block_is_raw() {
    // A standard block holding 65300 data bytes: too big for a TR-DOS file.
    let mut raw = vec![0xFF];
    raw.extend(pattern(65300, 3));
    raw.push(0);
    let mut body = 1000u16.to_le_bytes().to_vec();
    body.extend_from_slice(&(raw.len() as u16).to_le_bytes());
    body.extend(raw);
    let big = TzxBlock { id: 0x10, body };
    let tzx = Image::from_bytes(Tzx { major: 1, minor: 20, blocks: vec![big.clone()] }.to_bytes(), "tzx").unwrap();
    let t = tzx.load_transfer(0, &cfg()).unwrap();
    assert_eq!(t, Transfer::Raw(big.clone()));
    let mut other = Image::from_bytes(Tzx::new().to_bytes(), "tzx").unwrap();
    copy_one(&tzx, 0, &mut other).unwrap().unwrap();
    let Image::Tzx(z) = &other else { panic!() };
    assert_eq!(z.blocks, vec![big]);
}

#[test]
fn from_zx_clamps_header_length_to_body() {
    let f = ZxFile { name: b"short   ".to_vec(), typ: b'C', start: 30000, length: 1000, sectors: 2, line: None, body: vec![5; 500] };
    let p = Plus3File::from_zx(&f);
    assert_eq!(p.data.len(), 500);
    assert_eq!(p.header.unwrap().length, 500);
}

/// A standard speed block with `pause` ms and the given TAP block.
fn std_block(pause: u16, t: &TapBlock) -> TzxBlock {
    let mut raw = vec![t.flag];
    raw.extend_from_slice(&t.data);
    raw.push(t.data.iter().fold(t.flag, |x, b| x ^ b));
    let mut body = pause.to_le_bytes().to_vec();
    body.extend_from_slice(&(raw.len() as u16).to_le_bytes());
    body.extend(raw);
    TzxBlock { id: 0x10, body }
}

fn copy_to(src: &Image, idxs: &[usize], dst: &mut Image) {
    let mut ts = Vec::new();
    for &i in idxs {
        let t = src.load_transfer_to(i, dst, &cfg()).unwrap();
        ts.extend(dst.accept(t, &cfg()).unwrap());
    }
    dst.check_room(&ts).unwrap();
    for t in &ts {
        dst.save_transfer(t).unwrap();
    }
}

#[test]
fn tzx_to_tzx_is_byte_exact() {
    let hdr = std_block(777, &hdr_block(3, b"pic", 4, 30000, 32768));
    let data = std_block(1234, &TapBlock::new(0xFF, vec![1, 2, 3, 4]));
    let lone_hdr = std_block(55, &hdr_block(0, b"lone", 10, 10, 10));
    let blocks = vec![hdr.clone(), data.clone(), turbo(), jump(), lone_hdr.clone()];
    let src = Image::from_bytes(Tzx { major: 1, minor: 20, blocks }.to_bytes(), "tzx").unwrap();
    let text = TzxBlock { id: 0x30, body: vec![2, b'h', b'i'] };
    let mut dst = Image::from_bytes(Tzx { major: 1, minor: 13, blocks: vec![text.clone()] }.to_bytes(), "tzx").unwrap();
    copy_to(&src, &[0, 1, 2, 3, 4], &mut dst);
    // The jump is skipped; the rest arrive exactly as they were.
    let again = Image::from_bytes(dst.to_bytes(), "tzx").unwrap();
    let Image::Tzx(z) = &again else { panic!() };
    assert_eq!(z.blocks, vec![text, hdr, data, turbo(), lone_hdr]);

    // TZX -> TAP still converts: the data block (with its header) becomes
    // a header + data pair.
    let mut tap = Image::from_bytes(Vec::new(), "tap").unwrap();
    copy_to(&src, &[1], &mut tap);
    let Image::Tap(t) = &tap else { panic!() };
    assert_eq!(t.blocks, vec![hdr_block(3, b"pic", 4, 30000, 32768), TapBlock::new(0xFF, vec![1, 2, 3, 4])]);
}

#[test]
fn dsk_rename_refuses_long_parts() {
    let mut dsk = blank_dsk();
    dsk.save(&code_screen()).unwrap();
    let before = dsk.to_bytes();
    for name in [&b"toolongname.scr"[..], b"pic.scrx", b"123456789"] {
        let err = dsk.rename(0, name, None).unwrap_err();
        assert!(matches!(&err, Error::Format(m) if m == "name must be 8.3"), "{err:?}");
    }
    assert_eq!(dsk.to_bytes(), before);
    dsk.rename(0, b"12345678.abc", None).unwrap();
    assert_eq!(dsk.entries()[0].name, "12345678.ABC");
}

#[test]
fn export_bytes_matches_export_transfer() {
    use zxsn_core::copy::export_bytes;
    let p3 = Plus3File {
        name: *b"GAME    ",
        ext: *b"BIN",
        user: 0,
        header: Some(Plus3Header { typ: 3, length: 1000, param1: 30000, param2: 32768 }),
        data: pattern(1000, 3),
    };
    let cases = [
        Transfer::Zx(code_screen()),
        Transfer::Zx(basic_boot()),
        Transfer::Plus3(p3),
        Transfer::Raw(turbo()),
    ];
    let dir = tmpdir("bytes");
    for t in &cases {
        for raw in [false, true] {
            let (name, data) = export_bytes(t, raw, &cfg()).unwrap().unwrap();
            let p = export_transfer(t, &dir, raw, &cfg()).unwrap().unwrap();
            assert_eq!(p.file_name().unwrap().to_string_lossy(), name);
            assert_eq!(fs::read(&p).unwrap(), data);
            fs::remove_file(&p).unwrap();
        }
    }
    assert_eq!(export_bytes(&Transfer::Raw(jump()), false, &cfg()).unwrap(), None);
    let _ = fs::remove_dir_all(&dir);
}
