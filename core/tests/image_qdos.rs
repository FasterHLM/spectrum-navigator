//! Sinclair QL (QDOS) disks behind `Image`: detection, rows, copying to and
//! from the PC and other images, F4 / label / rename / delete, the read-only case.

use zxsn_core::catalog::{catalog, may_be_image, summary};
use zxsn_core::copy::{export_bytes, import_bytes_transfer, import_bytes_unpacking, unpacks_into, CopyCfg};
use zxsn_core::disk::SectorDisk;
use zxsn_core::image::Image;
use zxsn_core::mgt::Mgt;
use zxsn_core::qdos::{to_pc, Qdos, QdosFile};
use zxsn_core::transfer::Transfer;
use zxsn_core::trdos::new_trd;
use zxsn_core::{Error, ZxFile};

fn ql(files: &[QdosFile]) -> Vec<u8> {
    let mut q = Qdos::blank(b"PICOLE2");
    for f in files {
        q.save(f).unwrap();
    }
    q.to_bytes()
}

/// `e1_dat` (text), `prog_obj` (executable, data space 90436), `lib_rel` (type 2).
fn sample() -> Vec<u8> {
    let text: Vec<u8> = (0..3000).map(|i| b"hello QL\n"[i % 9]).collect();
    ql(&[
        QdosFile::data(b"e1_dat", text),
        QdosFile::exec(b"prog_obj", 90436, vec![0x4A, 0xFB, 1, 2, 3]),
        QdosFile { typ: 2, ..QdosFile::data(b"lib_rel", vec![7; 600]) },
    ])
}

fn ql_img(b: Vec<u8>) -> Image {
    match Image::from_bytes(b, "img").unwrap() {
        i @ Image::Qdos(_) => i,
        _ => panic!("not QDOS"),
    }
}

fn qdos(img: &Image) -> &Qdos {
    match img {
        Image::Qdos(q) => q.disk().expect("a QL floppy"),
        _ => panic!("not QDOS"),
    }
}

fn trd_img() -> Image {
    Image::from_bytes(new_trd(80, b"T").unwrap().to_bytes(), "trd").unwrap()
}

fn zx(name: &[u8], typ: u8, start: u16, data: &[u8]) -> ZxFile {
    let sectors = data.len().div_ceil(256);
    let mut body = data.to_vec();
    body.resize(sectors * 256, 0);
    ZxFile { name: name.to_vec(), typ, start, length: data.len() as u16, sectors: sectors as u8, line: None, body }
}

/// A level-2 directory on the disk: read-only. Built by hand: QDOS writes
/// no such entry here, so a file saved as data is turned into one.
fn read_only() -> Vec<u8> {
    let b = ql(&[QdosFile::data(b"a", vec![1; 10]), QdosFile::data(b"sub", vec![0; 64])]);
    let q = Qdos::parse(&b).unwrap();
    // Entry 2 is at byte 128 of the directory (cluster 1); type at +5.
    let mut b = q.to_bytes();
    let dir = (0..b.len() / 512).find(|&s| b[s * 512 + 128 + 0x10..s * 512 + 128 + 0x13] == *b"sub").unwrap();
    b[dir * 512 + 128 + 5] = 255;
    b
}

#[test]
fn detected_by_signature_and_size_for_any_name() {
    for ext in ["img", "dat", ""] {
        assert!(matches!(Image::from_bytes(sample(), ext).unwrap(), Image::Qdos(_)), "{ext}");
    }
    assert!(may_be_image(&sample()[..4096], "img"));
    assert!(may_be_image(&sample()[..4096], ""));
    // A size off by one is not a QL disk (and not anything else).
    let mut b = sample();
    b.push(0);
    assert!(!matches!(Image::from_bytes(b, "img"), Ok(Image::Qdos(_))));
    // A damaged QL disk is an error, not another format.
    let mut b = sample();
    b[0x1B] = 0; // no sectors per track
    assert!(Image::from_bytes(b, "img").is_err());
}

#[test]
fn rows_name_length_type_data_space() {
    let img = ql_img(sample());
    let e = img.entries();
    assert_eq!(e.len(), 3);
    assert_eq!((e[0].name.as_str(), e[0].ext.as_str(), e[0].length), ("e1_dat", "DAT", 3000));
    assert_eq!((e[1].name.as_str(), e[1].ext.as_str(), e[1].length), ("prog_obj", "EXE", 5));
    assert_eq!(e[1].cols[0], "90,436", "data space");
    assert_eq!(e[0].cols[0], "", "no data space for data");
    assert_eq!(e[2].ext, "REL");
    assert_eq!(e[1].cols[1], "5");
    assert_eq!(img.file_count(), 3);
    assert_eq!(img.free_kb(), Some((qdos(&img).free_bytes() / 1024) as u32));
    let long = vec![b'n'; 36];
    let img = ql_img(ql(&[QdosFile::data(&long, vec![1])]));
    assert_eq!(img.entries()[0].name, "n".repeat(36));
}

