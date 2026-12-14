//! MGT (+D / DISCiPLE, SAM Coupé) disk images. Images are built here byte
//! by byte from the layout in the DISCiPLE/+D Technical Guide and the SAM
//! MasterDOS directory notes: 80 tracks × 2
//! sides × 10 sectors × 512 bytes, sides interleaved per track in the file;
//! directory on side 0 tracks 0–3 (80 entries of 256 bytes); data sectors
//! hold 510 bytes and a link (track, sector) in the last two bytes.

use zxsn_core::mgt::{is_mgt, type_name, Mgt, MgtFile, DATA_SECTORS, IMAGE_LEN};
use zxsn_core::Error;

const SEC: usize = 512;

/// Track/sector of data sector `i` in sector-map order: side 0 tracks
/// 4–79, then side 1 (track | 0x80) tracks 0–79.
fn addr(i: usize) -> (u8, u8) {
    if i < 760 {
        (4 + (i / 10) as u8, (i % 10) as u8 + 1)
    } else {
        let j = i - 760;
        (0x80 | (j / 10) as u8, (j % 10) as u8 + 1)
    }
}

/// Image offset of track/sector (track bit 7 = side 1).
fn off(t: u8, s: u8) -> usize {
    let side = (t >> 7) as usize;
    (((t & 0x7F) as usize * 2 + side) * 10 + s as usize - 1) * SEC
}

fn slot_off(slot: usize) -> usize {
    let n = slot / 2;
    off((n / 10) as u8, (n % 10) as u8 + 1) + (slot % 2) * 256
}

/// Directory entry: type, name (space-padded), sector count (big-endian),
/// first track/sector, map bits for `sectors`, bytes 210–255 = `tail`.
fn put_entry(b: &mut [u8], slot: usize, typ: u8, name: &[u8], sectors: &[usize], tail: &[u8]) {
    let o = slot_off(slot);
    let e = &mut b[o..o + 256];
    e.fill(0);
    e[0] = typ;
    e[1..11].fill(b' ');
    e[1..1 + name.len()].copy_from_slice(name);
    e[11..13].copy_from_slice(&(sectors.len() as u16).to_be_bytes());
    if let Some(&f) = sectors.first() {
        let (t, s) = addr(f);
        e[13] = t;
        e[14] = s;
    }
    for &i in sectors {
        e[15 + i / 8] |= 1 << (i % 8);
    }
    e[210..210 + tail.len()].copy_from_slice(tail);
}

/// Stores `stored` in the data sectors `sectors` (510 bytes each), linked.
fn put_chain(b: &mut [u8], sectors: &[usize], stored: &[u8]) {
    assert_eq!(sectors.len(), stored.len().div_ceil(510).max(1));
    for (k, &i) in sectors.iter().enumerate() {
        let (t, s) = addr(i);
        let o = off(t, s);
        b[o..o + SEC].fill(0);
        let chunk = stored.get(k * 510..stored.len().min((k + 1) * 510)).unwrap_or(&[]);
        b[o..o + chunk.len()].copy_from_slice(chunk);
        let (nt, ns) = sectors.get(k + 1).map(|&n| addr(n)).unwrap_or((0, 0));
        b[o + 510] = nt;
        b[o + 511] = ns;
    }
}

/// Bytes 210–219 of a tape-type entry: 0, then the 9-byte header (tape
/// type, length, start, 216–217, 218–219).
fn tape_tail(tape: u8, len: u16, start: u16, w216: u16, w218: u16) -> Vec<u8> {
    let mut t = vec![0, tape];
    for w in [len, start, w216, w218] {
        t.extend_from_slice(&w.to_le_bytes());
    }
    t
}

fn pattern(len: usize, seed: u8) -> Vec<u8> {
    (0..len).map(|i| (i as u8).wrapping_mul(31).wrapping_add(seed)).collect()
}

/// 10 PRINT "HI": one line, 12 bytes.
fn basic() -> Vec<u8> {
    vec![0, 10, 8, 0, 0xF5, b'"', b'H', b'I', b'"', 0x0E, 0x0D, 0x0D][..12].to_vec()
}

fn name10(s: &[u8]) -> [u8; 10] {
    let mut n = [b' '; 10];
    n[..s.len()].copy_from_slice(s);
    n
}

