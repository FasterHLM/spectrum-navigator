//! MDOS images behind `Image`: detection, rows, conversions, copying.

use zxsn_core::catalog::catalog;
use zxsn_core::copy::{export_bytes, import_bytes_transfer, CopyCfg};
use zxsn_core::disk::{DskImage, SectorDisk};
use zxsn_core::image::Image;
use zxsn_core::mdos::{Mdos, MdosFile};
use zxsn_core::plus3::{Plus3File, Plus3Header};
use zxsn_core::transfer::Transfer;
use zxsn_core::trdos::{new_trd, TrDos};
use zxsn_core::{hobeta, Error, ZxFile};

fn mf(typ: u8, name: &[u8], p1: u16, p2: u16, data: Vec<u8>) -> MdosFile {
    MdosFile { name: name.to_vec(), typ, param1: p1, param2: p2, attr: 0x0F, data }
}

/// `10 CLS` `20 STOP`.
fn basic() -> Vec<u8> {
    vec![0, 10, 2, 0, 0xFB, 0x0D, 0, 20, 2, 0, 0xE2, 0x0D]
}

fn d80(files: &[MdosFile]) -> Vec<u8> {
    let mut m = Mdos::blank(80, b"DISK").unwrap();
    for f in files {
        m.save(f).unwrap();
    }
    m.to_bytes()
}

fn sample() -> Vec<u8> {
    let prog = basic();
    d80(&[
        mf(b'P', b"run", 10, prog.len() as u16, prog),
        mf(b'B', b"screen", 16384, 0x8000, vec![5; 6912]),
        mf(b'N', b"nums", 0, 0, vec![1, 2, 3]),
    ])
}

#[test]
fn detected_by_content_and_extension() {
    let b = sample();
    for ext in ["d80", "D80", "", "trd", "img"] {
        assert!(matches!(Image::from_bytes(b.clone(), ext), Ok(Image::Mdos(_))), "{ext}");
    }
    let d40 = Mdos::blank(40, b"X").unwrap().to_bytes();
    assert!(matches!(Image::from_bytes(d40, "d40"), Ok(Image::Mdos(_))));
    // A .d80 that is not MDOS: the MDOS error, not a TRD one.
    let err = Image::from_bytes(vec![0; 737280], "d80").err().unwrap().to_string();
    assert!(err.contains("MDOS"), "{err}");
}

#[test]
fn rows_like_tape_columns() {
    let img = Image::from_bytes(sample(), "d80").unwrap();
    let e = img.entries();
    assert_eq!(e.len(), 3);
    assert_eq!((e[0].name.as_str(), e[0].ext.as_str(), e[0].length), ("run", "P", 12));
    assert_eq!(e[0].cols, [String::new(), "12".to_string(), "10".to_string()]);
    assert_eq!((e[1].name.as_str(), e[1].ext.as_str()), ("screen", "B"));
    assert_eq!(e[1].cols, ["16,384".to_string(), "6,912".to_string(), String::new()]);
    assert_eq!((e[0].start, e[0].sectors, e[0].deleted), (None, None, false));
    assert_eq!(img.file_count(), 3);
    assert_eq!(img.free_kb(), Some((1426 - 1 - 14 - 1) / 2));
}

#[test]
fn load_converts_to_trdos() {
    let img = Image::from_bytes(sample(), "d80").unwrap();
    let cfg = CopyCfg::default();
    let p = img.load(0, &cfg).unwrap();
    assert_eq!((p.typ, p.start, p.length, p.line), (b'B', 12, 12, Some(10)));
    assert_eq!(&p.name[..], b"run       ");
    assert_eq!(&p.body[..12], &basic()[..]);
    assert_eq!(&p.body[12..16], &[0x80, 0xAA, 10, 0]);
    let c = img.load(1, &cfg).unwrap();
    assert_eq!((c.typ, c.start, c.length, c.sectors), (b'C', 16384, 6912, 27));
    let n = img.load(2, &cfg).unwrap();
    assert_eq!(n.typ, b'D');
}

#[test]
fn save_converts_from_trdos() {
    let mut img = Image::from_bytes(d80(&[]), "d80").unwrap();
    let mut body = basic();
    body.extend_from_slice(&[0x80, 0xAA, 20, 0]);
    body.resize(256, 0);
    let prog = ZxFile { name: b"boot    ".to_vec(), typ: b'B', start: 12, length: 12, sectors: 1, line: None, body };
    img.save(&prog).unwrap();
    let code = ZxFile { name: b"pic".to_vec(), typ: b'C', start: 16384, length: 300, sectors: 2, line: None, body: vec![9; 512] };
    img.save(&code).unwrap();
    let Image::Mdos(m) = &img else { panic!() };
    let e = m.entries();
    assert_eq!((e[0].typ, &e[0].name[..4], e[0].length, e[0].param1, e[0].param2), (b'P', &b"boot"[..], 12, 20, 12));
    assert_eq!(m.read(0).unwrap(), basic());
    assert_eq!((e[1].typ, e[1].length, e[1].param1, e[1].param2), (b'B', 300, 16384, 0x8000));
    assert_eq!(m.read(1).unwrap(), vec![9; 300]);
}