#[test]
fn catalog_of_a_ql_disk() {
    let s = summary(&sample(), "img").unwrap();
    assert_eq!(s[0], format!("QL disk (QDOS), label PICOLE2, 3 files, 80x2 tracks, {}K free", (Qdos::parse(&sample()).unwrap().free_bytes() / 1024)));
    let c = catalog(&sample(), "img").unwrap();
    assert!(c.iter().any(|l| l.starts_with("prog_obj") && l.contains("EXE") && l.contains("90,436")), "{c:?}");
    let ro = summary(&read_only(), "img").unwrap();
    assert!(ro[0].ends_with(", read-only"), "{ro:?}");
}

#[test]
fn export_to_pc_is_to_pc_for_f5_and_alt_f5() {
    let img = ql_img(sample());
    let cfg = CopyCfg::default();
    for raw in [false, true] {
        let t = img.load_transfer(1, &cfg).unwrap();
        let (name, data) = export_bytes(&t, raw, &cfg).unwrap().unwrap();
        assert_eq!(name, "prog_obj");
        assert_eq!(data, to_pc(0, 1, 90436, 0, &[0x4A, 0xFB, 1, 2, 3]));
        let (name, data) = export_bytes(&img.load_transfer(0, &cfg).unwrap(), raw, &cfg).unwrap().unwrap();
        assert_eq!(name, "e1_dat");
        assert_eq!(data.len(), 3000, "data files plain");
    }
    // Characters a PC name cannot hold become `_`.
    let img = ql_img(ql(&[QdosFile::data(b"a:b*c?", vec![1])]));
    let (name, _) = export_bytes(&img.load_transfer(0, &cfg).unwrap(), false, &cfg).unwrap().unwrap();
    assert_eq!(name, "a_b_c_");
}

#[test]
fn import_from_pc_restores_type_and_data_space() {
    let target = ql_img(ql(&[]));
    let cfg = CopyCfg::default();
    let pc = to_pc(0, 1, 4096, 0, b"code");
    let t = import_bytes_transfer("prog_exe", &pc, &target, 0, &cfg).unwrap();
    let [Transfer::Qdos(f)] = &t[..] else { panic!("{t:?}") };
    assert_eq!((f.name.as_slice(), f.typ, f.data_space, f.data.as_slice()), (&b"prog_exe"[..], 1, 4096, &b"code"[..]));
    let t = import_bytes_transfer("readme.txt", b"plain text", &target, 0, &cfg).unwrap();
    let [Transfer::Qdos(f)] = &t[..] else { panic!("{t:?}") };
    assert_eq!((f.name.as_slice(), f.typ, f.data.as_slice()), (&b"readme.txt"[..], 0, &b"plain text"[..]));
    // A Hobeta file is data like any other: QL does not know Hobeta.
    let t = import_bytes_transfer("x.$c", &[0; 300], &target, 0, &cfg).unwrap();
    assert!(matches!(&t[..], [Transfer::Qdos(f)] if f.typ == 0 && f.data.len() == 300));
}

#[test]
fn ql_to_ql_as_is_and_skipped_in_spectrum_images() {
    let src = ql_img(sample());
    let cfg = CopyCfg::default();
    let mut dst = ql_img(ql(&[]));
    let ts: Vec<Transfer> =
        (0..3).map(|i| dst.accept(src.load_transfer(i, &cfg).unwrap(), &cfg).unwrap().unwrap()).collect();
    dst.check_room(&ts).unwrap();
    for t in &ts {
        dst.save_transfer(t).unwrap();
    }
    let (a, b) = (qdos(&src), qdos(&dst));
    for i in 0..3 {
        let (x, y) = (&a.entries()[i], &b.entries()[i]);
        assert_eq!((&x.name, x.typ, x.data_space, x.update), (&y.name, y.typ, y.data_space, y.update));
        assert_eq!(a.read(i).unwrap(), b.read(i).unwrap());
    }
    let mgt = Image::Mgt(Mgt::blank());
    for target in [trd_img(), mgt] {
        assert!(target.accept(src.load_transfer(0, &cfg).unwrap(), &cfg).unwrap().is_none());
    }
    assert!(src.load(0, &cfg).is_err(), "no TR-DOS form");
}

