//! BS-DOS images behind `Image`: detection, folders, rows, conversions,
//! copying, and a large hard-disk file worked on slot by slot.

use zxsn_core::bsdos::{Bsdos, BsdosFile, Loc, SLOT_BYTES};
use zxsn_core::catalog::catalog;
use zxsn_core::copy::{export_bytes, import_bytes_transfer, import_bytes_unpacking, is_unpack_name, CopyCfg};
use zxsn_core::disk::{DskImage, SectorDisk};
use zxsn_core::image::{Image, MAX_IMAGE_BYTES};
use zxsn_core::mdos::{Mdos, MdosFile};
use zxsn_core::plus3::{Plus3File, Plus3Header};
use zxsn_core::tap::Tap;
use zxsn_core::transfer::Transfer;
use zxsn_core::trdos::{new_trd, TrDos};
use zxsn_core::{hobeta, Error, ZxFile};

fn bf(typ: u8, name: &[u8], p1: u16, p2: u16, data: Vec<u8>) -> BsdosFile {
    BsdosFile { typ, name: name.to_vec(), param1: p1, param2: p2, has_header: true, data }
}

/// `10 CLS` `20 STOP`.
fn basic() -> Vec<u8> {
    vec![0, 10, 2, 0, 0xFB, 0x0D, 0, 20, 2, 0, 0xE2, 0x0D]
}

const ROOT: Loc = Loc { disk: 0, dir: 0 };

/// A floppy: `run` (program, line 10), `screen` (code at 16384) in the root,
/// folder `GAMES` holding `inner` and folder `deep` holding `x`.
fn sample() -> Vec<u8> {
    let mut b = Bsdos::blank(b"DiskName").unwrap();
    let prog = basic();
    b.save(ROOT, &bf(0, b"run", 10, prog.len() as u16, prog)).unwrap();
    b.save(ROOT, &bf(3, b"screen", 16384, 32768, vec![5; 6912])).unwrap();
    let games = b.mkdir(ROOT, b"GAMES").unwrap();
    b.save(games, &bf(3, b"inner", 30000, 32768, vec![1, 2, 3])).unwrap();
    let deep = b.mkdir(games, b"deep").unwrap();
    b.save(deep, &bf(3, b"x", 1, 32768, vec![9; 10])).unwrap();
    b.to_bytes()
}

fn slot(b: Vec<u8>) -> Vec<u8> {
    let mut s = b;
    s.resize(SLOT_BYTES, 0xFF);
    s
}

fn hdd(disks: &[Vec<u8>]) -> Vec<u8> {
    disks.iter().flat_map(|d| slot(d.clone())).collect()
}

fn trd() -> Image {
    Image::from_bytes(new_trd(80, b"T").unwrap().to_bytes(), "trd").unwrap()
}

fn blank_img() -> Image {
    Image::from_bytes(Bsdos::blank(b"B").unwrap().to_bytes(), "mbd").unwrap()
}

#[test]
fn detected_by_content_and_extension() {
    let b = sample();
    for ext in ["mbd", "MBD", "", "trd", "img"] {
        assert!(matches!(Image::from_bytes(b.clone(), ext), Ok(Image::Bsdos(_))), "{ext}");
    }
    let h = hdd(&[sample(), sample()]);
    assert!(matches!(Image::from_bytes(h.clone(), "mbh"), Ok(Image::Bsdos(_))));
    assert!(matches!(Image::from_bytes(h, ""), Ok(Image::Bsdos(_))));
    // An .mbd that is not BS-DOS: the BS-DOS error, not a TRD one.
    let err = Image::from_bytes(vec![0; 10000], "mbd").err().unwrap().to_string();
    assert!(err.contains("BS-DOS"), "{err}");
    assert!(is_unpack_name("a.MBD") && !is_unpack_name("a.mbh"));
}

