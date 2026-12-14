//! Kempston Disk Interface disks (`.kdi`): an Extended DSK of 80 x 2 x 10 x 512
//! sectors numbered from 0, the directory on track 20, side 0. `SN_KDI_DIR=<dir>
//! cargo test -p zxsn-core --test kdi -- --ignored --nocapture` checks every
//! `.kdi` of a folder against the rules of `core/src/kdi/mod.rs`.

use zxsn_core::catalog;
use zxsn_core::copy::CopyCfg;
use zxsn_core::image::Image;
use zxsn_core::transfer::Transfer;
use zxsn_core::Error;

mod common;
use common::kdi_disk::{at, disk, edsk, sample, File, PROG};

#[test]
fn opens_as_kdi_with_rows() {
    let (bytes, _, _) = sample();
    let img = Image::from_bytes(bytes, "kdi").unwrap();
    assert!(matches!(img, Image::Kdi(_)));
    let e = img.entries();
    assert_eq!(e.len(), 3);
    assert_eq!((e[0].name.as_str(), e[0].ext.as_str(), e[0].cols[2].as_str()), ("AUTO", "P", "10"));
    assert_eq!((e[1].name.as_str(), e[1].ext.as_str(), e[1].length), ("code", "B", 6000));
    assert_eq!(e[1].cols[0], "32,768");
    assert_eq!(img.file_count(), 3);
    // 800 blocks, 5 for the directory and 1 + 6 + 3 for the files.
    assert_eq!(img.free_kb(), Some(800 - 5 - 10));
}

#[test]
fn also_by_content_in_a_dsk() {
    let (bytes, _, _) = sample();
    assert!(matches!(Image::from_bytes(bytes, "dsk").unwrap(), Image::Kdi(_)));
}

#[test]
fn files_read_across_track_sides() {
    let (bytes, code, across) = sample();
    let img = Image::from_bytes(bytes, "kdi").unwrap();
    let cfg = CopyCfg::default();
    for (idx, want) in [(1, &code), (2, &across)] {
        let Transfer::Opus(f) = img.load_transfer(idx, &cfg).unwrap() else { panic!("not a tape-style file") };
        assert_eq!(&f.data, want, "file {idx}");
    }
    let Transfer::Opus(p) = img.load_transfer(0, &cfg).unwrap() else { panic!() };
    assert_eq!((p.kind, p.param1, p.param2, p.data), (0, 10, PROG.len() as u16, PROG.to_vec()));
    // The tape form: a program with its autostart line, code at its address.
    let z = img.load(2, &cfg).unwrap();
    assert_eq!((z.typ, z.start), (b'C', 0x6000));
    let z = img.load(0, &cfg).unwrap();
    assert_eq!((z.typ, z.line), (b'B', Some(10)));
}

#[test]
fn system_blocks_count_as_used() {
    let bytes = disk(b"SYS       ", &[], 10);
    let img = Image::from_bytes(bytes, "kdi").unwrap();
    assert!(img.entries().is_empty());
    assert_eq!(img.free_kb(), Some(800 - 5 - 10));
}

#[test]
fn unmodified_image_serialises_back() {
    let (bytes, _, _) = sample();
    let img = Image::from_bytes(bytes.clone(), "kdi").unwrap();
    assert_eq!(img.to_bytes(), bytes);
}

#[test]
fn catalogue_summary_and_info() {
    let (bytes, _, _) = sample();
    let img = Image::from_bytes(bytes, "kdi").unwrap();
    let text = catalog::image_summary(&img).join(" ");
    assert!(text.contains("KDI disk"), "{text}");
    assert!(text.contains("TESTDISK"), "{text}");
    assert!(text.contains("3 files"), "{text}");
}

#[test]
fn a_dsk_without_a_directory_stays_what_it_was() {
    // The same container with no KDOS directory is not a KDI disk.
    let r = Image::from_bytes(edsk(0xE5), "kdi");
    assert!(!matches!(r, Ok(Image::Kdi(_))));
    let r = Image::from_bytes(edsk(0xE5), "dsk");
    assert!(!matches!(r, Ok(Image::Kdi(_))));
}