/// Program in sector 0, 1200 bytes of code on side 1 (sectors 760..763)
/// and a 48K snapshot after it.
fn sample() -> (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>) {
    let mut b = vec![0u8; IMAGE_LEN];
    let prog = basic();
    let tail = tape_tail(0, 12, 23755, 12, 10);
    let mut stored = tail[1..10].to_vec();
    stored.extend_from_slice(&prog);
    put_entry(&mut b, 0, 1, b"run", &[0], &tail);
    put_chain(&mut b, &[0], &stored);
    let code = pattern(1200, 7);
    let tail = tape_tail(3, 1200, 32768, 0xFFFF, 0);
    let mut stored = tail[1..10].to_vec();
    stored.extend_from_slice(&code);
    let secs = [760, 761, 762];
    put_entry(&mut b, 1, 0x44, b"Code", &secs, &tail); // protected bit 6
    put_chain(&mut b, &secs, &stored);
    let snap = pattern(49152, 3);
    let secs: Vec<usize> = (1..98).collect();
    let mut tail = vec![0u8; 46];
    tail[30] = 0x34; // a register byte at 240
    put_entry(&mut b, 3, 5, b"snap", &secs, &tail);
    put_chain(&mut b, &secs, &snap);
    (b, prog, code, snap)
}

#[test]
fn parses_synthetic_image() {
    let (b, prog, code, snap) = sample();
    assert!(is_mgt(&b));
    let m = Mgt::parse(&b).unwrap();
    assert!(!m.read_only());
    let e = m.entries();
    assert_eq!(e.len(), 3);
    assert_eq!((e[0].slot, e[0].typ, e[0].name, e[0].sectors), (0, 1, name10(b"run"), 1));
    assert_eq!((e[0].first_track, e[0].first_sector), (4, 1));
    assert_eq!((e[0].length, e[0].param1, e[0].param2), (12, 10, 12), "line, length without variables");
    assert_eq!((e[1].slot, e[1].typ, e[1].raw_type, e[1].protected, e[1].hidden), (1, 4, 0x44, true, false));
    assert_eq!((e[1].first_track, e[1].first_sector), (0x80, 1));
    assert_eq!((e[1].length, e[1].param1, e[1].param2), (1200, 32768, 32768));
    assert_eq!((e[2].slot, e[2].typ, e[2].length, e[2].sectors), (3, 5, 49152, 97));
    assert_eq!(e[2].tail[30], 0x34);
    assert!(e.iter().all(|e| !e.odd));
    assert_eq!(m.read(0).unwrap(), prog);
    assert_eq!(m.read(1).unwrap(), code);
    assert_eq!(m.read(2).unwrap(), snap);
    assert!(m.read(3).is_err());
    assert_eq!(m.free_bytes(), ((DATA_SECTORS - 101) * 510) as u64);
    assert_eq!(m.to_bytes(), b);
}

#[test]
fn type_names() {
    assert_eq!(type_name(1), "BAS");
    assert_eq!(type_name(4), "CDE");
    assert_eq!(type_name(7), "SCREEN$");
    assert_eq!(type_name(0x45), "SNP 48k", "flags ignored");
    assert_eq!(type_name(9), "SNP 128k");
    assert_eq!(type_name(19), "SAM CODE");
    assert_eq!(type_name(14), "?");
}

#[test]
fn blank_disk() {
    let m = Mgt::blank();
    let b = m.to_bytes();
    assert_eq!(b.len(), 819200);
    assert!(b.iter().all(|&x| x == 0));
    assert!(is_mgt(&b));
    let p = Mgt::parse(&b).unwrap();
    assert!(p.entries().is_empty());
    assert_eq!(p.free_bytes(), (1560 * 510) as u64);
}

#[test]
fn not_mgt() {
    for len in [0usize, 1, 655360, 737280, 819199, 819201] {
        let b = vec![0u8; len];
        assert!(!is_mgt(&b), "{len}");
        assert!(Mgt::parse(&b).is_err(), "{len}");
    }
    // Right size, garbage directory: parses (odd entries) but is not sniffed.
    let mut r = Rng(5);
    let mut b = vec![0u8; IMAGE_LEN];
    for x in &mut b[..4 * 20 * SEC] {
        *x = r.next() as u8;
    }
    assert!(!is_mgt(&b));
}

#[test]
fn erased_slots_are_not_listed() {
    let (mut b, _, _, _) = sample();
    b[slot_off(1)] = 0; // name stays, type 0 = erased
    let m = Mgt::parse(&b).unwrap();
    let e = m.entries();
    assert_eq!(e.len(), 2);
    assert_eq!((e[0].slot, e[1].slot), (0, 3));
    assert_eq!(m.free_bytes(), ((DATA_SECTORS - 98) * 510) as u64);
}

#[test]
fn directory_is_on_side_zero_tracks_0_to_3() {
    let mut b = vec![0u8; IMAGE_LEN];
    put_entry(&mut b, 79, 4, b"last", &[5], &tape_tail(3, 3, 0, 0, 0));
    put_chain(&mut b, &[5], &[3, 3, 0, 0, 0, 0, 0, 0, 0, 1, 2, 3]);
    assert_eq!(slot_off(79), (3 * 20 + 9) * SEC + 256, "track 3 side 0 sector 10");
    let m = Mgt::parse(&b).unwrap();
    assert_eq!(m.entries()[0].slot, 79);
    assert_eq!(m.read(0).unwrap(), [1, 2, 3]);
}