#[test]
fn rows_folders_and_paths() {
    let mut img = Image::from_bytes(sample(), "mbd").unwrap();
    let e = img.entries();
    assert_eq!(e.len(), 3);
    assert!(e[0].is_dir && e[0].name == "GAMES" && e[0].ext.is_empty());
    assert_eq!((e[1].name.as_str(), e[1].ext.as_str(), e[1].length, e[1].is_dir), ("run", "P", 12, false));
    assert_eq!(e[1].cols, [String::new(), "12".to_string(), "10".to_string()]);
    assert_eq!((e[2].name.as_str(), e[2].ext.as_str()), ("screen", "B"));
    assert_eq!(e[2].cols, ["16,384".to_string(), "6,912".to_string(), String::new()]);
    assert_eq!(img.file_count(), 3);
    assert_eq!(img.dir_path(), "");
    assert_eq!(img.folder(), Some(ROOT));
    // Enter on a file does nothing.
    assert!(!img.enter_dir(1).unwrap());
    assert!(img.enter_dir(0).unwrap());
    assert_eq!(img.dir_path(), "GAMES/");
    let e = img.entries();
    assert_eq!((e[0].name.as_str(), e[0].is_dir), ("deep", true));
    assert_eq!(e[1].name, "inner");
    assert!(img.enter_dir(0).unwrap());
    assert_eq!(img.dir_path(), "GAMES/deep/");
    let cfg = CopyCfg::default();
    assert_eq!(img.load(0, &cfg).unwrap().body[..10], [9; 10]);
    assert_eq!(img.dir_up().unwrap(), Some("deep".to_string()));
    assert_eq!(img.dir_up().unwrap(), Some("GAMES".to_string()));
    assert_eq!(img.folder(), Some(ROOT));
    assert_eq!(img.dir_up().unwrap(), None, "the root of a floppy: leave the image");
    // A folder row does not load.
    assert!(img.load(0, &cfg).is_err());
}

#[test]
fn folder_survives_reopening() {
    let b = sample();
    let mut img = Image::from_bytes(b.clone(), "mbd").unwrap();
    img.enter_dir(0).unwrap();
    let at = img.folder();
    let mut again = Image::from_bytes(b, "mbd").unwrap();
    again.set_folder(at).unwrap();
    assert_eq!(again.entries(), img.entries());
    // A folder that is not there: refused, the view stays.
    assert!(again.set_folder(Some(Loc { disk: 0, dir: 77 })).is_err());
    assert_eq!(again.folder(), at);
    // Other images have only the top.
    let mut t = trd();
    t.set_folder(None).unwrap();
    assert!(t.set_folder(at).is_err());
    assert_eq!(t.folder(), None);
}

/// A new hard disk: `n` blank disks in 2M slots (0xFF after each), each with
/// the label and an identity of its own; a file saved on one stays there.
#[test]
fn blank_hard_disk() {
    assert!(Bsdos::blank_hdd(b"HD", 0).is_err());
    assert!(Bsdos::blank_hdd(b"HD", 17).is_err());
    let b = Bsdos::blank_hdd(b"HD", 3).unwrap();
    let bytes = b.to_bytes();
    assert_eq!(bytes.len(), 3 * SLOT_BYTES);
    let floppy = Bsdos::blank(b"HD").unwrap().to_bytes().len();
    let ids: Vec<&[u8]> = (0..3).map(|k| &bytes[k * SLOT_BYTES + 0x40..k * SLOT_BYTES + 0x60]).collect();
    assert!(ids[0] != ids[1] && ids[1] != ids[2] && ids[0] != ids[2], "identities differ");
    for k in 0..3 {
        assert!(bytes[k * SLOT_BYTES + floppy..(k + 1) * SLOT_BYTES].iter().all(|&x| x == 0xFF));
    }
    let mut img = Image::from_bytes(bytes, "mbh").unwrap();
    let e = img.entries();
    assert_eq!(e.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["disk 0: HD", "disk 1: HD", "disk 2: HD"]);
    img.enter_dir(1).unwrap();
    img.save(&ZxFile { name: b"code".to_vec(), typ: b'C', start: 32768, length: 300, sectors: 2, line: None, body: vec![7; 512] }).unwrap();
    let disks = Bsdos::parse(&img.to_bytes()).unwrap().disks();
    assert_eq!(disks.len(), 3);
    assert!(disks[1].free_bytes < disks[0].free_bytes && disks[0].free_bytes == disks[2].free_bytes);
}

