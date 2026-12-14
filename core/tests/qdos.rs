//! Sinclair QL (QDOS) floppy images. Images are built here byte by byte
//! from the layout in qltools (`qltools.h`/`qltools.c`): 80 tracks × 2 sides × 9 sectors × 512, sides
//! interleaved per track; logical sector → physical through the sector
//! table and the per-track skew; sector 0 header and a map of 3 bytes per
//! 3-sector cluster; the directory is file 0 (64-byte entries).

use zxsn_core::qdos::{from_pc, is_qdos, pcfile, sanitize_label, to_pc, Qdos, QdosFile, DD_LEN};
use zxsn_core::Error;

const SEC: usize = 512;
const CB: usize = 1536;
const TABLE: [u8; 18] = [0, 3, 6, 0x80, 0x83, 0x86, 1, 4, 7, 0x81, 0x84, 0x87, 2, 5, 8, 0x82, 0x85, 0x88];

/// Image offset of logical sector `ls` (skew 5).
fn phys(ls: usize) -> usize {
    let t = ls / 18;
    let e = TABLE[ls % 18] as usize;
    let side = e >> 7;
    let s = ((e & 0x7F) + t * 5) % 9;
    ((t * 2 + side) * 9 + s) * SEC
}

fn put_cluster(b: &mut [u8], c: usize, data: &[u8]) {
    for i in 0..3 {
        let o = phys(c * 3 + i);
        let chunk = data.get(i * SEC..data.len().min((i + 1) * SEC)).unwrap_or(&[]);
        b[o..o + SEC].fill(0);
        b[o..o + chunk.len()].copy_from_slice(chunk);
    }
}

fn get_cluster(b: &[u8], c: usize) -> Vec<u8> {
    (0..3).flat_map(|i| b[phys(c * 3 + i)..phys(c * 3 + i) + SEC].to_vec()).collect()
}

fn entry(len: usize, typ: u8, ds: u32, name: &[u8], n: u16) -> Vec<u8> {
    let mut e = vec![0u8; 64];
    e[0..4].copy_from_slice(&(len as u32 + 64).to_be_bytes());
    e[5] = typ;
    e[6..10].copy_from_slice(&ds.to_be_bytes());
    e[14..16].copy_from_slice(&(name.len() as u16).to_be_bytes());
    e[16..16 + name.len()].copy_from_slice(name);
    e[0x34..0x38].copy_from_slice(&0x7102_3417u32.to_be_bytes());
    e[0x38..0x3A].copy_from_slice(&1u16.to_be_bytes());
    e[0x3A..0x3C].copy_from_slice(&n.to_be_bytes());
    e
}

/// A disk under construction: map (owner, block) per cluster, directory
/// bytes and its clusters.
struct Disk {
    b: Vec<u8>,
    map: Vec<(u16, u16)>,
    dir: Vec<u8>,
    dir_clusters: Vec<usize>,
    free_override: Option<u16>,
}

impl Disk {
    fn new() -> Disk {
        let mut b = vec![0u8; DD_LEN];
        b[0..4].copy_from_slice(b"QL5A");
        b[4..14].copy_from_slice(b"TESTDISK  ");
        b[0x0E..0x10].copy_from_slice(&[0x12, 0x34]);
        b[0x10..0x14].copy_from_slice(&7u32.to_be_bytes());
        for (i, w) in [0u16, 1440, 1440, 9, 18, 80, 3, 0, 0, 5].iter().enumerate() {
            b[0x14 + 2 * i..0x16 + 2 * i].copy_from_slice(&w.to_be_bytes());
        }
        b[0x28..0x3A].copy_from_slice(&TABLE);
        let mut map = vec![(0xFDFu16, 0xFFFu16); 480];
        map[0] = (0xF80, 0);
        map[1] = (0, 0);
        Disk { b, map, dir: vec![0; 64], dir_clusters: vec![1], free_override: None }
    }

    /// File `n` (= its directory slot) in `clusters` by block.
    fn file(&mut self, n: u16, name: &[u8], typ: u8, ds: u32, data: &[u8], clusters: &[usize]) {
        let e = entry(data.len(), typ, ds, name, n);
        let at = n as usize * 64;
        if self.dir.len() < at + 64 {
            self.dir.resize(at + 64, 0);
        }
        self.dir[at..at + 64].copy_from_slice(&e);
        let mut stored = vec![0u8; 64]; // header copy left zero, as on the sample
        stored.extend_from_slice(data);
        assert_eq!(clusters.len(), stored.len().div_ceil(CB));
        for (k, &c) in clusters.iter().enumerate() {
            self.map[c] = (n, k as u16);
            put_cluster(&mut self.b, c, stored.get(k * CB..stored.len().min((k + 1) * CB)).unwrap());
        }
    }

    fn build(&self) -> Vec<u8> {
        let mut b = self.b.clone();
        let mut meta = get_cluster(&b, 0);
        for (c, &(o, k)) in self.map.iter().enumerate() {
            meta[0x60 + 3 * c] = (o >> 4) as u8;
            meta[0x61 + 3 * c] = (((o & 15) << 4) as u8) | (k >> 8) as u8;
            meta[0x62 + 3 * c] = k as u8;
        }
        let free = self.map.iter().filter(|m| m.0 & 0xFF0 == 0xFD0).count() as u16 * 3;
        meta[0x14..0x16].copy_from_slice(&self.free_override.unwrap_or(free).to_be_bytes());
        meta[0x22..0x24].copy_from_slice(&((self.dir.len() / SEC) as u16).to_be_bytes());
        meta[0x24..0x26].copy_from_slice(&((self.dir.len() % SEC) as u16).to_be_bytes());
        put_cluster(&mut b, 0, &meta);
        for (k, &c) in self.dir_clusters.iter().enumerate() {
            put_cluster(&mut b, c, self.dir.get(k * CB..self.dir.len().min((k + 1) * CB)).unwrap_or(&[]));
        }
        b
    }
}

