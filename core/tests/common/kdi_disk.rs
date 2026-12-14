//! A small synthetic Kempston Disk Interface disk (80 x 2 x 10 sectors, three files).
#![allow(dead_code)]

pub const TRACKS: usize = 80;
pub const SIDES: usize = 2;
pub const SECS: usize = 10;

/// The sector `(track, side, r)` as an offset into the EDSK built by [`edsk`].
pub fn at(track: usize, side: usize, r: usize) -> usize {
    0x100 + (track * SIDES + side) * (0x100 + SECS * 512) + 0x100 + r * 512
}

pub fn edsk(fill: u8) -> Vec<u8> {
    let mut d = vec![0u8; 0x100];
    d[..0x22].copy_from_slice(b"EXTENDED CPC DSK File\r\nDisk-Info\r\n");
    d[0x22..0x2C].copy_from_slice(b"SAMdisk   ");
    d[0x30] = TRACKS as u8;
    d[0x31] = SIDES as u8;
    for i in 0..TRACKS * SIDES {
        d[0x34 + i] = ((0x100 + SECS * 512) / 256) as u8;
    }
    for t in 0..TRACKS {
        for s in 0..SIDES {
            let mut info = vec![0u8; 0x100];
            info[..12].copy_from_slice(b"Track-Info\r\n");
            info[0x10] = t as u8;
            info[0x11] = s as u8;
            info[0x14] = 2;
            info[0x15] = SECS as u8;
            info[0x16] = 0x4E;
            info[0x17] = fill;
            for r in 0..SECS {
                let e = 0x18 + r * 8;
                info[e..e + 4].copy_from_slice(&[t as u8, s as u8, r as u8, 2]);
                info[e + 6..e + 8].copy_from_slice(&512u16.to_le_bytes());
            }
            d.extend_from_slice(&info);
            d.extend(std::iter::repeat_n(fill, SECS * 512));
        }
    }
    d
}

/// Block `b` (1024 bytes) is the sectors `2k`, `2k + 1` of track side `b / 5`.
pub fn block_at(b: usize) -> usize {
    let ts = b / 5;
    at(ts / 2, ts % 2, b % 5 * 2)
}

pub struct File<'a> {
    pub name: &'a [u8; 10],
    pub kind: u8,
    pub len: u16,
    pub p1: u16,
    pub p2: u16,
    pub first: u16,
    pub data: Vec<u8>,
}

/// A formatted disk with `files` (their blocks and bitmap bits set, blocks
/// 0..`reserved` marked used as a system area).
pub fn disk(label: &[u8; 10], files: &[File], reserved: usize) -> Vec<u8> {
    let mut d = edsk(0xA5);
    let rec = at(20, 0, 0);
    d[rec..rec + 512].fill(0);
    d[rec + 3..rec + 13].copy_from_slice(label);
    d[rec + 0x1B..rec + 0x24].copy_from_slice(&[0xA5, 0x32, 0x50, 9, 1, 0, 0, 0x20, 3]);
    d[rec + 0x24..rec + 0x60].fill(0xA5);
    let mut used = vec![false; 808];
    used[800..].fill(true);
    used[200..=204].fill(true);
    used[..reserved].fill(true);
    for (i, f) in files.iter().enumerate() {
        let e = at(20, 0, 1) + i * 32;
        d[e..e + 32].fill(0);
        d[e + 2] = f.kind;
        d[e + 3..e + 13].copy_from_slice(f.name);
        d[e + 13..e + 15].copy_from_slice(&f.len.to_le_bytes());
        d[e + 15..e + 17].copy_from_slice(&f.p1.to_le_bytes());
        d[e + 17..e + 19].copy_from_slice(&f.p2.to_le_bytes());
        let blocks = f.data.len().div_ceil(1024);
        d[e + 22] = blocks as u8;
        d[e + 23..e + 25].copy_from_slice(&f.first.to_le_bytes());
        for b in 0..blocks {
            let o = block_at(usize::from(f.first) + b);
            let chunk = &f.data[b * 1024..f.data.len().min((b + 1) * 1024)];
            d[o..o + 1024].fill(0);
            d[o..o + chunk.len()].copy_from_slice(chunk);
            used[usize::from(f.first) + b] = true;
        }
    }
    for (b, u) in used.iter().enumerate() {
        if *u {
            d[rec + 0x60 + b / 8] |= 1 << (b % 8);
        }
    }
    d
}

pub fn pattern(len: usize, seed: u8) -> Vec<u8> {
    (0..len).map(|i| (i as u8).wrapping_mul(7).wrapping_add(seed)).collect()
}

/// A BASIC program `10 REM x`.
pub const PROG: [u8; 10] = [0, 10, 6, 0, 0xEA, b'x', b'x', b'x', b'x', 0x0D];

pub fn sample() -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let code = pattern(6000, 3);
    // 3 blocks that cross a track side: blocks 3, 4 | 5.
    let across = pattern(2500, 9);
    let bytes = disk(
        b"TESTDISK  ",
        &[
            File { name: b"AUTO      ", kind: 0, len: PROG.len() as u16, p1: 10, p2: PROG.len() as u16, first: 0, data: PROG.to_vec() },
            File { name: b"code      ", kind: 3, len: 6000, p1: 0x8000, p2: 0, first: 1, data: code.clone() },
            File { name: b"across    ", kind: 3, len: 2500, p1: 0x6000, p2: 0, first: 8, data: across.clone() },
        ],
        0,
    );
    (bytes, code, across)
}