#[test]
fn hard_disk_lists_disks_as_folders() {
    let mut second = Bsdos::blank(b"").unwrap();
    second.save(ROOT, &bf(3, b"two", 1, 2, vec![2; 5])).unwrap();
    let mut img = Image::from_bytes(hdd(&[sample(), second.to_bytes()]), "mbh").unwrap();
    assert_eq!(img.folder(), None);
    let e = img.entries();
    assert_eq!(e.len(), 2);
    assert!(e.iter().all(|e| e.is_dir));
    assert_eq!((e[0].name.as_str(), e[1].name.as_str()), ("disk 0: DiskName", "disk 1"));
    let cfg = CopyCfg::default();
    assert!(img.delete(&[0], &cfg).is_err(), "a whole disk is not deleted");
    assert!(img.rename(0, b"x", None).is_err());
    assert!(img.free_kb().is_some());
    assert!(img.enter_dir(1).unwrap());
    assert_eq!(img.dir_path(), "disk 1/");
    assert_eq!(img.entries()[0].name, "two");
    assert_eq!(img.dir_up().unwrap(), Some("disk 1".to_string()));
    assert_eq!(img.dir_up().unwrap(), None);
    img.enter_dir(0).unwrap();
    img.enter_dir(0).unwrap();
    assert_eq!(img.dir_path(), "disk 0/GAMES/");
}

#[test]
fn load_and_save_through_trdos_form() {
    let cfg = CopyCfg::default();
    let img = Image::from_bytes(sample(), "mbd").unwrap();
    let p = img.load(1, &cfg).unwrap();
    assert_eq!((p.typ, p.start, p.length, p.line), (b'B', 12, 12, Some(10)));
    assert_eq!(&p.name[..], b"run       ");
    assert_eq!(&p.body[12..16], &[0x80, 0xAA, 10, 0]);
    let c = img.load(2, &cfg).unwrap();
    assert_eq!((c.typ, c.start, c.length, c.sectors), (b'C', 16384, 6912, 27));

    let mut img = blank_img();
    let mut body = basic();
    body.extend_from_slice(&[0x80, 0xAA, 20, 0]);
    body.resize(256, 0);
    img.save(&ZxFile { name: b"boot    ".to_vec(), typ: b'B', start: 12, length: 12, sectors: 1, line: None, body })
        .unwrap();
    let Image::Bsdos(v) = &img else { panic!() };
    let f = v.load(0).unwrap();
    assert_eq!((f.typ, &f.name[..], f.param1, f.param2, &f.data[..]), (0, &b"boot"[..], 20, 12, &basic()[..]));
}