fn pattern(len: usize, seed: u8) -> Vec<u8> {
    (0..len).map(|i| (i as u8).wrapping_mul(31).wrapping_add(seed ^ (i >> 8) as u8)).collect()
}

/// Data in 1, an executable over three scattered clusters in 2, a text
/// file in 4 (slot 3 empty).
fn sample() -> (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>) {
    let mut d = Disk::new();
    let a = pattern(100, 1);
    let x = pattern(4000, 2); // 4064 stored: 3 clusters
    let t: Vec<u8> = (0..2000).map(|i| b"hello QL\n"[i % 9]).collect();
    d.file(1, b"a_dat", 0, 0, &a, &[2]);
    d.file(2, b"prog_exe", 1, 0x1234, &x, &[300, 5, 77]);
    d.dir.resize(4 * 64, 0);
    d.file(4, b"text_txt", 0, 0, &t, &[400, 401]);
    (d.build(), a, x, t)
}

#[test]
fn parses_synthetic_image() {
    let (b, a, x, t) = sample();
    assert!(is_qdos(&b));
    let q = Qdos::parse(&b).unwrap();
    assert!(!q.read_only() && !q.is_hd());
    assert_eq!(q.label(), b"TESTDISK");
    assert_eq!(q.update_count(), 7);
    let e = q.entries();
    assert_eq!(e.len(), 3);
    assert_eq!((e[0].file, e[0].name.as_slice(), e[0].typ, e[0].length), (1, &b"a_dat"[..], 0, 100));
    assert_eq!((e[1].file, e[1].typ, e[1].data_space, e[1].length), (2, 1, 0x1234, 4000));
    assert_eq!((e[1].type_name(), e[1].version, e[1].update), ("exec", 1, 0x7102_3417));
    assert_eq!((e[2].file, e[2].name.as_slice()), (4, &b"text_txt"[..]));
    assert!(e.iter().all(|e| !e.odd));
    assert_eq!(q.read(0).unwrap(), a);
    assert_eq!(q.read(1).unwrap(), x);
    assert_eq!(q.read(2).unwrap(), t);
    assert!(q.read(3).is_err());
    assert_eq!(q.free_bytes(), ((480 - 8) * CB) as u64);
    assert_eq!(q.header_free_sectors() as usize, (480 - 8) * 3);
    assert_eq!(q.to_bytes(), b);
}

#[test]
fn logical_sectors_go_through_table_and_skew() {
    // Logical 1 = side 0 sector 3, 3 = side 1 sector 0, 18 = track 1 skewed by 5.
    assert_eq!(phys(1), 3 * SEC);
    assert_eq!(phys(3), 9 * SEC);
    assert_eq!(phys(18), (2 * 9 + 5) * SEC);
    assert_eq!(phys(18 + 3), (3 * 9 + 5) * SEC);
    assert_eq!(phys(36 + 2), (4 * 9 + (6 + 10) % 9) * SEC);
    // A file saved on a blank disk lands where the formula says.
    let mut q = Qdos::blank(b"x");
    let data = pattern(3 * CB, 9);
    q.save(&QdosFile::data(b"f", data.clone())).unwrap();
    let b = q.to_bytes();
    // Clusters 2, 3, 4, 5: logical sectors 6..18; byte 64 of data starts at file byte 128.
    let mut stored = Vec::new();
    for c in 2..5 {
        stored.extend(get_cluster(&b, c));
    }
    stored.extend(get_cluster(&b, 5)[..64 + 64].to_vec());
    assert_eq!(&stored[64..64 + data.len()], &data[..]);
    assert_eq!(&b[phys(6) + 64..phys(6) + 80], &data[..16]);
    assert_eq!(&b[phys(7)..phys(7) + 16], &data[SEC - 64..SEC - 48]);
}

#[test]
fn not_qdos() {
    for len in [0usize, 512, 737279, 737281, 819200, 1474561] {
        let mut b = vec![0u8; len];
        if len >= 4 {
            b[..4].copy_from_slice(b"QL5A");
        }
        assert!(!is_qdos(&b), "{len}");
        assert!(Qdos::parse(&b).is_err(), "{len}");
    }
    // Right size, other signatures (an SD image's MBR / FAT boot sector).
    for sig in [&b"QL5C"[..], b"\xEB\x3C\x90M", b"\0\0\0\0", b"ql5a"] {
        let mut b = Disk::new().build();
        b[..4].copy_from_slice(sig);
        assert!(!is_qdos(&b));
        assert!(Qdos::parse(&b).is_err());
    }
    let mut mbr = vec![0u8; DD_LEN];
    mbr[510] = 0x55;
    mbr[511] = 0xAA;
    assert!(!is_qdos(&mbr));
}

