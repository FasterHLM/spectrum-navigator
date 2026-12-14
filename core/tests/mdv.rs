//! QL Microdrive cartridges (QLay `.mdv`, 255 × 686 bytes): built here
//! byte by byte (the layout of MAME's `microdrv.cpp`, checksums 0x0F0F +
//! byte sum, little-endian), then parsed, read, written and damaged.

use zxsn_core::qdos::mdv::{checksum, is_mdv, Mdv, MDV_LEN, REC_LEN, SECTORS};
use zxsn_core::qdos::QdosFile;
use zxsn_core::Error;

const DATA: usize = 52;

fn rec(b: &[u8], r: usize) -> &[u8] {
    &b[r * REC_LEN..(r + 1) * REC_LEN]
}

/// A cartridge under construction: records in tape order, sector numbers
/// ascending (QLay) or 0 then descending (as some tools write them).
struct Cart {
    b: Vec<u8>,
    /// Record of each sector number.
    at: Vec<Option<usize>>,
    map: Vec<(u8, u8)>,
    last: (u8, u8),
    dir: Vec<u8>,
    dir_sectors: Vec<u8>,
}

fn set_csum(r: &mut [u8], from: usize, to: usize) {
    let c = checksum(&r[from..to]);
    r[to..to + 2].copy_from_slice(&c.to_le_bytes());
}

impl Cart {
    fn new(name: &[u8; 10], descending: bool) -> Cart {
        let mut b = vec![0u8; MDV_LEN];
        let mut at = vec![None; 256];
        for r in 0..SECTORS {
            let sno = if descending && r > 0 { 255 - r } else { r } as u8;
            let x = &mut b[r * REC_LEN..(r + 1) * REC_LEN];
            x[10] = 0xFF;
            x[11] = 0xFF;
            x[12] = 0xFF;
            x[13] = sno;
            x[14..24].copy_from_slice(name);
            x[24] = 0x12;
            x[25] = 0x34;
            set_csum(x, 12, 26);
            x[38] = 0xFF;
            x[39] = 0xFF;
            x[40] = 0xFD;
            set_csum(x, 40, 42);
            x[50] = 0xFF;
            x[51] = 0xFF;
            set_csum(x, 52, 564);
            x[566..].fill(0x5A);
            at[sno as usize] = Some(r);
        }
        let mut map = vec![(0xFD, 0); SECTORS];
        map[0] = (0xF8, 0);
        Cart { b, at, map, last: (0, 0), dir: vec![0; 64], dir_sectors: vec![] }
    }

    fn rec_mut(&mut self, sno: u8) -> &mut [u8] {
        let r = self.at[sno as usize].unwrap();
        &mut self.b[r * REC_LEN..(r + 1) * REC_LEN]
    }

    fn put(&mut self, sno: u8, fno: u8, bno: u8, data: &[u8]) {
        let x = self.rec_mut(sno);
        x[40] = fno;
        x[41] = bno;
        set_csum(x, 40, 42);
        x[DATA..DATA + 512].fill(0);
        x[DATA..DATA + data.len()].copy_from_slice(data);
        set_csum(x, 52, 564);
        self.map[sno as usize] = (if fno == 0x80 { 0xF8 } else { fno }, bno);
    }

    /// File `n` in `sectors` (by block), with its directory entry.
    fn file(&mut self, n: u8, name: &[u8], typ: u8, ds: u32, data: &[u8], sectors: &[u8]) {
        let e = entry(data.len() + 64, typ, ds, name);
        let mut stored = e.clone();
        stored.extend_from_slice(data);
        assert_eq!(stored.len().div_ceil(512), sectors.len());
        for (k, c) in stored.chunks(512).enumerate() {
            self.put(sectors[k], n, k as u8, c);
        }
        let at = n as usize * 64;
        if self.dir.len() < at + 64 {
            self.dir.resize(at + 64, 0);
        }
        self.dir[at..at + 64].copy_from_slice(&e);
    }

    fn build(&mut self) -> Vec<u8> {
        let len = self.dir.len() as u32;
        self.dir[0..4].copy_from_slice(&len.to_be_bytes());
        let need = self.dir.len().div_ceil(512);
        let secs: Vec<u8> = if self.dir_sectors.is_empty() { (1..=need as u8).collect() } else { self.dir_sectors.clone() };
        let dir = self.dir.clone();
        for (k, c) in dir.chunks(512).enumerate() {
            self.put(secs[k], 0, k as u8, c);
        }
        let mut m = vec![0u8; 512];
        for (i, &(f, b)) in self.map.iter().enumerate() {
            m[2 * i] = f;
            m[2 * i + 1] = b;
        }
        m[510] = self.last.0;
        m[511] = self.last.1;
        self.put(0, 0x80, 0, &m);
        self.b.clone()
    }
}

