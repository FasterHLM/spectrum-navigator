mod common;

use std::path::{Path, PathBuf};

use common::zipgen::{crc, ZEntry, ZipGen};
use zxsn_core::disk::SectorDisk;
use zxsn_core::image::Image;
use zxsn_core::loc::ImageLoc;
use zxsn_core::trdos::{new_trd, TrDos};
use zxsn_core::zip::{replace_entry, ZipArchive, ZipEntry};
use zxsn_core::{Error, ZxFile};

fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

fn write(dir: &tempfile::TempDir, g: &ZipGen) -> PathBuf {
    let p = dir.path().join("t.zip");
    g.write(&p);
    p
}

/// The whole local record of `e`: header, name, extra, data and the data descriptor if any.
fn local_region<'a>(bytes: &'a [u8], e: &ZipEntry) -> &'a [u8] {
    let p = e.local_offset as usize;
    assert_eq!(&bytes[p..p + 4], b"PK\x03\x04");
    let mut len = 30 + u16_at(bytes, p + 26) as usize + u16_at(bytes, p + 28) as usize + e.comp_size as usize;
    if e.flags & 0x0008 != 0 {
        len += 16;
    }
    &bytes[p..p + len]
}

/// Central directory records, in order, and the archive comment.
fn central(bytes: &[u8]) -> (Vec<Vec<u8>>, Vec<u8>) {
    let mut eocd = bytes.len() - 22;
    while &bytes[eocd..eocd + 4] != b"PK\x05\x06" {
        eocd -= 1;
    }
    let n = u16_at(bytes, eocd + 10) as usize;
    let mut p = u32_at(bytes, eocd + 16) as usize;
    let mut recs = Vec::new();
    for _ in 0..n {
        assert_eq!(&bytes[p..p + 4], b"PK\x01\x02");
        let len = 46 + u16_at(bytes, p + 28) as usize + u16_at(bytes, p + 30) as usize + u16_at(bytes, p + 32) as usize;
        recs.push(bytes[p..p + len].to_vec());
        p += len;
    }
    assert_eq!(p, eocd);
    let clen = u16_at(bytes, eocd + 20) as usize;
    (recs, bytes[eocd + 22..eocd + 22 + clen].to_vec())
}

fn assert_changed(r: zxsn_core::Result<()>) {
    match r {
        Err(Error::Format(m)) => assert_eq!(m, "Image changed on disk"),
        other => panic!("{other:?}"),
    }
}

fn pattern(n: usize) -> Vec<u8> {
    (0..n).map(|i| (i * 7 + i / 13) as u8).collect()
}

fn four() -> ZipGen {
    // Extended timestamp extra field: id 0x5455, len 5, flags 1, mtime.
    let ut = [0x55, 0x54, 5, 0, 1, 0x10, 0x20, 0x30, 0x40];
    ZipGen::new()
        .add(ZEntry::stored(b"one.trd", &pattern(300)))
        .add(ZEntry::deflate(b"games/two.scl", &pattern(5000)).time(0x1234, 0x4321))
        .add(ZEntry::deflate(b"three.tap", &pattern(2000)).descriptor())
        .add(ZEntry::stored(b"four.tzx", &pattern(100)).extra(&ut))
        .comment(b"archive note")
}