#[test]
fn bad_geometry_is_an_error() {
    let good = Disk::new().build();
    assert!(Qdos::parse(&good).is_ok());
    // (offset, word): sectors/track, per cylinder, tracks, cluster size, total.
    for (at, w) in [(0x1A, 10u16), (0x1A, 0), (0x1C, 17), (0x1E, 81), (0x1E, 0), (0x20, 0), (0x20, 7), (0x18, 1439)] {
        let mut b = good.clone();
        b[at..at + 2].copy_from_slice(&w.to_be_bytes());
        assert!(is_qdos(&b));
        assert!(Qdos::parse(&b).is_err(), "{at:#x}={w}");
    }
    // Sector table: a sector twice, past the track, sector 0 not first.
    for (i, v) in [(1usize, 0u8), (2, 9), (5, 0x89), (0, 3)] {
        let mut b = good.clone();
        b[0x28 + i] = v;
        assert!(Qdos::parse(&b).is_err(), "table[{i}]={v:#x}");
    }
}

#[test]
fn damaged_map_and_directory() {
    // Map cluster not marked as the map.
    let mut d = Disk::new();
    d.map[0] = (0xFDF, 0);
    assert!(Qdos::parse(&d.build()).is_err());
    // Directory: no cluster, a block twice, a gap.
    let mut d = Disk::new();
    d.map[1] = (0xFDF, 0xFFF);
    assert!(Qdos::parse(&d.build()).is_err());
    let mut d = Disk::new();
    d.map[9] = (0, 0);
    assert!(Qdos::parse(&d.build()).is_err());
    let mut d = Disk::new();
    d.map[9] = (0, 2);
    assert!(Qdos::parse(&d.build()).is_err());
    // End of directory past its clusters, not on an entry, zero.
    for (eb, ey) in [(3u16, 64u16), (4, 0), (2, 32), (0, 0), (0, 600)] {
        let mut b = Disk::new().build();
        let mut meta = get_cluster(&b, 0);
        meta[0x22..0x24].copy_from_slice(&eb.to_be_bytes());
        meta[0x24..0x26].copy_from_slice(&ey.to_be_bytes());
        put_cluster(&mut b, 0, &meta);
        assert!(Qdos::parse(&b).is_err(), "{eb}/{ey}");
    }
}

#[test]
fn damaged_files_fail_alone() {
    // Block twice (a "loop"), a block missing, a block past the file only.
    let (b, a, _, t) = sample();
    let mut d = Disk::new();
    d.file(1, b"a", 0, 0, &a, &[2]);
    d.file(2, b"x", 0, 0, &pattern(4000, 2), &[3, 4, 6]);
    d.file(3, b"t", 0, 0, &t, &[7, 8]);
    d.map[5] = (2, 1); // block 1 of file 2 twice
    d.map[8] = (3, 7); // file 3 loses block 1
    d.map[10] = (1, 0xFFF); // file 1 gets a stray far block: ignored
    let q = Qdos::parse(&d.build()).unwrap();
    assert_eq!(q.read(0).unwrap(), a);
    assert!(q.read(1).is_err());
    assert!(q.read(2).is_err());
    // Length past the clusters.
    let mut d = Disk::new();
    d.file(1, b"a", 0, 0, &a, &[2]);
    d.dir[64..68].copy_from_slice(&(CB as u32 + 1).to_be_bytes());
    assert!(Qdos::parse(&d.build()).unwrap().read(0).is_err());
    d.dir[64..68].copy_from_slice(&(CB as u32).to_be_bytes());
    assert_eq!(Qdos::parse(&d.build()).unwrap().read(0).unwrap().len(), CB - 64);
    let _ = b;
}

#[test]
fn garbage_entries_are_odd_listed_and_kept() {
    let mut d = Disk::new();
    d.file(1, b"good", 0, 0, b"abc", &[2]);
    d.dir.resize(5 * 64, 0);
    d.dir[128..192].fill(0xEE); // name length 0xEEEE, length huge
    d.dir[192 + 3] = 10; // length 10: below the header
    d.dir[192 + 15] = 1;
    d.dir[256..260].copy_from_slice(&100u32.to_be_bytes());
    d.dir[256 + 15] = 37; // name too long
    d.map[20] = (2, 0); // clusters of the odd entries
    d.map[21] = (3, 0);
    let b = d.build();
    let mut q = Qdos::parse(&b).unwrap();
    let e = q.entries();
    assert_eq!(e.len(), 4);
    for (i, e) in e.iter().enumerate().skip(1) {
        assert!(e.odd, "{i}");
        assert!(q.read(i).is_err());
    }
    assert!(q.rename(1, b"x").is_err());
    assert!(q.delete(&[0, 2]).is_err(), "one odd refuses all");
    assert_eq!(q.to_bytes(), b);
    // A new file skips their clusters and numbers.
    q.save(&QdosFile::data(b"new", vec![5; 10])).unwrap();
    let n = q.entries().into_iter().find(|e| e.name == b"new").unwrap();
    assert_eq!(n.file, 5);
    assert_eq!(get_cluster(&q.to_bytes(), 20), get_cluster(&b, 20));
    assert_eq!(q.read(4).unwrap(), vec![5; 10]);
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
    let _ = is_qdos(b);
    let _ = from_pc(b);
    if let Ok(q) = Qdos::parse(b) {
        let _ = (q.free_bytes(), q.label(), q.update_count());
        let n = q.entries().len();
        for i in 0..n + 1 {
            let _ = q.read(i);
            if let Ok(f) = q.load(i) {
                let _ = f.to_pc();
            }
        }
        let mut w = q.clone();
        let _ = w.save(&QdosFile::data(b"fz", vec![7; 5000]));
        let _ = w.rename(0, b"r");
        let _ = w.set_label(b"lbl");
        let all: Vec<usize> = (0..n).collect();
        let _ = w.delete(&all);
        let _ = w.free_bytes();
    }
}