#[test]
fn transfers_keep_programs_and_code() {
    let cfg = CopyCfg::default();
    let src = Image::from_bytes(sample(), "mbd").unwrap();
    let t = src.load_transfer(1, &cfg).unwrap();
    assert!(matches!(&t, Transfer::Bsdos(f) if f.typ == 0 && f.name == b"run"));
    assert_eq!(t.display_name(), "run");
    let other = blank_img();
    assert_eq!(other.accept(t.clone(), &cfg).unwrap(), Some(t.clone()));
    // -> TR-DOS: B with its line and length without variables.
    let Some(Transfer::Zx(z)) = trd().accept(t.clone(), &cfg).unwrap() else { panic!() };
    assert_eq!((z.typ, z.start, z.line), (b'B', 12, Some(10)));
    // -> TAP: a program header with line 10, the TAP way.
    let mut tap = Tap::new();
    tap.save(&z).unwrap();
    assert_eq!(tap.blocks[0].header().map(|h| (h.typ, h.param1, h.param2)), Some((0, 10, 12)));
    // -> MDOS: P with both parameters.
    let mdos = Image::from_bytes(Mdos::blank(80, b"M").unwrap().to_bytes(), "d80").unwrap();
    let Some(Transfer::Mdos(m)) = mdos.accept(t.clone(), &cfg).unwrap() else { panic!() };
    assert_eq!((m.typ, m.param1, m.param2, m.data.len()), (b'P', 10, 12, 12));
    // -> DSK: a Program header.
    let dsk = Image::from_bytes(DskImage::blank_plus3().to_bytes(), "dsk").unwrap();
    let Some(Transfer::Plus3(p)) = dsk.accept(t, &cfg).unwrap() else { panic!() };
    assert_eq!(p.header.map(|h| (h.typ, h.param1, h.param2, h.length)), Some((0, 10, 12, 12)));
    assert_eq!((&p.name[..], &p.ext[..]), (&b"run     "[..], &b"B  "[..]));
    // Code stays code every way.
    let code = src.load_transfer(2, &cfg).unwrap();
    let Some(Transfer::Zx(z)) = trd().accept(code.clone(), &cfg).unwrap() else { panic!() };
    assert_eq!((z.typ, z.start, z.length), (b'C', 16384, 6912));
    let Some(Transfer::Mdos(m)) = mdos.accept(code, &cfg).unwrap() else { panic!() };
    assert_eq!((m.typ, m.param1), (b'B', 16384));
    // DSK -> BS-DOS: header as it is, NAME.EXT kept.
    let h = Plus3Header { typ: 3, length: 4, param1: 30000, param2: 32768 };
    let p3 = Plus3File { name: *b"CODE    ", ext: *b"BIN", user: 0, header: Some(h), data: vec![1, 2, 3, 4] };
    let Some(Transfer::Bsdos(b)) = other.accept(Transfer::Plus3(p3), &cfg).unwrap() else { panic!() };
    assert_eq!((b.typ, b.param1, b.param2, &b.name[..]), (3, 30000, 32768, &b"CODE.BIN"[..]));
    assert_eq!(b.to_plus3().name, *b"CODE    ");
    assert_eq!(b.to_plus3().ext, *b"BIN");
    // MDOS -> BS-DOS: P stays a program.
    let mp = MdosFile { name: b"prg".to_vec(), typ: b'P', param1: 5, param2: 12, attr: 0x0F, data: basic() };
    let Some(Transfer::Bsdos(b)) = other.accept(Transfer::Mdos(mp), &cfg).unwrap() else { panic!() };
    assert_eq!((b.typ, b.param1, b.param2), (0, 5, 12));
    // TR-DOS -> BS-DOS.
    let mut t = TrDos::open(new_trd(80, b"T").unwrap()).unwrap();
    t.save(&ZxFile { name: b"x".to_vec(), typ: b'C', start: 1, length: 3, sectors: 1, line: None, body: vec![7; 256] })
        .unwrap();
    let ti = Image::from_bytes(t.disk.to_bytes(), "trd").unwrap();
    let Some(Transfer::Bsdos(b)) = other.accept(ti.load_transfer(0, &cfg).unwrap(), &cfg).unwrap() else { panic!() };
    assert_eq!((b.typ, b.param1, b.data.len()), (3, 1, 3));
}

#[test]
fn long_files_go_whole_where_they_fit() {
    let cfg = CopyCfg::default();
    let long = Transfer::Bsdos(bf(3, b"long", 0, 32768, vec![3; 70000]));
    let mdos = Image::from_bytes(Mdos::blank(80, b"M").unwrap().to_bytes(), "d80").unwrap();
    assert!(matches!(mdos.accept(long.clone(), &cfg), Ok(Some(Transfer::Mdos(m))) if m.data.len() == 70000));
    assert!(matches!(trd().accept(long.clone(), &cfg), Err(Error::TooLarge)));
    assert!(matches!(export_bytes(&long, false, &cfg), Err(Error::TooLarge)));
    let (name, data) = export_bytes(&long, true, &cfg).unwrap().unwrap();
    assert_eq!((name.as_str(), data.len()), ("long.$c!", 70000));
}

