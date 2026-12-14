//! BS-DOS (MB-02) disk images: reading and writing. Images are built here, byte by byte,
//! from the layout worked out on the user's samples (docs.mbd,
//! formatted_hdd.mbh) — see docs/plans/2026-11-15-zxsn-bsdos-task1-report.md.

use zxsn_core::bsdos::{is_bsdos, sanitize_dir_name, sanitize_name, Bsdos, BsdosFile, Loc};
use zxsn_core::Error;

const SEC: usize = 1024;
const FAT1: usize = 2 * SEC;
const FAT2: usize = 6 * SEC;
const DIRLIST: usize = 10;
const ROOT: usize = 11;
const SLOT: usize = 2 * 1024 * 1024;

fn w(b: &mut [u8], off: usize, v: u16) {
    b[off..off + 2].copy_from_slice(&v.to_le_bytes());
}

/// FAT entry `n` in the first copy (`finish` copies it to the second).
fn fat_set(b: &mut [u8], n: usize, v: u16) {
    w(b, FAT1 + 2 * n, v);
}


fn name26(s: &[u8]) -> [u8; 26] {
    let mut n = [b' '; 26];
    n[..s.len()].copy_from_slice(s);
    n
}

/// Header of a directory: flags 0x80, time, date, parent, 26-char name.
fn dir_header(parent: u8, name: &[u8]) -> [u8; 32] {
    let mut e = [0u8; 32];
    e[0] = 0x80;
    e[1..5].copy_from_slice(&[0x34, 0x0F, 0xBD, 0x46]);
    e[5] = parent;
    e[6..32].copy_from_slice(&name26(name));
    e
}

/// Blank formatted disk like docs.mbd: boot (geometry, FAT places, label),
/// FAT copies in sectors 2–5 and 6–9, directory list in 10, root in 11.
fn blank(tracks: u16, sides: u16, spt: u16, label: &[u8]) -> Vec<u8> {
    let total = tracks as usize * sides as usize * spt as usize;
    let mut b = vec![0u8; total * SEC];
    b[..4].copy_from_slice(&[0x18, 0x7E, 0x80, 0x02]);
    w(&mut b, 0x04, tracks);
    w(&mut b, 0x06, spt);
    w(&mut b, 0x08, sides);
    w(&mut b, 0x0A, 1);
    w(&mut b, 0x0C, DIRLIST as u16);
    w(&mut b, 0x0E, 4);
    w(&mut b, 0x10, 0x1000);
    w(&mut b, 0x12, 2);
    w(&mut b, 0x14, 6);
    b[0x16..0x26].copy_from_slice(&[0, 0xFF, 0x1E, 0, 3, 7, 4, 8, 5, 9, 0, 1, 1, 0, 0, 0]);
    b[0x26..0x26 + label.len()].copy_from_slice(label);
    fat_set(&mut b, 1, 0xFF00);
    for n in [2, 3, 4, 6, 7, 8] {
        fat_set(&mut b, n, 0xC000 | (n as u16 + 1));
    }
    for n in [5, 9, DIRLIST, ROOT] {
        fat_set(&mut b, n, 0x8400);
    }
    for n in total..2048 {
        fat_set(&mut b, n, 0xFFFF);
    }
    b[DIRLIST * SEC..DIRLIST * SEC + 4].copy_from_slice(&[0x80, 0x06, ROOT as u8, 0x80]);
    b[ROOT * SEC..ROOT * SEC + 32].copy_from_slice(&dir_header(0, b"..noname.."));
    finish(&mut b);
    b
}

/// Checksum (byte 1 = sum of bytes 2..4096) and the second FAT copy.
fn finish(b: &mut [u8]) {
    let sum = b[FAT1 + 2..FAT1 + 4096].iter().fold(0u8, |a, &x| a.wrapping_add(x));
    b[FAT1] = 1;
    b[FAT1 + 1] = sum;
    b.copy_within(FAT1..FAT1 + 4096, FAT2);
}

/// File entry: flags 0xB0, date, 17-byte tape header, body address,
/// 32-bit length, flag byte 0xFF, first sector.
fn file_entry(typ: u8, name: &[u8], len: u32, p1: u16, p2: u16, first: u16) -> [u8; 32] {
    let mut e = [0u8; 32];
    e[0] = 0xB0;
    e[1..5].copy_from_slice(&[0x13, 0x98, 0x63, 0x10]);
    e[5] = typ;
    e[6..16].fill(b' ');
    e[6..6 + name.len()].copy_from_slice(name);
    e[16..18].copy_from_slice(&(len as u16).to_le_bytes());
    e[18..20].copy_from_slice(&p1.to_le_bytes());
    e[20..22].copy_from_slice(&p2.to_le_bytes());
    e[22..24].copy_from_slice(&p1.to_le_bytes());
    e[24..28].copy_from_slice(&len.to_le_bytes());
    e[28] = 0xFF;
    e[30..32].copy_from_slice(&first.to_le_bytes());
    e
}

fn put_entry(b: &mut [u8], sector: usize, slot: usize, e: &[u8; 32]) {
    let o = sector * SEC + slot * 32;
    b[o..o + 32].copy_from_slice(e);
}

/// Stores `data` in `blocks` and chains them: 0xC000 | next, the last
/// 0x8000 | bytes used in it.
fn put_data(b: &mut [u8], blocks: &[u16], data: &[u8]) {
    assert_eq!(blocks.len(), data.len().div_ceil(SEC));
    for (i, chunk) in data.chunks(SEC).enumerate() {
        let o = blocks[i] as usize * SEC;
        b[o..o + chunk.len()].copy_from_slice(chunk);
        let v = match blocks.get(i + 1) {
            Some(&n) => 0xC000 | n,
            None => 0x8000 | chunk.len() as u16,
        };
        fat_set(b, blocks[i] as usize, v);
    }
}

/// Directory `num` with its header in `sector`.
fn add_dir(b: &mut [u8], num: usize, parent: u8, name: &[u8], sector: usize) {
    let o = DIRLIST * SEC + 4 * num;
    b[o..o + 4].copy_from_slice(&[0x80, 0, sector as u8, 0x80 | (sector >> 8) as u8]);
    fat_set(b, sector, 0x8400);
    put_entry(b, sector, 0, &dir_header(parent, name));
}

fn pattern(len: usize, seed: u8) -> Vec<u8> {
    (0..len)
        .map(|i| (i as u32).wrapping_mul(31).wrapping_add(seed as u32 ^ (i as u32 >> 10)) as u8)
        .collect()
}

const ROOT_LOC: Loc = Loc { disk: 0, dir: 0 };

/// Root: a code file over 3 sectors (128, 200, 129), a 1-sector program.
fn sample() -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let mut b = blank(82, 2, 11, b"DiskName");
    let code = pattern(2 * SEC + 869, 1);
    put_data(&mut b, &[128, 200, 129], &code);
    put_entry(&mut b, ROOT, 1, &file_entry(3, b"readme_eng", code.len() as u32, 0x8000, 0x8000, 128));
    let prog = vec![0, 10, 2, 0, 0xEA, 0x0D];
    put_data(&mut b, &[130], &prog);
    let mut e = file_entry(0, b"autoexe", 6, 10, 6, 130);
    e[22..24].copy_from_slice(&0x5CCBu16.to_le_bytes());
    put_entry(&mut b, ROOT, 2, &e);
    finish(&mut b);
    (b, code, prog)
}

