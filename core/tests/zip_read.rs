mod common;

use std::collections::BTreeSet;
use std::path::PathBuf;

use common::zipgen::{deflate, ZEntry, ZipGen};
use zxsn_core::zip::{is_zip_name, ZipArchive, ZipListItem};
use zxsn_core::Error;

fn write(dir: &tempfile::TempDir, name: &str, bytes: &[u8]) -> PathBuf {
    let p = dir.path().join(name);
    std::fs::write(&p, bytes).unwrap();
    p
}

fn open(bytes: &[u8]) -> (tempfile::TempDir, ZipArchive) {
    let d = tempfile::tempdir().unwrap();
    let p = write(&d, "t.zip", bytes);
    let z = ZipArchive::open(&p).unwrap();
    (d, z)
}

fn names(items: &[ZipListItem]) -> BTreeSet<(String, bool)> {
    items.iter().map(|i| (i.name.clone(), i.is_dir)).collect()
}

fn set(v: &[(&str, bool)]) -> BTreeSet<(String, bool)> {
    v.iter().map(|&(n, d)| (n.to_string(), d)).collect()
}

fn pattern(n: usize, seed: u32) -> Vec<u8> {
    let mut x = seed;
    (0..n)
        .map(|i| {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
            if i % 3 == 0 {
                (x >> 16) as u8
            } else {
                b'A' + (i % 7) as u8
            }
        })
        .collect()
}

fn three() -> ZipGen {
    ZipGen::new()
        .add(ZEntry::stored(b"a.trd", &pattern(65_536, 1)))
        .add(ZEntry::deflate(b"games/b.scl", &pattern(3000, 2)))
        .add(ZEntry::deflate(b"games/x/c.tap", &pattern(100, 3)))
}

#[test]
fn lists_root_and_subdir() {
    let (_d, z) = open(&three().build());
    assert_eq!(z.entries.len(), 3);
    assert_eq!(names(&z.list("")), set(&[("games", true), ("a.trd", false)]));
    assert_eq!(names(&z.list("games/")), set(&[("x", true), ("b.scl", false)]));
    assert_eq!(names(&z.list("games/x/")), set(&[("c.tap", false)]));
    let root = z.list("");
    let a = root.iter().find(|i| i.name == "a.trd").unwrap();
    assert_eq!(a.entry, Some(0));
    assert_eq!(a.size, 65536);
    assert_eq!((a.dos_time, a.dos_date), (0x6000, 0x5A21));
    let g = root.iter().find(|i| i.name == "games").unwrap();
    assert_eq!(g.entry, None);
}

#[test]
fn explicit_dirs_merge_and_duplicates() {
    let g = ZipGen::new()
        .add(ZEntry::stored(b"games/b.scl", b"1"))
        .add(ZEntry::dir(b"games/"))
        .add(ZEntry::stored(b"games/b.scl", b"22"))
        .add(ZEntry::stored(b"win\\c.trd", b"3"));
    let (_d, z) = open(&g.build());
    assert!(z.entries[1].is_dir);
    assert_eq!(z.entries[3].name, "win/c.trd");
    let root = z.list("");
    assert_eq!(names(&root), set(&[("games", true), ("win", true)]));
    assert_eq!(root.iter().filter(|i| i.name == "games").count(), 1);
    let sub = z.list("games/");
    assert_eq!(sub.len(), 1);
    assert_eq!(sub[0].entry, Some(0));
    assert_eq!(z.find_entry(b"games/b.scl").unwrap().index, 0);
    assert!(z.find_entry(b"nope").is_none());
}

#[test]
fn read_stored_and_deflate() {
    let (_d, z) = open(&three().build());
    assert_eq!(z.entries[0].method, 0);
    assert_eq!(z.entries[1].method, 8);
    assert_eq!(z.read_entry(0).unwrap(), pattern(65536, 1));
    assert_eq!(z.read_entry(1).unwrap(), pattern(3000, 2));
    assert_eq!(z.read_entry(2).unwrap(), pattern(100, 3));
    assert!(z.read_entry(3).is_err());
}

#[test]
fn data_descriptor_and_extra() {
    let g = ZipGen::new()
        .add(ZEntry::deflate(b"d.trd", &pattern(5000, 4)).descriptor().extra(b"\x55\x54\x05\x00\x01\x00\x00\x00\x00"))
        .add(ZEntry::stored(b"s.trd", b"stored").descriptor());
    let (_d, z) = open(&g.build());
    assert_eq!(z.read_entry(0).unwrap(), pattern(5000, 4));
    assert_eq!(z.read_entry(1).unwrap(), b"stored");
}