// ---------------------------------------------------------------- damage

fn one_file(secs: &[usize], len: u16) -> Vec<u8> {
    let mut b = vec![0u8; IMAGE_LEN];
    let tail = tape_tail(3, len, 0, 0, 0);
    let mut stored = tail[1..10].to_vec();
    stored.extend_from_slice(&pattern(len as usize, 1));
    stored.resize(secs.len() * 510, 0);
    put_entry(&mut b, 0, 4, b"f", secs, &tail);
    put_chain(&mut b, secs, &stored);
    b
}

#[test]
fn chain_loop_is_an_error() {
    let mut b = one_file(&[0, 1, 2], 1500);
    let (t, s) = addr(2);
    b[off(t, s) + 510] = 4; // sector 2 points back to sector 0 (track 4/1)
    b[off(t, s) + 511] = 1;
    let m = Mgt::parse(&b).unwrap();
    assert!(m.read(0).is_err());
}

#[test]
fn chain_outside_the_disk_is_an_error() {
    // Track 80, track 0x80+80, sector 0, sector 11, the directory (track 2).
    for (t, s) in [(80u8, 1u8), (0xD0, 1), (5, 0), (5, 11), (2, 3), (0x7F, 1), (0xFF, 10)] {
        let mut b = one_file(&[0, 1], 600);
        let (ft, fs) = addr(0);
        b[off(ft, fs) + 510] = t;
        b[off(ft, fs) + 511] = s;
        let m = Mgt::parse(&b).unwrap();
        assert!(m.read(0).is_err(), "{t}/{s}");
        let mut b = one_file(&[0], 6);
        b[slot_off(0) + 13] = t;
        b[slot_off(0) + 14] = s;
        let m = Mgt::parse(&b).unwrap();
        assert!(m.read(0).is_err(), "first {t}/{s}");
        assert!(!is_mgt(&b), "first {t}/{s}");
    }
}

#[test]
fn chain_length_must_match_sector_count() {
    // Count says 3, the chain ends after 2.
    let mut b = one_file(&[0, 1, 2], 1500);
    let (t, s) = addr(1);
    b[off(t, s) + 510] = 0;
    b[off(t, s) + 511] = 0;
    assert!(Mgt::parse(&b).unwrap().read(0).is_err());
    // Count says 2, the chain goes on.
    let mut b = one_file(&[0, 1, 2], 1000);
    b[slot_off(0) + 12] = 2;
    assert!(Mgt::parse(&b).unwrap().read(0).is_err());
    // Count 0 and a count past the disk.
    for n in [0u16, 1561, 0xFFFF] {
        let mut b = one_file(&[0], 6);
        b[slot_off(0) + 11..slot_off(0) + 13].copy_from_slice(&n.to_be_bytes());
        assert!(Mgt::parse(&b).unwrap().read(0).is_err(), "{n}");
    }
    // Header length past what the sectors hold.
    let mut b = one_file(&[0], 100);
    b[slot_off(0) + 212..slot_off(0) + 214].copy_from_slice(&502u16.to_le_bytes());
    assert!(Mgt::parse(&b).unwrap().read(0).is_err());
    b[slot_off(0) + 212..slot_off(0) + 214].copy_from_slice(&501u16.to_le_bytes());
    assert_eq!(Mgt::parse(&b).unwrap().read(0).unwrap().len(), 501);
}