#[test]
fn fuzz_never_panics() {
    let mut r = Rng(0x9E37_79B9_7F4A_7C15);
    for len in [0usize, 1, 7, 8, 29, 30, 512, DD_LEN] {
        let mut b: Vec<u8> = (0..len).map(|_| r.next() as u8).collect();
        exercise(&b);
        if len >= 30 {
            b[..18].copy_from_slice(pcfile::QEMU_MAGIC);
            exercise(&b);
        }
    }
    let (good, _, _, _) = sample();
    let hot = [phys(0), phys(1), phys(2), phys(3), phys(4), phys(5)];
    for round in 0..300 {
        let mut b = good.clone();
        for _ in 0..1 + (r.next() % 48) as usize {
            let i = match round % 3 {
                0 => (r.next() as usize) % b.len(),
                1 => hot[(r.next() as usize) % 3] + (r.next() as usize) % 0x200,
                _ => hot[3 + (r.next() as usize) % 3] + (r.next() as usize) % 0x200,
            };
            b[i] = r.next() as u8;
        }
        exercise(&b);
    }
    // Random map, random directory, sane header.
    for _ in 0..20 {
        let mut b = good.clone();
        let mut meta = get_cluster(&b, 0);
        for x in &mut meta[0x63..] {
            *x = r.next() as u8;
        }
        put_cluster(&mut b, 0, &meta);
        let mut dir = get_cluster(&b, 1);
        for x in &mut dir[64..] {
            *x = if r.next().is_multiple_of(3) { r.next() as u8 } else { 0 };
        }
        put_cluster(&mut b, 1, &dir);
        exercise(&b);
    }
}

// ---------------------------------------------------------------- writing

#[test]
fn blank_disk_layout() {
    let q = Qdos::blank(b"MyDisk");
    let b = q.to_bytes();
    assert_eq!(b.len(), DD_LEN);
    assert!(is_qdos(&b));
    assert_eq!(&b[..14], b"QL5AMyDisk    ");
    let words: Vec<u16> = (0..10).map(|i| u16::from_be_bytes([b[0x14 + 2 * i], b[0x15 + 2 * i]])).collect();
    assert_eq!(words, [1434, 1440, 1440, 9, 18, 80, 3, 0, 64, 5]);
    assert_eq!(&b[0x28..0x3A], &TABLE);
    assert_eq!(&b[0x3A..0x4C], &[0, 6, 12, 1, 7, 13, 2, 8, 14, 3, 9, 15, 4, 10, 16, 5, 11, 17]);
    let meta = get_cluster(&b, 0);
    assert_eq!(&meta[0x60..0x6C], &[0xF8, 0, 0, 0, 0, 0, 0xFD, 0xFF, 0xFF, 0xFD, 0xFF, 0xFF]);
    assert_eq!(&meta[0x60 + 3 * 479..0x60 + 3 * 480], &[0xFD, 0xFF, 0xFF]);
    assert!(q.entries().is_empty());
    assert_eq!(q.free_bytes(), (478 * CB) as u64);
    assert_eq!(q.label(), b"MyDisk");
    assert_eq!(q.update_count(), 0);
    let p = Qdos::parse(&b).unwrap();
    assert_eq!(p.header_free_sectors(), 1434);
}

#[test]
fn save_writes_entry_header_copy_and_counters() {
    let mut q = Qdos::blank(b"w");
    let data = pattern(3000, 4);
    let mut f = QdosFile::exec(b"prog_exe", 4096, data.clone());
    f.update = 0x7000_0001;
    q.save(&f).unwrap();
    let b = q.to_bytes();
    assert_eq!(q.update_count(), 1);
    assert_eq!(q.header_free_sectors(), 1434 - 6);
    assert_eq!(q.free_bytes(), (476 * CB) as u64);
    let e = &q.entries()[0];
    assert_eq!((e.file, e.typ, e.data_space, e.length, e.update), (1, 1, 4096, 3000, 0x7000_0001));
    let dir = get_cluster(&b, 1);
    let mut want = entry(3000, 1, 4096, b"prog_exe", 1);
    want[0x34..0x38].copy_from_slice(&0x7000_0001u32.to_be_bytes());
    want[0x38..0x3A].fill(0);
    assert_eq!(&dir[64..128], &want[..]);
    assert_eq!(&get_cluster(&b, 2)[..64], &want[..], "header copy");
    assert_eq!(&b[0x22..0x26], &[0, 0, 0, 128], "end of directory");
    let meta = get_cluster(&b, 0);
    assert_eq!(&meta[0x66..0x6C], &[0, 0x10, 0, 0, 0x10, 1], "file 1 blocks 0, 1");
    assert_eq!(q.read(0).unwrap(), data);
    assert_eq!(q.load(0).unwrap().to_pc()[..30], to_pc(0, 1, 4096, 0, &[])[..]);
}

#[test]
fn directory_grows_into_a_new_cluster() {
    let mut q = Qdos::blank(b"g");
    for i in 0..23 {
        q.save(&QdosFile::data(format!("f{i}").as_bytes(), vec![i as u8; 10])).unwrap();
    }
    let free = q.free_bytes();
    assert_eq!(&q.to_bytes()[0x22..0x26], &[0, 3, 0, 0], "24 entries = 3 sectors");
    q.save(&QdosFile::data(b"f23", vec![23; 10])).unwrap();
    assert_eq!(q.free_bytes(), free - 2 * CB as u64, "a directory cluster and the file");
    assert_eq!(&q.to_bytes()[0x22..0x26], &[0, 3, 0, 64]);
    for i in 0..24 {
        assert_eq!(q.read(i).unwrap(), vec![i as u8; 10]);
    }
    let p = Qdos::parse(&q.to_bytes()).unwrap();
    assert_eq!(p.entries().len(), 24);
    assert_eq!(p.header_free_sectors() as u64 * 512, p.free_bytes());
}

