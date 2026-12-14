//! HDF hard disk images (RS-IDE): a FAT volume through the SD layer (read, write, create), a +3e
//! IDEDOS disk as a read-only image. Synthetic files.

mod common;

use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use common::idedos_disk::{hdf, F};
use zxsn_core::copy::{export_bytes, CopyCfg};
use zxsn_core::hdf::{HdfHeader, HEADER_LEN};
use zxsn_core::image::Image;
use zxsn_core::plus3::Plus3Header;
use zxsn_core::sd::{self, create_hdf_with, create_image, is_sd_name, list, probe, read_file, stamp, SdWriter};
use zxsn_core::transfer::Transfer;
use zxsn_core::{Error, ZxFile};

fn t0() -> std::time::SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_794_661_543)
}

fn new_hdf(d: &tempfile::TempDir, name: &str, mb: u32) -> std::path::PathBuf {
    let p = d.path().join(name);
    create_hdf_with(&p, mb, &mut |_, _| true).unwrap();
    p
}

fn names(img: &Path, dir: &str) -> Vec<String> {
    let mut v: Vec<_> = list(img, dir).unwrap().into_iter().map(|e| e.name).collect();
    v.sort();
    v
}

#[test]
fn created_hdf_has_header_mbr_and_fat() {
    let d = tempfile::tempdir().unwrap();
    let p = new_hdf(&d, "new.hdf", 32);
    let bytes = std::fs::read(&p).unwrap();
    assert_eq!(bytes.len(), (32 << 20) + HEADER_LEN);
    let h = HdfHeader::parse(&bytes[..HEADER_LEN], bytes.len() as u64).unwrap();
    assert_eq!((h.revision, h.halved, h.data_offset), (0x11, false, HEADER_LEN as u64));
    assert_eq!((h.heads, h.sectors), (16, 63));
    assert_eq!(h.model, "ZXSN HDF");
    // The MBR is at the data offset, the partition at LBA 63 from there.
    assert_eq!(&bytes[HEADER_LEN + 510..HEADER_LEN + 512], [0x55, 0xAA]);
    let l = probe(&p).unwrap();
    assert_eq!(l.start, HEADER_LEN as u64 + 63 * 512);
    let info = sd::info(&p).unwrap();
    assert_eq!(info.fat, "FAT16");
    assert!(is_sd_name("disk.HDF"));
}

#[test]
fn hdf_fat_read_write_roundtrip() {
    let d = tempfile::tempdir().unwrap();
    let p = new_hdf(&d, "w.hdf", 32);
    let data: Vec<u8> = (0..20_000u32).map(|i| (i * 13) as u8).collect();
    let mut w = SdWriter::open(&p, Some(&stamp(&p).unwrap())).unwrap();
    w.mkdir_all("BIN").unwrap();
    w.write_new("BIN/Game.tap", &data, t0()).unwrap();
    w.write_new("readme.txt", b"hi", t0()).unwrap();
    w.rename("readme.txt", "notes.txt").unwrap();
    w.close().unwrap();
    assert_eq!(names(&p, ""), ["BIN", "notes.txt"]);
    assert_eq!(read_file(&p, "bin/game.tap", 1 << 20).unwrap(), data);
    // The header is untouched, the file is still an HDF of the same size.
    let bytes = std::fs::read(&p).unwrap();
    assert_eq!(bytes.len(), (32 << 20) + HEADER_LEN);
    assert!(HdfHeader::parse(&bytes[..HEADER_LEN], bytes.len() as u64).is_ok());
    // Removing writes through too.
    let mut w = SdWriter::open(&p, None).unwrap();
    w.remove_all("BIN").unwrap();
    w.close().unwrap();
    assert_eq!(names(&p, ""), ["notes.txt"]);
}

#[test]
fn raw_sd_image_in_an_hdf_wrapper_reads() {
    let d = tempfile::tempdir().unwrap();
    let raw = d.path().join("raw.img");
    create_image(&raw, 32).unwrap();
    let mut w = SdWriter::open(&raw, None).unwrap();
    w.write_new("A.TXT", b"abc", t0()).unwrap();
    w.close().unwrap();
    let mut bytes = HdfHeader::new_bytes(32 * 2048).to_vec();
    bytes.extend(std::fs::read(&raw).unwrap());
    let p = d.path().join("wrapped.hdf");
    std::fs::write(&p, &bytes).unwrap();
    assert_eq!(read_file(&p, "a.txt", 100).unwrap(), b"abc");
    // The same without the header is not found under an .hdf name by content alone: the plain
    // volume still probes as an SD image.
    assert!(probe(&raw).is_some());
}