#[test]
fn damaged_extent_is_refused() {
    let mut bytes = disk(
        b"BAD       ",
        &[File { name: b"far       ", kind: 3, len: 100, p1: 0, p2: 0, first: 0, data: vec![1; 100] }],
        0,
    );
    // Make the entry start at block 900.
    let e = at(20, 0, 1);
    bytes[e + 23..e + 25].copy_from_slice(&900u16.to_le_bytes());
    let img = Image::from_bytes(bytes, "kdi").unwrap();
    assert_eq!(img.entries()[0].ext, "?");
    assert!(img.load(0, &CopyCfg::default()).is_err());
}

/// The samples of `SN_KDI_DIR`: every file loads and a BASIC program parses to
/// its end; the used blocks of the files agree with the bitmap.
#[test]
#[ignore]
fn samples() {
    let Ok(dir) = std::env::var("SN_KDI_DIR") else {
        eprintln!("SN_KDI_DIR not set");
        return;
    };
    let mut disks = 0;
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if !p.extension().is_some_and(|x| x.eq_ignore_ascii_case("kdi")) {
            continue;
        }
        let img = Image::open(&p).unwrap();
        assert!(matches!(img, Image::Kdi(_)), "{}", p.display());
        let cfg = CopyCfg::default();
        let rows = img.entries();
        let mut blocks = 0;
        for (i, r) in rows.iter().enumerate() {
            let Transfer::Opus(f) = img.load_transfer(i, &cfg).unwrap_or_else(|e| panic!("{} {}: {e}", p.display(), r.name)) else { panic!() };
            assert_eq!(f.data.len() as u32, r.length, "{}", r.name);
            if f.kind == 0 {
                // Lines: number (2, big endian), length (2), the text, 0x0D.
                let (mut at, end) = (0usize, usize::from(f.param2));
                while at < end {
                    let n = usize::from(u16::from_le_bytes([f.data[at + 2], f.data[at + 3]]));
                    assert_eq!(f.data[at + 3 + n], 0x0D, "{} line at {at}", r.name);
                    at += 4 + n;
                }
                assert_eq!(at, end, "{}", r.name);
            }
            blocks += r.length.div_ceil(1024);
        }
        println!("{}: {} files, {} K of data, {:?} K free", p.file_name().unwrap().to_string_lossy(), rows.len(), blocks, img.free_kb());
        disks += 1;
    }
    assert!(disks > 0, "no .kdi in SN_KDI_DIR");
}

#[test]
fn f5_takes_a_kdi_file_apart() {
    let (bytes, _, _) = sample();
    assert!(zxsn_core::copy::is_unpack_name("game.KDI"));
    assert!(matches!(zxsn_core::copy::image_in_file("game.kdi", &bytes), Some(Image::Kdi(_))));
}

// ---- writing ----

use zxsn_core::kdi::{Kdi, KdiFile};

fn code(name: &[u8; 10], len: usize, seed: u8) -> KdiFile {
    KdiFile { name: *name, kind: 3, param1: 0x6000, param2: 0, data: common::kdi_disk::pattern(len, seed) }
}

fn name(i: usize) -> [u8; 10] {
    let mut n = [b' '; 10];
    let s = format!("n{i}");
    n[..s.len()].copy_from_slice(s.as_bytes());
    n
}

fn reopen(k: &Kdi) -> Kdi {
    match Image::from_bytes(k.to_bytes(), "kdi").unwrap() {
        Image::Kdi(k) => k,
        _ => panic!("not a KDI disk"),
    }
}

/// The used blocks of the bitmap.
fn used(bytes: &[u8]) -> Vec<usize> {
    let rec = at(20, 0, 0);
    (0..800).filter(|b| bytes[rec + 0x60 + b / 8] >> (b % 8) & 1 != 0).collect()
}