fn entry(len: usize, typ: u8, ds: u32, name: &[u8]) -> Vec<u8> {
    let mut e = vec![0u8; 64];
    e[0..4].copy_from_slice(&(len as u32).to_be_bytes());
    e[5] = typ;
    e[6..10].copy_from_slice(&ds.to_be_bytes());
    e[0x0E..0x10].copy_from_slice(&(name.len() as u16).to_be_bytes());
    e[0x10..0x10 + name.len()].copy_from_slice(name);
    e
}

fn pattern(len: usize, seed: u8) -> Vec<u8> {
    (0..len).map(|i| (i as u8).wrapping_mul(7).wrapping_add(seed)).collect()
}

/// `boot` (1 sector), `game_exe` (executable, 3 sectors, scattered), `text`.
fn sample(descending: bool) -> (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>) {
    let mut c = Cart::new(b"GAMES     ", descending);
    let (boot, game, text) = (b"10 LRUN mdv1_game".to_vec(), pattern(1200, 3), pattern(700, 9));
    c.file(1, b"boot", 0, 0, &boot, &[10]);
    c.file(2, b"game_exe", 1, 4096, &game, &[40, 20, 30]);
    c.file(3, b"text", 0, 0, &text, &[100, 99]);
    (c.build(), boot, game, text)
}

/// Every formatted record's three checksums are right.
fn all_checksums_ok(b: &[u8]) -> bool {
    (0..SECTORS).all(|r| {
        let x = rec(b, r);
        if x[10] != 0xFF || x[11] != 0xFF {
            return true;
        }
        let ok = |from: usize, to: usize| checksum(&x[from..to]).to_le_bytes() == x[to..to + 2];
        ok(12, 26) && ok(40, 42) && ok(52, 564)
    })
}

fn record_of(b: &[u8], sno: u8) -> usize {
    (0..SECTORS).find(|&r| rec(b, r)[10] == 0xFF && rec(b, r)[13] == sno).unwrap()
}

/// Map entry of sector `s` as stored in sector 0.
fn map_of(b: &[u8], s: u8) -> (u8, u8) {
    let m = &rec(b, record_of(b, 0))[DATA..];
    (m[2 * s as usize], m[2 * s as usize + 1])
}

#[test]
fn checksum_is_0f0f_plus_byte_sum() {
    assert_eq!(checksum(&[]), 0x0F0F);
    assert_eq!(checksum(&[0x80, 0]), 0x0F8F);
    assert_eq!(checksum(&[0xFF; 512]), (0x0F0Fu32 + 0xFF * 512) as u16);
}

#[test]
fn parses_synthetic_cartridge() {
    for desc in [false, true] {
        let (b, boot, game, text) = sample(desc);
        assert!(is_mdv(&b));
        let m = Mdv::parse(&b).unwrap();
        assert_eq!(m.label(), b"GAMES");
        let e = m.entries();
        assert_eq!(e.len(), 3);
        assert_eq!((e[0].name.as_slice(), e[0].file, e[0].length), (&b"boot"[..], 1, boot.len() as u32));
        assert_eq!((e[1].typ, e[1].data_space), (1, 4096));
        assert_eq!(m.read(0).unwrap(), boot);
        assert_eq!(m.read(1).unwrap(), game);
        assert_eq!(m.read(2).unwrap(), text);
        // 255 sectors: map, directory and 6 file sectors used.
        assert_eq!(m.free_bytes(), (255 - 1 - 1 - 6) * 512);
        assert!(!m.read_only());
        assert_eq!(m.to_bytes(), b);
        let f = m.load(1).unwrap();
        assert_eq!((f.name.as_slice(), f.typ, f.data_space, f.data), (&b"game_exe"[..], 1, 4096, game));
    }
}

#[test]
fn not_mdv() {
    assert!(!is_mdv(&[]));
    assert!(!is_mdv(&vec![0; MDV_LEN]));
    let (mut b, ..) = sample(false);
    b.push(0);
    assert!(!is_mdv(&b));
    assert!(Mdv::parse(&b).is_err());
    assert!(Mdv::parse(&vec![0; MDV_LEN]).is_err());
}