#[test]
fn replace_keeps_others_byte_exact() {
    let d = tempfile::tempdir().unwrap();
    let p = write(&d, &four());
    let before = std::fs::read(&p).unwrap();
    let old = ZipArchive::open(&p).unwrap();
    let old_data: Vec<Vec<u8>> = (0..4).map(|i| old.read_entry(i).unwrap()).collect();
    let new_data = pattern(7000).iter().map(|b| b ^ 0x5A).collect::<Vec<u8>>();
    let e = &old.entries[1];
    replace_entry(&p, &e.raw_name, e.crc, e.size, &new_data).unwrap();

    let after = std::fs::read(&p).unwrap();
    let new = ZipArchive::open(&p).unwrap();
    let names = |z: &ZipArchive| z.entries.iter().map(|e| e.raw_name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&old), names(&new));
    for i in [0, 2, 3] {
        assert_eq!(local_region(&before, &old.entries[i]), local_region(&after, &new.entries[i]), "entry {i}");
    }
    let offs: Vec<u64> = new.entries.iter().map(|e| e.local_offset).collect();
    assert!(offs.windows(2).all(|w| w[0] < w[1]));

    let (old_cd, old_comment) = central(&before);
    let (new_cd, new_comment) = central(&after);
    assert_eq!(old_comment, b"archive note");
    assert_eq!(new_comment, old_comment);
    for i in [0, 2, 3] {
        let (mut a, b) = (old_cd[i].clone(), &new_cd[i]);
        a[42..46].copy_from_slice(&b[42..46]);
        assert_eq!(&a, b, "central {i}");
    }

    let r = &new.entries[1];
    assert_eq!(r.method, 8);
    assert_eq!(r.crc, crc(&new_data));
    assert_eq!(r.size, new_data.len() as u64);
    assert_eq!(new.read_entry(1).unwrap(), new_data);
    assert_eq!(u16_at(&new_cd[1], 30), 0);
    for i in [0, 2, 3] {
        assert_eq!(new.read_entry(i).unwrap(), old_data[i]);
    }
}

#[test]
fn raw_name_bytes_kept() {
    // "Игры/ДЕМО.trd" in CP866, no UTF-8 flag.
    let name: &[u8] = &[0x88, 0xA3, 0xE0, 0xEB, b'/', 0x84, 0x85, 0x8C, 0x8E, b'.', b't', b'r', b'd'];
    let d = tempfile::tempdir().unwrap();
    let p = write(&d, &ZipGen::new().add(ZEntry::stored(b"a", b"x")).add(ZEntry::stored(name, b"old")));
    replace_entry(&p, name, crc(b"old"), 3, b"new contents").unwrap();
    let z = ZipArchive::open(&p).unwrap();
    let e = &z.entries[1];
    assert_eq!(e.raw_name, name);
    assert_eq!(e.flags & 0x0800, 0);
    assert_eq!(e.name, "Игры/ДЕМО.trd");
    let bytes = std::fs::read(&p).unwrap();
    let l = e.local_offset as usize;
    assert_eq!(u16_at(&bytes, l + 6) & 0x0800, 0);
    assert_eq!(&bytes[l + 30..l + 30 + name.len()], name);
    assert_eq!(z.read_entry(1).unwrap(), b"new contents");
}

#[test]
fn utf8_flag_kept() {
    let d = tempfile::tempdir().unwrap();
    let name = "дир/игра.trd".as_bytes();
    let p = write(&d, &ZipGen::new().add(ZEntry::deflate(name, b"old").utf8().flags(0x0800 | 0x0002)));
    replace_entry(&p, name, crc(b"old"), 3, b"new").unwrap();
    let z = ZipArchive::open(&p).unwrap();
    assert_eq!(z.entries[0].flags, 0x0800);
    assert_eq!(z.entries[0].name, "дир/игра.trd");
}

#[test]
fn stale_entry_refused() {
    let d = tempfile::tempdir().unwrap();
    let p = write(&d, &four());
    let before = std::fs::read(&p).unwrap();
    let z = ZipArchive::open(&p).unwrap();
    let e = &z.entries[1];
    assert_changed(replace_entry(&p, &e.raw_name, e.crc ^ 1, e.size, b"x"));
    assert_changed(replace_entry(&p, &e.raw_name, e.crc, e.size + 1, b"x"));
    assert_changed(replace_entry(&p, b"games/gone.scl", e.crc, e.size, b"x"));
    assert_eq!(std::fs::read(&p).unwrap(), before);
}

#[test]
fn unsupported_for_writing() {
    let base = || ZipGen::new().add(ZEntry::stored(b"a.trd", b"aaaa")).add(ZEntry::deflate(b"b.scl", &[7; 900]));
    let cases = [
        base().zip64(),
        base().prefix(&[0xAB; 100]),
        base().adjusted_prefix(&[0xCD; 64]),
        base().add(ZEntry::stored(b"secret.trd", b"zzzz").flags(0x0001)),
    ];
    for g in cases {
        let d = tempfile::tempdir().unwrap();
        let p = write(&d, &g);
        let before = std::fs::read(&p).unwrap();
        match replace_entry(&p, b"a.trd", crc(b"aaaa"), 4, b"new") {
            Err(Error::Format(m)) => assert_eq!(m, "archive format not supported for writing"),
            other => panic!("{other:?}"),
        }
        assert_eq!(std::fs::read(&p).unwrap(), before);
    }
}

