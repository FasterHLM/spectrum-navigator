//! MGT (+D / DISCiPLE) images behind `Image`: detection, rows, conversions,
//! copying, the read-only case.

use zxsn_core::bsdos::{Bsdos, BsdosFile, BsdosView};
use zxsn_core::catalog::{catalog, may_be_image};
use zxsn_core::copy::{export_bytes, image_in_file, import_bytes_transfer, CopyCfg};
use zxsn_core::disk::{DskImage, SectorDisk};
use zxsn_core::image::Image;
use zxsn_core::mdos::{Mdos, MdosFile};
use zxsn_core::mgt::{Mgt, MgtFile, IMAGE_LEN, TAIL_LEN};
use zxsn_core::plus3::{Plus3File, Plus3Header};
use zxsn_core::transfer::Transfer;
use zxsn_core::trdos::{new_trd, TrDos};
use zxsn_core::{hobeta, Error, ZxFile};

/// `10 CLS` `20 STOP`.
fn basic() -> Vec<u8> {
    vec![0, 10, 2, 0, 0xFB, 0x0D, 0, 20, 2, 0, 0xE2, 0x0D]
}

fn snap(name: &[u8]) -> MgtFile {
    let mut tail = [0u8; TAIL_LEN];
    tail[10] = 0x3F; // a register byte, to see it kept
    MgtFile { name: name.to_vec(), typ: 5, tail, data: vec![0xAB; 49152] }
}

fn mgt(files: &[MgtFile]) -> Vec<u8> {
    let mut m = Mgt::blank();
    for f in files {
        m.save(f).unwrap();
    }
    m.to_bytes()
}

/// `run` (BASIC, LINE 10), `code` (1000 bytes at 30000), `pic` (SCREEN$),
/// `game` (48K snapshot).
fn sample() -> Vec<u8> {
    let prog = basic();
    let mut pic = MgtFile::code(b"pic", 16384, vec![5; 6912]);
    pic.typ = 7;
    mgt(&[
        MgtFile::program(b"run", 10, prog.len() as u16, prog),
        MgtFile::code(b"code", 30000, vec![7; 1000]),
        pic,
        snap(b"game"),
    ])
}

/// Entry 0 byte 255 set: MasterDOS's longer directory, read-only.
fn read_only() -> Vec<u8> {
    let mut b = sample();
    b[255] = 1;
    b
}

fn trd_img() -> Image {
    Image::from_bytes(new_trd(80, b"T").unwrap().to_bytes(), "trd").unwrap()
}

fn mgt_img(b: Vec<u8>) -> Image {
    Image::from_bytes(b, "mgt").unwrap()
}

#[test]
fn detected_by_extension_and_content() {
    let b = sample();
    for ext in ["mgt", "MGT", "", "img", "dsk"] {
        assert!(matches!(Image::from_bytes(b.clone(), ext), Ok(Image::Mgt(_))), "{ext}");
    }
    // A blank disk (all zeros) too.
    assert!(matches!(Image::from_bytes(vec![0; IMAGE_LEN], "mgt"), Ok(Image::Mgt(_))));
    // A damaged entry: `is_mgt` says no, but `.mgt` still opens (the entry is odd).
    let mut odd = sample();
    let o = 4 * 256; // slot 4
    odd[o] = 0x0E;
    odd[o + 1..o + 11].copy_from_slice(b"broken    ");
    assert!(!zxsn_core::mgt::is_mgt(&odd));
    let img = Image::from_bytes(odd.clone(), "mgt").unwrap();
    let e = img.entries();
    assert_eq!((e[4].name.as_str(), e[4].ext.as_str()), ("broken", "?"));
    assert!(!matches!(Image::from_bytes(odd, ""), Ok(Image::Mgt(_))));
    // A .mgt of the wrong size: the MGT error.
    let err = Image::from_bytes(vec![0; 1000], "mgt").err().unwrap().to_string();
    assert!(err.contains("MGT"), "{err}");
    // A TRD is never an MGT, nor is a TR-DOS disk padded to 819200 bytes.
    assert!(matches!(trd_img(), Image::Trd(_)));
    let mut big = new_trd(80, b"T").unwrap().to_bytes();
    big.resize(IMAGE_LEN, 0);
    assert!(!matches!(Image::from_bytes(big, ""), Ok(Image::Mgt(_))));
    assert!(may_be_image(&b[..0x900], "mgt"));
}