#[test]
fn transfers_between_mdos_trdos_and_dsk() {
    let cfg = CopyCfg::default();
    let src = Image::from_bytes(sample(), "d80").unwrap();
    let t = src.load_transfer(0, &cfg).unwrap();
    assert!(matches!(&t, Transfer::Mdos(f) if f.typ == b'P' && f.name == b"run"));
    assert_eq!(t.display_name(), "run");
    // MDOS -> MDOS: as is.
    let other = Image::from_bytes(d80(&[]), "d80").unwrap();
    assert_eq!(other.accept(t.clone(), &cfg).unwrap(), Some(t.clone()));
    // MDOS -> TR-DOS: a ZX file.
    let trd = Image::from_bytes(new_trd(80, b"T").unwrap().to_bytes(), "trd").unwrap();
    let Some(Transfer::Zx(z)) = trd.accept(t.clone(), &cfg).unwrap() else { panic!() };
    assert_eq!((z.typ, z.line), (b'B', Some(10)));
    // MDOS -> DSK: a Program with its autostart.
    let dsk = Image::from_bytes(DskImage::blank_plus3().to_bytes(), "dsk").unwrap();
    let Some(Transfer::Plus3(p)) = dsk.accept(t, &cfg).unwrap() else { panic!() };
    assert_eq!(p.header.map(|h| (h.typ, h.param1, h.param2)), Some((0, 10, 12)));
    // DSK -> MDOS: a code file.
    let h = Plus3Header { typ: 3, length: 4, param1: 30000, param2: 32768 };
    let p3 = Plus3File { name: *b"CODE    ", ext: *b"BIN", user: 0, header: Some(h), data: vec![1, 2, 3, 4] };
    let Some(Transfer::Mdos(m)) = other.accept(Transfer::Plus3(p3), &cfg).unwrap() else { panic!() };
    assert_eq!((m.typ, m.param1, &m.data[..]), (b'B', 30000, &[1u8, 2, 3, 4][..]));
    // ZX -> MDOS.
    let mut t = TrDos::open(new_trd(80, b"T").unwrap()).unwrap();
    t.save(&ZxFile { name: b"x".to_vec(), typ: b'C', start: 1, length: 3, sectors: 1, line: None, body: vec![7; 256] })
        .unwrap();
    let trd = Image::from_bytes(t.disk.to_bytes(), "trd").unwrap();
    let zt = trd.load_transfer(0, &cfg).unwrap();
    let Some(Transfer::Mdos(m)) = other.accept(zt, &cfg).unwrap() else { panic!() };
    assert_eq!((m.typ, m.param1, m.data.len()), (b'B', 1, 3));
}

#[test]
fn check_room_and_save_transfer() {
    let cfg = CopyCfg::default();
    let mut img = Image::from_bytes(Mdos::blank(40, b"X").unwrap().to_bytes(), "d40").unwrap();
    let big = Transfer::Mdos(mf(b'B', b"big", 0, 0, vec![0; 400 * 1024]));
    assert!(matches!(img.check_room(&[big]), Err(Error::DiskFull)));
    let ok = Transfer::Mdos(mf(b'B', b"ok", 0, 0, vec![1; 1000]));
    img.check_room(std::slice::from_ref(&ok)).unwrap();
    img.save_transfer(&ok).unwrap();
    assert_eq!(img.load_transfer(0, &cfg).unwrap(), ok);
    let zx = Transfer::Zx(ZxFile { name: b"z".to_vec(), typ: b'C', start: 0, length: 1, sectors: 1, line: None, body: vec![0; 256] });
    assert!(img.check_room(std::slice::from_ref(&zx)).is_err(), "not in this image's form");
    assert!(img.save_transfer(&zx).is_err());
}

#[test]
fn rename_type_params_label_delete() {
    let cfg = CopyCfg::default();
    let mut img = Image::from_bytes(sample(), "d80").unwrap();
    img.rename(1, b"logo", None).unwrap();
    img.rename(2, b"chars", Some(b'C')).unwrap();
    img.set_mdos_params(1, b'B', 30000, 1).unwrap();
    img.set_mdos_label(b"NEW").unwrap();
    let img2 = Image::from_bytes(img.to_bytes(), "d80").unwrap();
    let e = img2.entries();
    assert_eq!((e[1].name.as_str(), e[1].cols[0].as_str()), ("logo", "30,000"));
    assert_eq!((e[2].name.as_str(), e[2].ext.as_str()), ("chars", "C"));
    let Image::Mdos(m) = &img2 else { panic!() };
    assert_eq!(&m.label()[..3], b"NEW");
    let mut img = img2;
    img.delete(&[0], &cfg).unwrap();
    assert!(img.entries()[0].deleted);
    assert!(img.load(0, &cfg).is_err());
    assert!(img.set_label([b' '; 11]).is_err(), "TR-DOS label call");
}