#[test]
fn delete_frees_only_own_clusters_and_slot_is_reused() {
    let (b, a, _, t) = sample();
    let mut q = Qdos::parse(&b).unwrap();
    let free0 = q.free_bytes();
    q.delete(&[1]).unwrap();
    assert_eq!(q.free_bytes(), free0 + 3 * CB as u64);
    assert_eq!(q.update_count(), 8);
    assert_eq!(q.header_free_sectors() as u64 * 512, q.free_bytes());
    let nb = q.to_bytes();
    let meta = get_cluster(&nb, 0);
    assert_eq!(&meta[0x60 + 3 * 5..0x60 + 3 * 5 + 3], &[0xFD, 0x20, 1], "erased: 0xFD2, block kept");
    let dir = get_cluster(&nb, 1);
    assert_eq!(&dir[128..132], &[0; 4]);
    assert_eq!((dir[128 + 5], dir[128 + 14], dir[128 + 15]), (0, 0, 0));
    // Every cluster but the map, directory and the deleted file's is byte-identical.
    for c in 0..480 {
        if ![0, 1, 5, 77, 300].contains(&c) {
            assert_eq!(get_cluster(&nb, c), get_cluster(&b, c), "cluster {c}");
        }
    }
    assert_eq!(q.entries().len(), 2);
    assert_eq!(q.read(0).unwrap(), a);
    assert_eq!(q.read(1).unwrap(), t);
    // The lowest empty number (2) and lowest free clusters (3, 4) come back.
    q.save(&QdosFile::data(b"n", pattern(2000, 3))).unwrap();
    let e = q.entries();
    assert_eq!((e[1].file, e[1].name.as_slice()), (2, &b"n"[..]));
    let meta = get_cluster(&q.to_bytes(), 0);
    assert_eq!(&meta[0x60 + 9..0x60 + 15], &[0, 0x20, 0, 0, 0x20, 1]);
    assert!(q.delete(&[7]).is_err());
    q.delete(&[0, 1, 2]).unwrap();
    assert!(q.entries().is_empty());
    assert_eq!(q.free_bytes(), (478 * CB) as u64);
}

#[test]
fn full_disk_and_clash_leave_image_unchanged() {
    let mut q = Qdos::blank(b"f");
    q.save(&QdosFile::data(b"Game", vec![1; 100])).unwrap();
    let before = q.to_bytes();
    let room = q.free_bytes() as usize - 64;
    let big = QdosFile::data(b"big", vec![2; room + 1]);
    assert!(matches!(q.save(&big).unwrap_err(), Error::DiskFull));
    assert!(matches!(q.check_room(&[&big]), Err(Error::DiskFull)));
    assert_eq!(q.to_bytes(), before);
    let err = q.save(&QdosFile::data(b"GAME", vec![3])).unwrap_err();
    assert!(err.to_string().contains("exists"), "{err}");
    assert!(q.save(&QdosFile { typ: 255, ..QdosFile::data(b"d", vec![]) }).is_err());
    assert_eq!(q.to_bytes(), before);
    q.save(&QdosFile::data(b"fits", vec![4; room])).unwrap();
    assert_eq!(q.free_bytes(), 0);
    assert_eq!(q.header_free_sectors(), 0);
    let before = q.to_bytes();
    assert!(matches!(q.save(&QdosFile::data(b"e", vec![])).unwrap_err(), Error::DiskFull));
    assert_eq!(q.to_bytes(), before);
}

#[test]
fn rename_and_label() {
    let mut q = Qdos::blank(b"old");
    q.save(&QdosFile::data(b"one", vec![1; 10])).unwrap();
    q.save(&QdosFile::data(b"two", vec![2; 10])).unwrap();
    let n = q.update_count();
    assert!(q.rename(1, b"ONE").is_err());
    q.rename(0, b"one").unwrap();
    assert_eq!(q.update_count(), n, "same name: nothing written");
    q.rename(0, b"dir_new_name\x01").unwrap();
    assert_eq!(q.entries()[0].name, b"dir_new_name_");
    assert_eq!(q.update_count(), n + 1);
    let b = q.to_bytes();
    assert_eq!(&get_cluster(&b, 1)[64..128], &get_cluster(&b, 2)[..64], "header copy follows");
    assert_eq!(q.read(0).unwrap(), vec![1; 10]);
    q.rename(0, &[b'x'; 50]).unwrap();
    assert_eq!(q.entries()[0].name, vec![b'x'; 36]);
    q.set_label(b"New label long").unwrap();
    assert_eq!(q.label(), b"New label");
    assert_eq!(&q.to_bytes()[4..14], b"New label ");
    assert_eq!(sanitize_label(b"a\xFFb"), *b"a_b       ");
    let n = q.update_count();
    q.set_label(b"New label").unwrap();
    assert_eq!(q.update_count(), n);
}

#[test]
fn rename_keeps_a_zero_header_copy() {
    let (b, _, _, _) = sample();
    let mut q = Qdos::parse(&b).unwrap();
    q.rename(0, b"renamed").unwrap();
    assert_eq!(&get_cluster(&q.to_bytes(), 2)[..64], &[0; 64]);
    assert_eq!(q.entries()[0].name, b"renamed");
}