#[test]
fn header_checksums_are_not_required() {
    // Real cartridges carry sector headers whose checksum was made for
    // another sector number; the map and the blocks are what count.
    let (mut b, _, game, _) = sample(true);
    for r in 0..SECTORS {
        b[r * REC_LEN + 26] ^= 0x55;
    }
    let m = Mdv::parse(&b).unwrap();
    assert_eq!(m.read(1).unwrap(), game);
}

#[test]
fn unformatted_sectors_are_absent_and_not_free() {
    let mut c = Cart::new(b"SHORT     ", false);
    c.file(1, b"a", 0, 0, &[1; 10], &[5]);
    for s in 200..255u8 {
        c.map[s as usize] = (0xFF, 0);
    }
    let mut b = c.build();
    for s in 200..255u8 {
        let r = record_of(&b, s);
        b[r * REC_LEN..(r + 1) * REC_LEN].fill(0);
    }
    let m = Mdv::parse(&b).unwrap();
    assert_eq!(m.free_bytes(), (200 - 3) * 512);
    // A map that sends a block to a missing sector fails that file only.
    let mut c = Cart::new(b"SHORT     ", false);
    c.file(1, b"a", 0, 0, &[1; 10], &[5]);
    c.file(2, b"b", 0, 0, &[2; 10], &[250]);
    let mut b = c.build();
    let r = record_of(&b, 250);
    b[r * REC_LEN..(r + 1) * REC_LEN].fill(0);
    let m = Mdv::parse(&b).unwrap();
    assert_eq!(m.read(0).unwrap(), vec![1; 10]);
    assert!(m.read(1).is_err());
}

#[test]
fn damaged_map_and_directory_are_errors() {
    let (b, ..) = sample(false);
    let r0 = record_of(&b, 0);
    // Map data checksum.
    let mut x = b.clone();
    x[r0 * REC_LEN + DATA + 100] ^= 1;
    assert!(Mdv::parse(&x).is_err());
    // Map block header.
    let mut x = b.clone();
    x[r0 * REC_LEN + 40] = 0x81;
    assert!(Mdv::parse(&x).is_err());
    // No sector 0.
    let mut x = b.clone();
    x[r0 * REC_LEN + 10] = 0;
    assert!(Mdv::parse(&x).is_err());
    // A sector number twice.
    let mut x = b.clone();
    x[record_of(&b, 7) * REC_LEN + 13] = 8;
    assert!(Mdv::parse(&x).is_err());
    // Sector number 255.
    let mut x = b.clone();
    x[record_of(&b, 7) * REC_LEN + 13] = 255;
    assert!(Mdv::parse(&x).is_err());
    // Directory data checksum.
    let mut x = b.clone();
    x[record_of(&b, 1) * REC_LEN + DATA + 70] ^= 1;
    assert!(Mdv::parse(&x).is_err());
    // Directory length not a multiple of 64 / past its sectors / too short.
    for len in [100u32, 513, 32, 0] {
        let mut c = Cart::new(b"X         ", false);
        c.file(1, b"a", 0, 0, &[1; 10], &[5]);
        let mut x = c.build();
        let r = record_of(&x, 1) * REC_LEN;
        x[r + DATA..r + DATA + 4].copy_from_slice(&len.to_be_bytes());
        let c = checksum(&x[r + 52..r + 564]);
        x[r + 564..r + 566].copy_from_slice(&c.to_le_bytes());
        assert!(Mdv::parse(&x).is_err(), "{len}");
    }
    // Directory blocks missing (block 1 of 2) or doubled.
    let mut c = Cart::new(b"X         ", false);
    for n in 1..10u8 {
        c.file(n, b"f", 0, 0, &[n], &[10 + n]);
    }
    c.dir_sectors = vec![1, 2];
    let good = c.build();
    assert_eq!(Mdv::parse(&good).unwrap().entries().len(), 9);
    let mut x = good.clone();
    let r0 = record_of(&x, 0) * REC_LEN;
    x[r0 + DATA + 4] = 0;
    x[r0 + DATA + 5] = 0;
    let cs = checksum(&x[r0 + 52..r0 + 564]);
    x[r0 + 564..r0 + 566].copy_from_slice(&cs.to_le_bytes());
    assert!(Mdv::parse(&x).is_err(), "block 0 twice");
    let mut x = good;
    x[r0 + DATA + 4] = 0xFD;
    x[r0 + DATA + 5] = 0;
    let cs = checksum(&x[r0 + 52..r0 + 564]);
    x[r0 + 564..r0 + 566].copy_from_slice(&cs.to_le_bytes());
    assert!(Mdv::parse(&x).is_err(), "block 1 missing");
    // Map entry 0 not the map's.
    let mut x = Cart::new(b"X         ", false).build();
    let r0 = record_of(&x, 0) * REC_LEN;
    x[r0 + DATA] = 0xFD;
    let cs = checksum(&x[r0 + 52..r0 + 564]);
    x[r0 + 564..r0 + 566].copy_from_slice(&cs.to_le_bytes());
    assert!(Mdv::parse(&x).is_err());
}