#[test]
fn halved_hdf_has_no_fat_and_bad_data_offset_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let p = new_hdf(&d, "h.hdf", 32);
    let mut bytes = std::fs::read(&p).unwrap();
    bytes[8] = 1;
    std::fs::write(&p, &bytes).unwrap();
    assert!(probe(&p).is_none());
    assert!(list(&p, "").is_err());
    bytes[8] = 0;
    bytes[9] = 0xFF;
    bytes[10] = 0xFF;
    std::fs::write(&p, &bytes).unwrap();
    // The offset points past the end of the file: not an HDF, and not a FAT volume either.
    assert!(probe(&p).is_none());
}

fn files() -> Vec<F> {
    vec![
        F { name: "HELLO.TXT", data: b"hello, +3e".to_vec(), header: None },
        F {
            name: "BIG.BIN",
            data: (0..70_000u32).map(|i| (i % 251) as u8).collect(),
            header: Some(Plus3Header { typ: 3, length: 0, param1: 0x8000, param2: 32768 }),
        },
        F {
            name: "PROG.BAS",
            data: vec![1, 2, 3, 4],
            header: Some(Plus3Header { typ: 0, length: 4, param1: 10, param2: 4 }),
        },
    ]
}

#[test]
fn idedos_image_lists_partitions_as_folders() {
    let f = files();
    let bytes = hdf(&[("GAMES", &f), ("EMPTY", &[])], 4, false, false);
    let mut img = Image::from_bytes(bytes, "hdf").unwrap();
    let top = img.entries();
    assert_eq!(top.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["GAMES", "EMPTY"]);
    assert!(top.iter().all(|e| e.is_dir));
    assert_eq!(img.dir_path(), "");
    assert!(img.enter_dir(0).unwrap());
    assert_eq!(img.dir_path(), "GAMES/");
    let rows = img.entries();
    assert_eq!(rows.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["HELLO.TXT", "BIG.BIN", "PROG.BAS"]);
    assert_eq!((rows[1].ext.as_str(), rows[1].length, rows[1].cols[0].as_str()), ("C", 70_000, "32768"));
    // A file without a header has the size of its records.
    assert_eq!((rows[0].ext.as_str(), rows[0].length), ("-", 128));
    assert_eq!(rows[2].ext, "P");
    assert!(img.free_kb().unwrap() > 0);
    // Up leaves the partition, not the image.
    assert_eq!(img.dir_up().unwrap().as_deref(), Some("GAMES"));
    assert_eq!(img.entries().len(), 2);
}

#[test]
fn idedos_copy_out_and_into_other_images() {
    let f = files();
    let bytes = hdf(&[("GAMES", &f)], 4, false, false);
    let mut img = Image::from_bytes(bytes, "hdf").unwrap();
    img.enter_dir(0).unwrap();
    let cfg = CopyCfg::default();
    // Raw: the file as it is on the disk, with its +3DOS header.
    let t = img.load_transfer(0, &cfg).unwrap();
    let (name, data) = export_bytes(&t, true, &cfg).unwrap().unwrap();
    assert_eq!(name, "HELLO.TXT");
    assert_eq!(data.len(), 128);
    assert_eq!(&data[..10], b"hello, +3e");
    let t = img.load_transfer(1, &cfg).unwrap();
    let (name, data) = export_bytes(&t, true, &cfg).unwrap().unwrap();
    assert_eq!(name, "BIG.BIN");
    assert_eq!(&data[..8], b"PLUS3DOS");
    assert_eq!(data.len(), 70_000 + 128);
    // Into a TAP: through the tape form.
    let z = img.load(1, &cfg);
    assert!(matches!(z, Err(Error::TooLarge)));
    let z = img.load(2, &cfg).unwrap();
    assert_eq!((z.typ, z.name.len()), (b'B', 8));
    let mut tap = Image::from_bytes(Vec::new(), "tap").unwrap();
    let Some(Transfer::Zx(zf)) = tap.accept(img.load_transfer(2, &cfg).unwrap(), &cfg).unwrap() else { panic!() };
    tap.save(&zf).unwrap();
    assert_eq!(tap.entries().len(), 2);
    let _: Option<ZxFile> = None;
}