#[test]
fn parses_synthetic_mbd() {
    let (b, code, prog) = sample();
    assert_eq!(b.len(), 1_847_296);
    assert!(is_bsdos(&b));
    let m = Bsdos::parse(&b).unwrap();
    assert!(!m.is_hdd());
    assert_eq!(m.label(), name26_zero(b"DiskName"));
    let g = m.geometry(0).unwrap();
    assert_eq!((g.tracks, g.sides, g.sectors), (82, 2, 11));
    let es = m.list(ROOT_LOC).unwrap();
    assert_eq!(es.len(), 2);
    let e = &es[0];
    assert!(!e.is_dir && !e.deleted && !e.odd);
    assert_eq!((e.slot, e.flags, e.typ), (1, 0xB0, 3));
    assert_eq!(e.name, b"readme_eng");
    assert_eq!((e.length, e.header_len, e.param1, e.param2), (code.len() as u32, code.len() as u16, 0x8000, 0x8000));
    assert_eq!((e.addr, e.body_flag, e.first, e.time, e.date), (0x8000, 0xFF, 128, 0x9813, 0x1063));
    assert_eq!(m.read(ROOT_LOC, 0).unwrap(), code);
    let p = &es[1];
    assert_eq!((p.typ, p.param1, p.param2, p.addr, p.length), (0, 10, 6, 0x5CCB, 6));
    assert_eq!(p.name, b"autoexe   ");
    assert_eq!(m.read(ROOT_LOC, 1).unwrap(), prog);
    assert!(m.read(ROOT_LOC, 2).is_err());
    // 1804 sectors − 12 system − 4 data.
    assert_eq!(m.free_bytes(), ((1804 - 12 - 4) * SEC) as u64);
    assert_eq!(m.to_bytes(), b);
    assert_eq!(m.parent(ROOT_LOC), None);
    assert_eq!(m.dir_name(ROOT_LOC).unwrap(), name26(b"..noname.."));
}

fn name26_zero(s: &[u8]) -> [u8; 26] {
    let mut n = [0u8; 26];
    n[..s.len()].copy_from_slice(s);
    n
}

#[test]
fn blank_disk_has_no_files() {
    let b = blank(82, 2, 11, b"E");
    let m = Bsdos::parse(&b).unwrap();
    assert!(m.list(ROOT_LOC).unwrap().is_empty());
    assert_eq!(m.free_bytes(), ((1804 - 12) * SEC) as u64);
    let d = m.disks();
    assert_eq!(d.len(), 1);
    assert_eq!((d[0].offset, d[0].free_bytes), (0, ((1804 - 12) * SEC) as u64));
}

#[test]
fn subdirectories_nest_by_parent() {
    let (mut b, code, _) = sample();
    add_dir(&mut b, 1, 0, b"games", 300);
    add_dir(&mut b, 2, 1, b"arcade", 301);
    add_dir(&mut b, 3, 3, b"self", 302); // its own parent: shown in the root
    add_dir(&mut b, 4, 5, b"loop a", 303); // 4 → 5 → 4: shown in the root
    add_dir(&mut b, 5, 4, b"loop b", 304);
    add_dir(&mut b, 6, 9, b"orphan", 305); // parent 9 does not exist
    let data = pattern(100, 7);
    put_data(&mut b, &[400], &data);
    put_entry(&mut b, 301, 1, &file_entry(3, b"pac", 100, 0x6000, 0x8000, 400));
    finish(&mut b);
    let m = Bsdos::parse(&b).unwrap();
    let root = m.list(ROOT_LOC).unwrap();
    let dirs: Vec<(u16, Vec<u8>)> =
        root.iter().filter(|e| e.is_dir).map(|e| (e.dir, e.name.clone())).collect();
    assert_eq!(
        dirs,
        [
            (1, name26(b"games").to_vec()),
            (3, name26(b"self").to_vec()),
            (4, name26(b"loop a").to_vec()),
            (5, name26(b"loop b").to_vec()),
            (6, name26(b"orphan").to_vec()),
        ]
    );
    assert!(root[..5].iter().all(|e| e.is_dir), "folders first");
    assert_eq!(root[5..].len(), 2);
    assert_eq!(m.read(ROOT_LOC, 5).unwrap(), code);
    assert!(m.read(ROOT_LOC, 0).is_err(), "a folder is not read");
    let games = Loc { disk: 0, dir: 1 };
    let g = m.list(games).unwrap();
    assert_eq!(g.len(), 1);
    assert!(g[0].is_dir && g[0].dir == 2);
    let arcade = Loc { disk: 0, dir: 2 };
    assert_eq!(m.parent(arcade), Some(games));
    assert_eq!(m.parent(games), Some(ROOT_LOC));
    assert_eq!(m.parent(Loc { disk: 0, dir: 4 }), Some(ROOT_LOC));
    let a = m.list(arcade).unwrap();
    assert_eq!((a.len(), a[0].name.as_slice()), (1, &b"pac       "[..]));
    assert_eq!(m.read(arcade, 0).unwrap(), data);
    assert!(m.list(Loc { disk: 0, dir: 7 }).is_err(), "no such directory");
    assert!(m.list(Loc { disk: 1, dir: 0 }).is_err(), "no such disk");
}

#[test]
fn directory_over_two_sectors() {
    let (mut b, _, _) = sample();
    // Root continues in sector 12: slots 32.. hold one more file.
    fat_set(&mut b, ROOT, 0xC000 | 12);
    fat_set(&mut b, 12, 0x8400);
    let data = pattern(10, 3);
    put_data(&mut b, &[500], &data);
    put_entry(&mut b, 12, 0, &file_entry(3, b"far", 10, 0, 0, 500));
    finish(&mut b);
    let m = Bsdos::parse(&b).unwrap();
    let es = m.list(ROOT_LOC).unwrap();
    assert_eq!(es.len(), 3);
    assert_eq!(es[2].slot, 32);
    assert_eq!(m.read(ROOT_LOC, 2).unwrap(), data);
}

#[test]
fn deleted_and_odd_entries() {
    let (mut b, _, _) = sample();
    let mut e = file_entry(3, b"gone", 10, 0, 0, 600);
    e[0] = 0x30;
    put_entry(&mut b, ROOT, 3, &e);
    let mut e = file_entry(3, b"weird", 10, 0, 0, 601);
    e[0] = 0x80; // no header, no body
    put_entry(&mut b, ROOT, 4, &e);
    finish(&mut b);
    let m = Bsdos::parse(&b).unwrap();
    let es = m.list(ROOT_LOC).unwrap();
    assert_eq!(es.len(), 4);
    assert!(es[2].deleted && !es[2].odd);
    assert!(es[3].odd && !es[3].deleted);
    assert!(m.read(ROOT_LOC, 2).is_err());
    assert!(m.read(ROOT_LOC, 3).is_err());
}

#[test]
fn empty_and_headerless_files() {
    let (mut b, _, _) = sample();
    put_entry(&mut b, ROOT, 3, &file_entry(3, b"empty", 0, 0, 0, 0));
    let data = pattern(50, 9);
    put_data(&mut b, &[700], &data);
    let mut e = file_entry(0, b"", 50, 0, 0, 700);
    e[0] = 0x90; // body only
    e[5..22].fill(0);
    put_entry(&mut b, ROOT, 4, &e);
    finish(&mut b);
    let m = Bsdos::parse(&b).unwrap();
    let es = m.list(ROOT_LOC).unwrap();
    assert_eq!(m.read(ROOT_LOC, 2).unwrap(), Vec::<u8>::new());
    assert!(!es[3].has_header && es[3].has_body);
    assert_eq!(m.read(ROOT_LOC, 3).unwrap(), data);
}

#[test]
fn bad_first_fat_copy_uses_second() {
    let (mut b, code, _) = sample();
    // Damage FAT 1 (bad checksum): the chain of readme_eng breaks there.
    fat_set(&mut b, 128, 0x8001);
    let m = Bsdos::parse(&b).unwrap();
    assert_eq!(m.read(ROOT_LOC, 0).unwrap(), code);
}

