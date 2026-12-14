//! MDOS (Didaktik 40/80) disk images: reading. Images are built here, byte
//! by byte, from the layout in "Rutiny ROM D40" (George K., Proxima 1993).

use zxsn_core::mdos::{is_mdos, Mdos};

const SEC: usize = 512;
const FAT_ENTRIES: usize = 1705;

/// Blank formatted disk: boot (geometry, label, "SDOS"), FAT with boot/FAT/
/// directory (0–13) and sectors past the disk marked 0xDDD, directory 0xE5.
fn blank(tracks: u8, sides: u8, spt: u8, label: &[u8]) -> Vec<u8> {
    let total = tracks as usize * sides as usize * spt as usize;
    let mut b = vec![0xE5u8; total * SEC];
    b[..6 * SEC].fill(0);
    let flags = if sides == 2 { 0x10 } else { 0 } | if tracks == 40 { 0x08 } else { 0 };
    b[177] = flags;
    b[178] = tracks;
    b[179] = spt;
    b[180] = 0;
    b[181] = flags;
    b[182] = tracks;
    b[183] = spt;
    b[192..192 + label.len()].copy_from_slice(label);
    b[202] = 0x46;
    b[203] = 0x47;
    b[204..208].copy_from_slice(b"SDOS");
    for n in (0..14).chain(total..FAT_ENTRIES) {
        fat_set(&mut b, n, 0xDDD);
    }
    b
}

/// 341 entries per FAT sector (sectors 1–5); a pair A,B takes 3 bytes:
/// low A, (high A << 4 | high B), low B.
fn fat_set(b: &mut [u8], n: usize, v: u16) {
    let (k, l) = (n / 341, n % 341);
    let off = SEC + k * SEC + l + l / 2;
    if l % 2 == 0 {
        b[off] = v as u8;
        b[off + 1] = (b[off + 1] & 0x0F) | ((v >> 4) as u8 & 0xF0);
    } else {
        b[off] = (b[off] & 0xF0) | ((v >> 8) as u8 & 0x0F);
        b[off + 1] = v as u8;
    }
}

fn entry(typ: u8, name: &[u8], length: u32, p1: u16, p2: u16, first: u16, attr: u8) -> [u8; 32] {
    let mut e = [0xE5u8; 32];
    e[0] = typ;
    e[1..11].fill(0);
    e[1..1 + name.len()].copy_from_slice(name);
    e[11..13].copy_from_slice(&(length as u16).to_le_bytes());
    e[13..15].copy_from_slice(&p1.to_le_bytes());
    e[15..17].copy_from_slice(&p2.to_le_bytes());
    e[17..19].copy_from_slice(&first.to_le_bytes());
    e[19] = 0;
    e[20] = attr;
    e[21] = (length >> 16) as u8;
    e
}

fn put_entry(b: &mut [u8], slot: usize, e: &[u8; 32]) {
    let o = 6 * SEC + slot * 32;
    b[o..o + 32].copy_from_slice(e);
}

/// Stores `data` in `blocks` (one sector each) and chains them in the FAT;
/// the last entry is 0xE00 + length % 512, an empty file is 0xC00.
fn put_data(b: &mut [u8], blocks: &[u16], data: &[u8]) {
    if data.is_empty() {
        fat_set(b, blocks[0] as usize, 0xC00);
        return;
    }
    assert_eq!(blocks.len(), data.len().div_ceil(SEC));
    for (i, chunk) in data.chunks(SEC).enumerate() {
        let o = blocks[i] as usize * SEC;
        b[o..o + chunk.len()].copy_from_slice(chunk);
        let next = match blocks.get(i + 1) {
            Some(&n) => n,
            None => 0xE00 + (data.len() % SEC) as u16,
        };
        fat_set(b, blocks[i] as usize, next);
    }
}

fn pattern(len: usize, seed: u8) -> Vec<u8> {
    (0..len)
        .map(|i| (i as u32).wrapping_mul(31).wrapping_add(seed as u32 ^ (i as u32 >> 9)) as u8)
        .collect()
}

/// Tiny BASIC program: `10 CLS` and `20 STOP`.
fn basic() -> Vec<u8> {
    vec![0, 10, 2, 0, 0xFB, 0x0D, 0, 20, 2, 0, 0xE2, 0x0D]
}

/// D80 with a program, a scattered code file (one block on each side of
/// the first FAT sector boundary), an empty file, a deleted entry and a
/// 24-bit long file.
fn sample_d80() -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let mut b = blank(80, 2, 9, b"TEST");
    let prog = basic();
    put_data(&mut b, &[14], &prog);
    put_entry(&mut b, 0, &entry(b'P', b"run", prog.len() as u32, 10, prog.len() as u16, 14, 0x0F));
    let code = pattern(1300, 1);
    put_data(&mut b, &[341, 340, 20], &code);
    put_entry(&mut b, 1, &entry(b'B', b"code", 1300, 32768, 0x8000, 341, 0x2F));
    put_data(&mut b, &[15], &[]);
    put_entry(&mut b, 2, &entry(b'B', b"empty", 0, 0, 0, 15, 0x0F));
    let mut dead = entry(b'B', b"gone", 512, 0, 0, 16, 0x0F);
    dead[0] = 0xE5;
    put_entry(&mut b, 4, &dead);
    let long = pattern(70000, 7);
    let blocks: Vec<u16> = (100..100 + 137).collect();
    put_data(&mut b, &blocks, &long);
    put_entry(&mut b, 127, &entry(b'Q', b"sequence10", 70000, 0, 0, 100, 0x0F));
    (b, code, long)
}