#[test]
fn blank_disk_looks_like_a_formatted_one() {
    let k = Kdi::blank(b"NEW").unwrap();
    let b = k.to_bytes();
    assert_eq!(b.len(), 256 + 160 * 5376);
    assert_eq!(&b[..0x22], b"EXTENDED CPC DSK File\r\nDisk-Info\r\n");
    assert_eq!(&b[0x22..0x24], b"SN");
    assert_eq!((b[0x30], b[0x31], b[0x34], b[0x34 + 159]), (80, 2, 0x15, 0x15));
    let t = 256 + (20 * 2 + 1) * 5376;
    assert_eq!(&b[t..t + 0x18], b"Track-Info\r\n\0\0\0\0\x14\x01\x01\x00\x02\x0a\x52\xE5");
    assert_eq!(&b[t + 0x18..t + 0x18 + 16], &[20, 1, 0, 2, 0, 0, 0, 2, 20, 1, 1, 2, 0, 0, 0, 2]);
    assert_eq!(used(&b), vec![200, 201, 202, 203, 204]);
    assert_eq!(k.label(), "NEW");
    assert_eq!(k.free_blocks(), 795);
    assert!(k.entries().is_empty());
    // Everything else is A5, as on the samples.
    let rec = at(20, 0, 0);
    assert!(b[at(20, 0, 1)..at(20, 0, 1) + 9 * 512].iter().all(|&c| c == 0xA5));
    assert_eq!(&b[at(0, 0, 0)..at(0, 0, 0) + 8], &[0xA5; 8]);
    assert_eq!(&b[rec + 0x1B..rec + 0x24], &[0xA5, 0x32, 0x50, 9, 1, 0, 0, 0x20, 3]);
    assert!(matches!(Image::from_bytes(b, "kdi").unwrap(), Image::Kdi(_)));
}

#[test]
fn save_reopen_load() {
    let mut k = Kdi::blank(b"T").unwrap();
    let files = [code(b"one       ", 10, 1), code(b"two       ", 1024, 2), code(b"three     ", 1025, 3), code(b"big       ", 40000, 4)];
    for f in &files {
        k.save(f).unwrap();
    }
    let k = reopen(&k);
    assert_eq!(k.entries().len(), 4);
    for (i, f) in files.iter().enumerate() {
        assert_eq!(&k.load(i).unwrap(), f);
    }
    // First fit from block 0, one file after the other.
    let firsts: Vec<_> = k.entries().iter().map(|e| (e.first, e.blocks)).collect();
    assert_eq!(firsts, vec![(0, 1), (1, 1), (2, 2), (4, 40)]);
    assert_eq!(k.free_blocks(), 795 - 44);
}

#[test]
fn files_go_around_the_directory_blocks() {
    let mut k = Kdi::blank(b"T").unwrap();
    k.save(&code(b"a         ", 60000, 1)).unwrap();
    for i in 0..2 {
        k.save(&code(&name(i), 60000, 1)).unwrap();
    }
    // 3 x 59 = 177 blocks, 23 are left below the directory.
    k.save(&code(b"b         ", 30 * 1024, 2)).unwrap();
    k.save(&code(b"c         ", 20 * 1024, 3)).unwrap();
    let e: Vec<_> = k.entries().iter().map(|e| e.first).collect();
    assert_eq!(e, vec![0, 59, 118, 205, 177]);
    // A file past 64 KB is refused.
    assert!(matches!(k.save(&code(b"d         ", 65536, 3)), Err(Error::TooLarge)));
}

#[test]
fn delete_frees_the_blocks_and_leaves_a_free_position() {
    let mut k = Kdi::blank(b"T").unwrap();
    for (i, n) in [b"a         ", b"b         ", b"c         "].into_iter().enumerate() {
        k.save(&code(n, 3000, i as u8)).unwrap();
    }
    let table = at(20, 0, 0) + 0x100;
    // The table holds the hash of each name: C = RLCA(byte XOR C).
    assert_eq!(k.to_bytes()[table..table + 4], [zxsn_core::kdi::name_hash(b"a         "), zxsn_core::kdi::name_hash(b"b         "), zxsn_core::kdi::name_hash(b"c         "), 0]);
    assert_eq!(zxsn_core::kdi::name_hash(b"AUTO      "), 0x93);
    k.delete(&[1]).unwrap();
    let k = reopen(&k);
    assert_eq!(k.entries().iter().map(|e| e.display_name()).collect::<Vec<_>>(), ["a", "c"]);
    assert_eq!(used(&k.to_bytes()), vec![0, 1, 2, 6, 7, 8, 200, 201, 202, 203, 204]);
    assert_eq!(k.load(1).unwrap().data, common::kdi_disk::pattern(3000, 2));
    // As K-DOS: position 1 is A5 with table byte 0, c stays at position 2.
    let rec = at(20, 0, 1) + 32;
    assert!(k.to_bytes()[rec..rec + 32].iter().all(|&c| c == 0xA5));
    assert_eq!(k.to_bytes()[table + 1], 0);
    assert_eq!(k.to_bytes()[at(20, 0, 1) + 2 * 32 + 3], b'c');
    // A new file takes the free position and the freed blocks.
    let mut k = k;
    k.save(&code(b"d         ", 3000, 7)).unwrap();
    assert_eq!(k.to_bytes()[at(20, 0, 1) + 32 + 3], b'd');
    assert_eq!(k.to_bytes()[table + 1], zxsn_core::kdi::name_hash(b"d         "));
    assert!(k.entries().iter().any(|e| e.display_name() == "d" && e.first == 3));
}