#[test]
fn not_bsdos() {
    assert!(!is_bsdos(&[]));
    assert!(!is_bsdos(&[0u8; 1_847_296]));
    let (b, _, _) = sample();
    let mut x = b.clone();
    x[2] = 0x81;
    assert!(!is_bsdos(&x), "signature");
    let mut x = b.clone();
    w(&mut x, 0x04, 80);
    assert!(!is_bsdos(&x), "size differs from the geometry");
    let mut x = b.clone();
    w(&mut x, 0x10, 0x0E00);
    assert!(!is_bsdos(&x), "FAT length differs from its sectors");
    let mut x = b.clone();
    w(&mut x, 0x0C, 5000);
    assert!(!is_bsdos(&x), "directory list outside the disk");
    assert!(Bsdos::parse(&b[..1000]).is_err());
    assert!(Bsdos::parse(&b[..b.len() - 1]).is_err());
}

#[test]
fn corrupt_chains_are_errors() {
    let (b, _, _) = sample();
    let cases: [(usize, u16, &str); 5] = [
        (200, 0xC000 | 128, "loop"),
        (200, 0xC000 | 1900, "outside the disk"),
        (200, 0xC000 | 900, "into a free sector"),
        (129, 0x8000 | 870, "length differs"),
        (129, 0x8000, "zero bytes in the last sector"),
    ];
    for (n, v, what) in cases {
        let mut x = b.clone();
        fat_set(&mut x, n, v);
        finish(&mut x);
        let m = Bsdos::parse(&x).unwrap();
        assert!(m.read(ROOT_LOC, 0).is_err(), "{what}");
        assert!(m.read(ROOT_LOC, 1).is_ok(), "{what}: others still read");
    }
    let mut x = b.clone();
    put_entry(&mut x, ROOT, 1, &file_entry(3, b"big", 0x7FFF_FFFF, 0, 0, 128));
    finish(&mut x);
    assert!(Bsdos::parse(&x).unwrap().read(ROOT_LOC, 0).is_err());
}

#[test]
fn corrupt_directories_are_errors() {
    let (b, _, _) = sample();
    // Root chain loops on itself: a floppy without a root is an error; on
    // a hard disk only that disk's listing fails.
    let mut x = b.clone();
    fat_set(&mut x, ROOT, 0xC000 | ROOT as u16);
    finish(&mut x);
    assert!(Bsdos::parse(&x).is_err());
    let h = hdd(&[x, b.clone()]);
    let m = Bsdos::parse(&h).unwrap();
    assert!(m.list(ROOT_LOC).is_err());
    assert_eq!(m.list(Loc { disk: 1, dir: 0 }).unwrap().len(), 2);
    // A directory whose sector is outside the disk: the others still list.
    let mut x = b.clone();
    add_dir(&mut x, 1, 0, b"bad", 300);
    let o = DIRLIST * SEC + 4;
    x[o + 2..o + 4].copy_from_slice(&(0x8000u16 | 1900).to_le_bytes());
    finish(&mut x);
    let m = Bsdos::parse(&x).unwrap();
    let root = m.list(ROOT_LOC).unwrap();
    assert!(root.iter().any(|e| e.is_dir && e.dir == 1));
    assert!(m.list(Loc { disk: 0, dir: 1 }).is_err());
    // Directory list chain loops.
    let mut x = b.clone();
    fat_set(&mut x, DIRLIST, 0xC000 | DIRLIST as u16);
    finish(&mut x);
    assert!(Bsdos::parse(&x).is_err());
}

/// Hard-disk image: 2 MiB slots, each a disk padded with 0xFF.
fn hdd(disks: &[Vec<u8>]) -> Vec<u8> {
    let mut h = Vec::new();
    for d in disks {
        let mut s = d.clone();
        s.resize(SLOT, 0xFF);
        h.extend_from_slice(&s);
    }
    h
}

#[test]
fn hard_disk_image_holds_disks() {
    let (a, _, _) = sample();
    let mut c = blank(82, 2, 11, b"Second");
    let data = pattern(3000, 5);
    put_data(&mut c, &[128, 129, 130], &data);
    put_entry(&mut c, ROOT, 1, &file_entry(3, b"x", 3000, 0, 0, 128));
    finish(&mut c);
    let h = hdd(&[a, vec![0xFF; SEC], c]);
    assert!(is_bsdos(&h));
    let m = Bsdos::parse(&h).unwrap();
    assert!(m.is_hdd());
    let d = m.disks();
    assert_eq!(d.iter().map(|d| (d.index, d.offset)).collect::<Vec<_>>(), [(0, 0), (2, 2 * SLOT as u64)]);
    assert_eq!(d[1].label, name26_zero(b"Second"));
    let loc = Loc { disk: 2, dir: 0 };
    assert_eq!(m.list(loc).unwrap().len(), 1);
    assert_eq!(m.read(loc, 0).unwrap(), data);
    assert!(m.list(Loc { disk: 1, dir: 0 }).is_err(), "unformatted slot");
    assert_eq!(m.free_bytes(), d[0].free_bytes + d[1].free_bytes);
    // No formatted slot: not BS-DOS.
    assert!(!is_bsdos(&vec![0xFFu8; 2 * SLOT]));
}

/// xorshift; no new dependencies.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

fn read_all(b: &[u8]) {
    let _ = is_bsdos(b);
    if let Ok(m) = Bsdos::parse(b) {
        let _ = m.label();
        let _ = m.free_bytes();
        for d in m.disks() {
            for dir in 0..300u16 {
                let loc = Loc { disk: d.index, dir };
                let _ = m.parent(loc);
                let _ = m.dir_name(loc);
                if let Ok(es) = m.list(loc) {
                    for i in 0..es.len() + 1 {
                        let _ = m.read(loc, i);
                    }
                }
            }
        }
    }
}

#[test]
fn fuzz_never_panics() {
    let mut r = Rng(0x9E37_79B9_7F4A_7C15);
    for len in [0usize, 1, 63, 64, 1024, 12 * 1024, 1_847_296] {
        let b: Vec<u8> = (0..len).map(|_| r.next() as u8).collect();
        read_all(&b);
    }
    let (mut good, _, _) = sample();
    add_dir(&mut good, 1, 0, b"d", 300);
    add_dir(&mut good, 2, 1, b"e", 301);
    finish(&mut good);
    for round in 0..300 {
        let mut b = good.clone();
        let hits = 1 + (r.next() % 64) as usize;
        for _ in 0..hits {
            // Mostly the boot, FATs, directory list and root (sectors 0–11).
            let i = match round % 4 {
                0 => (r.next() as usize) % b.len(),
                1 => 300 * SEC + (r.next() as usize) % (2 * SEC),
                _ => (r.next() as usize) % (12 * SEC),
            };
            b[i] = r.next() as u8;
        }
        read_all(&b);
        let cut = (r.next() as usize) % b.len();
        read_all(&b[..cut]);
    }
    // Random FAT and directories behind a valid boot sector.
    for _ in 0..50 {
        let mut b = blank(82, 2, 11, b"F");
        for x in &mut b[SEC..12 * SEC] {
            *x = r.next() as u8;
        }
        read_all(&b);
        b[FAT1..FAT1 + 4096].fill(0xC0);
        read_all(&b);
    }
}

fn sample_copy(name: &str) -> Option<(tempfile::TempDir, Vec<u8>)> {
    let src = std::path::Path::new(r"C:\zxdev\tools\emuls\Unreal\soft").join(name);
    if !src.exists() {
        eprintln!("sample {name} not found, skipped");
        return None;
    }
    let dir = tempfile::tempdir().unwrap();
    let copy = dir.path().join(name);
    std::fs::copy(&src, &copy).unwrap();
    let b = std::fs::read(&copy).unwrap();
    Some((dir, b))
}