#[test]
fn damaged_files_fail_alone() {
    let (b, boot, _, text) = sample(false);
    // Data checksum of game_exe block 1 (sector 20).
    let mut x = b.clone();
    x[record_of(&b, 20) * REC_LEN + DATA + 3] ^= 0x10;
    let m = Mdv::parse(&x).unwrap();
    assert!(m.read(1).is_err());
    assert_eq!(m.read(0).unwrap(), boot);
    assert_eq!(m.read(2).unwrap(), text);
    // Block header naming another file than the map does.
    let mut x = b.clone();
    let r = record_of(&b, 30) * REC_LEN;
    x[r + 40] = 3;
    let cs = checksum(&x[r + 40..r + 42]);
    x[r + 42..r + 44].copy_from_slice(&cs.to_le_bytes());
    assert!(Mdv::parse(&x).unwrap().read(1).is_err());
    // Block header checksum.
    let mut x = b.clone();
    x[record_of(&b, 100) * REC_LEN + 42] ^= 1;
    let m = Mdv::parse(&x).unwrap();
    assert!(m.read(2).is_err());
    assert_eq!(m.read(0).unwrap(), boot);
    // A block missing from the map.
    let mut c = Cart::new(b"X         ", false);
    c.file(1, b"a", 0, 0, &[1; 900], &[5, 6]);
    c.map[6] = (0xFD, 0);
    assert!(Mdv::parse(&c.build()).unwrap().read(0).is_err());
}

#[test]
fn deleted_entries_and_stale_blocks_are_ignored() {
    // QDOS deletes by zeroing the entry's length and name length (the name
    // stays) and freeing the map; the old block headers stay.
    let (b, ..) = sample(false);
    let mut m = Mdv::parse(&b).unwrap();
    m.delete(&[1]).unwrap();
    let e = m.entries();
    assert_eq!(e.iter().map(|e| e.name.clone()).collect::<Vec<_>>(), vec![b"boot".to_vec(), b"text".to_vec()]);
    let x = m.to_bytes();
    for s in [40u8, 20, 30] {
        assert_eq!(map_of(&x, s), (0xFD, 0));
        assert_eq!(rec(&x, record_of(&x, s))[40..42], [0xFD, 0], "block header freed");
    }
    assert!(all_checksums_ok(&x));
    assert_eq!(m.free_bytes(), (255 - 2 - 3) * 512);
}

#[test]
fn save_writes_blocks_map_directory_and_checksums() {
    let (b, boot, game, text) = sample(false);
    let mut m = Mdv::parse(&b).unwrap();
    let data = pattern(2000, 77);
    m.save(&QdosFile::exec(b"new_exe", 1234, data.clone())).unwrap();
    let x = m.to_bytes();
    assert!(all_checksums_ok(&x));
    let back = Mdv::parse(&x).unwrap();
    let e = back.entries();
    assert_eq!(e.len(), 4);
    let n = e.iter().position(|e| e.name == b"new_exe").unwrap();
    assert_eq!((e[n].file, e[n].typ, e[n].data_space), (4, 1, 1234));
    assert_eq!(back.read(n).unwrap(), data);
    assert_eq!((back.read(0).unwrap(), back.read(1).unwrap(), back.read(2).unwrap()), (boot, game, text));
    assert_eq!(back.free_bytes(), (255 - 2 - 6 - 5) * 512);
    // The header copy at the start of the file is the entry.
    let first = (0..255u8).find(|&s| map_of(&x, s) == (4, 0)).unwrap();
    assert_eq!(rec(&x, record_of(&x, first))[DATA..DATA + 64], e[n].raw);
    // The map's last pair names the last sector given out.
    let last = (0..255u8).filter(|&s| map_of(&x, s).0 == 4).max().unwrap();
    assert_eq!(map_of(&x, 255).1, last);
}