#[test]
fn check_room_and_save_transfer() {
    let cfg = CopyCfg::default();
    let mut img = blank_img();
    let big = Transfer::Bsdos(bf(3, b"big", 0, 0, vec![0; 1900 * 1024]));
    assert!(matches!(img.check_room(&[big]), Err(Error::DiskFull)));
    let ok = Transfer::Bsdos(bf(3, b"ok", 0, 0, vec![1; 1000]));
    img.check_room(std::slice::from_ref(&ok)).unwrap();
    img.save_transfer(&ok).unwrap();
    assert_eq!(img.load_transfer(0, &cfg).unwrap(), ok);
    let zx = Transfer::Zx(ZxFile { name: b"z".to_vec(), typ: b'C', start: 0, length: 1, sectors: 1, line: None, body: vec![0; 256] });
    assert!(img.check_room(std::slice::from_ref(&zx)).is_err(), "not in this image's form");
    assert!(img.save_transfer(&zx).is_err());
}

#[test]
fn rename_params_label_mkdir_delete() {
    let cfg = CopyCfg::default();
    let mut img = Image::from_bytes(sample(), "mbd").unwrap();
    img.rename(0, b"PLAY", None).unwrap();
    img.rename(2, b"logo", None).unwrap();
    // Unchanged name: nothing to do (no "File exists").
    img.rename(1, b"run", None).unwrap();
    img.set_bsdos_params(2, 3, 30000, 1).unwrap();
    assert!(img.set_bsdos_params(0, 3, 1, 1).is_err(), "a folder has no parameters");
    img.set_bsdos_label(b"NEW").unwrap();
    img.mkdir(b"Tools").unwrap();
    let mut img2 = Image::from_bytes(img.to_bytes(), "mbd").unwrap();
    let e = img2.entries();
    assert_eq!((e[0].name.as_str(), e[1].name.as_str()), ("PLAY", "Tools"));
    assert_eq!((e[3].name.as_str(), e[3].cols[0].as_str()), ("logo", "30,000"));
    let Image::Bsdos(v) = &img2 else { panic!() };
    assert_eq!(&v.label()[..3], b"NEW");
    // The folder goes with all it holds; free space comes back.
    let free = img2.free_kb().unwrap();
    img2.delete(&[0], &cfg).unwrap();
    let e = img2.entries();
    assert_eq!(e[0].name, "Tools");
    assert!(img2.free_kb().unwrap() > free);
    img2.delete(&[1], &cfg).unwrap();
    assert!(img2.entries()[1].deleted && img2.entries()[1].ext == "-");
    assert!(img2.load(1, &cfg).is_err());
}

#[test]
fn catalog_lists_files_and_folders() {
    let b = sample();
    let c = catalog(&b, "mbd").unwrap();
    assert!(c[0].starts_with("BS-DOS floppy (MB-02), label DiskName, 2 files, 1 folder"), "{c:?}");
    assert!(c.iter().any(|l| l.starts_with("GAMES") && l.ends_with("<DIR>")), "{c:?}");
    assert!(c.iter().any(|l| l.starts_with("run") && l.contains(" P")), "{c:?}");
    assert!(catalog(&b, "").is_some());
    let h = catalog(&hdd(&[sample()]), "mbh").unwrap();
    assert!(h[0].starts_with("BS-DOS hard disk (MB-02), label DiskName, 1 disk"), "{h:?}");
}