#[test]
fn implicit_dirs_and_cp866() {
    // "игры/диск.trd" in CP866, no UTF-8 flag.
    let cp: &[u8] = b"\xA8\xA3\xE0\xEB/\xA4\xA8\xE1\xAA.trd";
    let (_d, z) = open(&ZipGen::new().add(ZEntry::stored(cp, b"x")).build());
    assert_eq!(z.entries[0].raw_name, cp);
    assert_eq!(z.entries[0].name, "игры/диск.trd");
    assert_eq!(names(&z.list("")), set(&[("игры", true)]));
    assert_eq!(names(&z.list("игры/")), set(&[("диск.trd", false)]));

    let utf = "игры/диск.trd".as_bytes();
    let (_d2, z2) = open(&ZipGen::new().add(ZEntry::stored(utf, b"x").utf8()).build());
    assert_eq!(z2.entries[0].name, "игры/диск.trd");
    assert_eq!(names(&z2.list("")), set(&[("игры", true)]));
}

#[test]
fn declared_too_large() {
    let g = ZipGen::new().add(ZEntry::stored(b"big.trd", b"tiny").size(0xFFFF_FFF0));
    let (_d, z) = open(&g.build());
    assert_eq!(z.entries[0].size, 0xFFFF_FFF0);
    assert!(matches!(z.read_entry(0), Err(Error::TooLarge)));
    let g = ZipGen::new().add(ZEntry::deflate(b"big.trd", b"tiny").size(0xFFFF_FFF0));
    let (_d, z) = open(&g.build());
    assert!(matches!(z.read_entry(0), Err(Error::TooLarge)));
}

#[test]
fn inflate_bomb_stops() {
    let zeros = vec![0u8; 40 * 1024 * 1024];
    let comp = deflate(&zeros);
    drop(zeros);
    let g = ZipGen::new().add(ZEntry::stored(b"bomb.trd", b"").raw(8, &comp).size(1000).crc(0));
    let (_d, z) = open(&g.build());
    assert!(matches!(z.read_entry(0), Err(Error::TooLarge)));
}

#[test]
fn size_mismatch_is_err() {
    let g = ZipGen::new().add(ZEntry::deflate(b"a.trd", &pattern(500, 5)).size(400));
    let (_d, z) = open(&g.build());
    assert!(z.read_entry(0).is_err());
}