#[test]
fn full_disk_and_directory() {
    let mut k = Kdi::blank(b"T").unwrap();
    for i in 0..144 {
        k.save(&code(&name(i), 100, 1)).unwrap();
    }
    assert!(matches!(k.save(&code(b"more      ", 100, 1)), Err(Error::DirFull)));
    assert!(matches!(k.check_room(&[&code(b"more      ", 100, 1)]), Err(Error::DirFull)));
    k.delete(&[5]).unwrap();
    k.save(&code(b"more      ", 100, 1)).unwrap();

    let mut k = Kdi::blank(b"T").unwrap();
    for i in 0..79 {
        k.save(&code(&name(i), 10 * 1024, 1)).unwrap();
    }
    // 795 blocks: 79 files of 10 leave 5 at the end.
    assert_eq!(k.free_blocks(), 5);
    assert!(matches!(k.save(&code(b"x         ", 6000, 1)), Err(Error::DiskFull)));
    assert!(matches!(k.check_room(&[&code(b"x         ", 3000, 1), &code(b"y         ", 3000, 1)]), Err(Error::DiskFull)));
    k.check_room(&[&code(b"x         ", 2000, 1), &code(b"y         ", 3000, 1)]).unwrap();
    assert!(matches!(k.save(&code(&name(0), 10, 1)), Err(Error::Format(_))));
}

#[test]
fn rename_label_and_params() {
    let mut k = Kdi::blank(b"T").unwrap();
    k.save(&code(b"a         ", 100, 1)).unwrap();
    k.save(&code(b"b         ", 100, 2)).unwrap();
    k.rename(0, b"hello").unwrap();
    assert!(k.rename(1, b"hello").is_err());
    k.rename(1, b"b").unwrap();
    k.set_label(b"My disk").unwrap();
    k.set_params(1, 0, 20, 100).unwrap();
    assert!(k.set_params(1, 9, 0, 0).is_err());
    let k = reopen(&k);
    assert_eq!(k.label(), "My disk");
    assert_eq!(k.entries()[0].display_name(), "hello");
    let e = &k.entries()[1];
    assert_eq!((e.kind, e.param1, e.param2), (0, 20, 100));
    assert_eq!(k.load(1).unwrap().data, common::kdi_disk::pattern(100, 2));
}

#[test]
fn compact_moves_files_down() {
    let mut k = Kdi::blank(b"T").unwrap();
    for i in 0..4 {
        k.save(&code(&name(i), 2000 + 1000 * i, i as u8)).unwrap();
    }
    assert!(!k.fragmented());
    k.delete(&[0, 2]).unwrap();
    assert!(k.fragmented());
    k.compact().unwrap();
    assert!(!k.fragmented());
    let k = reopen(&k);
    assert_eq!(k.entries().iter().map(|e| e.first).collect::<Vec<_>>(), vec![0, 3]);
    assert_eq!(k.load(0).unwrap().data, common::kdi_disk::pattern(3000, 1));
    assert_eq!(k.load(1).unwrap().data, common::kdi_disk::pattern(5000, 3));
    assert_eq!(used(&k.to_bytes()), vec![0, 1, 2, 3, 4, 5, 6, 7, 200, 201, 202, 203, 204]);
}