#[test]
fn export_and_import() {
    let cfg = CopyCfg::default();
    let img = Image::from_bytes(sample(), "mbd").unwrap();
    let t = img.load_transfer(2, &cfg).unwrap();
    let (name, data) = export_bytes(&t, false, &cfg).unwrap().unwrap();
    assert_eq!(name, "screen.$c");
    let h = hobeta::parse(&data).unwrap();
    assert_eq!((h.typ, h.start, h.length), (b'C', 16384, 6912));
    let p = img.load_transfer(1, &cfg).unwrap();
    assert_eq!(export_bytes(&p, false, &cfg).unwrap().unwrap().0, "run.$b");
    // A plain PC file: code at the Hobeta start, the whole of it.
    let target = blank_img();
    let ts = import_bytes_transfer("Picture.scr", &vec![4; 70000], &target, 255, &cfg).unwrap();
    let [Transfer::Bsdos(b)] = &ts[..] else { panic!("{ts:?}") };
    assert_eq!((b.typ, b.param1, &b.name[..], b.data.len()), (3, cfg.hobeta_start_addr, &b"Picture"[..], 70000));
    // A Hobeta file keeps its type and start.
    let ts = import_bytes_transfer("screen.$c", &data, &target, 255, &cfg).unwrap();
    let [Transfer::Bsdos(b)] = &ts[..] else { panic!() };
    assert_eq!((b.typ, b.param1, b.data.len()), (3, 16384, 6912));
}

#[test]
fn mbd_file_unpacks_its_top_files() {
    let cfg = CopyCfg::default();
    let ts = import_bytes_unpacking("disk.mbd", &sample(), &trd(), 255, &cfg, true).unwrap();
    let names: Vec<String> = ts.iter().map(Transfer::display_name).collect();
    assert_eq!(names, ["run", "screen"], "folders left out");
    let ts = import_bytes_unpacking("disk.mbd", &sample(), &blank_img(), 255, &cfg, true).unwrap();
    assert!(ts.iter().all(|t| matches!(t, Transfer::Bsdos(_))));
}

/// A hard-disk file past the image limit: 17 slots, disks in slots 0 and 16.
fn big_hdd(dir: &std::path::Path) -> std::path::PathBuf {
    let path = dir.join("big.mbh");
    let slots = (MAX_IMAGE_BYTES as usize).div_ceil(SLOT_BYTES) + 1;
    let mut f = std::fs::File::create(&path).unwrap();
    use std::io::{Seek, SeekFrom, Write};
    f.write_all(&slot(sample())).unwrap();
    f.set_len((slots * SLOT_BYTES) as u64).unwrap();
    let mut last = Bsdos::blank(b"Last").unwrap();
    last.save(ROOT, &bf(3, b"end", 1, 2, vec![7; 2000])).unwrap();
    f.seek(SeekFrom::Start(((slots - 1) * SLOT_BYTES) as u64)).unwrap();
    f.write_all(&slot(last.to_bytes())).unwrap();
    path
}

#[test]
fn large_hard_disk_works_slot_by_slot() {
    let cfg = CopyCfg::default();
    let d = tempfile::tempdir().unwrap();
    let path = big_hdd(d.path());
    let before = std::fs::read(&path).unwrap();
    assert!(before.len() as u64 > MAX_IMAGE_BYTES);
    let mut img = Image::open(&path).unwrap();
    let Image::Bsdos(v) = &img else { panic!() };
    assert!(!v.in_memory() && v.is_hdd());
    let e = img.entries();
    let names: Vec<&str> = e.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["disk 0: DiskName", "disk 16: Last"]);
    assert_eq!(img.free_kb(), None, "free space is per disk here");
    img.enter_dir(1).unwrap();
    assert_eq!(img.entries()[0].name, "end");
    assert!(img.free_kb().is_some());
    img.save(&ZxFile { name: b"new".to_vec(), typ: b'C', start: 5, length: 3, sectors: 1, line: None, body: vec![8; 256] })
        .unwrap();
    img.commit(&path).unwrap();
    let after = std::fs::read(&path).unwrap();
    assert_eq!(after.len(), before.len());
    let last = 16 * SLOT_BYTES;
    assert_eq!(after[..last], before[..last], "other slots untouched");
    // Read back through a fresh open, in the same folder.
    let at = img.folder();
    let mut again = Image::open(&path).unwrap();
    again.set_folder(at).unwrap();
    let names: Vec<String> = again.entries().into_iter().map(|e| e.name).collect();
    assert_eq!(names, ["end", "new"]);
    assert_eq!(again.load(1, &cfg).unwrap().body[..3], [8, 8, 8]);
    // The file changed since `again` was opened: its write is refused.
    again.delete(&[0], &cfg).unwrap();
    std::fs::OpenOptions::new().write(true).open(&path).unwrap().set_len(after.len() as u64 + SLOT_BYTES as u64).unwrap();
    assert!(matches!(again.commit(&path), Err(Error::Changed)));
    // Not over another file either.
    assert!(again.commit(&d.path().join("other.mbh")).is_err());
}

