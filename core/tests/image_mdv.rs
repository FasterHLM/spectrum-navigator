//! QL Microdrive cartridges behind `Image` (as `Image::Qdos`, like QL
//! floppies): detection, rows, catalog, copying to and from the PC, QL
//! floppies and Spectrum images, unpacking, writes.

use zxsn_core::catalog::{catalog, may_be_image, summary};
use zxsn_core::disk::SectorDisk;
use zxsn_core::copy::{export_bytes, import_bytes_transfer, import_bytes_unpacking, unpacks_into, CopyCfg};
use zxsn_core::image::Image;
use zxsn_core::qdos::mdv::{Mdv, MDV_LEN, REC_LEN};
use zxsn_core::qdos::{to_pc, Qdos, QdosFile, QlMedium};
use zxsn_core::transfer::Transfer;
use zxsn_core::trdos::new_trd;

fn cart(files: &[QdosFile]) -> Vec<u8> {
    let mut m = Mdv::blank(b"GAMES");
    for f in files {
        m.save(f).unwrap();
    }
    m.to_bytes()
}

fn sample() -> Vec<u8> {
    let text: Vec<u8> = (0..3000).map(|i| b"hello QL\n"[i % 9]).collect();
    cart(&[
        QdosFile::data(b"boot", b"10 LRUN mdv1_game_bas".to_vec()),
        QdosFile::exec(b"game_exe", 90436, vec![0x4A, 0xFB, 1, 2, 3]),
        QdosFile::data(b"text", text),
    ])
}

fn img(b: Vec<u8>, ext: &str) -> Image {
    Image::from_bytes(b, ext).unwrap()
}

fn medium(i: &Image) -> &QlMedium {
    match i {
        Image::Qdos(q) => q,
        _ => panic!("not QL"),
    }
}

#[test]
fn detected_by_content_and_extension() {
    for ext in ["mdv", "MDV", "dat", ""] {
        let i = img(sample(), ext);
        assert!(medium(&i).is_mdv(), "{ext}");
    }
    let b = sample();
    assert!(may_be_image(&b[..4096], ""));
    assert!(may_be_image(&b[..100], "mdv"));
    // A damaged cartridge named .mdv is an error, not another format.
    let mut x = sample();
    x[52 + 3] ^= 1; // map data checksum
    assert!(Image::from_bytes(x.clone(), "mdv").is_err());
    assert!(Image::from_bytes(x, "").is_err());
    // A wrong size is no cartridge.
    let mut x = sample();
    x.truncate(MDV_LEN - REC_LEN);
    assert!(!matches!(Image::from_bytes(x, "mdv"), Ok(Image::Qdos(_))));
    // A QL floppy stays a floppy.
    let q = Qdos::blank(b"F").to_bytes();
    assert!(!medium(&img(q, "img")).is_mdv());
}

#[test]
fn rows_like_a_ql_disk() {
    let i = img(sample(), "mdv");
    let e = i.entries();
    assert_eq!(e.len(), 3);
    assert_eq!((e[0].name.as_str(), e[0].ext.as_str(), e[0].length), ("boot", "DAT", 21));
    assert_eq!((e[1].ext.as_str(), e[1].cols[0].as_str()), ("EXE", "90,436"));
    assert_eq!(i.file_count(), 3);
    assert_eq!(i.free_kb(), Some((medium(&i).free_bytes() / 1024) as u32));
    assert_eq!(medium(&i).label(), b"GAMES");
}

#[test]
fn catalog_of_a_cartridge() {
    let free = Mdv::parse(&sample()).unwrap().free_bytes() / 1024;
    let s = summary(&sample(), "mdv").unwrap();
    assert_eq!(s[0], format!("QL Microdrive cartridge, label GAMES, 3 files, 255 sectors, {free}K free"));
    let c = catalog(&sample(), "").unwrap();
    assert!(c.iter().any(|l| l.starts_with("game_exe") && l.contains("EXE") && l.contains("90,436")), "{c:?}");
}