/// The user's floppy (read-only copy): both readme files read at their
/// directory length and are RTF text.
#[test]
#[ignore]
fn sample_docs_mbd() {
    let Some((_dir, b)) = sample_copy("docs.mbd") else { return };
    assert_eq!(b.len(), 1_847_296);
    assert!(is_bsdos(&b));
    let m = Bsdos::parse(&b).unwrap();
    assert_eq!(m.label(), name26_zero(b"DiskName"));
    assert_eq!(m.dir_name(ROOT_LOC).unwrap(), name26(b"..noname.."));
    let es = m.list(ROOT_LOC).unwrap();
    let got: Vec<(Vec<u8>, u8, u32, u16, u16, u16)> =
        es.iter().map(|e| (e.name.clone(), e.typ, e.length, e.param1, e.param2, e.first)).collect();
    assert_eq!(
        got,
        [
            (b"readme_eng".to_vec(), 3, 4965, 0x8000, 0x8000, 128),
            (b"readme_rus".to_vec(), 3, 8450, 0x8000, 0x8000, 133),
        ]
    );
    for (i, e) in es.iter().enumerate() {
        assert!(!e.is_dir && !e.deleted && !e.odd);
        let d = m.read(ROOT_LOC, i).unwrap();
        assert_eq!(d.len(), e.length as usize);
        assert!(d.starts_with(b"{\\rtf1"), "{i}");
        // readme_eng ends with one NUL (saved with it).
        let text = d.strip_suffix(&[0]).unwrap_or(&d);
        assert!(text.ends_with(b"}\r\n"), "{i}");
        assert!(text.iter().all(|&c| c == b'\r' || c == b'\n' || c == b'\t' || (0x20..0x7F).contains(&c) || c >= 0x80));
    }
    // 1804 − 12 system − 5 − 9 data sectors.
    assert_eq!(m.free_bytes(), ((1804 - 12 - 14) * SEC) as u64);
}

/// The user's hard-disk image (read-only copy): ten 2 MiB disks, each with
/// Masterboot, BSdos308, autosys and autoexe.
#[test]
#[ignore]
fn sample_formatted_hdd_mbh() {
    let Some((_dir, b)) = sample_copy("formatted_hdd.mbh") else { return };
    assert_eq!(b.len(), 10 * SLOT);
    assert!(is_bsdos(&b));
    let m = Bsdos::parse(&b).unwrap();
    assert!(m.is_hdd());
    let d = m.disks();
    assert_eq!(d.len(), 10);
    for disk in &d {
        assert_eq!(disk.label, name26_zero(b"Template inMBD plugin 0.60"));
        let loc = Loc { disk: disk.index, dir: 0 };
        assert_eq!(m.dir_name(loc).unwrap(), name26(b"pure boot"));
        let es = m.list(loc).unwrap();
        let got: Vec<(&[u8], u8, u32, u16, u16)> =
            es.iter().map(|e| (e.name.as_slice(), e.typ, e.length, e.param1, e.param2)).collect();
        assert_eq!(
            got,
            [
                (&b"Masterboot"[..], 3, 0x0800, 0x6400, 0x2020),
                (b"BSdos308  ", 3, 0x5B9A, 0x8000, 0x8888),
                (b"autosys   ", 3, 0x01FF, 0x5E88, 0x8888),
                (b"autoexe   ", 0, 6, 10, 6),
            ]
        );
        for (i, e) in es.iter().enumerate() {
            assert_eq!(m.read(loc, i).unwrap().len(), e.length as usize, "{i}");
        }
        assert_eq!(m.read(loc, 3).unwrap(), [0, 10, 2, 0, 0x5E, 0x0D]);
        // 1804 − 12 system − 2 − 23 − 1 − 1 data sectors.
        assert_eq!(disk.free_bytes, ((1804 - 12 - 27) * SEC) as u64);
    }
}

// ---------------------------------------------------------------- writes

fn bf(typ: u8, name: &[u8], p1: u16, p2: u16, data: Vec<u8>) -> BsdosFile {
    BsdosFile { typ, name: name.to_vec(), param1: p1, param2: p2, has_header: true, data }
}

fn fat_get(b: &[u8], n: usize) -> u16 {
    u16::from_le_bytes([b[FAT1 + 2 * n], b[FAT1 + 2 * n + 1]])
}

/// Both FAT copies equal and the checksum holds.
fn assert_fat_ok(b: &[u8]) {
    assert_eq!(b[FAT1..FAT1 + 4096], b[FAT2..FAT2 + 4096], "FAT copies differ");
    let sum = b[FAT1 + 2..FAT1 + 4096].iter().fold(0u8, |a, &x| a.wrapping_add(x));
    assert_eq!(b[FAT1 + 1], sum, "FAT checksum");
}

fn raw(b: &[u8], sector: usize, slot: usize) -> &[u8] {
    &b[sector * SEC + slot * 32..sector * SEC + slot * 32 + 32]
}

fn is_exists<T: std::fmt::Debug>(r: zxsn_core::Result<T>) -> bool {
    matches!(r, Err(Error::Format(ref s)) if s.contains("exists"))
}

#[test]
fn blank_mbd_like_docs() {
    let m = Bsdos::blank(b"New disk").unwrap();
    let b = m.to_bytes();
    assert_eq!(b.len(), 1_847_296);
    assert!(is_bsdos(&b));
    let r = blank(82, 2, 11, b"New disk");
    assert_eq!(b[..0x40], r[..0x40], "boot fields");
    assert!(b[0x40..0x60].iter().any(|&x| x != 0), "disk identity");
    assert!(b[0x60..SEC].iter().all(|&x| x == 0));
    assert!(b[SEC..2 * SEC].iter().all(|&x| x == 0));
    assert_eq!(b[FAT1..DIRLIST * SEC], r[FAT1..DIRLIST * SEC], "FAT copies");
    assert_fat_ok(&b);
    assert_eq!(b[DIRLIST * SEC..ROOT * SEC], r[DIRLIST * SEC..ROOT * SEC], "directory list");
    assert_eq!(b[ROOT * SEC], 0x80);
    assert_eq!(b[ROOT * SEC + 5..ROOT * SEC + 32], r[ROOT * SEC + 5..ROOT * SEC + 32], "root header");
    assert!(b[ROOT * SEC + 32..].iter().all(|&x| x == 0));
    let m = Bsdos::parse(&b).unwrap();
    assert!(m.list(ROOT_LOC).unwrap().is_empty());
    assert_eq!(m.free_bytes(), ((1804 - 12) * SEC) as u64);
    assert_eq!(m.label(), name26_zero(b"New disk"));
    assert_eq!(m.dir_name(ROOT_LOC).unwrap(), name26(b"..noname.."));
    let m = Bsdos::blank(b"A very long disk name that goes on\x01").unwrap();
    assert_eq!(&m.label(), b"A very long disk name that");
    assert_eq!(Bsdos::blank(b"a\x01\xFF  ").unwrap().label(), name26_zero(b"a__"));
}

#[test]
fn save_read_roundtrip() {
    let mut m = Bsdos::blank(b"W").unwrap();
    let code = pattern(2 * SEC + 5, 3);
    m.save(ROOT_LOC, &bf(3, b"code", 0x8000, 0x8000, code.clone())).unwrap();
    let prog = vec![0, 10, 2, 0, 0xEA, 0x0D];
    m.save(ROOT_LOC, &bf(0, b"run", 10, 6, prog.clone())).unwrap();
    m.save(ROOT_LOC, &bf(3, b"full", 0, 0, pattern(SEC, 4))).unwrap();
    m.save(ROOT_LOC, &bf(3, b"empty", 0, 0, vec![])).unwrap();
    let mut hl = bf(0, b"", 0, 0, pattern(10, 5));
    hl.has_header = false;
    m.save(ROOT_LOC, &hl).unwrap();
    let b = m.to_bytes();
    assert_fat_ok(&b);
    let m = Bsdos::parse(&b).unwrap();
    let es = m.list(ROOT_LOC).unwrap();
    assert_eq!(es.len(), 5);
    let e = &es[0];
    assert_eq!((e.slot, e.flags, e.typ, e.name.as_slice()), (1, 0xB0, 3, &b"code      "[..]));
    assert_eq!(
        (e.length, e.header_len, e.param1, e.param2, e.addr, e.body_flag, e.attr, e.first),
        (2053, 2053, 0x8000, 0x8000, 0x8000, 0xFF, 0, 128)
    );
    assert_ne!(e.date, 0);
    assert_eq!(m.read(ROOT_LOC, 0).unwrap(), code);
    assert_eq!([fat_get(&b, 128), fat_get(&b, 129), fat_get(&b, 130)], [0xC000 | 129, 0xC000 | 130, 0x8005]);
    assert!(b[130 * SEC + 5..131 * SEC].iter().all(|&x| x == 0), "slack zeroed");
    let p = &es[1];
    assert_eq!((p.typ, p.param1, p.param2, p.addr, p.first, p.length), (0, 10, 6, 0x5CCB, 131, 6));
    assert_eq!(m.read(ROOT_LOC, 1).unwrap(), prog);
    assert_eq!(m.read(ROOT_LOC, 2).unwrap(), pattern(SEC, 4));
    assert_eq!(fat_get(&b, 132), 0x8400);
    let z = &es[3];
    assert_eq!((z.flags, z.length, z.has_header, z.has_body), (0xA0, 0, true, false));
    assert!(m.read(ROOT_LOC, 3).unwrap().is_empty());
    let h = &es[4];
    assert_eq!((h.flags, h.has_header, h.has_body, h.first), (0x90, false, true, 133));
    assert!(raw(&b, ROOT, 5)[5..24].iter().all(|&x| x == 0));
    assert_eq!(m.read(ROOT_LOC, 4).unwrap(), pattern(10, 5));
    assert_eq!(m.free_bytes(), ((1804 - 12 - 6) * SEC) as u64);
}