#[test]
fn odd_entries_are_listed_and_kept() {
    let (mut b, _, _, _) = sample();
    for (slot, garbage) in [(2usize, 14u8), (4, 0x8F), (5, 0x40)] {
        b[slot_off(slot)] = garbage;
        b[slot_off(slot) + 15] = 0xFF; // claims sectors 0..8 in its map
    }
    let m = Mgt::parse(&b).unwrap();
    let e = m.entries();
    assert_eq!(e.len(), 6);
    for i in [2usize, 4, 5] {
        assert!(e[i].odd, "{i}");
        assert!(m.read(i).is_err(), "{i}");
    }
    assert!(!is_mgt(&b));
    let mut w = m.clone();
    assert!(w.rename(2, b"x").is_err());
    assert!(w.delete(&[4]).is_err());
    assert!(w.set_params(5, 4, 1, 2).is_err());
    assert_eq!(w.to_bytes(), b);
    // A new file skips the odd slots and every sector their maps claim.
    w.save(&MgtFile::code(b"new", 30000, vec![1; 10])).unwrap();
    let e = w.entries();
    let n = e.iter().find(|e| e.name == name10(b"new")).unwrap();
    assert_eq!(n.slot, 6);
    assert_eq!((n.first_track, n.first_sector), addr(98));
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

fn exercise(b: &[u8]) {
    let _ = is_mgt(b);
    if let Ok(m) = Mgt::parse(b) {
        let _ = m.free_bytes();
        let n = m.entries().len();
        for i in 0..n + 1 {
            let _ = m.read(i);
            if let Ok(f) = m.load(i) {
                let _ = f.to_zx();
                let _ = f.to_mdos();
                let _ = f.to_plus3();
            }
        }
        // Writes on a damaged image: errors are fine, panics and hangs not.
        let mut w = m.clone();
        let _ = w.save(&MgtFile::code(b"fz", 1, vec![7; 1500]));
        let _ = w.rename(0, b"r");
        let _ = w.set_params(0, 4, 1, 2);
        let all: Vec<usize> = (0..n).collect();
        let _ = w.delete(&all);
        let _ = w.free_bytes();
    }
}

#[test]
fn fuzz_never_panics() {
    let mut r = Rng(0x9E37_79B9_7F4A_7C15);
    for len in [0usize, 1, 511, 512, 10240, IMAGE_LEN] {
        let b: Vec<u8> = (0..len).map(|_| r.next() as u8).collect();
        exercise(&b);
    }
    let (good, _, _, _) = sample();
    for round in 0..200 {
        let mut b = good.clone();
        let hits = 1 + (r.next() % 64) as usize;
        for _ in 0..hits {
            // Mostly the directory sectors and the first data sectors.
            let i = match round % 3 {
                0 => (r.next() as usize) % b.len(),
                1 => slot_off((r.next() as usize) % 6) + (r.next() as usize) % 256,
                _ => off(4, 1) + (r.next() as usize) % (4 * SEC),
            };
            b[i] = r.next() as u8;
        }
        exercise(&b);
        let cut = (r.next() as usize) % b.len();
        exercise(&b[..cut]);
    }
    // Random directory, random links.
    for _ in 0..20 {
        let mut b = vec![0u8; IMAGE_LEN];
        for x in &mut b[..30 * SEC] {
            *x = r.next() as u8;
        }
        for k in 0..1600 {
            b[k * SEC + 510] = r.next() as u8 % 0xD2;
            b[k * SEC + 511] = r.next() as u8 % 12;
        }
        exercise(&b);
    }
}

// ---------------------------------------------------------------- writing

fn map_bits(b: &[u8], slot: usize) -> Vec<usize> {
    let o = slot_off(slot) + 15;
    (0..1560).filter(|&i| b[o + i / 8] & (1 << (i % 8)) != 0).collect()
}

#[test]
fn save_writes_gdos_layout() {
    let mut m = Mgt::blank();
    let prog = basic();
    m.save(&MgtFile::program(b"run", 10, 12, prog.clone())).unwrap();
    let code = pattern(1100, 9);
    m.save(&MgtFile::code(b"code", 40000, code.clone())).unwrap();
    let b = m.to_bytes();
    let e = &b[slot_off(0)..slot_off(0) + 256];
    assert_eq!(e[0], 1);
    assert_eq!(&e[1..11], b"run       ");
    assert_eq!(&e[11..15], &[0, 1, 4, 1], "count big-endian, track 4 sector 1");
    assert_eq!(map_bits(&b, 0), [0]);
    assert_eq!(&e[210..220], &tape_tail(0, 12, 23755, 12, 10)[..]);
    assert!(e[220..].iter().all(|&x| x == 0));
    let o = off(4, 1);
    assert_eq!(&b[o..o + 9], &e[211..220], "header copy in the first sector");
    assert_eq!(&b[o + 9..o + 21], &prog[..]);
    assert_eq!(&b[o + 510..o + 512], &[0, 0], "last sector");
    let e = &b[slot_off(1)..slot_off(1) + 256];
    assert_eq!(e[0], 4);
    assert_eq!(&e[11..15], &[0, 3, 4, 2], "1109 bytes = 3 sectors from 4/2");
    assert_eq!(map_bits(&b, 1), [1, 2, 3]);
    assert_eq!(&e[210..220], &tape_tail(3, 1100, 40000, 0xFFFF, 0)[..]);
    assert_eq!(&b[off(4, 2) + 510..off(4, 2) + 512], &[4, 3]);
    assert_eq!(&b[off(4, 3) + 510..off(4, 3) + 512], &[4, 4]);
    assert_eq!(&b[off(4, 4) + 510..off(4, 4) + 512], &[0, 0]);
    let m = Mgt::parse(&b).unwrap();
    assert_eq!(m.read(0).unwrap(), prog);
    assert_eq!(m.read(1).unwrap(), code);
    assert_eq!(m.free_bytes(), ((1560 - 4) * 510) as u64);
}

#[test]
fn save_spans_both_sides_and_roundtrips_any_type() {
    let mut m = Mgt::blank();
    // 770 sectors: all of side 0 (760) and 10 on side 1.
    let big = MgtFile { name: b"big".to_vec(), typ: 10, tail: [0; 46], data: pattern(770 * 510, 2) };
    m.save(&big).unwrap();
    let e = &m.entries()[0];
    assert_eq!(e.sectors, 770);
    assert_eq!(m.read(0).unwrap(), big.data);
    let b = m.to_bytes();
    assert_eq!(&b[off(79, 10) + 510..off(79, 10) + 512], &[0x80, 1], "side 0 → side 1");
    assert_eq!(&b[off(0x80, 10) + 510..off(0x80, 10) + 512], &[0, 0]);
    // Snapshot with registers in the directory: load + save is exact.
    let (s, _, _, _) = sample();
    let src = Mgt::parse(&s).unwrap();
    let snap = src.load(2).unwrap();
    assert_eq!((snap.typ, snap.tail[30], snap.data.len()), (5, 0x34, 49152));
    m.save(&snap).unwrap();
    let e = m.entries();
    assert_eq!((e[1].typ, e[1].tail, e[1].sectors), (5, src.entries()[2].tail, 97));
    assert_eq!(m.read(1).unwrap(), snap.data);
    // Flags (protected) survive too.
    let c = src.load(1).unwrap();
    assert_eq!((c.typ, c.name.as_slice()), (0x44, &b"Code"[..]));
    m.save(&c).unwrap();
    assert_eq!(m.entries()[2].raw_type, 0x44);
}

#[test]
fn delete_frees_sectors_and_slot_is_reused() {
    let mut m = Mgt::blank();
    let free0 = m.free_bytes();
    m.save(&MgtFile::code(b"a", 1, pattern(1000, 1))).unwrap(); // 2 sectors
    m.save(&MgtFile::code(b"b", 2, pattern(2000, 2))).unwrap(); // 4
    m.save(&MgtFile::code(b"c", 3, pattern(100, 3))).unwrap(); // 1
    assert_eq!(m.free_bytes(), free0 - 7 * 510);
    m.delete(&[1]).unwrap();
    assert_eq!(m.free_bytes(), free0 - 3 * 510);
    let b = m.to_bytes();
    assert_eq!(b[slot_off(1)], 0, "type byte 0 = erased");
    let e = m.entries();
    assert_eq!(e.len(), 2);
    assert_eq!(m.read(1).unwrap(), pattern(100, 3));
    // Slot 1 and the lowest free sectors (2..5) are reused.
    m.save(&MgtFile::code(b"new", 4, pattern(1500, 5))).unwrap();
    let e = m.entries();
    assert_eq!((e[1].slot, e[1].name, e[1].first_track, e[1].first_sector), (1, name10(b"new"), 4, 3));
    assert_eq!(m.read(1).unwrap(), pattern(1500, 5));
    assert!(m.delete(&[9]).is_err());
    m.delete(&[0, 1, 2]).unwrap();
    assert_eq!(m.free_bytes(), free0);
    assert!(m.entries().is_empty());
}

#[test]
fn disk_full_and_too_large_leave_image_unchanged() {
    let mut m = Mgt::blank();
    m.save(&MgtFile::code(b"a", 1, pattern(1000, 1))).unwrap();
    let before = m.to_bytes();
    let room = m.free_bytes() as usize;
    let big = MgtFile { name: b"big".to_vec(), typ: 10, tail: [0; 46], data: pattern(room + 1, 2) };
    assert!(matches!(m.save(&big).unwrap_err(), Error::DiskFull));
    assert!(matches!(m.check_room(&[&big]), Err(Error::DiskFull)));
    assert_eq!(m.to_bytes(), before);
    assert!(matches!(m.save(&MgtFile::code(b"huge", 0, vec![0; 65536])).unwrap_err(), Error::TooLarge));
    assert_eq!(m.to_bytes(), before);
    let fits = MgtFile { name: b"fits".to_vec(), typ: 10, tail: [0; 46], data: pattern(room, 3) };
    m.save(&fits).unwrap();
    assert_eq!(m.free_bytes(), 0);
    assert!(matches!(m.save(&MgtFile::code(b"e", 0, Vec::new())).unwrap_err(), Error::DiskFull));
}

#[test]
fn dir_full_after_80_files() {
    let mut m = Mgt::blank();
    for i in 0..80 {
        m.save(&MgtFile::code(format!("f{i}").as_bytes(), 0, vec![i as u8; 10])).unwrap();
    }
    let before = m.to_bytes();
    let one = MgtFile::code(b"one more", 0, vec![1]);
    assert!(matches!(m.save(&one).unwrap_err(), Error::DirFull));
    assert!(matches!(m.check_room(&[&one]), Err(Error::DirFull)));
    assert_eq!(m.to_bytes(), before);
    assert_eq!(m.read(79).unwrap(), vec![79; 10]);
}

#[test]
fn file_exists_ignores_case_and_padding() {
    let mut m = Mgt::blank();
    m.save(&MgtFile::code(b"Game", 0, vec![1])).unwrap();
    let before = m.to_bytes();
    let err = m.save(&MgtFile::program(b"GAME  ", 0, 1, vec![2])).unwrap_err();
    assert!(err.to_string().contains("exists"), "{err}");
    assert_eq!(m.to_bytes(), before);
    m.save(&MgtFile::code(b"other", 0, vec![1])).unwrap();
    assert!(m.rename(1, b"gAmE").is_err());
    m.rename(0, b"Game").unwrap(); // same name: nothing to do
    m.rename(0, b"Renamed").unwrap();
    assert_eq!(m.entries()[0].name, name10(b"Renamed"));
}

#[test]
fn names_are_sanitized() {
    let mut m = Mgt::blank();
    m.save(&MgtFile::code(b"a\x01b\xFFlonger-than-10", 0, vec![1])).unwrap();
    m.save(&MgtFile::code(b"", 0, vec![1])).unwrap();
    m.save(&MgtFile::code(b"   ", 1, vec![1])).unwrap_err(); // also `_`: exists
    let e = m.entries();
    assert_eq!(e[0].name, *b"a_b_longer");
    assert_eq!(e[1].name, name10(b"_"));
    let f = m.load(0).unwrap();
    assert_eq!(f.name, b"a_b_longer");
}

#[test]
fn set_params_updates_directory_and_header_copy() {
    let mut m = Mgt::blank();
    m.save(&MgtFile::code(b"c", 30000, pattern(600, 1))).unwrap();
    m.set_params(0, 4, 40000, 0).unwrap();
    let b = m.to_bytes();
    let e = &b[slot_off(0)..slot_off(0) + 256];
    assert_eq!(&e[214..216], &40000u16.to_le_bytes());
    assert_eq!(&b[off(4, 1)..off(4, 1) + 9], &e[211..220]);
    assert_eq!(m.entries()[0].param1, 40000);
    // Code → program: autostart line 5, length without variables 600.
    m.set_params(0, 1, 5, 600).unwrap();
    let b = m.to_bytes();
    let e = &b[slot_off(0)..slot_off(0) + 256];
    assert_eq!(e[0], 1);
    // The start is a program's own; nothing of the code header is left.
    assert_eq!(&e[210..220], &tape_tail(0, 600, 23755, 600, 5)[..]);
    assert_eq!(&b[off(4, 1)..off(4, 1) + 9], &e[211..220]);
    assert_eq!(m.read(0).unwrap(), pattern(600, 1), "data stays");
    // Program → code: 216 0xFFFF and no autorun address, not the old line and length.
    m.set_params(0, 4, 32768, 0).unwrap();
    let b = m.to_bytes();
    let e = &b[slot_off(0)..slot_off(0) + 256];
    assert_eq!(&e[210..220], &tape_tail(3, 600, 32768, 0xFFFF, 0)[..]);
    assert_eq!(&b[off(4, 1)..off(4, 1) + 9], &e[211..220]);
    m.set_params(0, 1, 5, 600).unwrap();
    // Not for snapshots or a bad type; the image stays.
    let before = m.to_bytes();
    assert!(m.set_params(0, 5, 0, 0).is_err());
    assert!(m.set_params(0, 0, 0, 0).is_err());
    let snap = MgtFile { name: b"s".to_vec(), typ: 5, tail: [0; 46], data: vec![0; 49152] };
    m.save(&snap).unwrap();
    let before2 = m.to_bytes();
    assert!(m.set_params(1, 4, 0, 0).is_err());
    assert_eq!(m.to_bytes(), before2);
    let _ = before;
}

#[test]
fn set_params_with_broken_first_sector_writes_nothing() {
    let mut b = one_file(&[0], 6);
    b[slot_off(0) + 13] = 90;
    let mut m = Mgt::parse(&b).unwrap();
    assert!(m.set_params(0, 4, 1, 2).is_err());
    assert_eq!(m.to_bytes(), b);
}

#[test]
fn save_never_reuses_claimed_sectors() {
    // File A's map claims sector 0..2; file B's chain runs through 3 and 4
    // although its map says only 3 (damaged map).
    let mut b = vec![0u8; IMAGE_LEN];
    put_entry(&mut b, 0, 4, b"a", &[0, 1, 2], &tape_tail(3, 1, 0, 0, 0));
    put_entry(&mut b, 1, 4, b"b", &[3, 4], &tape_tail(3, 600, 0, 0, 0));
    let o = slot_off(1) + 15;
    b[o] &= !(1 << 4);
    put_chain(&mut b, &[3, 4], &[0; 609]);
    let mut m = Mgt::parse(&b).unwrap();
    assert_eq!(m.free_bytes(), ((1560 - 5) * 510) as u64);
    m.save(&MgtFile::code(b"c", 0, vec![9; 10])).unwrap();
    let e = m.entries();
    assert_eq!((e[2].first_track, e[2].first_sector), addr(5));
}

#[test]
fn delete_keeps_cross_linked_sectors() {
    let mut b = vec![0u8; IMAGE_LEN];
    put_entry(&mut b, 0, 4, b"a", &[0, 1], &tape_tail(3, 600, 0, 0, 0));
    put_chain(&mut b, &[0, 1], &[1; 609]);
    put_entry(&mut b, 1, 4, b"b", &[1], &tape_tail(3, 1, 0, 0, 0));
    let mut m = Mgt::parse(&b).unwrap();
    m.delete(&[0]).unwrap();
    m.save(&MgtFile::code(b"c", 0, vec![9; 1000])).unwrap(); // 2 sectors
    let e = m.entries();
    let c = e.iter().find(|e| e.name == name10(b"c")).unwrap();
    assert_eq!((c.first_track, c.first_sector), addr(0));
    assert_eq!(map_bits(&m.to_bytes(), c.slot as usize), [0, 2], "sector 1 still B's");
}

#[test]
fn extended_directory_is_read_only() {
    let (mut b, prog, _, _) = sample();
    b[slot_off(0) + 255] = 2; // MasterDOS/Betados: 2 more directory tracks
    let mut m = Mgt::parse(&b).unwrap();
    assert!(m.read_only());
    assert_eq!(m.read(0).unwrap(), prog);
    assert!(m.save(&MgtFile::code(b"x", 0, vec![1])).is_err());
    assert!(m.delete(&[0]).is_err());
    assert!(m.rename(0, b"y").is_err());
    assert!(m.set_params(0, 1, 1, 1).is_err());
    assert_eq!(m.to_bytes(), b);
}

// ---------------------------------------------------------------- convert

#[test]
fn to_and_from_tape() {
    let (b, prog, code, _) = sample();
    let m = Mgt::parse(&b).unwrap();
    let z = m.load(0).unwrap().to_zx().unwrap();
    assert_eq!((z.typ, z.start, z.length, z.line), (b'B', 12, 12, Some(10)));
    assert_eq!(&z.body[..12], &prog[..]);
    assert_eq!(&z.body[12..16], &[0x80, 0xAA, 10, 0]);
    assert_eq!(z.name, b"run       ");
    let z = m.load(1).unwrap().to_zx().unwrap();
    assert_eq!((z.typ, z.start, z.length), (b'C', 32768, 1200));
    assert_eq!(&z.body[..1200], &code[..]);
    let err = m.load(2).unwrap().to_zx().unwrap_err();
    assert!(err.to_string().contains("SNP 48k"), "{err}");
    // Back: a program stays a program, code stays code.
    let p = MgtFile::from_zx(&m.load(0).unwrap().to_zx().unwrap());
    assert_eq!((p.typ, p.param1(), p.param2(), p.data.clone()), (1, 10, 12, prog));
    let c = MgtFile::from_zx(&m.load(1).unwrap().to_zx().unwrap());
    assert_eq!((c.typ, c.param1(), c.data.len()), (4, 32768, 1200));
}

#[test]
fn screen_goes_out_as_code() {
    let mut m = Mgt::blank();
    let mut s = MgtFile::code(b"pic", 16384, pattern(6912, 1));
    s.typ = 7;
    m.save(&s).unwrap();
    let e = &m.entries()[0];
    assert_eq!((e.typ, e.length, e.param1), (7, 6912, 16384));
    assert_eq!(m.to_bytes()[slot_off(0) + 211], 3, "tape type code");
    let z = m.load(0).unwrap().to_zx().unwrap();
    assert_eq!((z.typ, z.start, z.length), (b'C', 16384, 6912));
    let p3 = m.load(0).unwrap().to_plus3().unwrap();
    let h = p3.header.unwrap();
    assert_eq!((h.typ, h.length, h.param1), (3, 6912, 16384));
}

#[test]
fn arrays_keep_their_type() {
    let mut m = Mgt::blank();
    let a = MgtFile::tape(2, b"arr", 0xC100, 0, vec![1, 2, 3]).unwrap();
    m.save(&a).unwrap();
    let e = &m.entries()[0];
    assert_eq!((e.typ, e.param1), (3, 0xC100));
    let md = m.load(0).unwrap().to_mdos().unwrap();
    assert_eq!((md.typ, md.param1), (b'C', 0xC100));
    let back = MgtFile::from_mdos(&md);
    assert_eq!((back.typ, back.param1()), (3, 0xC100));
    let bs = m.load(0).unwrap().to_bsdos().unwrap();
    assert_eq!((bs.typ, bs.param1), (2, 0xC100));
    assert!(MgtFile::tape(4, b"x", 0, 0, vec![]).is_err());
}

#[test]
fn to_and_from_mdos_plus3_bsdos() {
    let (b, prog, code, _) = sample();
    let m = Mgt::parse(&b).unwrap();
    let md = m.load(0).unwrap().to_mdos().unwrap();
    assert_eq!((md.typ, md.param1, md.param2, md.data.clone()), (b'P', 10, 12, prog.clone()));
    let back = MgtFile::from_mdos(&md);
    assert_eq!((back.typ, back.param1(), back.param2()), (1, 10, 12));
    let md = m.load(1).unwrap().to_mdos().unwrap();
    assert_eq!((md.typ, md.param1, md.data.clone()), (b'B', 32768, code.clone()));
    let p3 = m.load(0).unwrap().to_plus3().unwrap();
    let h = p3.header.unwrap();
    assert_eq!((h.typ, h.length, h.param1, h.param2), (0, 12, 10, 12));
    let back = MgtFile::from_plus3(&p3, 0);
    assert_eq!((back.typ, back.param1(), back.param2(), back.data), (1, 10, 12, prog));
    let bs = m.load(1).unwrap().to_bsdos().unwrap();
    assert_eq!((bs.typ, bs.param1, bs.has_header), (3, 32768, true));
    let back = MgtFile::from_bsdos(&bs, 0);
    assert_eq!((back.typ, back.param1(), back.data), (4, 32768, code));
    // A headerless BS-DOS block / +3 file becomes code at the given address.
    let mut raw = bs.clone();
    raw.has_header = false;
    assert_eq!(MgtFile::from_bsdos(&raw, 25000).param1(), 25000);
    assert!(m.load(2).unwrap().to_mdos().is_err(), "snapshot refused");
}

// ---------------------------------------------------------------- sample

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

/// The user's sample (read-only; a temp copy is read): every file reads
/// at its directory length, the program walks as BASIC.
#[test]
#[ignore]
fn sample_dt_tool() {
    let src = std::path::Path::new(r"C:\zxdev\tools\emuls\Unreal\soft\DT+Tool.mgt");
    if !src.exists() {
        eprintln!("sample not found, skipped");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let copy = dir.path().join("sample.mgt");
    std::fs::copy(src, &copy).unwrap();
    let b = std::fs::read(&copy).unwrap();
    assert_eq!(b.len(), 819200);
    assert!(is_mgt(&b));
    let m = Mgt::parse(&b).unwrap();
    assert!(!m.read_only());
    let e = m.entries();
    assert_eq!(e.len(), 2);
    assert_eq!((e[0].typ, e[0].name, e[0].sectors, e[0].length), (1, *b"DT+ TOOL  ", 1, 270));
    assert_eq!((e[0].param1, e[0].param2), (0, 270), "LINE 0, no variables");
    assert_eq!((e[1].typ, e[1].name, e[1].sectors, e[1].length), (4, *b"dt+.cde   ", 7, 3200));
    assert_eq!(e[1].param1, 30000);
    for (i, e) in e.iter().enumerate() {
        assert_eq!(m.read(i).unwrap().len(), e.length as usize, "{i}");
    }
    let prog = m.read(0).unwrap();
    assert_eq!(basic_lines(&prog)[0], 10);
    assert_eq!(m.free_bytes(), ((1560 - 8) * 510) as u64);
    // Loading every file and saving it on a blank disk gives the same bytes.
    let mut n = Mgt::blank();
    for i in 0..e.len() {
        n.save(&m.load(i).unwrap()).unwrap();
    }
    let nb = n.to_bytes();
    for i in 0..2 {
        let o = slot_off(i);
        assert_eq!(&nb[o..o + 256], &b[o..o + 256], "entry {i}");
    }
    assert_eq!(&nb[off(4, 1)..off(5, 1)], &b[off(4, 1)..off(5, 1)], "data sectors of track 4");
}