#[test]
fn level2_directory_is_read_only() {
    let mut d = Disk::new();
    d.file(1, b"a", 0, 0, b"abc", &[2]);
    d.file(2, b"sub", 255, 0, &[0; 64], &[3]);
    let b = d.build();
    let mut q = Qdos::parse(&b).unwrap();
    assert!(q.read_only());
    assert_eq!(q.read(0).unwrap(), b"abc");
    assert_eq!(q.entries()[1].type_name(), "dir");
    assert!(q.save(&QdosFile::data(b"x", vec![1])).is_err());
    assert!(q.delete(&[0]).is_err());
    assert!(q.rename(0, b"y").is_err());
    assert_eq!(q.to_bytes(), b);
}

#[test]
fn empty_slot_whose_number_owns_clusters_is_not_reused() {
    let mut d = Disk::new();
    d.file(1, b"a", 0, 0, b"abc", &[2]);
    d.dir.resize(3 * 64, 0);
    d.file(3, b"c", 0, 0, b"c", &[4]);
    d.map[3] = (2, 0); // orphan cluster of file 2 (its entry empty)
    let mut q = Qdos::parse(&d.build()).unwrap();
    q.save(&QdosFile::data(b"new", vec![9])).unwrap();
    let e = q.entries();
    assert_eq!(e.last().unwrap().file, 4);
    assert_eq!(q.read(2).unwrap(), vec![9]);
}

#[test]
fn hd_disk_reads() {
    // QL5B: 18 sectors per track, the table spans 36 bytes, map in 2 clusters.
    let mut b = vec![0u8; 1_474_560];
    b[..4].copy_from_slice(b"QL5B");
    for (i, w) in [2871u16, 2880, 2880, 18, 36, 80, 3, 0, 128, 2].iter().enumerate() {
        b[0x14 + 2 * i..0x16 + 2 * i].copy_from_slice(&w.to_be_bytes());
    }
    for i in 0..36u8 {
        b[0x28 + i as usize] = if i < 18 { i } else { 0x80 | (i - 18) };
    }
    let geo = |ls: usize| {
        let t = ls / 36;
        let e = b[0x28 + ls % 36] as usize;
        ((t * 2 + (e >> 7)) * 18 + ((e & 0x7F) + t * 2) % 18) * SEC
    };
    let offs: Vec<usize> = (0..12).map(geo).collect();
    let mut logical = vec![0u8; 12 * SEC];
    logical[..0x60].copy_from_slice(&b[..0x60]);
    let mut set = |c: usize, o: u16, k: u16| {
        logical[0x60 + 3 * c] = (o >> 4) as u8;
        logical[0x61 + 3 * c] = (((o & 15) << 4) as u8) | (k >> 8) as u8;
        logical[0x62 + 3 * c] = k as u8;
    };
    set(0, 0xF80, 0);
    set(1, 0xF80, 1);
    set(2, 0, 0);
    set(3, 1, 0);
    for c in 4..960 {
        set(c, 0xFDF, 0xFFF);
    }
    // Cluster 2 (logical 6..8) is the directory, cluster 3 (9..11) file 1.
    let e = entry(5, 0, 0, b"hd", 1);
    logical[6 * SEC + 64..6 * SEC + 128].copy_from_slice(&e);
    logical[9 * SEC + 64..9 * SEC + 69].copy_from_slice(b"hello");
    let mut img = b.clone();
    for ls in 0..12 {
        img[offs[ls]..offs[ls] + SEC].copy_from_slice(&logical[ls * SEC..(ls + 1) * SEC]);
    }
    let q = Qdos::parse(&img).unwrap();
    assert!(q.is_hd());
    assert_eq!(q.entries()[0].name, b"hd");
    assert_eq!(q.read(0).unwrap(), b"hello");
    assert_eq!(q.free_bytes(), (956 * CB) as u64);
}

// ---------------------------------------------------------------- PC files