#[test]
fn large_file_that_is_not_bsdos_is_too_large() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("big.trd");
    std::fs::File::create(&path).unwrap().set_len(MAX_IMAGE_BYTES + 1).unwrap();
    assert!(matches!(Image::open(&path), Err(Error::TooLarge)));
    let mbh = d.path().join("zero.mbh");
    std::fs::File::create(&mbh).unwrap().set_len(17 * SLOT_BYTES as u64).unwrap();
    assert!(Image::open(&mbh).is_err());
}

/// The user's samples through `Image` (temp copies): every root file of
/// docs.mbd loads for copying; formatted_hdd.mbh shows its disks as folders.
#[test]
#[ignore]
fn samples_through_image() {
    let cfg = CopyCfg::default();
    let base = std::path::Path::new(r"C:\zxdev\tools\emuls\Unreal\soft");
    let d = tempfile::tempdir().unwrap();
    for name in ["docs.mbd", "formatted_hdd.mbh"] {
        let src = base.join(name);
        if !src.exists() {
            eprintln!("sample {name} not found, skipped");
            continue;
        }
        let copy = d.path().join(name);
        std::fs::copy(&src, &copy).unwrap();
        let mut img = Image::open(&copy).unwrap();
        if name.ends_with("mbh") {
            assert_eq!(img.entries().len(), 10);
            img.enter_dir(3).unwrap();
            let names: Vec<String> = img.entries().into_iter().map(|e| e.name).collect();
            assert!(["Masterboot", "BSdos308", "autosys", "autoexe"].iter().all(|n| names.contains(&n.to_string())), "{names:?}");
        }
        for (i, e) in img.entries().iter().enumerate() {
            if !e.is_dir && !e.deleted {
                img.load_transfer(i, &cfg).unwrap();
            }
        }
        assert_eq!(std::fs::read(&copy).unwrap(), std::fs::read(&src).unwrap());
    }
}

#[test]
fn failed_set_folder_keeps_the_view() {
    use zxsn_core::bsdos::BsdosView;
    let d = tempfile::tempdir().unwrap();
    let path = big_hdd(d.path());
    let mut v = BsdosView::open_file(&path).unwrap();
    v.set_folder(Some(ROOT)).unwrap();
    let rows = v.rows().unwrap();
    let path_text = v.path_text();
    // Disk 16 reads, but it has no directory 77: refused, nothing changes.
    assert!(v.set_folder(Some(Loc { disk: 16, dir: 77 })).is_err());
    assert_eq!(v.folder(), Some(ROOT));
    assert_eq!(v.rows().unwrap(), rows);
    assert_eq!(v.path_text(), path_text);
    assert!(v.up_folder().is_some());
    // The good folder of that disk still opens.
    v.set_folder(Some(Loc { disk: 16, dir: 0 })).unwrap();
    assert_eq!(v.rows().unwrap()[0].name, b"end       ".to_vec());
}