#[test]
fn adjusted_prefix_is_read() {
    // The refusal above is not from a misread archive.
    let d = tempfile::tempdir().unwrap();
    let p = write(&d, &ZipGen::new().add(ZEntry::stored(b"a.trd", b"aaaa")).adjusted_prefix(&[0xCD; 64]));
    let z = ZipArchive::open(&p).unwrap();
    assert_eq!(z.entries[0].local_offset, 64);
    assert_eq!(z.read_entry(0).unwrap(), b"aaaa");
}

#[test]
fn duplicate_name_replaces_first() {
    let d = tempfile::tempdir().unwrap();
    let g = ZipGen::new()
        .add(ZEntry::stored(b"x.trd", b"first"))
        .add(ZEntry::stored(b"other", b"o"))
        .add(ZEntry::deflate(b"x.trd", &pattern(500)));
    let p = write(&d, &g);
    let before = std::fs::read(&p).unwrap();
    let old = ZipArchive::open(&p).unwrap();
    replace_entry(&p, b"x.trd", crc(b"first"), 5, b"replaced").unwrap();
    let after = std::fs::read(&p).unwrap();
    let new = ZipArchive::open(&p).unwrap();
    assert_eq!(new.entries.len(), 3);
    assert_eq!(new.read_entry(0).unwrap(), b"replaced");
    assert_eq!(new.read_entry(2).unwrap(), pattern(500));
    assert_eq!(local_region(&before, &old.entries[2]), local_region(&after, &new.entries[2]));
    let (old_cd, _) = central(&before);
    let (new_cd, _) = central(&after);
    let mut a = old_cd[2].clone();
    a[42..46].copy_from_slice(&new_cd[2][42..46]);
    assert_eq!(a, new_cd[2]);
}

#[test]
fn bad_layout_refused() {
    // (central record to patch, byte offset in it, how to change the u32 there)
    type Patch = (usize, usize, fn(u32) -> u32);
    let patches: [Patch; 3] = [
        (1, 42, |_| 0),      // second entry points at the first local header
        (0, 20, |c| c + 5),  // first entry's data runs into the second local header
        (1, 42, |o| o + 1),  // second entry's offset is not at a local header signature
    ];
    for (rec, at, f) in patches {
        let d = tempfile::tempdir().unwrap();
        let g = ZipGen::new().add(ZEntry::deflate(b"a.trd", &pattern(400))).add(ZEntry::stored(b"b.trd", b"bbbb"));
        let p = write(&d, &g);
        let mut bytes = std::fs::read(&p).unwrap();
        let z = ZipArchive::open(&p).unwrap();
        let (cd, _) = central(&bytes);
        let mut pos = bytes.len() - 22 - cd.iter().map(Vec::len).sum::<usize>();
        pos += cd[..rec].iter().map(Vec::len).sum::<usize>() + at;
        let v = f(u32_at(&bytes, pos));
        bytes[pos..pos + 4].copy_from_slice(&v.to_le_bytes());
        std::fs::write(&p, &bytes).unwrap();
        // Replace the entry whose record was not patched.
        let e = &z.entries[1 - rec];
        match replace_entry(&p, &e.raw_name, e.crc, e.size, b"new") {
            // Refused by the layout check, or read from its local headers (then never written).
            Err(Error::Format(m)) => assert!(m.ends_with("not supported for writing"), "patch {rec}/{at}: {m}"),
            other => panic!("patch {rec}/{at}: {other:?}"),
        }
        assert_eq!(std::fs::read(&p).unwrap(), bytes);
    }
}

fn trd_with(names: &[&[u8]]) -> Vec<u8> {
    let mut t = TrDos::open(new_trd(40, b"test").unwrap()).unwrap();
    for n in names {
        t.save(&zx(n)).unwrap();
    }
    t.disk.to_bytes()
}