#[test]
fn spectrum_files_go_in_as_raw_data() {
    let cfg = CopyCfg::default();
    let mut trd = trd_img();
    trd.save(&zx(b"game    ", b'C', 30000, &[5; 700])).unwrap();
    trd.save(&zx(b"boot    ", b'B', 20, &[1; 20])).unwrap();
    let dst = ql_img(ql(&[]));
    let t = dst.accept(trd.load_transfer(0, &cfg).unwrap(), &cfg).unwrap().unwrap();
    let Transfer::Qdos(f) = &t else { panic!("{t:?}") };
    assert_eq!((f.name.as_slice(), f.typ, f.data.as_slice()), (&b"game_c"[..], 0, &[5u8; 700][..]));
    let t = dst.accept(trd.load_transfer(1, &cfg).unwrap(), &cfg).unwrap().unwrap();
    let Transfer::Qdos(f) = &t else { panic!("{t:?}") };
    assert_eq!(f.name, b"boot_b");
}

#[test]
fn unpacking_a_ql_disk_only_into_a_ql_disk() {
    let cfg = CopyCfg::default();
    let ql_target = ql_img(ql(&[]));
    // Any name: the content decides.
    for name in ["disk.img", "disk.ql", "disk"] {
        assert!(unpacks_into(name, &sample(), &ql_target), "{name}");
        let ts = import_bytes_unpacking(name, &sample(), &ql_target, 0, &cfg, true).unwrap();
        assert_eq!(ts.len(), 3);
        assert!(matches!(&ts[1], Transfer::Qdos(f) if f.typ == 1 && f.data_space == 90436));
    }
    // Into a Spectrum image the QL disk is a file like any other.
    assert!(!unpacks_into("disk.img", &sample(), &trd_img()));
    // A Spectrum image file goes into a QL disk whole.
    let trd = new_trd(80, b"T").unwrap().to_bytes();
    assert!(!unpacks_into("game.trd", &trd, &ql_target));
    let ts = import_bytes_unpacking("game.trd", &trd, &ql_target, 0, &cfg, true).unwrap();
    assert!(matches!(&ts[..], [Transfer::Qdos(f)] if f.name == b"game.trd" && f.data.len() == trd.len()));
}

#[test]
fn params_label_rename_delete() {
    let mut img = ql_img(sample());
    img.set_qdos_params(0, 1, 512).unwrap();
    assert_eq!((qdos(&img).entries()[0].typ, qdos(&img).entries()[0].data_space), (1, 512));
    assert!(img.set_qdos_params(0, 7, 0).is_err());
    assert!(trd_img().set_qdos_params(0, 1, 0).is_err());
    img.set_qdos_label(b"NEWLABEL").unwrap();
    assert_eq!(qdos(&img).label(), b"NEWLABEL");
    img.rename(1, b"renamed_obj_with_a_long_name", None).unwrap();
    assert_eq!(img.entries()[1].name, "renamed_obj_with_a_long_name");
    let free = qdos(&img).free_bytes();
    img.delete(&[2], &CopyCfg::default()).unwrap();
    assert_eq!(img.file_count(), 2);
    assert!(qdos(&img).free_bytes() > free);
    let back = Image::from_bytes(img.to_bytes(), "img").unwrap();
    assert_eq!(back.entries().len(), 2);
}

#[test]
fn read_only_disk_refuses_every_write() {
    let b = read_only();
    let mut img = ql_img(b.clone());
    assert!(qdos(&img).read_only());
    assert_eq!(img.entries()[1].ext, "DIR");
    let cfg = CopyCfg::default();
    let t = Transfer::Qdos(QdosFile::data(b"x", vec![1]));
    assert!(matches!(img.check_room(std::slice::from_ref(&t)), Err(Error::ReadOnly)));
    assert!(matches!(img.save_transfer(&t), Err(Error::ReadOnly)));
    assert!(matches!(img.delete(&[0], &cfg), Err(Error::ReadOnly)));
    assert!(matches!(img.rename(0, b"y", None), Err(Error::ReadOnly)));
    assert!(matches!(img.set_qdos_params(0, 1, 1), Err(Error::ReadOnly)));
    assert!(matches!(img.set_qdos_label(b"z"), Err(Error::ReadOnly)));
    assert_eq!(img.to_bytes(), b);
    // Files still come out.
    assert!(img.load_transfer(0, &cfg).is_ok());
}

#[test]
fn ql_names_that_are_windows_devices_get_an_underscore() {
    let cfg = CopyCfg::default();
    let name = |n: &str| {
        let t = Transfer::Qdos(QdosFile::data(n.as_bytes(), vec![1]));
        export_bytes(&t, false, &cfg).unwrap().unwrap().0
    };
    for (ql, pc) in [
        ("con", "con_"),
        ("CON", "CON_"),
        ("nul.txt", "nul_.txt"),
        ("Aux.a.b", "Aux_.a.b"),
        ("prn", "prn_"),
        ("com1", "com1_"),
        ("LPT9.bas", "LPT9_.bas"),
        ("com0", "com0"),
        ("lpt10", "lpt10"),
        ("console", "console"),
        ("con_txt", "con_txt"),
        ("a.con", "a.con"),
        ("con .txt", "con _.txt"),
    ] {
        assert_eq!(name(ql), pc, "{ql}");
    }
}