#[test]
fn to_pc_and_back() {
    let i = img(sample(), "mdv");
    let cfg = CopyCfg::default();
    for raw in [false, true] {
        let (name, data) = export_bytes(&i.load_transfer(1, &cfg).unwrap(), raw, &cfg).unwrap().unwrap();
        assert_eq!(name, "game_exe");
        assert_eq!(data, to_pc(0, 1, 90436, 0, &[0x4A, 0xFB, 1, 2, 3]));
    }
    let pc = to_pc(0, 1, 4096, 0, b"code");
    let t = import_bytes_transfer("prog_exe", &pc, &i, 0, &cfg).unwrap();
    let mut i = i;
    i.check_room(&t).unwrap();
    i.save_transfer(&t[0]).unwrap();
    let back = img(i.to_bytes(), "mdv");
    let f = medium(&back).load(3).unwrap();
    assert_eq!((f.name.as_slice(), f.typ, f.data_space, f.data.as_slice()), (&b"prog_exe"[..], 1, 4096, &b"code"[..]));
}

#[test]
fn cartridge_to_floppy_and_back_and_not_into_spectrum_images() {
    let cfg = CopyCfg::default();
    let src = img(sample(), "mdv");
    let mut disk = img(Qdos::blank(b"D").to_bytes(), "img");
    let ts: Vec<Transfer> = (0..3).map(|k| disk.accept(src.load_transfer(k, &cfg).unwrap(), &cfg).unwrap().unwrap()).collect();
    disk.check_room(&ts).unwrap();
    for t in &ts {
        disk.save_transfer(t).unwrap();
    }
    let mut back = img(cart(&[]), "mdv");
    for k in 0..3 {
        let t = back.accept(disk.load_transfer(k, &cfg).unwrap(), &cfg).unwrap().unwrap();
        back.save_transfer(&t).unwrap();
    }
    let (a, b) = (medium(&src), medium(&back));
    for k in 0..3 {
        let (x, y) = (&a.entries()[k], &b.entries()[k]);
        assert_eq!((&x.name, x.typ, x.data_space, x.update), (&y.name, y.typ, y.data_space, y.update));
        assert_eq!(a.read(k).unwrap(), b.read(k).unwrap());
    }
    let trd = Image::from_bytes(new_trd(80, b"T").unwrap().to_bytes(), "trd").unwrap();
    assert!(trd.accept(src.load_transfer(0, &cfg).unwrap(), &cfg).unwrap().is_none());
    assert!(src.load(0, &cfg).is_err(), "no TR-DOS form");
}

#[test]
fn unpacking_cartridges_and_floppies_into_each_other() {
    let cfg = CopyCfg::default();
    let disk = img(Qdos::blank(b"D").to_bytes(), "img");
    let mdv = img(cart(&[]), "mdv");
    let floppy = {
        let mut q = Qdos::blank(b"F");
        q.save(&QdosFile::data(b"a", vec![1; 10])).unwrap();
        q.to_bytes()
    };
    for target in [&disk, &mdv] {
        for name in ["games.mdv", "games"] {
            assert!(unpacks_into(name, &sample(), target), "{name}");
            let ts = import_bytes_unpacking(name, &sample(), target, 0, &cfg, true).unwrap();
            assert_eq!(ts.len(), 3);
        }
        assert!(unpacks_into("f.img", &floppy, target));
    }
    let trd = Image::from_bytes(new_trd(80, b"T").unwrap().to_bytes(), "trd").unwrap();
    assert!(!unpacks_into("games.mdv", &sample(), &trd));
}

#[test]
fn params_label_rename_delete() {
    let mut i = img(sample(), "mdv");
    i.set_qdos_params(0, 1, 512).unwrap();
    i.set_qdos_label(b"NEWNAME").unwrap();
    i.rename(1, b"renamed_exe", None).unwrap();
    i.delete(&[2], &CopyCfg::default()).unwrap();
    let back = img(i.to_bytes(), "");
    let m = medium(&back);
    assert!(m.is_mdv());
    assert_eq!(m.label(), b"NEWNAME");
    let e = m.entries();
    assert_eq!(e.len(), 2);
    assert_eq!((e[0].typ, e[0].data_space), (1, 512));
    assert_eq!(e[1].name, b"renamed_exe");
}