#[test]
fn save_reuses_a_deleted_slot_and_clears_stale_headers() {
    let (b, ..) = sample(false);
    let mut m = Mdv::parse(&b).unwrap();
    m.delete(&[0]).unwrap();
    // A stale block of file 1 left by QDOS in a free sector.
    let mut x = m.to_bytes();
    let r = record_of(&x, 150) * REC_LEN;
    x[r + 40] = 1;
    x[r + 41] = 0;
    let cs = checksum(&x[r + 40..r + 42]);
    x[r + 42..r + 44].copy_from_slice(&cs.to_le_bytes());
    let mut m = Mdv::parse(&x).unwrap();
    m.save(&QdosFile::data(b"again", vec![9; 30])).unwrap();
    let e = m.entries();
    assert_eq!(e[0].name, b"again");
    assert_eq!(e[0].file, 1);
    let y = m.to_bytes();
    assert_eq!(map_of(&y, 150), (0xFD, 0));
    assert_eq!(rec(&y, record_of(&y, 150))[40], 0xFD, "stale header cleared");
    assert!(all_checksums_ok(&y));
}

#[test]
fn directory_grows_into_a_new_sector() {
    let mut m = Mdv::blank(b"EMPTY");
    assert_eq!(m.entries().len(), 0);
    for i in 0..9 {
        m.save(&QdosFile::data(format!("f{i}").as_bytes(), vec![i as u8; 10])).unwrap();
    }
    let x = m.to_bytes();
    let dirs = (0..255u8).filter(|&s| map_of(&x, s).0 == 0).count();
    assert_eq!(dirs, 2, "10 entries of 64 bytes need two sectors");
    let back = Mdv::parse(&x).unwrap();
    assert_eq!(back.entries().len(), 9);
    for i in 0..9 {
        assert_eq!(back.read(i).unwrap(), vec![i as u8; 10]);
    }
}

#[test]
fn blank_cartridge_layout() {
    let m = Mdv::blank(b"NEW");
    let b = m.to_bytes();
    assert_eq!(b.len(), MDV_LEN);
    assert!(is_mdv(&b));
    assert!(all_checksums_ok(&b));
    assert_eq!(m.label(), b"NEW");
    assert_eq!(&rec(&b, 3)[14..24], b"NEW       ");
    assert_eq!(map_of(&b, 0), (0xF8, 0));
    assert_eq!(map_of(&b, 1), (0, 0));
    assert_eq!(m.free_bytes(), 253 * 512);
}

#[test]
fn full_cartridge_and_clash_leave_bytes_unchanged() {
    let (b, ..) = sample(false);
    let mut m = Mdv::parse(&b).unwrap();
    assert!(matches!(m.save(&QdosFile::data(b"big", vec![0; 247 * 512])), Err(Error::DiskFull)));
    assert_eq!(m.to_bytes(), b);
    assert!(m.save(&QdosFile::data(b"BOOT", vec![1])).is_err(), "names ignore case");
    assert!(m.rename(0, b"TEXT").is_err());
    assert_eq!(m.to_bytes(), b);
    // What fits exactly fits.
    m.save(&QdosFile::data(b"big", vec![0; 247 * 512 - 64])).unwrap();
    assert_eq!(m.free_bytes(), 0);
    assert!(matches!(m.save(&QdosFile::data(b"x", vec![])), Err(Error::DiskFull)));
}

#[test]
fn rename_params_and_label() {
    let (b, boot, game, _) = sample(true);
    let mut m = Mdv::parse(&b).unwrap();
    m.rename(1, b"other_exe").unwrap();
    m.set_params(1, 1, 999).unwrap();
    m.set_label(b"RELABEL").unwrap();
    let x = m.to_bytes();
    assert!(all_checksums_ok(&x), "headers rewritten with right checksums");
    let back = Mdv::parse(&x).unwrap();
    assert_eq!(back.label(), b"RELABEL");
    let e = back.entries();
    assert_eq!((e[1].name.as_slice(), e[1].data_space), (&b"other_exe"[..], 999));
    assert_eq!(back.read(1).unwrap(), game);
    assert_eq!(back.read(0).unwrap(), boot);
    for r in 0..SECTORS {
        assert_eq!(&rec(&x, r)[14..24], b"RELABEL   ");
    }
    // The same values write nothing.
    let before = m.to_bytes();
    m.rename(1, b"other_exe").unwrap();
    m.set_label(b"RELABEL").unwrap();
    m.set_params(1, 1, 999).unwrap();
    assert_eq!(m.to_bytes(), before);
}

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
    let _ = is_mdv(b);
    if let Ok(mut m) = Mdv::parse(b) {
        for i in 0..m.entries().len() {
            let _ = m.read(i);
            let _ = m.load(i);
        }
        let _ = m.free_bytes();
        let _ = m.label();
        let before = m.to_bytes();
        let r = m.save(&QdosFile::data(b"fuzz", vec![1; 700]));
        if r.is_err() {
            assert_eq!(m.to_bytes(), before, "failed save changed bytes");
        }
        let _ = m.rename(0, b"zz");
        let _ = m.set_params(0, 1, 5);
        let _ = m.delete(&[0]);
        let _ = m.set_label(b"F");
    }
}

