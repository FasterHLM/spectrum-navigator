//! 7z and RAR archives open as read-only folders, like zip and tar.

use std::path::Path;

use zxsn_core::zip::{is_zip_file, is_zip_name, ZipArchive};

fn names(z: &ZipArchive) -> Vec<(String, bool, u64)> {
    z.entries.iter().map(|e| (e.name.clone(), e.is_dir, e.size)).collect()
}

fn data(n: usize, seed: u8) -> Vec<u8> {
    (0..n).map(|i| (i as u8).wrapping_mul(31).wrapping_add(seed)).collect()
}

fn write_7z(path: &Path, files: &[(&str, &[u8])]) {
    use sevenz_rust2::{ArchiveEntry, ArchiveWriter};
    let mut w = ArchiveWriter::create(path).unwrap();
    for (name, body) in files {
        w.push_archive_entry(ArchiveEntry::new_file(name), Some(*body)).unwrap();
    }
    w.finish().unwrap();
}

/// A RAR 4 archive of stored (not packed) files: what WinRAR writes with -m0.
fn rar4(files: &[(&str, &[u8])], dirs: &[&str]) -> Vec<u8> {
    fn block(out: &mut Vec<u8>, head: &[u8]) {
        // HEAD_CRC: the low 16 bits of the CRC32 of the header from HEAD_TYPE on.
        let crc = crc32fast::hash(head) as u16;
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(head);
    }
    fn file_head(name: &str, flags: u16, body: &[u8]) -> Vec<u8> {
        let mut h = vec![0x74];
        h.extend_from_slice(&(flags | 0x8000).to_le_bytes());
        h.extend_from_slice(&(32 + name.len() as u16).to_le_bytes());
        h.extend_from_slice(&(body.len() as u32).to_le_bytes()); // PACK_SIZE
        h.extend_from_slice(&(body.len() as u32).to_le_bytes()); // UNP_SIZE
        h.push(2); // HOST_OS: Windows
        h.extend_from_slice(&crc32fast::hash(body).to_le_bytes());
        h.extend_from_slice(&0x5A6B_0000u32.to_le_bytes()); // FTIME: 2025-03-11 00:00
        h.push(20); // UNP_VER 2.0
        h.push(0x30); // METHOD: store
        h.extend_from_slice(&(name.len() as u16).to_le_bytes());
        h.extend_from_slice(&(if flags & 0xE0 == 0xE0 { 0x10u32 } else { 0x20 }).to_le_bytes());
        h.extend_from_slice(name.as_bytes());
        h
    }
    let mut out = b"Rar!\x1A\x07\x00".to_vec();
    block(&mut out, &[0x73, 0, 0, 13, 0, 0, 0, 0, 0, 0, 0]);
    for d in dirs {
        block(&mut out, &file_head(d, 0xE0, b""));
    }
    for (name, body) in files {
        block(&mut out, &file_head(name, 0, body));
        out.extend_from_slice(body);
    }
    block(&mut out, &[0x7B, 0x00, 0x40, 7, 0]);
    out
}

#[test]
fn a_7z_reads_as_a_folder() {
    let d = tempfile::tempdir().unwrap();
    // Named .dsk, as zxart names some archives: found by its first bytes.
    let p = d.path().join("games.dsk");
    let (a, b) = (data(70_000, 1), data(6912, 2));
    write_7z(&p, &[("GAMES/elite.trd", &a), ("Глюк.scr", &b)]);
    assert!(is_zip_file(&p));
    let z = ZipArchive::open(&p).unwrap();
    assert_eq!(z.kind_name(), "7z archive");
    assert_eq!(
        names(&z),
        [("GAMES/elite.trd".to_string(), false, 70_000), ("Глюк.scr".into(), false, 6912)]
    );
    assert_eq!(z.read_entry(0).unwrap(), a);
    assert_eq!(z.read_entry(1).unwrap(), b);
    let mut via = Vec::new();
    std::io::Read::read_to_end(&mut z.entry_reader(1).unwrap(), &mut via).unwrap();
    assert_eq!(via, b);
    let names: Vec<String> = z.list("GAMES/").iter().map(|i| i.name.clone()).collect();
    assert_eq!(names, ["elite.trd"]);
    assert!(matches!(z.check_writable(), Err(zxsn_core::Error::ReadOnly)));
}

#[test]
fn a_rar_reads_as_a_folder() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("games.rar");
    let (a, b) = (data(4000, 3), data(100, 4));
    std::fs::write(&p, rar4(&[("GAMES\\elite.trd", &a), ("readme.txt", &b)], &["GAMES"])).unwrap();
    assert!(is_zip_name("games.rar") && is_zip_name("G.7Z") && !is_zip_name("rar"));
    assert!(is_zip_file(&p));
    let z = ZipArchive::open(&p).unwrap();
    assert_eq!(z.kind_name(), "RAR archive");
    assert_eq!(
        names(&z),
        [("GAMES/".to_string(), true, 0), ("GAMES/elite.trd".into(), false, 4000), ("readme.txt".into(), false, 100)]
    );
    assert_eq!(z.read_entry(1).unwrap(), a);
    assert_eq!(z.read_entry(2).unwrap(), b);
    assert!(z.read_entry_max(1, 100).is_err());
    assert!(matches!(z.check_writable(), Err(zxsn_core::Error::ReadOnly)));
}

#[test]
fn a_broken_7z_or_rar_is_an_error() {
    let d = tempfile::tempdir().unwrap();
    for (name, bytes) in [("a.7z", b"7z\xBC\xAF\x27\x1C\x00\x04garbage".to_vec()), ("a.rar", b"Rar!\x1A\x07\x00garbage".to_vec())] {
        let p = d.path().join(name);
        std::fs::write(&p, bytes).unwrap();
        assert!(ZipArchive::open(&p).is_err(), "{name}");
    }
}