#[test]
fn rows_like_tape_columns() {
    let img = mgt_img(sample());
    let e = img.entries();
    assert_eq!(e.len(), 4);
    assert_eq!((e[0].name.as_str(), e[0].ext.as_str(), e[0].length), ("run", "P", 12));
    assert_eq!(e[0].cols, [String::new(), "12".to_string(), "10".to_string()]);
    assert_eq!((e[1].name.as_str(), e[1].ext.as_str()), ("code", "B"));
    assert_eq!(e[1].cols, ["30,000".to_string(), "1,000".to_string(), String::new()]);
    assert_eq!((e[2].ext.as_str(), e[2].cols[0].as_str()), ("S", "16,384"));
    // A snapshot: `Z`, its type name where the start would be.
    assert_eq!((e[3].name.as_str(), e[3].ext.as_str(), e[3].length), ("game", "Z", 49152));
    assert_eq!(e[3].cols[0], "SNP 48k");
    assert_eq!((e[0].start, e[0].sectors, e[0].deleted, e[0].is_dir), (None, None, false, false));
    assert_eq!(img.file_count(), 4);
    let used = 1 + 2 + 14 + 97; // sectors of the four files (9-byte header + data, 510 per sector)
    assert_eq!(img.free_kb(), Some(((1560 - used) * 510 / 1024) as u32));
}

#[test]
fn catalog_line() {
    let lines = catalog(&sample(), "mgt").unwrap();
    assert!(lines[0].starts_with("MGT disk (+D/DISCiPLE), 4 files, "), "{lines:?}");
    assert!(lines[0].ends_with("K free"), "{lines:?}");
    assert!(lines.iter().any(|l| l.starts_with("run")), "{lines:?}");
    let ro = catalog(&read_only(), "mgt").unwrap();
    assert!(ro[0].ends_with(", read-only"), "{ro:?}");
}

#[test]
fn load_and_save_through_trdos_form() {
    let img = mgt_img(sample());
    let cfg = CopyCfg::default();
    let p = img.load(0, &cfg).unwrap();
    assert_eq!((p.typ, p.start, p.length, p.line), (b'B', 12, 12, Some(10)));
    assert_eq!(&p.body[12..16], &[0x80, 0xAA, 10, 0]);
    let s = img.load(2, &cfg).unwrap();
    assert_eq!((s.typ, s.start, s.length), (b'C', 16384, 6912));
    assert!(img.load(3, &cfg).is_err(), "a snapshot has no TR-DOS form");
    let mut img = mgt_img(mgt(&[]));
    let code = ZxFile { name: b"pic".to_vec(), typ: b'C', start: 16384, length: 300, sectors: 2, line: None, body: vec![9; 512] };
    img.save(&code).unwrap();
    let Image::Mgt(m) = &img else { panic!() };
    let e = m.entries();
    assert_eq!((e[0].typ, e[0].length, e[0].param1), (4, 300, 16384));
    assert_eq!(m.read(0).unwrap(), vec![9; 300]);
}