fn zx(name: &[u8]) -> ZxFile {
    ZxFile { name: name.to_vec(), typ: b'C', start: 0x6000, length: 256, sectors: 1, line: None, body: vec![0x42; 256] }
}

fn has(img: &Image, name: &[u8]) -> bool {
    img.entries().iter().any(|e| e.name.starts_with(&String::from_utf8_lossy(name).into_owned()))
}

#[test]
fn open_and_commit_loc() {
    let d = tempfile::tempdir().unwrap();
    let g = ZipGen::new()
        .add(ZEntry::stored(b"readme.txt", b"hello"))
        .add(ZEntry::deflate(b"demo/game.trd", &trd_with(&[b"first   "])));
    let p = write(&d, &g);
    let z = ZipArchive::open(&p).unwrap();
    let loc = ImageLoc::zip_entry(&p, z.find_entry(b"demo/game.trd").unwrap());
    assert_eq!(loc.display(), format!("{}/demo/game.trd", p.display()));
    assert_eq!(loc.ext_hint(), "trd");
    assert_eq!(loc.folder(), d.path());

    let mut img = Image::open_loc(&loc).unwrap();
    assert!(has(&img, b"first"));
    img.save(&zx(b"second  ")).unwrap();
    img.commit_loc(&loc).unwrap();
    let loc2 = loc.refreshed().unwrap();
    assert_ne!(loc2, loc);
    let again = Image::open_loc(&loc2).unwrap();
    assert!(has(&again, b"first") && has(&again, b"second"));
    assert_eq!(ZipArchive::open(&p).unwrap().read_entry(0).unwrap(), b"hello");

    let before = std::fs::read(&p).unwrap();
    assert_changed(img.commit_loc(&loc));
    assert_eq!(std::fs::read(&p).unwrap(), before);
    img.commit_loc(&loc2).unwrap();

    let gone = ImageLoc::Zip { zip: p.clone(), raw_name: b"nope.trd".to_vec(), name: "nope.trd".into(), crc: 0, size: 0 };
    assert!(gone.refreshed().is_err());
    assert!(matches!(Image::open_loc(&gone), Err(Error::Format(m)) if m == "Image changed on disk"));
}

#[test]
fn file_loc() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("disk.trd");
    std::fs::write(&p, trd_with(&[b"first   "])).unwrap();
    let loc = ImageLoc::File(p.clone());
    assert_eq!(loc.display(), p.display().to_string());
    assert_eq!(loc.ext_hint(), "trd");
    assert_eq!(loc.folder(), d.path());
    assert_eq!(loc.refreshed().unwrap(), loc);
    let mut img = Image::open_loc(&loc).unwrap();
    img.save(&zx(b"second  ")).unwrap();
    img.commit_loc(&loc).unwrap();
    assert!(has(&Image::open(&p).unwrap(), b"second"));
}

/// A `tar` that reads zip archives (bsdtar/libarchive; GNU tar does not).
fn have_tar() -> bool {
    std::process::Command::new("tar")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).contains("bsdtar"))
}

fn tar_list(p: &Path) -> Vec<String> {
    let o = std::process::Command::new("tar").arg("-tf").arg(p).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).lines().map(|l| l.to_string()).collect()
}

#[test]
fn external_unzip() {
    if !have_tar() {
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let p = write(&d, &four());
    let z = ZipArchive::open(&p).unwrap();
    let e = &z.entries[1];
    replace_entry(&p, &e.raw_name, e.crc, e.size, &pattern(9000)).unwrap();
    let e = &ZipArchive::open(&p).unwrap().entries[3];
    replace_entry(&p, &e.raw_name, e.crc, e.size, b"tzx").unwrap();
    assert_eq!(tar_list(&p), ["one.trd", "games/two.scl", "three.tap", "four.tzx"]);
    let out = d.path().join("x");
    std::fs::create_dir(&out).unwrap();
    let o = std::process::Command::new("tar").arg("-xf").arg(&p).arg("-C").arg(&out).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(std::fs::read(out.join("games/two.scl")).unwrap(), pattern(9000));
    assert_eq!(std::fs::read(out.join("four.tzx")).unwrap(), b"tzx");
}