#[test]
fn delete_erases_and_slot_is_reused() {
    let (b, _, prog) = sample();
    let mut m = Bsdos::parse(&b).unwrap();
    let free0 = m.free_bytes();
    m.delete(ROOT_LOC, &[0]).unwrap();
    let out = m.to_bytes();
    assert_fat_ok(&out);
    // Bit 7 of the entry and bit 15 of the FAT words cleared, the rest kept
    // (BS-DOS can unerase).
    assert_eq!(raw(&out, ROOT, 1)[0], 0x30);
    assert_eq!(raw(&out, ROOT, 1)[1..], raw(&b, ROOT, 1)[1..]);
    assert_eq!([fat_get(&out, 128), fat_get(&out, 200), fat_get(&out, 129)], [0x4000 | 200, 0x4000 | 129, 869]);
    assert_eq!(m.free_bytes(), free0 + 3 * SEC as u64);
    let es = m.list(ROOT_LOC).unwrap();
    assert!(es[0].deleted);
    assert_eq!(m.read(ROOT_LOC, 1).unwrap(), prog);
    m.delete(ROOT_LOC, &[0]).unwrap();
    assert_eq!(m.to_bytes(), out, "deleting a deleted entry changes nothing");
    let data = pattern(1500, 8);
    m.save(ROOT_LOC, &bf(3, b"new", 0, 0, data.clone())).unwrap();
    let es = m.list(ROOT_LOC).unwrap();
    assert_eq!((es[0].slot, es[0].deleted, es[0].first), (1, false, 128));
    assert_eq!(es[0].name, b"new       ");
    assert_eq!(m.read(ROOT_LOC, 0).unwrap(), data);
    assert!(m.delete(ROOT_LOC, &[9]).is_err());
}

#[test]
fn disk_full_leaves_image_unchanged() {
    let (b, _, _) = sample();
    let mut m = Bsdos::parse(&b).unwrap();
    let free = m.free_bytes() as usize;
    let big = bf(3, b"big", 0, 0, vec![7; free + 1]);
    assert!(matches!(m.check_room(ROOT_LOC, &[&big]), Err(Error::DiskFull)));
    assert!(matches!(m.save(ROOT_LOC, &big), Err(Error::DiskFull)));
    assert_eq!(m.to_bytes(), b);
    let fits = bf(3, b"fits", 0, 0, vec![7; free]);
    m.check_room(ROOT_LOC, &[&fits]).unwrap();
    m.save(ROOT_LOC, &fits).unwrap();
    assert_eq!(m.free_bytes(), 0);
    let before = m.to_bytes();
    assert!(matches!(m.save(ROOT_LOC, &bf(3, b"one", 0, 0, vec![1])), Err(Error::DiskFull)));
    assert_eq!(m.to_bytes(), before);
    m.save(ROOT_LOC, &bf(3, b"nothing", 0, 0, vec![])).unwrap();
    let es = m.list(ROOT_LOC).unwrap();
    assert_eq!(m.read(ROOT_LOC, 2).unwrap().len(), free);
    assert_eq!(es[3].length, 0);
    // Full directory sector and no sector to grow it: disk full too.
    for i in 0..27 {
        m.save(ROOT_LOC, &bf(3, format!("e{i}").as_bytes(), 0, 0, vec![])).unwrap();
    }
    assert_eq!(m.list(ROOT_LOC).unwrap().len(), 31);
    let before = m.to_bytes();
    assert!(matches!(m.save(ROOT_LOC, &bf(3, b"more", 0, 0, vec![])), Err(Error::DiskFull)));
    assert_eq!(m.to_bytes(), before);
}

#[test]
fn directory_grows_past_31_files() {
    let mut m = Bsdos::blank(b"G").unwrap();
    let files: Vec<BsdosFile> = (0..40).map(|i| bf(3, format!("f{i}").as_bytes(), 0, 0, vec![i as u8; 10])).collect();
    m.check_room(ROOT_LOC, &files.iter().collect::<Vec<_>>()).unwrap();
    for f in &files {
        m.save(ROOT_LOC, f).unwrap();
    }
    let b = m.to_bytes();
    assert_eq!((fat_get(&b, ROOT), fat_get(&b, 12)), (0xC000 | 12, 0x8400));
    let es = m.list(ROOT_LOC).unwrap();
    assert_eq!(es.len(), 40);
    assert_eq!((es[30].slot, es[31].slot), (31, 32));
    assert_eq!(es[31].name, b"f31       ");
    assert_eq!(raw(&b, 12, 0)[6..9], *b"f31");
    for (i, _) in es.iter().enumerate() {
        assert_eq!(m.read(ROOT_LOC, i).unwrap(), vec![i as u8; 10]);
    }
    assert_eq!(es[0].first, 128);
}

#[test]
fn file_exists_checks_type_and_name() {
    let mut m = Bsdos::blank(b"E").unwrap();
    m.save(ROOT_LOC, &bf(3, b"x", 0, 0, vec![1])).unwrap();
    let before = m.to_bytes();
    assert!(is_exists(m.save(ROOT_LOC, &bf(3, b"x", 0, 0, vec![2]))));
    assert!(is_exists(m.save(ROOT_LOC, &bf(3, b"x   ", 0, 0, vec![2]))));
    assert_eq!(m.to_bytes(), before);
    m.save(ROOT_LOC, &bf(0, b"x", 0, 0, vec![2])).unwrap();
    m.save(ROOT_LOC, &bf(3, b"X", 0, 0, vec![2])).unwrap();
    let mut hl = bf(3, b"", 0, 0, vec![3]);
    hl.has_header = false;
    m.save(ROOT_LOC, &hl).unwrap();
    m.save(ROOT_LOC, &hl).unwrap();
    assert!(m.save(ROOT_LOC, &bf(4, b"bad", 0, 0, vec![])).is_err(), "tape types 0-3");
    assert_eq!(m.list(ROOT_LOC).unwrap().len(), 5);
}

#[test]
fn names_are_sanitized() {
    assert_eq!(sanitize_name(b"averyverylongname"), *b"averyveryl");
    assert_eq!(sanitize_name(b"a\x01b\xFF"), *b"a_b_      ");
    assert_eq!(sanitize_name(b"abc   \0"), *b"abc       ");
    assert_eq!(sanitize_name(b""), *b"_         ");
    assert_eq!(sanitize_dir_name(b"games"), name26(b"games"));
    assert_eq!(sanitize_dir_name(b""), name26(b"_"));
    assert_eq!(&sanitize_dir_name(b"abcdefghijklmnopqrstuvwxyz0123"), b"abcdefghijklmnopqrstuvwxyz");
}