#[test]
fn transfers_between_mgt_and_the_others() {
    let cfg = CopyCfg::default();
    let src = mgt_img(sample());
    let prog = src.load_transfer(0, &cfg).unwrap();
    assert!(matches!(&prog, Transfer::Mgt(f) if f.typ == 1 && f.name == b"run"));
    assert_eq!(prog.display_name(), "run");
    let game = src.load_transfer(3, &cfg).unwrap();
    // MGT -> MGT: as is, snapshots too.
    let other = mgt_img(mgt(&[]));
    assert_eq!(other.accept(prog.clone(), &cfg).unwrap(), Some(prog.clone()));
    assert_eq!(other.accept(game.clone(), &cfg).unwrap(), Some(game.clone()));
    // MGT -> TR-DOS: a program with its autostart; a snapshot is skipped.
    let trd = trd_img();
    let Some(Transfer::Zx(z)) = trd.accept(prog.clone(), &cfg).unwrap() else { panic!() };
    assert_eq!((z.typ, z.start, z.line), (b'B', 12, Some(10)));
    assert_eq!(trd.accept(game.clone(), &cfg).unwrap(), None);
    // MGT -> DSK, MDOS, BS-DOS.
    let dsk = Image::from_bytes(DskImage::blank_plus3().to_bytes(), "dsk").unwrap();
    let Some(Transfer::Plus3(p)) = dsk.accept(prog.clone(), &cfg).unwrap() else { panic!() };
    assert_eq!(p.header.map(|h| (h.typ, h.param1, h.param2)), Some((0, 10, 12)));
    assert_eq!(dsk.accept(game.clone(), &cfg).unwrap(), None);
    let d80 = Image::Mdos(Mdos::blank(80, b"D").unwrap());
    let Some(Transfer::Mdos(m)) = d80.accept(prog.clone(), &cfg).unwrap() else { panic!() };
    assert_eq!((m.typ, m.param1, m.param2), (b'P', 10, 12));
    assert_eq!(d80.accept(game.clone(), &cfg).unwrap(), None);
    let mbd = Image::Bsdos(BsdosView::new(Bsdos::blank(b"B").unwrap()));
    let Some(Transfer::Bsdos(b)) = mbd.accept(src.load_transfer(1, &cfg).unwrap(), &cfg).unwrap() else { panic!() };
    assert_eq!((b.typ, b.param1, b.data.len()), (3, 30000, 1000));
    assert_eq!(mbd.accept(game, &cfg).unwrap(), None);
    // The others -> MGT.
    let h = Plus3Header { typ: 3, length: 4, param1: 30000, param2: 32768 };
    let p3 = Plus3File { name: *b"CODE    ", ext: *b"BIN", user: 0, header: Some(h), data: vec![1, 2, 3, 4] };
    let Some(Transfer::Mgt(f)) = other.accept(Transfer::Plus3(p3), &cfg).unwrap() else { panic!() };
    assert_eq!((f.typ, f.param1(), &f.data[..]), (4, 30000, &[1u8, 2, 3, 4][..]));
    let md = MdosFile { name: b"prog".to_vec(), typ: b'P', param1: 20, param2: 12, attr: 0x0F, data: basic() };
    let Some(Transfer::Mgt(f)) = other.accept(Transfer::Mdos(md), &cfg).unwrap() else { panic!() };
    assert_eq!((f.typ, f.param1(), f.param2()), (1, 20, 12));
    let bs = BsdosFile { typ: 3, name: b"bs".to_vec(), param1: 40000, param2: 32768, has_header: true, data: vec![1; 9] };
    let Some(Transfer::Mgt(f)) = other.accept(Transfer::Bsdos(bs), &cfg).unwrap() else { panic!() };
    assert_eq!((f.typ, f.param1()), (4, 40000));
    let mut t = TrDos::open(new_trd(80, b"T").unwrap()).unwrap();
    t.save(&ZxFile { name: b"x".to_vec(), typ: b'C', start: 1, length: 3, sectors: 1, line: None, body: vec![7; 256] })
        .unwrap();
    let trd = Image::from_bytes(t.disk.to_bytes(), "trd").unwrap();
    let Some(Transfer::Mgt(f)) = other.accept(trd.load_transfer(0, &cfg).unwrap(), &cfg).unwrap() else { panic!() };
    assert_eq!((f.typ, f.param1(), f.data.len()), (4, 1, 3));
}

#[test]
fn snapshot_copies_between_mgt_disks_with_its_registers() {
    let cfg = CopyCfg::default();
    let src = mgt_img(sample());
    let mut dst = mgt_img(mgt(&[]));
    let t = dst.accept(src.load_transfer(3, &cfg).unwrap(), &cfg).unwrap().unwrap();
    dst.check_room(std::slice::from_ref(&t)).unwrap();
    dst.save_transfer(&t).unwrap();
    let Image::Mgt(m) = &dst else { panic!() };
    let e = &m.entries()[0];
    assert_eq!((e.typ, e.length, e.tail[10]), (5, 49152, 0x3F));
    assert_eq!(m.read(0).unwrap(), vec![0xAB; 49152]);
}

#[test]
fn export_to_pc() {
    let cfg = CopyCfg::default();
    let img = mgt_img(sample());
    let t = img.load_transfer(0, &cfg).unwrap();
    let (name, data) = export_bytes(&t, false, &cfg).unwrap().unwrap();
    assert_eq!(name, "run.$b");
    let h = hobeta::parse(&data).unwrap();
    assert_eq!((h.typ, h.start, h.length), (b'B', 12, 12));
    let t = img.load_transfer(1, &cfg).unwrap();
    assert_eq!(export_bytes(&t, true, &cfg).unwrap().unwrap(), ("code.$c!".to_string(), vec![7; 1000]));
    // A snapshot goes as it is, F5 or Alt+F5, named by its type.
    let t = img.load_transfer(3, &cfg).unwrap();
    for raw in [false, true] {
        assert_eq!(export_bytes(&t, raw, &cfg).unwrap().unwrap(), ("game.snp48k".to_string(), vec![0xAB; 49152]));
    }
    // Code over 65280 bytes: raw only.
    let big = Transfer::Mgt(MgtFile::code(b"big", 0, vec![1; 65500]));
    assert!(matches!(export_bytes(&big, false, &cfg), Err(Error::TooLarge)));
    assert_eq!(export_bytes(&big, true, &cfg).unwrap().unwrap().1.len(), 65500);
}

