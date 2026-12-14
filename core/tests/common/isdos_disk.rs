//! A small synthetic IS-DOS disk in an FDI container (tests only).
#![allow(dead_code)]

/// Cylinders of the disk: 10 * 2 tracks * 20 blocks = 400 blocks.
pub const CYLS: usize = 10;
pub const BLOCKS: u32 = CYLS as u32 * 2 * 20;

pub struct Disk {
    pub blocks: Vec<u8>,
}

/// A directory entry: 8.3 name (cp866 bytes), attributes, load address, length, first block.
pub fn entry(name: &[u8], ext: &[u8], attr: u8, load: u16, size: u32, start: u16) -> [u8; 32] {
    let mut e = [0u8; 32];
    e[..8].fill(b' ');
    e[8..11].fill(b' ');
    e[..name.len()].copy_from_slice(name);
    e[8..8 + ext.len()].copy_from_slice(ext);
    e[11] = attr;
    e[12..14].copy_from_slice(&load.to_le_bytes());
    e[14..17].copy_from_slice(&size.to_le_bytes()[..3]);
    e[17..19].copy_from_slice(&start.to_le_bytes());
    e
}

/// File contents of `len` bytes: `seed`, `seed + 1`, ... (mod 251).
pub fn pattern(seed: u8, len: usize) -> Vec<u8> {
    (0..len).map(|i| ((i + seed as usize) % 251) as u8).collect()
}

impl Disk {
    pub fn new() -> Disk {
        Disk { blocks: vec![0; BLOCKS as usize * 256] }
    }

    pub fn put(&mut self, block: u32, data: &[u8]) {
        let at = block as usize * 256;
        self.blocks[at..at + data.len()].copy_from_slice(data);
    }

    pub fn put_entries(&mut self, block: u32, entries: &[[u8; 32]]) {
        let flat: Vec<u8> = entries.iter().flatten().copied().collect();
        self.put(block, &flat);
    }

    /// The disk as an FDI: every track five sectors of 1024 bytes numbered 1-4 and 9.
    pub fn fdi(&self) -> Vec<u8> {
        let tracks = CYLS * 2;
        let hdr_len = 14 + tracks * (7 + 5 * 7);
        let mut f = vec![0u8; hdr_len];
        f[..3].copy_from_slice(b"FDI");
        f[4..6].copy_from_slice(&(CYLS as u16).to_le_bytes());
        f[6..8].copy_from_slice(&2u16.to_le_bytes());
        f[10..12].copy_from_slice(&(hdr_len as u16).to_le_bytes());
        let mut pos = 14;
        for t in 0..tracks {
            f[pos..pos + 4].copy_from_slice(&((t * 5 * 1024) as u32).to_le_bytes());
            f[pos + 6] = 5;
            for (i, r) in [1u8, 2, 3, 4, 9].into_iter().enumerate() {
                let e = pos + 7 + i * 7;
                f[e] = (t / 2) as u8;
                f[e + 1] = (t % 2) as u8;
                f[e + 2] = r;
                f[e + 3] = 3;
                f[e + 5..e + 7].copy_from_slice(&((i * 1024) as u16).to_le_bytes());
            }
            pos += 7 + 5 * 7;
        }
        f.extend_from_slice(&self.blocks);
        f
    }
}

/// The disk the tests share:
///
/// - root (block 4, 7 entries with one free): `HELLO.TXT` (300 bytes, block 20),
///   `CODE.COM` (100 bytes, load #5DC0, block 22), `FRAG.TXT` (600 bytes in the
///   extents 30+2, 40+1 of the table in block 24), folder `SUB`, `BAD.BIN`
///   (1000 bytes from block 398: past the end of the disk)
/// - `SUB` (block 26; the root says 256 bytes, its own header 128, garbage
///   after that): `INNER.BIN`, a cp866 `ТЕСТ.TXT`, the fragmented folder `DEEP`
/// - `DEEP` (table in block 50, entries in block 51): `Z.BIN`
pub fn sample() -> Disk {
    let mut d = Disk::new();
    let mut boot = vec![0u8; 1024];
    boot[..2].copy_from_slice(&[0x18, 0x5E]);
    boot[2..13].copy_from_slice(b"TESTDISK   ");
    boot[13..16].copy_from_slice(b"DSK");
    boot[0x14] = 4;
    // The disk's blocks (18-19) and the allocation map in block 1 (bit 7
    // first): blocks 0-63 taken, the rest free.
    boot[18..20].copy_from_slice(&(BLOCKS as u16).to_le_bytes());
    d.put(0, &boot);
    let mut map = vec![0u8; 256];
    map[..8].fill(0xFF);
    d.put(1, &map);
    // CODE.COM is dated 22.02.2006 (bytes 30-31, MS-DOS packing); FRAG.TXT
    // holds junk there (year 2071), shown as no date.
    let mut code = entry(b"CODE", b"COM", 0x43, 0x5DC0, 100, 22);
    code[30..32].copy_from_slice(&0x3456u16.to_le_bytes());
    let mut frag = entry(b"FRAG", b"TXT", 0x03, 0, 600, 24);
    frag[30..32].copy_from_slice(&(((2071 - 1980) << 9 | 1 << 5 | 1) as u16).to_le_bytes());
    d.put_entries(
        4,
        &[
            entry(b".", b"", 0xE1, 0, 224, 4),
            entry(b"HELLO", b"TXT", 0x41, 0, 300, 20),
            [0; 32],
            code,
            frag,
            entry(b"SUB", b"", 0x61, 0, 256, 26),
            entry(b"BAD", b"BIN", 0x41, 0, 1000, 398),
        ],
    );
    d.put(20, &pattern(1, 300));
    d.put(22, &pattern(2, 100));
    d.put(24, &[2, 30, 0, 2, 40, 0, 1]);
    d.put(30, &pattern(3, 512));
    d.put(40, &pattern(4, 88));
    d.put_entries(
        26,
        &[
            entry(b"SUB", b"", 0x61, 0, 128, 26),
            entry(b"INNER", b"BIN", 0x41, 0, 10, 28),
            entry(&[0x92, 0x85, 0x91, 0x92], b"TXT", 0x41, 0, 5, 29),
            entry(b"DEEP", b"", 0x21, 0, 64, 50),
        ],
    );
    d.blocks[26 * 256 + 128..26 * 256 + 228].fill(0xAA);
    d.put(28, b"0123456789");
    d.put(29, b"hello");
    d.put(50, &[1, 51, 0, 1]);
    d.put_entries(51, &[entry(b"DEEP", b"", 0x21, 0, 64, 50), entry(b"Z", b"BIN", 0x41, 0, 3, 52)]);
    d.put(52, b"zzz");
    d
}