#[test]
fn rename_params_label_persist() {
    let (b, code, prog) = sample();
    let mut m = Bsdos::parse(&b).unwrap();
    m.rename(ROOT_LOC, 0, b"renamed").unwrap();
    m.set_params(ROOT_LOC, 0, 3, 0x6000, 0x1234).unwrap();
    m.set_label(0, b"Label 2").unwrap();
    let out = m.to_bytes();
    let m2 = Bsdos::parse(&out).unwrap();
    let es = m2.list(ROOT_LOC).unwrap();
    assert_eq!(es[0].name, b"renamed   ");
    assert_eq!((es[0].typ, es[0].param1, es[0].param2, es[0].length), (3, 0x6000, 0x1234, code.len() as u32));
    assert_eq!(m2.read(ROOT_LOC, 0).unwrap(), code);
    assert_eq!(m2.label(), name26_zero(b"Label 2"));
    // Only the fields asked for change.
    assert_eq!(raw(&out, ROOT, 1)[..5], raw(&b, ROOT, 1)[..5]);
    assert_eq!(raw(&out, ROOT, 1)[22..], raw(&b, ROOT, 1)[22..]);
    assert_eq!(raw(&out, ROOT, 2), raw(&b, ROOT, 2));
    // autoexe (program) may take the name; as code it clashes.
    m.rename(ROOT_LOC, 1, b"renamed").unwrap();
    let before = m.to_bytes();
    assert!(is_exists(m.set_params(ROOT_LOC, 1, 3, 0, 0)));
    assert!(m.set_params(ROOT_LOC, 1, 9, 0, 0).is_err());
    assert!(m.set_label(1, b"x").is_err(), "no such disk");
    assert!(m.rename(ROOT_LOC, 7, b"x").is_err());
    assert_eq!(m.to_bytes(), before);
    assert_eq!(m.read(ROOT_LOC, 1).unwrap(), prog);
}

#[test]
fn mkdir_nests_and_holds_files() {
    let (b, _, _) = sample();
    let mut m = Bsdos::parse(&b).unwrap();
    let games = m.mkdir(ROOT_LOC, b"games").unwrap();
    assert_eq!(games, Loc { disk: 0, dir: 1 });
    let arcade = m.mkdir(games, b"arcade").unwrap();
    assert_eq!(arcade, Loc { disk: 0, dir: 2 });
    let data = pattern(3000, 2);
    m.save(arcade, &bf(3, b"pac", 0x6000, 0x8000, data.clone())).unwrap();
    let before = m.to_bytes();
    assert!(is_exists(m.mkdir(ROOT_LOC, b"games")));
    assert_eq!(m.to_bytes(), before);
    m.mkdir(arcade, b"games").unwrap();
    let out = m.to_bytes();
    assert_fat_ok(&out);
    let m = Bsdos::parse(&out).unwrap();
    let root = m.list(ROOT_LOC).unwrap();
    assert!(root[0].is_dir && root[0].dir == 1);
    assert_eq!(root[0].name, name26(b"games"));
    assert_eq!(root.len(), 3);
    let g = m.list(games).unwrap();
    assert_eq!((g.len(), g[0].dir), (1, 2));
    assert_eq!(m.parent(arcade), Some(games));
    assert_eq!(m.dir_name(arcade).unwrap(), name26(b"arcade"));
    let a = m.list(arcade).unwrap();
    assert_eq!(a.len(), 2);
    assert!(a[0].is_dir && a[0].dir == 3);
    assert_eq!(m.read(arcade, 1).unwrap(), data);
    assert_eq!(a[1].first, 131, "data from 128 up");
    // Directory list: 0x80, byte 1 as the root's, first sector | 0x8000.
    assert_eq!(out[DIRLIST * SEC + 4..DIRLIST * SEC + 8], [0x80, 0x06, 12, 0x80]);
    assert_eq!(out[DIRLIST * SEC + 8..DIRLIST * SEC + 12], [0x80, 0x06, 13, 0x80]);
    assert_eq!((fat_get(&out, 12), fat_get(&out, 13)), (0x8400, 0x8400));
    assert_eq!((raw(&out, 12, 0)[0], raw(&out, 12, 0)[5]), (0x80, 0));
    assert_eq!(raw(&out, 13, 0)[5], 1, "parent of arcade");
    assert_eq!(raw(&out, 13, 0)[6..], name26(b"arcade"));
    assert!(out[12 * SEC + 32..13 * SEC].iter().all(|&x| x == 0));
}

#[test]
fn rename_directory() {
    let mut m = Bsdos::blank(b"R").unwrap();
    let a = m.mkdir(ROOT_LOC, b"one").unwrap();
    m.mkdir(ROOT_LOC, b"two").unwrap();
    m.rename(ROOT_LOC, 0, b"Games 2").unwrap();
    assert_eq!(m.dir_name(a).unwrap(), name26(b"Games 2"));
    let before = m.to_bytes();
    assert!(is_exists(m.rename(ROOT_LOC, 1, b"Games 2")));
    assert!(m.set_params(ROOT_LOC, 0, 3, 0, 0).is_err(), "a folder has no parameters");
    assert_eq!(m.to_bytes(), before);
}

#[test]
fn mkdir_until_the_list_is_full() {
    let mut m = Bsdos::blank(b"D").unwrap();
    for i in 1..=255u16 {
        assert_eq!(m.mkdir(ROOT_LOC, format!("d{i}").as_bytes()).unwrap().dir, i);
    }
    let before = m.to_bytes();
    assert!(matches!(m.mkdir(ROOT_LOC, b"one more"), Err(Error::DirFull)));
    assert_eq!(m.to_bytes(), before);
    assert_eq!(m.list(ROOT_LOC).unwrap().len(), 255);
    m.delete(ROOT_LOC, &[9]).unwrap();
    assert_eq!(m.mkdir(ROOT_LOC, b"again").unwrap().dir, 10, "number reused");
}

#[test]
fn delete_directory_with_contents() {
    let (b, code, prog) = sample();
    let mut m = Bsdos::parse(&b).unwrap();
    let free0 = m.free_bytes();
    let games = m.mkdir(ROOT_LOC, b"games").unwrap();
    let arcade = m.mkdir(games, b"arcade").unwrap();
    m.save(games, &bf(3, b"g", 0, 0, pattern(2000, 1))).unwrap();
    m.save(arcade, &bf(3, b"a", 0, 0, pattern(5000, 2))).unwrap();
    let other = m.mkdir(ROOT_LOC, b"other").unwrap();
    let keep = pattern(1200, 3);
    m.save(other, &bf(3, b"k", 0, 0, keep.clone())).unwrap();
    let free1 = m.free_bytes();
    m.delete(ROOT_LOC, &[0]).unwrap();
    let out = m.to_bytes();
    assert_fat_ok(&out);
    assert!(m.list(games).is_err() && m.list(arcade).is_err());
    let root = m.list(ROOT_LOC).unwrap();
    assert_eq!(root.len(), 3);
    assert_eq!(root[0].dir, other.dir);
    assert_eq!(m.read(other, 0).unwrap(), keep);
    assert_eq!(m.read(ROOT_LOC, 1).unwrap(), code);
    assert_eq!(m.read(ROOT_LOC, 2).unwrap(), prog);
    // games + arcade sectors, 2 + 5 data sectors.
    assert_eq!(m.free_bytes(), free1 + 9 * SEC as u64);
    assert_eq!(m.free_bytes(), free0 - 3 * SEC as u64);
    assert_eq!(out[DIRLIST * SEC + 4..DIRLIST * SEC + 8], [0x00, 0x06, 12, 0x80]);
    assert_eq!(out[DIRLIST * SEC + 8], 0x00);
    assert_eq!(raw(&out, 13, 1)[0] & 0x80, 0, "files inside marked deleted");
    assert_eq!(fat_get(&out, 12) & 0x8000, 0);
    // Number 1 is free again.
    assert_eq!(m.mkdir(ROOT_LOC, b"new").unwrap().dir, 1);
}