#[test]
fn parses_synthetic_d80() {
    let (b, code, long) = sample_d80();
    assert!(is_mdos(&b));
    let m = Mdos::parse(&b).unwrap();
    assert_eq!(&m.label(), b"TEST\0\0\0\0\0\0");
    let e = m.entries();
    assert_eq!(e.len(), 5, "4 files and one deleted entry");
    assert_eq!(e[0].typ, b'P');
    assert_eq!(&e[0].name, b"run\0\0\0\0\0\0\0");
    assert_eq!((e[0].length, e[0].param1, e[0].param2), (12, 10, 12));
    assert_eq!((e[0].first, e[0].attr, e[0].slot, e[0].deleted), (14, 0x0F, 0, false));
    assert_eq!(e[1].typ, b'B');
    assert_eq!((e[1].length, e[1].param1, e[1].param2, e[1].first), (1300, 32768, 0x8000, 341));
    assert_eq!(e[1].attr, 0x2F);
    assert_eq!((e[2].length, e[2].deleted), (0, false));
    assert!(e[3].deleted);
    assert_eq!(&e[3].name[..4], b"gone");
    assert_eq!(e[3].slot, 4);
    assert_eq!((e[4].typ, e[4].length, e[4].slot), (b'Q', 70000, 127));

    assert_eq!(m.read(0).unwrap(), basic());
    assert_eq!(m.read(1).unwrap(), code);
    assert_eq!(m.read(2).unwrap(), Vec::<u8>::new());
    assert!(m.read(3).is_err(), "deleted file has no chain");
    assert_eq!(m.read(4).unwrap(), long);
    assert!(m.read(5).is_err());

    // 1440 sectors, 14 system, used 1 + 3 + 1 + 137.
    assert_eq!(m.free_bytes(), (1440 - 14 - 142) * 512);
    assert_eq!(m.to_bytes(), b);
}

#[test]
fn parses_d40() {
    let mut b = blank(40, 2, 9, b"D40DISK");
    assert_eq!(b.len(), 368640);
    let data = pattern(600, 3);
    put_data(&mut b, &[718, 719], &data);
    put_entry(&mut b, 0, &entry(b'C', b"chars", 600, 0, 0, 718, 0x0F));
    assert!(is_mdos(&b));
    let m = Mdos::parse(&b).unwrap();
    assert_eq!(m.entries().len(), 1);
    assert_eq!(m.read(0).unwrap(), data);
    assert_eq!(m.free_bytes(), (720 - 14 - 2) * 512);
}

#[test]
fn blank_disk_has_no_files() {
    let b = blank(80, 2, 9, b"");
    let m = Mdos::parse(&b).unwrap();
    assert!(m.entries().is_empty());
    assert_eq!(m.free_bytes(), (1440 - 14) * 512);
    assert_eq!(m.label(), [0u8; 10]);
}

#[test]
fn zeroed_directory_slots_are_unused() {
    let mut b = blank(80, 2, 9, b"Z");
    b[6 * SEC..14 * SEC].fill(0);
    assert!(Mdos::parse(&b).unwrap().entries().is_empty());
}

#[test]
fn not_mdos() {
    let b = blank(80, 2, 9, b"X");
    let mut sig = b.clone();
    sig[204] = b'X';
    assert!(!is_mdos(&sig));
    assert!(Mdos::parse(&sig).is_err());
    let mut geo = b.clone();
    geo[178] = 100; // 100 x 2 x 9 sectors: more than the FAT holds
    assert!(!is_mdos(&geo));
    assert!(Mdos::parse(&geo).is_err());
    let mut zero = b.clone();
    zero[179] = 0;
    assert!(!is_mdos(&zero));
    assert!(Mdos::parse(&zero).is_err());
    assert!(!is_mdos(&vec![0u8; 737280]));
    assert!(!is_mdos(&[]));
}

#[test]
fn truncated_image() {
    let (b, code, _) = sample_d80();
    for len in [0, 100, 512, 3072, 7168, 368640, b.len() - 1] {
        assert!(!is_mdos(&b[..len]), "{len}");
    }
    // Not whole sectors, or no room for the directory: no disk.
    for len in [0, 100, 512, 3072, b.len() - 1] {
        assert!(Mdos::parse(&b[..len]).is_err(), "{len}");
    }
    let mut longer = b.clone();
    longer.push(0);
    assert!(Mdos::parse(&longer).is_err());
    // Cut short at a sector boundary (by extension): what is left reads, the
    // rest is outside the disk.
    let m = Mdos::parse(&b[..7168]).unwrap();
    assert!(m.read(1).is_err());
    assert_eq!(m.free_bytes(), 0);
    let mut m = Mdos::parse(&b[..368640]).unwrap();
    assert_eq!(m.read(1).unwrap(), code);
    assert!(m.read(m.entries().len() - 1).is_ok());
    assert_eq!(m.to_bytes(), &b[..368640]);
    // ...and is never written.
    assert!(m.read_only());
    assert!(matches!(m.delete(&[1]), Err(zxsn_core::Error::ReadOnly)));
    assert!(matches!(m.set_label(b"X"), Err(zxsn_core::Error::ReadOnly)));
    let f = MdosFile { typ: b'B', name: b"new".to_vec(), param1: 0, param2: 0, attr: 0x0F, data: vec![1] };
    assert!(matches!(m.check_room(&[&f]), Err(zxsn_core::Error::ReadOnly)));
    assert!(m.save(&f).is_err());
    assert_eq!(m.to_bytes(), &b[..368640]);
}