#[test]
fn crc_mismatch_is_err() {
    let g = ZipGen::new()
        .add(ZEntry::stored(b"a.trd", b"hello").crc(1))
        .add(ZEntry::deflate(b"b.trd", &pattern(800, 6)).crc(2));
    let (_d, z) = open(&g.build());
    for i in 0..2 {
        match z.read_entry(i) {
            Err(Error::Format(m)) => assert_eq!(m, "CRC mismatch"),
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn bad_method_is_err() {
    let g = ZipGen::new().add(ZEntry::stored(b"a.trd", b"BZh").raw(12, b"BZh91AY"));
    let (_d, z) = open(&g.build());
    let e = z.read_entry(0).unwrap_err();
    assert!(e.to_string().contains("compression method 12 not supported"), "{e}");
}

#[test]
fn encrypted_is_err() {
    let g = ZipGen::new().add(ZEntry::stored(b"a.trd", b"secret").flags(1));
    let (_d, z) = open(&g.build());
    let e = z.read_entry(0).unwrap_err();
    assert!(e.to_string().contains("encrypted entries are not supported"), "{e}");
}

fn eocd_pos(b: &[u8]) -> usize {
    (0..b.len() - 3).rev().find(|&i| &b[i..i + 4] == b"PK\x05\x06").unwrap()
}

#[test]
fn garbage_is_err() {
    let d = tempfile::tempdir().unwrap();
    // Random bytes of several lengths, and empty file.
    for (n, seed) in [(0usize, 1u32), (10, 2), (22, 3), (5000, 4), (70_000, 5)] {
        let p = write(&d, "r.zip", &pattern(n, seed));
        assert!(ZipArchive::open(&p).is_err(), "random {n}");
    }

    let good = three().build();
    // A broken central directory: the archive is read from its local headers,
    // as 7-Zip reads it, and is not written.
    let walked = |bytes: &[u8]| {
        let (_d, z) = open(bytes);
        assert_eq!(z.entries.len(), 3);
        assert_eq!(z.read_entry(0).unwrap(), pattern(65536, 1));
        assert!(z.check_writable().is_err());
    };
    // Central directory truncated: drop 10 bytes just before EOCD.
    let e = eocd_pos(&good);
    let mut cut = good[..e - 10].to_vec();
    cut.extend_from_slice(&good[e..]);
    walked(&cut);

    // More entries declared than records present.
    let mut more = good.clone();
    more[e + 8..e + 12].copy_from_slice(&[9, 0, 9, 0]);
    walked(&more);

    // CD offset past end of file.
    let mut past = good.clone();
    past[e + 16..e + 20].copy_from_slice(&0x7FFF_0000u32.to_le_bytes());
    walked(&past);

    // Huge CD size.
    let mut huge = good.clone();
    huge[e + 12..e + 16].copy_from_slice(&0xFFFF_FF00u32.to_le_bytes());
    walked(&huge);

    // Name length overruns the CD.
    let mut name = good.clone();
    let cd = u32::from_le_bytes(good[e + 16..e + 20].try_into().unwrap()) as usize;
    name[cd + 28..cd + 30].copy_from_slice(&0xFFFFu16.to_le_bytes());
    walked(&name);

    // Local header offset garbage: read from the local headers too.
    let mut loc = good.clone();
    loc[cd + 42..cd + 46].copy_from_slice(&0x0100_0000u32.to_le_bytes());
    walked(&loc);

    // Compressed size past the CD: read fails.
    let mut comp = good.clone();
    comp[cd + 20..cd + 24].copy_from_slice(&0x00FF_FFFFu32.to_le_bytes());
    let (_d3, z) = open(&comp);
    assert!(z.read_entry(0).is_err());

    // Corrupt deflate stream: read fails without panic.
    let mut bad = ZipGen::new().add(ZEntry::deflate(b"a.trd", &pattern(4000, 7))).build();
    for b in &mut bad[40..80] {
        *b ^= 0x5A;
    }
    let (_d4, z) = open(&bad);
    assert!(z.read_entry(0).is_err());
}

#[test]
fn prefix_and_comment() {
    let g = three().prefix(&[0xEE; 100]).comment(b"archive comment PK\x05\x06 inside");
    let (_d, z) = open(&g.build());
    assert_eq!(z.comment, b"archive comment PK\x05\x06 inside");
    assert_eq!(z.entries.len(), 3);
    assert_eq!(z.read_entry(0).unwrap(), pattern(65536, 1));
    assert_eq!(z.read_entry(2).unwrap(), pattern(100, 3));
}

#[test]
fn zip64_markers() {
    let g = three().zip64().prefix(&[1; 33]).comment(b"c");
    let (_d, z) = open(&g.build());
    assert_eq!(z.entries.len(), 3);
    assert_eq!(z.entries[0].size, 65536);
    assert_eq!(z.read_entry(0).unwrap(), pattern(65536, 1));
    assert_eq!(z.read_entry(1).unwrap(), pattern(3000, 2));
    let d = ZipGen::new().zip64().add(ZEntry::deflate(b"d", &pattern(900, 8)).descriptor());
    let (_d2, z) = open(&d.build());
    assert_eq!(z.read_entry(0).unwrap(), pattern(900, 8));
}

#[test]
fn zip_names() {
    assert!(is_zip_name("games.zip"));
    assert!(is_zip_name("GAMES.ZiP"));
    assert!(!is_zip_name("games.trd"));
    assert!(!is_zip_name("zip"));
    assert!(!is_zip_name("a.zip.trd"));
}

#[test]
fn an_entry_is_read_up_to_a_limit_of_its_own() {
    let (_d, z) = open(&three().build());
    assert!(matches!(z.read_entry_max(0, 65_535), Err(Error::TooLarge)), "stored, over the limit");
    assert!(matches!(z.read_entry_max(1, 2999), Err(Error::TooLarge)), "deflated, over the limit");
    assert_eq!(z.read_entry_max(0, 65_536).unwrap(), pattern(65_536, 1));
    assert_eq!(z.read_entry_max(1, 3000).unwrap(), pattern(3000, 2));
}

/// An entry past the image limit (a 32 MB SD card image and a bit, as in
/// Return to Holy Tower's release) is read with a larger limit.
#[test]
fn an_entry_past_the_image_limit_is_read_with_a_larger_one() {
    let big = vec![0u8; (zxsn_core::image::MAX_IMAGE_BYTES + 512) as usize];
    let (_d, z) = open(&ZipGen::new().add(ZEntry::deflate(b"sd.mmc", &big)).build());
    assert!(matches!(z.read_entry(0), Err(Error::TooLarge)));
    assert_eq!(z.read_entry_max(0, 256 << 20).unwrap().len(), big.len());
}