#[test]
fn delete_keeps_cross_linked_sectors() {
    let mut b = blank(82, 2, 11, b"X");
    // B: 140 -> 141. A: 150 -> 140 -> 141 (runs into B). C shares B's start.
    let bdata = pattern(1500, 1);
    put_data(&mut b, &[140, 141], &bdata);
    put_entry(&mut b, ROOT, 1, &file_entry(3, b"b", 1500, 0, 0, 140));
    fat_set(&mut b, 150, 0xC000 | 140);
    put_entry(&mut b, ROOT, 2, &file_entry(3, b"a", 1500 + 1024, 0, 0, 150));
    put_entry(&mut b, ROOT, 3, &file_entry(3, b"c", 1500, 0, 0, 140));
    finish(&mut b);
    let mut m = Bsdos::parse(&b).unwrap();
    m.delete(ROOT_LOC, &[1, 2]).unwrap();
    let out = m.to_bytes();
    assert_eq!(m.read(ROOT_LOC, 0).unwrap(), bdata, "B survives");
    assert_eq!(fat_get(&out, 150), 0x4000 | 140);
    assert_eq!((fat_get(&out, 140), fat_get(&out, 141)), (0xC000 | 141, 0x8000 | 476));
    m.delete(ROOT_LOC, &[0]).unwrap();
    let out = m.to_bytes();
    assert_eq!((fat_get(&out, 140), fat_get(&out, 141)), (0x4000 | 141, 476));
}

#[test]
fn save_never_reuses_sectors_others_point_to() {
    let mut b = blank(82, 2, 11, b"C");
    // A live file pointing to sector 128, which the FAT says is free, and a
    // folder whose sector 300 is free in the FAT (its listing fails).
    put_entry(&mut b, ROOT, 1, &file_entry(3, b"lost", 10, 0, 0, 128));
    add_dir(&mut b, 1, 0, b"broken", 300);
    fat_set(&mut b, 300, 0);
    finish(&mut b);
    let mut m = Bsdos::parse(&b).unwrap();
    assert_eq!(m.free_bytes(), ((1804 - 12 - 2) * SEC) as u64);
    m.save(ROOT_LOC, &bf(3, b"n", 0, 0, vec![1; 10])).unwrap();
    assert_eq!(m.list(ROOT_LOC).unwrap()[2].first, 129);
    let free = m.free_bytes() as usize;
    m.save(ROOT_LOC, &bf(3, b"all", 0, 0, vec![2; free])).unwrap();
    let out = m.to_bytes();
    assert_eq!((fat_get(&out, 128), fat_get(&out, 300)), (0, 0));
    assert_eq!(raw(&out, 300, 0), dir_header(0, b"broken"));
    assert!(out[300 * SEC + 32..301 * SEC].iter().all(|&x| x == 0));
}

#[test]
fn writes_on_corrupt_images() {
    let (b, code, _) = sample();
    // Broken folder: writes into it fail and change nothing.
    let mut x = b.clone();
    add_dir(&mut x, 1, 0, b"bad", 300);
    fat_set(&mut x, 300, 0xC000 | 300);
    finish(&mut x);
    let mut m = Bsdos::parse(&x).unwrap();
    let bad = Loc { disk: 0, dir: 1 };
    assert!(m.save(bad, &bf(3, b"x", 0, 0, vec![1])).is_err());
    assert!(m.mkdir(bad, b"x").is_err());
    assert!(m.delete(bad, &[0]).is_err());
    assert_eq!(m.to_bytes(), x);
    // Deleting the broken folder from the root erases only its first sector.
    m.delete(ROOT_LOC, &[0]).unwrap();
    assert_eq!(fat_get(&m.to_bytes(), 300), 0x4000 | 300);
    // Chains that loop or leave the disk: delete ends, the others stay.
    for v in [0xC000 | 128, 0xC000 | 1900, 0x0000] {
        let mut x = b.clone();
        fat_set(&mut x, 200, v);
        finish(&mut x);
        let mut m = Bsdos::parse(&x).unwrap();
        m.delete(ROOT_LOC, &[0]).unwrap();
        assert_fat_ok(&m.to_bytes());
        assert!(m.read(ROOT_LOC, 1).is_ok());
    }
    // FAT copy 1 bad: the write goes on from copy 2 and repairs both.
    let mut x = b.clone();
    fat_set(&mut x, 128, 0x8001);
    let mut m = Bsdos::parse(&x).unwrap();
    m.save(ROOT_LOC, &bf(3, b"n", 0, 0, vec![1; 10])).unwrap();
    let out = m.to_bytes();
    assert_fat_ok(&out);
    assert_eq!(fat_get(&out, 128), 0xC000 | 200);
    assert_eq!(m.read(ROOT_LOC, 0).unwrap(), code);
}

#[test]
fn hard_disk_writes_stay_in_their_disk() {
    let (a, _, _) = sample();
    let c = blank(82, 2, 11, b"Second");
    let h = hdd(&[a, vec![0xFF; SEC], c]);
    let mut m = Bsdos::parse(&h).unwrap();
    let loc = Loc { disk: 2, dir: 0 };
    let data = pattern(4000, 6);
    m.save(loc, &bf(3, b"x", 0, 0, data.clone())).unwrap();
    let d = m.mkdir(loc, b"sub").unwrap();
    assert_eq!(d, Loc { disk: 2, dir: 1 });
    m.save(d, &bf(3, b"y", 0, 0, vec![5; 10])).unwrap();
    m.set_label(2, b"Renamed").unwrap();
    assert!(m.save(Loc { disk: 1, dir: 0 }, &bf(3, b"x", 0, 0, vec![1])).is_err());
    let out = m.to_bytes();
    assert_eq!(out.len(), h.len());
    assert_eq!(out[..2 * SLOT], h[..2 * SLOT], "disks 0 and 1 untouched");
    assert_fat_ok(&out[2 * SLOT..]);
    assert!(out[2 * SLOT + 1804 * SEC..].iter().all(|&x| x == 0xFF), "slot padding");
    let m = Bsdos::parse(&out).unwrap();
    assert_eq!(m.read(loc, 1).unwrap(), data);
    assert_eq!(m.read(d, 0).unwrap(), vec![5; 10]);
    let disks = m.disks();
    assert_eq!(disks[1].label, name26_zero(b"Renamed"));
    assert_eq!(disks[0].label, name26_zero(b"DiskName"));
}

type Op = fn(&mut Bsdos) -> bool;

#[test]
fn fuzz_writes_never_panic_and_fail_cleanly() {
    let mut r = Rng(0x2545_F491_4F6C_DD1D);
    let (mut good, _, _) = sample();
    add_dir(&mut good, 1, 0, b"d", 300);
    add_dir(&mut good, 2, 1, b"e", 301);
    put_data(&mut good, &[400], &pattern(100, 1));
    put_entry(&mut good, 301, 1, &file_entry(3, b"in", 100, 0, 0, 400));
    finish(&mut good);
    let ops: [Op; 9] = [
        |m| m.save(ROOT_LOC, &bf(3, b"f", 0, 0, pattern(2500, 1))).is_ok(),
        |m| m.save(Loc { disk: 0, dir: 2 }, &bf(3, b"g", 0, 0, vec![1; 10])).is_ok(),
        |m| m.mkdir(ROOT_LOC, b"new").is_ok(),
        |m| m.mkdir(Loc { disk: 0, dir: 1 }, b"n2").is_ok(),
        |m| m.delete(ROOT_LOC, &[0, 1, 2]).is_ok(),
        |m| m.delete(Loc { disk: 0, dir: 1 }, &[0]).is_ok(),
        |m| m.rename(ROOT_LOC, 1, b"r").is_ok(),
        |m| m.set_params(ROOT_LOC, 2, 3, 1, 2).is_ok(),
        |m| m.set_label(0, b"L").is_ok(),
    ];
    for round in 0..120 {
        let mut b = good.clone();
        for _ in 0..1 + (r.next() % 32) as usize {
            let i = match round % 3 {
                0 => 300 * SEC + (r.next() as usize) % (2 * SEC),
                _ => SEC + (r.next() as usize) % (11 * SEC),
            };
            b[i] = r.next() as u8;
        }
        if round % 2 == 0 {
            finish(&mut b);
        }
        let Ok(mut m) = Bsdos::parse(&b) else { continue };
        for op in ops {
            let before = m.to_bytes();
            if !op(&mut m) {
                assert_eq!(m.to_bytes(), before, "round {round}: a failed write changed the image");
            }
            read_all(&m.to_bytes());
        }
    }
}