/// A disk formatted to fewer tracks than its image holds (MDOS formats any
/// count; the FAT reserves the rest): the image is kept whole, files stay in
/// the formatted tracks.
#[test]
fn format_shorter_than_image() {
    let mut b = blank(10, 2, 9, b"SHORT");
    b.resize(737280, 0xE5);
    assert!(!is_mdos(&b));
    let mut m = Mdos::parse(&b).unwrap();
    assert_eq!(m.geometry().tracks, 10);
    assert!(!m.read_only());
    assert_eq!(m.free_bytes(), (180 - 14) * 512);
    let f = MdosFile { typ: b'B', name: b"data".to_vec(), param1: 0, param2: 0, attr: 0x0F, data: pattern(2000, 9) };
    m.save(&f).unwrap();
    let out = m.to_bytes();
    assert_eq!(out.len(), 737280);
    assert_eq!(&out[180 * 512..], &b[180 * 512..], "nothing written past the format");
    let again = Mdos::parse(&out).unwrap();
    assert_eq!(again.read(0).unwrap(), pattern(2000, 9));
}

#[test]
fn corrupt_fat_loop() {
    let mut b = blank(80, 2, 9, b"L");
    put_entry(&mut b, 0, &entry(b'B', b"loop", 2000, 0, 0, 20, 0x0F));
    fat_set(&mut b, 20, 21);
    fat_set(&mut b, 21, 20);
    let m = Mdos::parse(&b).unwrap();
    let err = m.read(0).unwrap_err().to_string();
    assert!(err.contains("loop"), "{err}");
    // A self-loop, file as long as the whole disk.
    put_entry(&mut b, 0, &entry(b'B', b"loop", 0xFF_FFFF, 0, 0, 20, 0x0F));
    fat_set(&mut b, 20, 20);
    assert!(Mdos::parse(&b).unwrap().read(0).is_err());
}

#[test]
fn corrupt_block_out_of_range() {
    let mut b = blank(80, 2, 9, b"R");
    put_entry(&mut b, 0, &entry(b'B', b"far", 100, 0, 0, 2000, 0x0F));
    put_entry(&mut b, 1, &entry(b'B', b"link", 1000, 0, 0, 30, 0x0F));
    fat_set(&mut b, 30, 1500); // past 1440 sectors (FAT marks it 0xDDD anyway)
    put_entry(&mut b, 2, &entry(b'B', b"sys", 1000, 0, 0, 31, 0x0F));
    fat_set(&mut b, 31, 5); // FAT sector, not data
    put_entry(&mut b, 3, &entry(b'B', b"boot", 100, 0, 0, 0, 0x0F));
    put_data(&mut b, &[40], &pattern(10, 0));
    put_entry(&mut b, 4, &entry(b'B', b"ok", 10, 0, 0, 40, 0x0F));
    let m = Mdos::parse(&b).unwrap();
    for i in 0..4 {
        assert!(m.read(i).is_err(), "{i}");
    }
    assert_eq!(m.read(4).unwrap(), pattern(10, 0), "other files still read");
}

#[test]
fn corrupt_chain_length() {
    let mut b = blank(80, 2, 9, b"C");
    // Chain of 2 sectors, directory says 3.
    put_data(&mut b, &[20, 21], &pattern(1000, 0));
    put_entry(&mut b, 0, &entry(b'B', b"short", 1100, 0, 0, 20, 0x0F));
    // Chain of 3 sectors, directory says 1.
    put_data(&mut b, &[30, 31, 32], &pattern(1500, 0));
    put_entry(&mut b, 1, &entry(b'B', b"long", 100, 0, 0, 30, 0x0F));
    // Free sector in the middle of a chain.
    put_entry(&mut b, 2, &entry(b'B', b"hole", 1000, 0, 0, 40, 0x0F));
    fat_set(&mut b, 40, 41);
    // Empty-file marker on a non-empty file.
    fat_set(&mut b, 50, 0xC00);
    put_entry(&mut b, 3, &entry(b'B', b"empty", 10, 0, 0, 50, 0x0F));
    // Bad sector in a chain.
    fat_set(&mut b, 60, 0xDFF);
    put_entry(&mut b, 4, &entry(b'B', b"bad", 10, 0, 0, 60, 0x0F));
    let m = Mdos::parse(&b).unwrap();
    for i in 0..5 {
        assert!(m.read(i).is_err(), "{i}");
    }
}

#[test]
fn corrupt_dir_garbage() {
    for garbage in [0x00u8, 0x01, 0x9F, 0xFF, b' '] {
        let mut b = blank(80, 2, 9, b"G");
        put_data(&mut b, &[30], &pattern(10, 2));
        put_entry(&mut b, 0, &entry(b'B', b"good", 10, 0, 0, 30, 0x0F));
        let mut e = entry(b'B', b"x", 10, 0, 0, 20, 0x0F);
        e[0] = garbage;
        put_entry(&mut b, 3, &e);
        let m = Mdos::parse(&b).unwrap_or_else(|e| panic!("{garbage:#x}: {e}"));
        let es = m.entries();
        assert_eq!(es.len(), 2, "{garbage:#x}");
        assert!(!es[0].odd);
        assert_eq!(m.read(0).unwrap(), pattern(10, 2));
        assert!(es[1].odd && !es[1].deleted, "{garbage:#x}");
        assert_eq!((es[1].typ, es[1].slot), (garbage, 3));
        assert!(m.read(1).is_err(), "{garbage:#x}");
    }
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
    let _ = is_mdos(b);
    if let Ok(m) = Mdos::parse(b) {
        let _ = m.label();
        let _ = m.free_bytes();
        let n = m.entries().len();
        for i in 0..n + 1 {
            let _ = m.read(i);
        }
        // Writes on a damaged image: errors are fine, panics and hangs not.
        let mut w = m.clone();
        let f = zxsn_core::mdos::MdosFile {
            name: b"fz".to_vec(),
            typ: b'B',
            param1: 0,
            param2: 0,
            attr: 0x0F,
            data: vec![7; 1500],
        };
        let _ = w.save(&f);
        let _ = w.rename(0, b"r");
        let _ = w.set_params(0, b'C', 1, 2);
        let _ = w.set_label(b"L");
        let all: Vec<usize> = (0..n).collect();
        let _ = w.delete(&all);
        let _ = w.free_bytes();
    }
}