#[test]
fn catalog_lists_files() {
    let b = sample();
    let c = catalog(&b, "d80").unwrap();
    assert!(c[0].starts_with("MDOS disk (D80), label DISK, 3 files"), "{c:?}");
    assert!(c.iter().any(|l| l.starts_with("run") && l.contains(" P")), "{c:?}");
    // Without a helpful extension too.
    assert!(catalog(&b, "").is_some());
}

#[test]
fn export_hobeta_and_raw() {
    let cfg = CopyCfg::default();
    let img = Image::from_bytes(sample(), "d80").unwrap();
    let t = img.load_transfer(1, &cfg).unwrap();
    let (name, data) = export_bytes(&t, false, &cfg).unwrap().unwrap();
    assert_eq!(name, "screen.$c");
    let h = hobeta::parse(&data).unwrap();
    assert_eq!((h.typ, h.start, h.length), (b'C', 16384, 6912));
    let (name, data) = export_bytes(&t, true, &cfg).unwrap().unwrap();
    assert_eq!((name.as_str(), data.len()), ("screen.$c!", 6912));
    // Longer than a Hobeta file: raw keeps it whole, Hobeta refuses.
    let long = Transfer::Mdos(mf(b'Q', b"seq", 0, 0, vec![3; 70000]));
    assert!(matches!(export_bytes(&long, false, &cfg), Err(Error::TooLarge)));
    let (name, data) = export_bytes(&long, true, &cfg).unwrap().unwrap();
    assert_eq!((name.as_str(), data.len()), ("seq.$c!", 70000), "TR-DOS letter: code");
}

#[test]
fn import_from_pc() {
    let cfg = CopyCfg::default();
    let target = Image::from_bytes(d80(&[]), "d80").unwrap();
    // A Hobeta file keeps its type, start and name.
    let f = ZxFile { name: b"game    ".to_vec(), typ: b'C', start: 25000, length: 300, sectors: 2, line: None, body: vec![4; 512] };
    let mut hob = hobeta::header(&f).to_vec();
    hob.extend_from_slice(&f.body);
    let ts = import_bytes_transfer("game.$c", &hob, &target, 0, &cfg).unwrap();
    assert!(matches!(&ts[..], [Transfer::Mdos(m)] if m.name == b"game" && m.param1 == 25000 && m.data.len() == 300));
    // Anything else: one code file at hobeta_start_addr, named after the stem.
    let ts = import_bytes_transfer("picture.scr", &[1; 6912], &target, 0, &cfg).unwrap();
    assert!(matches!(&ts[..], [Transfer::Mdos(m)]
        if m.name == b"picture" && m.typ == b'B' && m.param1 == 32768 && m.data.len() == 6912));
    let ts = import_bytes_transfer("a-very-long-name.bin", &[1; 70000], &target, 0, &cfg).unwrap();
    assert!(matches!(&ts[..], [Transfer::Mdos(m)] if m.name == b"a-very-lon" && m.data.len() == 70000));
}

#[test]
fn rename_keeps_name_on_type_change_and_checks_new_pair() {
    let mut m = Mdos::blank(80, b"R").unwrap();
    m.save(&mf(b'B', b"a", 0, 0, vec![1])).unwrap();
    m.save(&mf(b'B', b"x", 0, 0, vec![2])).unwrap();
    let mut b = m.to_bytes();
    // Slot 1's name holds a byte the sanitizer would turn into `_`.
    b[6 * 512 + 32 + 2] = 0xC1;
    let mut img = Image::from_bytes(b, "d80").unwrap();
    let Image::Mdos(m) = &img else { panic!() };
    let raw = m.entries()[1].name;
    // Type only (the name passed is the entry's own): the name bytes stay.
    img.rename(1, &raw[..2], Some(b'C')).unwrap();
    let Image::Mdos(m) = &img else { panic!() };
    assert_eq!((m.entries()[1].typ, m.entries()[1].name), (b'C', raw));
    // Name and type together: `x`(C) -> `a`(P) while `a`(B) exists is fine.
    img.rename(1, b"a", Some(b'P')).unwrap();
    let Image::Mdos(m) = &img else { panic!() };
    assert_eq!((m.entries()[1].typ, &m.entries()[1].name[..2]), (b'P', &b"a\0"[..]));
    // ...but onto an existing pair it is refused.
    assert!(img.rename(0, b"a", Some(b'P')).unwrap_err().to_string().contains("File exists"));
}