/// The user's floppy (temp copy): a folder, files in and out of it, a
/// delete; everything else on the disk keeps its bytes. A blank disk has
/// the same system area as the sample.
#[test]
#[ignore]
fn sample_docs_mbd_roundtrip() {
    let Some((dir, b)) = sample_copy("docs.mbd") else { return };
    let mut m = Bsdos::parse(&b).unwrap();
    let eng = m.read(ROOT_LOC, 0).unwrap();
    let free0 = m.free_bytes();
    let folder = m.mkdir(ROOT_LOC, b"zxsn test").unwrap();
    let inside = pattern(5000, 1);
    m.save(folder, &bf(3, b"inside", 0x8000, 0, inside.clone())).unwrap();
    let prog = vec![0, 10, 2, 0, 0xEA, 0x0D];
    m.save(ROOT_LOC, &bf(0, b"prog", 10, 6, prog.clone())).unwrap();
    let es = m.list(ROOT_LOC).unwrap();
    assert_eq!(es[2].name, b"readme_rus");
    m.delete(ROOT_LOC, &[2]).unwrap();
    let path = dir.path().join("out.mbd");
    std::fs::write(&path, m.to_bytes()).unwrap();
    let out = std::fs::read(&path).unwrap();
    assert_fat_ok(&out);
    let m = Bsdos::parse(&out).unwrap();
    assert_eq!(m.read(ROOT_LOC, 1).unwrap(), eng);
    assert_eq!(m.read(ROOT_LOC, 3).unwrap(), prog);
    assert_eq!(m.read(folder, 0).unwrap(), inside);
    assert_eq!(out[..SEC], b[..SEC], "boot");
    assert_eq!(out[128 * SEC..133 * SEC], b[128 * SEC..133 * SEC], "readme_eng sectors");
    assert_eq!(out[133 * SEC..142 * SEC], b[133 * SEC..142 * SEC], "erased readme_rus keeps its data");
    // folder (1) + inside (5) + prog (1) − readme_rus (9)
    assert_eq!(m.free_bytes(), free0 + 2 * SEC as u64);
    // Blank vs the sample's system area.
    let k = Bsdos::blank(b"DiskName").unwrap().to_bytes();
    assert_eq!(k[..0x40], b[..0x40]);
    assert_eq!(k[DIRLIST * SEC..ROOT * SEC], b[DIRLIST * SEC..ROOT * SEC]);
    assert_eq!(k[ROOT * SEC + 5..ROOT * SEC + 32], b[ROOT * SEC + 5..ROOT * SEC + 32]);
    assert_eq!(k[FAT1], b[FAT1], "FAT word 0 low byte");
    for n in (2..128).chain(1804..2048) {
        assert_eq!(fat_get(&k, n), fat_get(&b, n), "FAT word {n}");
    }
    assert!(k[ROOT * SEC + 32..].iter().all(|&x| x == 0));
}

/// The user's hard-disk image (temp copy): writes to one disk leave the
/// other nine byte for byte.
#[test]
#[ignore]
fn sample_formatted_hdd_mbh_write() {
    let Some((_dir, b)) = sample_copy("formatted_hdd.mbh") else { return };
    let mut m = Bsdos::parse(&b).unwrap();
    let loc = Loc { disk: 3, dir: 0 };
    let sub = m.mkdir(loc, b"games").unwrap();
    m.save(sub, &bf(3, b"x", 0x8000, 0, pattern(3000, 4))).unwrap();
    m.delete(loc, &[1 + 2]).unwrap();
    m.set_label(3, b"Disk 3").unwrap();
    let out = m.to_bytes();
    assert_eq!(out[..3 * SLOT], b[..3 * SLOT]);
    assert_eq!(out[4 * SLOT..], b[4 * SLOT..]);
    assert_fat_ok(&out[3 * SLOT..]);
    let m = Bsdos::parse(&out).unwrap();
    assert_eq!(m.read(sub, 0).unwrap(), pattern(3000, 4));
    assert!(m.list(loc).unwrap()[3].deleted, "autosys");
    assert_eq!(m.read(loc, 2).unwrap().len(), 0x5B9A);
    assert_eq!(m.disks()[3].label, name26_zero(b"Disk 3"));
}

#[test]
fn self_parent_directory_is_top_level() {
    // Dir 1 is its own parent (a top-level directory, as on the MBD plugin
    // templates), dir 2 has parent 0: both are listed with the root.
    let mut b = blank(80, 2, 11, b"x");
    add_dir(&mut b, 1, 1, b"top", 300);
    add_dir(&mut b, 2, 0, b"sub", 301);
    finish(&mut b);
    let m = Bsdos::parse(&b).unwrap();
    let root: Vec<u16> = m.list(ROOT_LOC).unwrap().iter().filter(|e| e.is_dir).map(|e| e.dir).collect();
    assert_eq!(root, [1, 2]);
    let one = Loc { disk: 0, dir: 1 };
    let two = Loc { disk: 0, dir: 2 };
    assert!(m.list(one).unwrap().is_empty(), "dir 1 holds nothing, not itself");
    assert!(m.list(two).unwrap().is_empty());
    assert_eq!(m.parent(one), Some(ROOT_LOC));
    assert_eq!(m.parent(two), Some(ROOT_LOC));
}

#[test]
fn huge_directory_list_with_parent_loops_parses_quickly() {
    // Directory list of 41 sectors (10496 numbers), every number in use;
    // odd ones point at a header with parent 2, even ones at parent 1, so
    // every parent walk loops 1 → 2 → 1 …
    let mut b = blank(80, 2, 11, b"x");
    let list: Vec<usize> = std::iter::once(DIRLIST).chain(12..52).collect();
    for (i, &s) in list.iter().enumerate() {
        let v = match list.get(i + 1) {
            Some(&n) => 0xC000 | n as u16,
            None => 0x8400,
        };
        fat_set(&mut b, s, v);
        for j in 0..SEC / 4 {
            let num = i * (SEC / 4) + j;
            let sector = if num == 0 { ROOT } else if num % 2 == 1 { 300 } else { 301 };
            let o = s * SEC + 4 * j;
            b[o..o + 4].copy_from_slice(&[0x80, 0, sector as u8, 0x80 | (sector >> 8) as u8]);
        }
    }
    fat_set(&mut b, 300, 0x8400);
    fat_set(&mut b, 301, 0x8400);
    put_entry(&mut b, 300, 0, &dir_header(2, b"odd"));
    put_entry(&mut b, 301, 0, &dir_header(1, b"even"));
    finish(&mut b);
    let t = std::time::Instant::now();
    let m = Bsdos::parse(&b).unwrap();
    let root = m.list(ROOT_LOC).unwrap();
    assert!(t.elapsed() < std::time::Duration::from_secs(2), "took {:?}", t.elapsed());
    // Only directory numbers 0–255 count; the loops go under the root.
    assert_eq!(root.iter().filter(|e| e.is_dir).count(), 255);
    assert!(m.list(Loc { disk: 0, dir: 256 }).is_err());
    assert_eq!(m.parent(Loc { disk: 0, dir: 7 }), Some(ROOT_LOC));
}