#[test]
fn fuzz_never_panics() {
    let mut r = Rng(0x9E37_79B9_7F4A_7C15);
    for len in [0usize, 1, 207, 208, 512, 7168, 368640] {
        let b: Vec<u8> = (0..len).map(|_| r.next() as u8).collect();
        read_all(&b);
    }
    let (good, _, _) = sample_d80();
    for round in 0..300 {
        let mut b = good.clone();
        let hits = 1 + (r.next() % 64) as usize;
        for _ in 0..hits {
            // Mostly the boot, FAT and directory (first 14 sectors).
            let lim = if round % 4 == 0 { b.len() } else { 14 * SEC };
            let i = (r.next() as usize) % lim;
            b[i] = r.next() as u8;
        }
        read_all(&b);
        let cut = (r.next() as usize) % b.len();
        read_all(&b[..cut]);
    }
    // Random FAT and directory behind a valid boot sector.
    for _ in 0..50 {
        let mut b = blank(80, 2, 9, b"F");
        for x in &mut b[SEC..14 * SEC] {
            *x = r.next() as u8;
        }
        read_all(&b);
    }
}

/// The user's sample, if present; read-only (copied to a temp file first).
#[test]
#[ignore]
fn sample_ufo2() {
    let src = std::path::Path::new(r"C:\zxdev\tools\emuls\Unreal\soft\ufo-2.d80");
    if !src.exists() {
        eprintln!("sample not found, skipped");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let copy = dir.path().join("ufo-2.d80");
    std::fs::copy(src, &copy).unwrap();
    let b = std::fs::read(&copy).unwrap();
    assert!(is_mdos(&b));
    let m = Mdos::parse(&b).unwrap();
    assert_eq!(&m.label(), b"UFO-2\0\0\0\0\0");
    let e = m.entries();
    type Want = (u8, &'static [u8], u32, u16, u16, u16, u8);
    let want: [Want; 5] = [
        (b'P', b"run", 74, 10, 74, 14, 0x0F),
        (b'B', b"ufo-2-mdos", 2560, 0xC000, 0x8032, 15, 0x0F),
        (b'B', b"ufo-2-cod1", 16384, 0, 0x8000, 20, 0x2F),
        (b'B', b"ufo-2-save", 4096, 0, 0x8000, 52, 0x2F),
        (b'B', b"ufo-2-cod2", 634880, 0, 0x8000, 60, 0x2F),
    ];
    assert_eq!(e.len(), 5);
    for (i, (typ, name, len, p1, p2, first, attr)) in want.iter().enumerate() {
        let mut n = [0u8; 10];
        n[..name.len()].copy_from_slice(name);
        assert_eq!(e[i].typ, *typ, "{i}");
        assert_eq!(e[i].name, n, "{i}");
        assert_eq!(
            (e[i].length, e[i].param1, e[i].param2, e[i].first, e[i].attr),
            (*len, *p1, *p2, *first, *attr),
            "{i}"
        );
        assert!(!e[i].deleted);
        assert_eq!(m.read(i).unwrap().len(), *len as usize, "{i}");
    }
    // The program walks as BASIC lines 10, 20, 25, 30 and ends at 74 bytes.
    let prog = m.read(0).unwrap();
    let mut lines = Vec::new();
    let mut p = 0;
    while p + 4 <= prog.len() {
        lines.push(u16::from_be_bytes([prog[p], prog[p + 1]]));
        let l = u16::from_le_bytes([prog[p + 2], prog[p + 3]]) as usize;
        assert_eq!(prog[p + 4 + l - 1], 0x0D);
        p += 4 + l;
    }
    assert_eq!(p, 74);
    assert_eq!(lines, [10, 20, 25, 30]);
    // Blocks 14..=1299 used (1 + 5 + 32 + 8 + 1240), 1300..1440 free.
    assert_eq!(m.free_bytes(), 140 * 512);
}

// ---------------------------------------------------------------- writing

use zxsn_core::mdos::MdosFile;

fn mf(typ: u8, name: &[u8], p1: u16, p2: u16, data: Vec<u8>) -> MdosFile {
    MdosFile { name: name.to_vec(), typ, param1: p1, param2: p2, attr: 0x0F, data }
}

fn name10(s: &[u8]) -> [u8; 10] {
    let mut n = [0u8; 10];
    n[..s.len()].copy_from_slice(s);
    n
}

fn fat_get(b: &[u8], n: usize) -> u16 {
    let (k, l) = (n / 341, n % 341);
    let o = SEC + k * SEC + l + l / 2;
    if l % 2 == 0 {
        (b[o + 1] as u16 >> 4) << 8 | b[o] as u16
    } else {
        (b[o] as u16 & 15) << 8 | b[o + 1] as u16
    }
}

#[test]
fn blank_d80_and_d40() {
    for (tracks, total, flags) in [(80u8, 1440usize, 0x14u8), (40, 720, 0x18)] {
        let m = Mdos::blank(tracks, b"NEWDISK").unwrap();
        let b = m.to_bytes();
        assert_eq!(b.len(), total * SEC);
        assert!(is_mdos(&b));
        let p = Mdos::parse(&b).unwrap();
        assert!(p.entries().is_empty());
        assert_eq!(p.free_bytes(), ((total - 14) * SEC) as u64);
        assert_eq!(p.label(), name10(b"NEWDISK"));
        let g = p.geometry();
        assert_eq!((g.tracks, g.sides, g.sectors, g.d40), (tracks, 2, 9, tracks == 40));
        assert_eq!(&b[0xB0..0xB8], &[0x81, flags, tracks, 9, 0, flags, tracks, 9]);
        let other = 0x14 ^ 0x18 ^ flags; // the other drive type, 80 tracks
        assert_eq!(&b[0x8C..0x94], &[0, other, 80, 9, 0, other, 80, 9]);
        assert_eq!(&b[204..208], b"SDOS");
        for n in 0..1705 {
            let want = if n < 14 || n >= total { 0xDDD } else { 0 };
            assert_eq!(fat_get(&b, n), want, "FAT {n}");
        }
        assert!(b[6 * SEC..].iter().all(|&x| x == 0xE5), "directory and data 0xE5");
    }
    assert!(Mdos::blank(41, b"X").is_err());
    assert!(Mdos::blank(0, b"X").is_err());
}

#[test]
fn save_read_roundtrip() {
    let mut m = Mdos::blank(80, b"RT").unwrap();
    let prog = basic();
    m.save(&mf(b'P', b"run", 10, prog.len() as u16, prog.clone())).unwrap();
    let code = pattern(5000, 9);
    m.save(&mf(b'B', b"code", 32768, 0x8000, code.clone())).unwrap();
    m.save(&mf(b'B', b"empty", 0, 0, Vec::new())).unwrap();
    let long = pattern(70000, 4);
    m.save(&mf(b'Q', b"seq", 0, 0, long.clone())).unwrap();
    let m = Mdos::parse(&m.to_bytes()).unwrap();
    let e = m.entries();
    assert_eq!(e.len(), 4);
    assert_eq!((e[0].typ, e[0].name, e[0].length), (b'P', name10(b"run"), 12));
    assert_eq!((e[0].param1, e[0].param2, e[0].first, e[0].attr, e[0].slot), (10, 12, 14, 0x0F, 0));
    assert_eq!((e[1].first, e[1].length, e[1].param1), (15, 5000, 32768), "first free sectors");
    assert_eq!((e[2].first, e[2].length), (25, 0));
    assert_eq!((e[3].first, e[3].length), (26, 70000));
    assert_eq!(m.read(0).unwrap(), prog);
    assert_eq!(m.read(1).unwrap(), code);
    assert_eq!(m.read(2).unwrap(), Vec::<u8>::new());
    assert_eq!(m.read(3).unwrap(), long);
    // 1 + 10 + 1 (an empty file keeps a sector) + 137.
    assert_eq!(m.free_bytes(), ((1440 - 14 - 149) * SEC) as u64);
    let b = m.to_bytes();
    assert_eq!(fat_get(&b, 14), 0xE00 + 12);
    assert_eq!(fat_get(&b, 24), 0xE00 + 5000 % 512);
    assert_eq!(fat_get(&b, 25), 0xC00);
    // Directory bytes: 19 = 0, 21 = length >> 16, 22..32 = 0xE5.
    let d = &b[6 * SEC + 3 * 32..6 * SEC + 4 * 32];
    assert_eq!((d[19], d[21]), (0, 1));
    assert!(d[22..].iter().all(|&x| x == 0xE5));
}

#[test]
fn delete_frees_sectors_and_slot_is_reused() {
    let mut m = Mdos::blank(80, b"D").unwrap();
    let free0 = m.free_bytes();
    m.save(&mf(b'B', b"a", 0, 0, pattern(1024, 1))).unwrap();
    m.save(&mf(b'B', b"b", 0, 0, pattern(2048, 2))).unwrap();
    m.save(&mf(b'B', b"c", 0, 0, pattern(512, 3))).unwrap();
    m.save(&mf(b'B', b"e", 0, 0, Vec::new())).unwrap();
    assert_eq!(m.free_bytes(), free0 - 8 * 512);
    m.delete(&[1, 3]).unwrap();
    assert_eq!(m.free_bytes(), free0 - 3 * 512);
    let e = m.entries();
    assert_eq!(e.len(), 4);
    assert!(e[1].deleted && e[3].deleted && !e[0].deleted && !e[2].deleted);
    assert_eq!(m.read(2).unwrap(), pattern(512, 3));
    m.delete(&[1]).unwrap();
    assert_eq!(m.free_bytes(), free0 - 3 * 512, "deleting again is harmless");
    // The new file takes slot 1 and the lowest free sectors (16, 17, 18).
    m.save(&mf(b'B', b"new", 0, 0, pattern(1500, 5))).unwrap();
    let e = m.entries();
    assert_eq!((e[1].slot, e[1].name, e[1].first, e[1].deleted), (1, name10(b"new"), 16, false));
    assert_eq!(m.read(1).unwrap(), pattern(1500, 5));
    assert_eq!(m.free_bytes(), free0 - 6 * 512);
    assert!(m.delete(&[9]).is_err());
    m.delete(&[0, 1, 2]).unwrap();
    assert_eq!(m.free_bytes(), free0, "all space back");
}

#[test]
fn disk_full_leaves_image_unchanged() {
    let mut m = Mdos::blank(40, b"F").unwrap();
    m.save(&mf(b'B', b"a", 0, 0, pattern(1000, 1))).unwrap();
    let before = m.to_bytes();
    let room = m.free_bytes() as usize;
    let big = mf(b'B', b"big", 0, 0, pattern(room + 1, 2));
    let err = m.save(&big).unwrap_err();
    assert!(matches!(err, zxsn_core::Error::DiskFull), "{err}");
    assert_eq!(m.to_bytes(), before);
    assert!(matches!(m.check_room(&[&big]), Err(zxsn_core::Error::DiskFull)));
    m.save(&mf(b'B', b"fits", 0, 0, pattern(room, 3))).unwrap();
    assert_eq!(m.free_bytes(), 0);
    let err = m.save(&mf(b'B', b"e", 0, 0, Vec::new())).unwrap_err();
    assert!(matches!(err, zxsn_core::Error::DiskFull), "an empty file needs a sector");
    assert!(matches!(
        m.save(&mf(b'B', b"huge", 0, 0, vec![0; 0x100_0000])).unwrap_err(),
        zxsn_core::Error::TooLarge
    ));
}

#[test]
fn dir_full_after_128_files() {
    let mut m = Mdos::blank(80, b"F").unwrap();
    for i in 0..128 {
        m.save(&mf(b'B', format!("f{i}").as_bytes(), 0, 0, vec![i as u8; 10])).unwrap();
    }
    let before = m.to_bytes();
    let one = mf(b'B', b"one more", 0, 0, vec![1]);
    assert!(matches!(m.save(&one).unwrap_err(), zxsn_core::Error::DirFull));
    assert!(matches!(m.check_room(&[&one]), Err(zxsn_core::Error::DirFull)));
    assert_eq!(m.to_bytes(), before);
    assert_eq!(m.entries().len(), 128);
    assert_eq!(m.read(127).unwrap(), vec![127u8; 10]);
}

#[test]
fn file_exists_ignores_case_and_checks_type() {
    let mut m = Mdos::blank(80, b"X").unwrap();
    m.save(&mf(b'B', b"Game", 0, 0, vec![1])).unwrap();
    let before = m.to_bytes();
    let err = m.save(&mf(b'B', b"gAME", 0, 0, vec![2])).unwrap_err().to_string();
    assert!(err.contains("File exists"), "{err}");
    assert_eq!(m.to_bytes(), before);
    // MDOS finds files by type + name: a program of the same name is fine.
    m.save(&mf(b'P', b"game", 0, 0, vec![2])).unwrap();
    assert_eq!(m.entries().len(), 2);
}

#[test]
fn names_are_sanitized() {
    let mut m = Mdos::blank(80, b"X").unwrap();
    m.save(&mf(b'B', b"a\x01b\"c\xC1", 0, 0, vec![1])).unwrap();
    m.save(&mf(b'B', b"twelve-chars", 0, 0, vec![1])).unwrap();
    m.save(&mf(b'B', b"", 0, 0, vec![1])).unwrap();
    m.save(&mf(b'B', b"pad\0\0\0\0\0\0\0", 0, 0, vec![1])).unwrap();
    let e = m.entries();
    assert_eq!(e[0].name, name10(b"a_b_c_"));
    assert_eq!(e[1].name, *b"twelve-cha");
    assert_eq!(e[2].name, name10(b"_"));
    assert_eq!(e[3].name, name10(b"pad"));
    for t in [0u8, 0xE5, 0x80, b' '] {
        assert!(m.save(&mf(t, b"t", 0, 0, vec![1])).is_err(), "type {t:#x}");
    }
}

#[test]
fn rename_params_label_persist() {
    let mut m = Mdos::blank(80, b"OLD").unwrap();
    m.save(&mf(b'B', b"one", 100, 0x8000, vec![1, 2, 3])).unwrap();
    m.save(&mf(b'B', b"two", 200, 0x8000, vec![4])).unwrap();
    m.rename(0, b"uno").unwrap();
    let err = m.rename(0, b"TWO").unwrap_err().to_string();
    assert!(err.contains("File exists"), "{err}");
    m.set_params(1, b'P', 10, 1).unwrap();
    m.set_label(b"NEW LABEL!!").unwrap();
    let p = Mdos::parse(&m.to_bytes()).unwrap();
    let e = p.entries();
    assert_eq!((e[0].name, e[0].param1), (name10(b"uno"), 100));
    assert_eq!(p.read(0).unwrap(), vec![1, 2, 3]);
    assert_eq!((e[1].typ, e[1].param1, e[1].param2, e[1].length), (b'P', 10, 1, 1));
    assert_eq!(p.label(), *b"NEW LABEL!");
    m.set_label(b"ab").unwrap();
    assert_eq!(m.label(), name10(b"ab"));
    // A type change that clashes with another file of that type and name.
    m.save(&mf(b'C', b"uno", 0, 0, vec![9])).unwrap();
    assert!(m.set_params(0, b'C', 0, 0).is_err());
    assert!(m.set_params(0, 0xE5, 0, 0).is_err());
    m.delete(&[1]).unwrap();
    assert!(m.rename(1, b"x").is_err(), "deleted");
    assert!(m.set_params(1, b'B', 0, 0).is_err(), "deleted");
    assert!(m.rename(7, b"x").is_err());
}

#[test]
fn odd_slots_are_kept_and_never_reused() {
    let mut b = Mdos::blank(80, b"ODD").unwrap().to_bytes();
    let mut odd = entry(b'B', b"junk", 10, 0, 0, 20, 0x0F);
    odd[0] = 0x01;
    put_entry(&mut b, 0, &odd);
    let slot0 = b[6 * SEC..6 * SEC + 32].to_vec();
    let mut m = Mdos::parse(&b).unwrap();
    m.save(&mf(b'B', b"a", 0, 0, vec![1])).unwrap();
    let e = m.entries();
    assert!(e[0].odd);
    assert_eq!(e[1].slot, 1, "odd slot 0 not reused");
    assert!(m.delete(&[0]).is_err());
    assert!(m.rename(0, b"x").is_err());
    assert!(m.set_params(0, b'B', 0, 0).is_err());
    for i in 1..127 {
        m.save(&mf(b'B', format!("f{i}").as_bytes(), 0, 0, vec![1])).unwrap();
    }
    assert!(matches!(m.save(&mf(b'B', b"z", 0, 0, vec![1])).unwrap_err(), zxsn_core::Error::DirFull));
    assert_eq!(&m.to_bytes()[6 * SEC..6 * SEC + 32], &slot0[..]);
}

#[test]
fn delete_survives_corrupt_chains() {
    let mut b = blank(80, 2, 9, b"L");
    put_entry(&mut b, 0, &entry(b'B', b"loop", 2000, 0, 0, 20, 0x0F));
    fat_set(&mut b, 20, 21);
    fat_set(&mut b, 21, 20);
    put_entry(&mut b, 1, &entry(b'B', b"far", 100, 0, 0, 3000, 0x0F));
    put_entry(&mut b, 2, &entry(b'B', b"sys", 100, 0, 0, 3, 0x0F));
    let mut m = Mdos::parse(&b).unwrap();
    m.delete(&[0, 1, 2]).unwrap();
    assert_eq!(m.free_bytes(), ((1440 - 14) * SEC) as u64);
    assert_eq!(fat_get(&m.to_bytes(), 3), 0xDDD, "system sectors untouched");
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

/// Walks a BASIC program line by line; returns the line numbers.
fn basic_lines(prog: &[u8]) -> Vec<u16> {
    let mut lines = Vec::new();
    let mut p = 0;
    while p + 4 <= prog.len() {
        lines.push(u16::from_be_bytes([prog[p], prog[p + 1]]));
        let l = u16::from_le_bytes([prog[p + 2], prog[p + 3]]) as usize;
        assert!(l > 0 && p + 4 + l <= prog.len(), "line at {p}");
        assert_eq!(prog[p + 4 + l - 1], 0x0D, "line at {p}");
        p += 4 + l;
    }
    assert_eq!(p, prog.len());
    lines
}

/// The user's D40 sample (read-only copy): every file reads at its
/// directory length, programs walk as BASIC.
#[test]
#[ignore]
fn sample_eim_d40() {
    let Some((_dir, b)) = sample_copy("EIM.d40") else { return };
    assert_eq!(b.len(), 368640);
    assert!(is_mdos(&b));
    let m = Mdos::parse(&b).unwrap();
    let g = m.geometry();
    assert_eq!((g.tracks, g.sides, g.sectors, g.d40), (40, 2, 9, true));
    assert_eq!(m.label(), name10(b"EIMV104"));
    let e = m.entries();
    assert!(e.len() >= 3);
    assert_eq!((e[0].typ, e[0].name), (b'P', name10(b"run")));
    assert_eq!((e[1].typ, e[1].name), (b'B', name10(b"eimsc")));
    assert_eq!((e[2].typ, e[2].name), (b'B', name10(b"eistp")));
    for (i, x) in e.iter().enumerate() {
        if x.deleted || x.odd {
            continue;
        }
        let data = m.read(i).unwrap_or_else(|err| panic!("{i}: {err}"));
        assert_eq!(data.len(), x.length as usize, "{i}");
        if x.typ == b'P' {
            assert!(x.param2 as u32 <= x.length, "{i}");
            basic_lines(&data[..x.param2 as usize]);
        }
    }
}

/// Blank disks have the samples' boot format record and FAT layout.
#[test]
#[ignore]
fn blank_matches_samples() {
    for (name, tracks, total) in [("ufo-2.d80", 80u8, 1440usize), ("EIM.d40", 40, 720)] {
        let Some((_dir, s)) = sample_copy(name) else { continue };
        let b = Mdos::blank(tracks, &s[0xC0..0xCA]).unwrap().to_bytes();
        assert_eq!(b.len(), s.len());
        assert_eq!(&b[0xB0..0xC0], &s[0xB0..0xC0], "{name}: format record");
        assert_eq!(&b[0xC0..0xCA], &s[0xC0..0xCA], "{name}: label");
        assert_eq!(&b[0xCC..0xD0], &s[0xCC..0xD0], "{name}: SDOS");
        for n in (0..14).chain(total..1705) {
            assert_eq!(fat_get(&b, n), fat_get(&s, n), "{name}: FAT {n}");
        }
        for k in 1..=5 {
            assert_eq!(b[k * SEC + 511] & 0x0F, s[k * SEC + 511] & 0x0F, "{name}: FAT sector {k}");
        }
    }
    // The D40 sample was formatted in drive A with a D80 as drive B; a blank
    // D40 writes the same drive records.
    if let Some((_dir, s)) = sample_copy("EIM.d40") {
        let b = Mdos::blank(40, b"X").unwrap().to_bytes();
        assert_eq!(&b[0x80..0xB0], &s[0x80..0xB0], "drive records");
    }
}

#[test]
fn delete_keeps_cross_linked_sectors() {
    // A's chain runs into B's sectors: 20 -> 30 (B: 30 -> 31 end).
    let mut b = blank(80, 2, 9, b"X");
    put_data(&mut b, &[30, 31], &pattern(1000, 1));
    put_entry(&mut b, 1, &entry(b'B', b"b", 1000, 0, 0, 30, 0x0F));
    fat_set(&mut b, 20, 30);
    put_entry(&mut b, 0, &entry(b'B', b"a", 1500, 0, 0, 20, 0x0F));
    // C shares B's first sector.
    put_entry(&mut b, 2, &entry(b'B', b"c", 1000, 0, 0, 30, 0x0F));
    // An odd entry claims sector 40.
    put_data(&mut b, &[40], &pattern(10, 2));
    let mut odd = entry(b'B', b"odd", 10, 0, 0, 40, 0x0F);
    odd[0] = 0x02;
    put_entry(&mut b, 3, &odd);
    fat_set(&mut b, 41, 40);
    put_entry(&mut b, 4, &entry(b'B', b"d", 1000, 0, 0, 41, 0x0F));
    let mut m = Mdos::parse(&b).unwrap();
    m.delete(&[0, 2, 4]).unwrap();
    assert_eq!(m.read(1).unwrap(), pattern(1000, 1), "B survives");
    let out = m.to_bytes();
    assert_eq!(fat_get(&out, 20), 0, "A's own sector freed");
    assert_eq!(fat_get(&out, 41), 0);
    assert_eq!(fat_get(&out, 40), 0xE00 + 10, "odd entry's sector kept");
    // C went with A; deleting B, the last owner, frees the shared sector.
    m.delete(&[1]).unwrap();
    assert_eq!(fat_get(&m.to_bytes(), 30), 0);
}

#[test]
fn save_never_reuses_sectors_files_point_to() {
    // A live file whose FAT entries say free, and an odd one likewise.
    let mut b = blank(80, 2, 9, b"X");
    put_data(&mut b, &[14, 15], &pattern(700, 3));
    put_entry(&mut b, 0, &entry(b'B', b"live", 700, 0, 0, 14, 0x0F));
    fat_set(&mut b, 14, 0);
    fat_set(&mut b, 15, 0);
    let mut odd = entry(b'B', b"odd", 10, 0, 0, 16, 0x0F);
    odd[0] = 0x03;
    put_entry(&mut b, 1, &odd);
    b[16 * SEC] = 0xAB;
    let mut m = Mdos::parse(&b).unwrap();
    let free = m.free_bytes();
    assert_eq!(free, ((1440 - 14 - 2) * SEC) as u64, "claimed sectors are not free");
    m.save(&mf(b'B', b"new", 0, 0, pattern(600, 4))).unwrap();
    let out = m.to_bytes();
    assert_eq!(&out[14 * SEC..14 * SEC + 512], &pattern(700, 3)[..512], "live file's bytes survive");
    assert_eq!(out[16 * SEC], 0xAB, "odd file's sector untouched");
    let e = m.entries();
    assert_eq!(e[2].first, 15, "15 is not reachable: FAT[14] is 0");
    assert_eq!(m.read(2).unwrap(), pattern(600, 4));
    assert_eq!(m.free_bytes(), free - 2 * 512);
}

#[test]
fn names_trim_after_cut_and_compare_trimmed() {
    let mut m = Mdos::blank(80, b"X").unwrap();
    m.save(&mf(b'B', b"abcdefghi  xyz", 0, 0, vec![1])).unwrap();
    assert_eq!(m.entries()[0].name, name10(b"abcdefghi"));
    // An entry on disk padded with spaces clashes with the trimmed name.
    let mut b = Mdos::blank(80, b"X").unwrap().to_bytes();
    put_data(&mut b, &[14], &[1]);
    put_entry(&mut b, 0, &entry(b'B', b"game      ", 1, 0, 0, 14, 0x0F));
    let mut m = Mdos::parse(&b).unwrap();
    let err = m.save(&mf(b'B', b"GAME", 0, 0, vec![2])).unwrap_err().to_string();
    assert!(err.contains("File exists"), "{err}");
}

#[test]
fn rename_typed_checks_new_type_and_name_once() {
    let mut b = Mdos::blank(80, b"R").unwrap().to_bytes();
    put_data(&mut b, &[14], &[1]);
    // A name MDOS would not write itself (non-ASCII, quote).
    put_entry(&mut b, 0, &entry(b'B', b"a\xC1\"b", 1, 0, 0, 14, 0x0F));
    let mut m = Mdos::parse(&b).unwrap();
    // Type only: the name bytes stay as they are.
    m.rename_typed(0, None, Some(b'C')).unwrap();
    let e = m.entries();
    assert_eq!((e[0].typ, e[0].name), (b'C', name10(b"a\xC1\"b")));
    // Name and type: the clash is checked for the new pair.
    m.save(&mf(b'B', b"a", 0, 0, vec![1])).unwrap();
    m.save(&mf(b'B', b"x", 0, 0, vec![2])).unwrap();
    m.rename_typed(2, Some(b"a"), Some(b'P')).unwrap();
    let e = m.entries();
    assert_eq!((e[2].typ, e[2].name), (b'P', name10(b"a")));
    let before = m.to_bytes();
    let err = m.rename_typed(1, Some(b"A"), Some(b'P')).unwrap_err().to_string();
    assert!(err.contains("File exists"), "{err}");
    assert_eq!(m.to_bytes(), before);
    // Nothing changes: nothing written, no clash with itself.
    m.rename_typed(2, Some(b"a"), Some(b'P')).unwrap();
    assert!(m.rename_typed(2, None, Some(0xE5)).is_err());
}