#[test]
fn idedos_image_is_read_only() {
    let f = files();
    let bytes = hdf(&[("GAMES", &f)], 4, false, false);
    let mut img = Image::from_bytes(bytes, "hdf").unwrap();
    img.enter_dir(0).unwrap();
    let cfg = CopyCfg::default();
    let zf = img.load(2, &cfg).unwrap();
    assert!(matches!(img.save(&zf), Err(Error::ReadOnly)));
    assert!(matches!(img.delete(&[0], &cfg), Err(Error::ReadOnly)));
    assert!(matches!(img.rename(0, b"x", None), Err(Error::ReadOnly)));
    assert!(matches!(img.check_room(&[]), Err(Error::ReadOnly)));
    let t = img.load_transfer(0, &cfg).unwrap();
    assert!(matches!(img.accept(t, &cfg), Err(Error::ReadOnly)));
}

#[test]
fn idedos_shared_mbr_and_eight_bit_disks() {
    let f = files();
    for (halved, shared) in [(false, true), (true, false), (true, true)] {
        let bytes = hdf(&[("GAMES", &f)], 4, halved, shared);
        let mut img = Image::from_bytes(bytes, "hdf").unwrap();
        img.enter_dir(0).unwrap();
        let t = img.load_transfer(0, &CopyCfg::default()).unwrap();
        let Transfer::Plus3(p) = t else { panic!() };
        assert_eq!(&p.data[..10], b"hello, +3e", "halved {halved} shared {shared}");
    }
}

#[test]
fn hdf_with_unknown_content_is_refused_with_its_geometry() {
    let mut bytes = HdfHeader::new_bytes(16 * 63 * 40).to_vec();
    bytes.resize(HEADER_LEN + 4096, 0);
    let Err(Error::Format(m)) = Image::from_bytes(bytes, "hdf") else { panic!() };
    assert!(m.contains("40 cylinders") && m.contains("16 heads") && m.contains("63 sectors"), "{m}");
    assert!(m.contains("no +3e IDEDOS"), "{m}");
}

#[test]
fn damaged_hdf_is_refused() {
    let f = files();
    let good = hdf(&[("GAMES", &f)], 4, false, false);
    // Cut inside the header.
    assert!(Image::from_bytes(good[..0x40].to_vec(), "hdf").is_err());
    // Unknown revision.
    let mut b = good.clone();
    b[7] = 0x30;
    assert!(Image::from_bytes(b, "hdf").is_err());
    // A data offset past the file.
    let mut b = good.clone();
    b[9] = 0xFF;
    b[10] = 0xFF;
    assert!(Image::from_bytes(b[..0x100].to_vec(), "hdf").is_err());
    // A partition cut off: the table lists it, entering it is refused.
    let cut = good[..HEADER_LEN + 512 * 128 + 4096 * 3].to_vec();
    let mut img = Image::from_bytes(cut, "hdf").unwrap();
    assert!(img.enter_dir(0).is_err());
}

#[test]
fn large_hdf_is_read_in_place() {
    let f = files();
    let bytes = hdf(&[("GAMES", &f)], 4, false, false);
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("disk.hdf");
    std::fs::write(&p, &bytes).unwrap();
    let mut img = Image::open(&p).unwrap();
    img.enter_dir(0).unwrap();
    assert_eq!(img.entries().len(), 3);
    assert!(matches!(img.load_transfer(0, &CopyCfg::default()), Ok(Transfer::Plus3(_))));
}

#[test]
fn interleaved_eight_bit_disk_without_the_flag() {
    let f = files();
    // The 8-bit form with the flag, then every byte followed by a zero byte and the flag cleared:
    // what an 8-bit interface that wrote no flag leaves.
    let half = hdf(&[("GAMES", &f)], 4, true, false);
    let mut out = half[..HEADER_LEN].to_vec();
    out[8] = 0;
    for &b in &half[HEADER_LEN..] {
        out.push(b);
        out.push(0);
    }
    let mut img = Image::from_bytes(out, "hdf").unwrap();
    img.enter_dir(0).unwrap();
    let Transfer::Plus3(p) = img.load_transfer(0, &CopyCfg::default()).unwrap() else { panic!() };
    assert_eq!(&p.data[..10], b"hello, +3e");
}