#[test]
fn pc_files_qemulator_header_and_xtcc() {
    let data = pattern(500, 6);
    // Data files go out plain; executables with the 30-byte header.
    assert_eq!(to_pc(0, 0, 0, 0, &data), data);
    let x = to_pc(0, 1, 16384, 0, &data);
    assert_eq!(&x[..18], b"]!QDOS File Header");
    assert_eq!(&x[18..30], &[0, 15, 0, 1, 0, 0, 0x40, 0, 0, 0, 0, 0]);
    assert_eq!(&x[30..], &data[..]);
    let p = from_pc(&x);
    assert_eq!((p.access, p.typ, p.data_space, p.extra, p.data.clone()), (0, 1, 16384, 0, data.clone()));
    // 44-byte header (Microdrive sector header after): its 14 bytes dropped.
    let mut y = x[..30].to_vec();
    y[19] = 22;
    y.extend_from_slice(&[0xAA; 14]);
    y.extend_from_slice(&data);
    assert_eq!(from_pc(&y).data, data);
    // XTcc trailer.
    let z = pcfile::xtcc_append(&data, 0x0001_2345);
    let p = from_pc(&z);
    assert_eq!((p.typ, p.data_space, p.data), (1, 0x12345, data.clone()));
    // Short or garbage length bytes, a header cut short: plain data.
    for (len_byte, cut) in [(14u8, None), (0, None), (255, Some(200usize)), (15, Some(29))] {
        let mut w = x.clone();
        w[19] = len_byte;
        if let Some(c) = cut {
            w.truncate(c);
        }
        let p = from_pc(&w);
        assert_eq!((p.typ, p.data), (0, w.clone()), "{len_byte}");
    }
    // A type past 2 (255 a directory, which is never written) comes in as data.
    for t in [3u8, 7, 254, 255] {
        let mut w = x.clone();
        w[21] = t;
        let p = from_pc(&w);
        assert_eq!((p.typ, p.data_space, p.data.clone()), (0, 0, data.clone()), "{t}");
        let mut q = Qdos::blank(b"t");
        q.save(&QdosFile::from_pc(b"odd", &w)).unwrap();
        assert_eq!(q.entries()[0].typ, 0);
    }
    let mut w = x.clone();
    w[21] = 2;
    assert_eq!(from_pc(&w).typ, 2);
    // A header that is the whole file: empty data.
    assert_eq!(from_pc(&x[..30]).data, Vec::<u8>::new());
    assert_eq!(from_pc(b"XTcc\0\0\0\x10").typ, 1);
    assert_eq!(from_pc(b"").typ, 0);
    // Through a disk: import, save, load, export = the same bytes.
    let mut q = Qdos::blank(b"pc");
    q.save(&QdosFile::from_pc(b"prog", &x)).unwrap();
    let e = &q.entries()[0];
    assert_eq!((e.typ, e.data_space, e.length), (1, 16384, 500));
    assert_eq!(q.load(0).unwrap().to_pc(), x);
    q.save(&QdosFile::from_pc(b"xt", &z)).unwrap();
    assert_eq!(q.load(1).unwrap().to_pc(), to_pc(0, 1, 0x12345, 0, &data));
}

// ---------------------------------------------------------------- samples

fn temp_copy(src: &str) -> Option<(tempfile::TempDir, Vec<u8>)> {
    let src = std::path::Path::new(src);
    if !src.exists() {
        eprintln!("{} not found, skipped", src.display());
        return None;
    }
    let dir = tempfile::tempdir().unwrap();
    let copy = dir.path().join("copy");
    std::fs::copy(src, &copy).unwrap();
    let b = std::fs::read(&copy).unwrap();
    Some((dir, b))
}

/// The user's PICole2.img (a temp copy): label, 91 files, the executable's
/// data space, and text that only reads whole in the right sector order:
/// `e2_dat` holds offset/length records of `e1_dat` (text XOR 0xAA).
#[test]
#[ignore]
fn sample_picole2() {
    let Some((_d, b)) = temp_copy(r"C:\zxdev\tools\emuls\Unreal\soft\PICole2.img") else { return };
    assert_eq!(b.len(), 737280);
    assert!(is_qdos(&b));
    let q = Qdos::parse(&b).unwrap();
    assert_eq!(q.label(), b"PICOLE2");
    assert_eq!(q.update_count(), 0x10FA);
    let e = q.entries();
    assert_eq!(e.len(), 91);
    assert!(e.iter().all(|e| !e.odd));
    assert_eq!(q.free_bytes(), 6 * CB as u64);
    assert_eq!(q.header_free_sectors(), 18);
    let find = |n: &[u8]| e.iter().position(|e| e.name == n).unwrap();
    let x = &e[find(b"picole2_obj")];
    assert_eq!((x.typ, x.data_space, x.length), (1, 90436, 55210 - 64));
    let obj = q.read(find(b"picole2_obj")).unwrap();
    assert_eq!(&obj[6..8], &[0x4A, 0xFB], "QDOS job header flag");
    assert_eq!(&obj[10..17], b"PICOLE2");
    let boot = q.read(find(b"boot")).unwrap();
    assert!(boot.starts_with(b"100 TK2_EXT\n110 EXEC_W flp1_PICole2_obj"));
    let e1 = q.read(find(b"e1_dat")).unwrap();
    assert_eq!(e1.len(), 13850 - 64);
    let text: Vec<u8> = e1.iter().map(|c| c ^ 0xAA).collect();
    assert!(text.starts_with(b"Well"));
    let odd = text.iter().filter(|&&c| !(c == 0x20 || c == 0x0A || (0x20..0x7F).contains(&c))).count();
    assert!(odd * 100 < text.len(), "{odd} odd bytes: text reads whole across 10 clusters");
    assert_eq!(q.read(find(b"title_scr")).unwrap().len(), 32768);
    let e2 = String::from_utf8(q.read(find(b"e2_dat")).unwrap()).unwrap();
    let nums: Vec<usize> = e2.lines().map(|l| l.trim().parse().unwrap()).collect();
    let recs: Vec<&[usize]> = nums.chunks(6).filter(|r| r.len() == 6).collect();
    let exact = recs.windows(2).filter(|w| w[1][0] == w[0][0] + w[0][1] + 1).count();
    assert!(exact * 10 > recs.len() * 9, "most records follow on exactly");
    assert!(recs.len() > 50);
    for w in recs.windows(2) {
        assert!(w[1][0] > w[0][0] + w[0][1], "records follow on");
    }
    let last = recs.last().unwrap();
    assert!(last[0] + last[1] <= e1.len());
    for (i, e) in e.iter().enumerate() {
        assert_eq!(q.read(i).unwrap().len(), e.length as usize, "{i}");
    }
    // Every file onto a blank disk and back.
    let mut n = Qdos::blank(b"copy");
    for i in 0..e.len() {
        n.save(&q.load(i).unwrap()).unwrap();
    }
    let n = Qdos::parse(&n.to_bytes()).unwrap();
    for (i, e) in e.iter().enumerate() {
        assert_eq!(n.read(i).unwrap(), q.read(i).unwrap(), "{i}");
        assert_eq!((n.entries()[i].typ, n.entries()[i].data_space), (e.typ, e.data_space));
    }
    assert_eq!(n.header_free_sectors() as u64 * 512, n.free_bytes());
}