#[test]
fn fuzz_never_panics() {
    let (b, ..) = sample(false);
    let mut rng = Rng(0x1234_5678_9ABC_DEF1);
    let hot: Vec<usize> = (0..SECTORS).flat_map(|r| (0..60).map(move |k| r * REC_LEN + k)).collect();
    for _ in 0..300 {
        let mut x = b.clone();
        for _ in 0..1 + rng.next() % 6 {
            let p = if rng.next().is_multiple_of(2) {
                hot[(rng.next() as usize) % hot.len()]
            } else {
                // Inside the map or the directory data.
                let s = (rng.next() % 2) as u8;
                record_of(&b, s) * REC_LEN + DATA + (rng.next() as usize) % 512
            };
            x[p] = rng.next() as u8;
        }
        // Keep the map and directory data checksums right half of the time,
        // so damaged contents (not only checksums) are parsed.
        if rng.next().is_multiple_of(2) {
            for s in [0u8, 1] {
                if let Some(r) = (0..SECTORS).find(|&r| x[r * REC_LEN + 10] == 0xFF && x[r * REC_LEN + 13] == s) {
                    let o = r * REC_LEN;
                    let cs = checksum(&x[o + 52..o + 564]);
                    x[o + 564..o + 566].copy_from_slice(&cs.to_le_bytes());
                    let cs = checksum(&x[o + 40..o + 42]);
                    x[o + 42..o + 44].copy_from_slice(&cs.to_le_bytes());
                }
            }
        }
        exercise(&x);
    }
}

/// Every `.mdv` under `ZXSN_SOFT` (the zxart folder), read through temp
/// copies: how many open, how many files read, the errors.
#[test]
#[ignore]
fn samples_from_zxart() {
    let Ok(root) = std::env::var("ZXSN_SOFT") else {
        eprintln!("ZXSN_SOFT not set, skipped");
        return;
    };
    fn walk(d: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("mdv")) {
                out.push(p);
            }
        }
    }
    let mut files = Vec::new();
    walk(std::path::Path::new(&root), &mut files);
    let tmp = tempfile::tempdir().unwrap();
    let (mut opened, mut failed, mut read, mut bad) = (0, 0, 0, 0);
    for (i, p) in files.iter().enumerate() {
        let copy = tmp.path().join(format!("{i}.mdv"));
        std::fs::copy(p, &copy).unwrap();
        let b = std::fs::read(&copy).unwrap();
        let name = p.file_name().unwrap().to_string_lossy();
        match Mdv::parse(&b) {
            Ok(m) => {
                opened += 1;
                let e = m.entries();
                let mut errs = Vec::new();
                for (k, en) in e.iter().enumerate() {
                    match m.read(k) {
                        Ok(d) => {
                            assert_eq!(d.len(), en.length as usize);
                            read += 1;
                        }
                        Err(err) => {
                            bad += 1;
                            errs.push(format!("{}: {err}", String::from_utf8_lossy(&en.name)));
                        }
                    }
                }
                eprintln!(
                    "{name}: label {:?}, {} files, {}K free {errs:?}",
                    String::from_utf8_lossy(&m.label()),
                    e.len(),
                    m.free_bytes() / 1024
                );
                // A write on a copy reads back.
                let mut w = m.clone();
                if w.save(&QdosFile::data(b"zxsn_test", vec![0x42; 600])).is_ok() {
                    let back = Mdv::parse(&w.to_bytes()).unwrap();
                    let k = back.entries().iter().position(|x| x.name == b"zxsn_test").unwrap();
                    assert_eq!(back.read(k).unwrap(), vec![0x42; 600]);
                }
            }
            Err(err) => {
                failed += 1;
                eprintln!("{name}: {} bytes, {err}", b.len());
            }
        }
        exercise(&b);
    }
    eprintln!("{} files: {opened} opened, {failed} failed; {read} files read, {bad} failed", files.len());
    assert!(!files.is_empty());
}