#[test]
fn through_the_image_api() {
    let mut img = Image::from_bytes(Kdi::blank(b"T").unwrap().to_bytes(), "kdi").unwrap();
    let cfg = CopyCfg::default();
    let (bytes, _, _) = sample();
    let src = Image::from_bytes(bytes, "kdi").unwrap();
    // Rows of another KDI disk go in.
    for i in 0..3 {
        let t = src.load_transfer(i, &cfg).unwrap();
        let t = img.accept(t, &cfg).unwrap().unwrap();
        img.check_room(std::slice::from_ref(&t)).unwrap();
        img.save_transfer(&t).unwrap();
    }
    assert_eq!(img.file_count(), 3);
    let z = src.load(1, &cfg).unwrap();
    let got = img.load(1, &cfg).unwrap();
    assert_eq!((got.typ, got.start, got.body.clone()), (z.typ, z.start, z.body.clone()));
    // A tape-style file goes in as a program with its autostart line.
    let mut z2 = src.load(0, &cfg).unwrap();
    z2.name = b"other     ".to_vec();
    img.save(&z2).unwrap();
    img.rename(0, b"RENAMED", None).unwrap();
    img.delete(&[1], &cfg).unwrap();
    assert_eq!(img.file_count(), 3);
    let again = Image::from_bytes(img.to_bytes(), "kdi").unwrap();
    assert_eq!(again.entries()[0].name, "RENAMED");
    assert_eq!(again.entries()[2].name, "other");
    let p = again.load(2, &cfg).unwrap();
    assert_eq!((p.typ, p.line), (b'B', Some(10)));
}

/// On copies of the samples: add a file, delete a file; every other file is
/// byte for byte what it was, the bitmap follows the directory.
#[test]
#[ignore]
fn samples_round_trip() {
    let Ok(dir) = std::env::var("SN_KDI_DIR") else {
        eprintln!("SN_KDI_DIR not set");
        return;
    };
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if !p.extension().is_some_and(|x| x.eq_ignore_ascii_case("kdi")) {
            continue;
        }
        let bytes = std::fs::read(&p).unwrap();
        // The blank disk has the container and the record of a SAMdisk one.
        if bytes[0x22..0x29] == *b"SAMdisk" && bytes[0x30] == 80 {
            let blank = Kdi::blank(b"X").unwrap().to_bytes();
            assert_eq!(blank[0x30..0x34 + 160], bytes[0x30..0x34 + 160], "{}", p.display());
            for t in 0..160 {
                let o = 256 + t * 5376;
                assert_eq!(blank[o..o + 0x100], bytes[o..o + 0x100], "{} track {t}", p.display());
            }
            let rec = at(20, 0, 0);
            assert_eq!(blank[rec + 0x10..rec + 0x60], bytes[rec + 0x10..rec + 0x60], "{}", p.display());
            assert_eq!(blank[rec + 0xC4..rec + 0x100], bytes[rec + 0xC4..rec + 0x100], "{}", p.display());
        }
        let Image::Kdi(mut k) = Image::from_bytes(bytes.clone(), "kdi").unwrap() else { panic!() };
        let before: Vec<KdiFile> = (0..k.entries().len()).map(|i| k.load(i).unwrap()).collect();
        let used0 = used(&bytes).len();
        let new = code(b"zz-new    ", 5000, 5);
        if k.free_blocks() >= 5 {
            k.save(&new).unwrap();
            let k2 = reopen(&k);
            assert_eq!(k2.load(before.len()).unwrap(), new);
            assert_eq!(used(&k2.to_bytes()).len(), used0 + 5);
            for (i, f) in before.iter().enumerate() {
                assert_eq!(&k2.load(i).unwrap(), f, "{} {}", p.display(), i);
            }
            // Delete the file just added: the bitmap is as it was.
            let mut k3 = k2.clone();
            k3.delete(&[before.len()]).unwrap();
            assert_eq!(used(&k3.to_bytes()), used(&bytes), "{}", p.display());
            assert_eq!(k3.to_bytes()[at(20, 0, 1)..at(20, 0, 10)], bytes[at(20, 0, 1)..at(20, 0, 10)], "{}", p.display());
        }
        // Delete the second file of the disk.
        let mut k4 = Kdi::from_dsk(zxsn_core::disk::dsk::DskImage::from_bytes(&bytes).unwrap()).unwrap();
        k4.delete(&[1]).unwrap();
        let k4 = reopen(&k4);
        assert_eq!(k4.entries().len(), before.len() - 1);
        for i in 0..k4.entries().len() {
            let want = if i == 0 { &before[0] } else { &before[i + 1] };
            assert_eq!(&k4.load(i).unwrap(), want, "{}", p.display());
        }
        println!("{}: write round trip ok", p.display());
    }
}