#[test]
fn import_from_pc() {
    let cfg = CopyCfg::default();
    let target = mgt_img(mgt(&[]));
    let mut body = vec![3u8; 300];
    body.resize(512, 0);
    let f = ZxFile { name: b"game    ".to_vec(), typ: b'C', start: 25000, length: 300, sectors: 2, line: None, body };
    let mut hob = hobeta::header(&f).to_vec();
    hob.extend_from_slice(&f.body);
    let ts = import_bytes_transfer("game.$c", &hob, &target, 0, &cfg).unwrap();
    let [Transfer::Mgt(m)] = &ts[..] else { panic!("{ts:?}") };
    assert_eq!((m.typ, m.param1(), m.data.len(), &m.name[..]), (4, 25000, 300, &b"game"[..]));
    let ts = import_bytes_transfer("picture-long.scr", &[1; 6912], &target, 0, &cfg).unwrap();
    let [Transfer::Mgt(m)] = &ts[..] else { panic!("{ts:?}") };
    assert_eq!((m.typ, m.param1(), m.data.len(), &m.name[..]), (4, 32768, 6912, &b"picture-lo"[..]));
    assert!(matches!(import_bytes_transfer("huge.bin", &vec![0; 70000], &target, 0, &cfg), Err(Error::TooLarge)));
}

#[test]
fn check_room_save_delete_rename_params() {
    let cfg = CopyCfg::default();
    let mut img = mgt_img(sample());
    let full = Transfer::Mgt(MgtFile::code(b"big", 0, vec![0; 65000]));
    let many: Vec<Transfer> = (0..13).map(|_| full.clone()).collect();
    assert!(matches!(img.check_room(&many), Err(Error::DiskFull)));
    let zx = Transfer::Zx(ZxFile { name: b"z".to_vec(), typ: b'C', start: 0, length: 1, sectors: 1, line: None, body: vec![0; 256] });
    assert!(img.check_room(std::slice::from_ref(&zx)).is_err(), "not in this image's form");
    assert!(img.save_transfer(&zx).is_err());
    // Same name: File exists, image unchanged.
    let before = img.to_bytes();
    let dup = Transfer::Mgt(MgtFile::code(b"CODE", 1, vec![1]));
    let err = img.save_transfer(&dup).unwrap_err().to_string();
    assert!(err.contains("File exists"), "{err}");
    assert_eq!(img.to_bytes(), before);
    img.rename(1, b"newcode", None).unwrap();
    img.rename(1, b"newcode", None).unwrap();
    assert_eq!(img.entries()[1].name, "newcode");
    img.set_mgt_params(1, 7, 16384, 0).unwrap();
    assert_eq!((img.entries()[1].ext.as_str(), img.entries()[1].cols[0].as_str()), ("S", "16,384"));
    assert!(img.set_mgt_params(3, 4, 1, 1).is_err(), "a snapshot has no parameters");
    img.delete(&[0], &cfg).unwrap();
    assert_eq!(img.file_count(), 3);
    assert!(img.set_mgt_params(0, 4, 1, 1).is_ok());
}

#[test]
fn read_only_disk_refuses_writes() {
    let cfg = CopyCfg::default();
    let mut img = mgt_img(read_only());
    assert_eq!(img.entries().len(), 4);
    assert!(img.load_transfer(1, &cfg).is_ok(), "files still read");
    let t = Transfer::Mgt(MgtFile::code(b"new", 1, vec![1]));
    assert!(matches!(img.check_room(std::slice::from_ref(&t)), Err(Error::ReadOnly)));
    assert!(matches!(img.save_transfer(&t), Err(Error::ReadOnly)));
    assert!(matches!(img.delete(&[0], &cfg), Err(Error::ReadOnly)));
    assert!(matches!(img.rename(0, b"x", None), Err(Error::ReadOnly)));
    assert!(matches!(img.set_mgt_params(1, 4, 1, 1), Err(Error::ReadOnly)));
    assert_eq!(img.to_bytes(), read_only());
}

#[test]
fn mgt_file_unpacks() {
    let img = image_in_file("disk.mgt", &sample()).unwrap();
    assert!(matches!(img, Image::Mgt(_)));
    assert!(zxsn_core::copy::is_unpack_name("A.MGT"));
}