/// The user's Q-emuLator executables (temp copies): in through the
/// header, out byte-identical.
#[test]
#[ignore]
fn sample_oldtower_roundtrip() {
    let mut q = Qdos::blank(b"tower");
    for (name, path, len) in [
        (&b"OldTower"[..], r"C:\zxdev\tools\emuls\Unreal\soft\OldTower", 56736usize),
        (b"OldTower_M", r"C:\zxdev\tools\emuls\Unreal\soft\OldTower_M", 106948),
    ] {
        let Some((_d, b)) = temp_copy(path) else { return };
        assert_eq!(b.len(), len);
        let f = QdosFile::from_pc(name, &b);
        assert_eq!((f.typ, f.data_space, f.data.len()), (1, 16384, len - 30));
        assert_eq!(&f.data[..2], &[0x61, 0x00], "BSR");
        q.save(&f).unwrap();
        let i = q.entries().iter().position(|e| e.name == name).unwrap();
        let p = Qdos::parse(&q.to_bytes()).unwrap();
        assert_eq!(p.load(i).unwrap().to_pc(), b, "{}", String::from_utf8_lossy(name));
    }
}

#[test]
fn set_params_type_and_data_space() {
    let mut q = Qdos::blank(b"p");
    q.save(&QdosFile::data(b"prog", pattern(2000, 5))).unwrap();
    q.save(&QdosFile::data(b"other", vec![9; 10])).unwrap();
    let n = q.update_count();
    q.set_params(0, 1, 0x4000).unwrap();
    let e = &q.entries()[0];
    assert_eq!((e.typ, e.data_space, e.length), (1, 0x4000, 2000));
    assert_eq!(q.update_count(), n + 1);
    let b = q.to_bytes();
    assert_eq!(&get_cluster(&b, 1)[64..128], &get_cluster(&b, 2)[..64], "header copy follows");
    assert_eq!(q.read(0).unwrap(), pattern(2000, 5));
    // The same values write nothing.
    q.set_params(0, 1, 0x4000).unwrap();
    assert_eq!(q.update_count(), n + 1);
    // Data and relocatable files have no data space.
    q.set_params(0, 2, 0x4000).unwrap();
    assert_eq!((q.entries()[0].typ, q.entries()[0].data_space), (2, 0));
    q.set_params(0, 0, 77).unwrap();
    assert_eq!((q.entries()[0].typ, q.entries()[0].data_space), (0, 0));
    // Other types, a bad index: refused, nothing changes.
    let before = q.to_bytes();
    assert!(q.set_params(0, 3, 0).is_err());
    assert!(q.set_params(0, 255, 0).is_err());
    assert!(q.set_params(5, 1, 0).is_err());
    assert_eq!(q.to_bytes(), before);
    assert_eq!(q.entries()[1].name, b"other");
}

#[test]
fn set_params_keeps_a_zero_header_copy_and_refuses_read_only() {
    let (b, _, x, _) = sample();
    let mut q = Qdos::parse(&b).unwrap();
    q.set_params(1, 1, 99).unwrap();
    assert_eq!(&get_cluster(&q.to_bytes(), 300)[..64], &[0; 64]);
    assert_eq!(q.entries()[1].data_space, 99);
    assert_eq!(q.read(1).unwrap(), x);
    let mut d = Disk::new();
    d.file(1, b"a", 1, 5, b"abc", &[2]);
    d.file(2, b"sub", 255, 0, &[0; 64], &[3]);
    let b = d.build();
    let mut q = Qdos::parse(&b).unwrap();
    assert!(q.set_params(0, 1, 6).is_err());
    assert_eq!(q.to_bytes(), b);
}

/// A disk whose directory has `slots` entries (entry 0 included), all
/// empty but the last, a file in its own slot.
fn long_directory(slots: usize) -> Vec<u8> {
    let mut d = Disk::new();
    let clusters = (slots * 64).div_ceil(CB);
    d.dir_clusters = (1..=clusters).collect();
    for (k, &c) in d.dir_clusters.clone().iter().enumerate() {
        d.map[c] = (0, k as u16);
    }
    d.dir.resize((slots - 1) * 64, 0);
    let last = clusters + 1;
    d.file((slots - 1) as u16, b"last", 0, 0, b"end", &[last]);
    d.build()
}

#[test]
fn directory_past_the_special_owners_is_refused() {
    // 0xF80 slots: file numbers up to 0xF7F, below the special owners.
    let mut q = Qdos::parse(&long_directory(0xF80)).unwrap();
    assert_eq!(q.entries().len(), 1);
    assert_eq!(q.read(0).unwrap(), b"end");
    q.check_room(&[&QdosFile::data(b"x", vec![1])]).unwrap();
    q.save(&QdosFile::data(b"x", vec![1])).unwrap();
    assert_eq!(q.entries()[0].file, 1);
    // One slot more would number a file 0xF80 (the map's owner).
    let b = long_directory(0xF81);
    match Qdos::parse(&b) {
        Err(Error::Format(m)) => assert!(m.contains("directory"), "{m}"),
        Err(e) => panic!("{e}"),
        Ok(_) => panic!("a directory of 0xF81 slots parsed"),
    }
}
