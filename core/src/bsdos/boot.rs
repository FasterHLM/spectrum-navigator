//! BS-DOS boot sector (logical sector 0 of a disk) and the allocation table.
//!
//! Boot offsets (16-bit little-endian words unless noted), as found on
//! docs.mbd and every disk of formatted_hdd.mbh:
//! 0x00 JR to the boot code; 0x02–0x03 0x80 0x02 (taken as the signature);
//! 0x04 tracks; 0x06 sectors per track; 0x08 sides; 0x0A sectors per
//! cluster (1); 0x0C first sector of the directory list; 0x0E FAT sectors
//! (per copy); 0x10 FAT length in bytes; 0x12 / 0x14 first sector of FAT
//! copy 1 / 2; 0x1A–0x1F bytes: (copy 1, copy 2) of FAT sectors 2–4;
//! 0x26 disk name (26 bytes); 0x40 32 random bytes (disk identity).
//!
//! FAT: one word per logical sector. Word 0 holds the checksum in its high
//! byte (sum of the FAT bytes from offset 2 to the FAT length) and word 1
//! is 0xFF00, so sectors 0 and 1 have no entry. Bit 15 set: sector in use;
//! then bit 14 set: next sector of the chain in bits 0–13, clear: last
//! sector, bits 0–13 = bytes used in it (1–1024). 0x0000 free; 0xFFFF past
//! the end of the disk.

use super::{SECTOR, SLOT_BYTES};

pub const SIGNATURE: [u8; 2] = [0x80, 0x02];
pub const LABEL_AT: usize = 0x26;
pub const LABEL_LEN: usize = 26;

pub const USED: u16 = 0x8000;
pub const LINK: u16 = 0x4000;
pub const VALUE: u16 = 0x3FFF;

/// Disk format from the boot sector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geometry {
    pub tracks: u16,
    pub sides: u16,
    pub sectors: u16,
}

impl Geometry {
    /// Logical sectors of 1024 bytes on the disk.
    pub fn total_sectors(&self) -> usize {
        self.tracks as usize * self.sides as usize * self.sectors as usize
    }
}

/// What the boot sector says about the layout of the disk.
#[derive(Debug, Clone)]
pub struct Boot {
    pub geometry: Geometry,
    /// FAT sectors of copy 1 and copy 2, in table order.
    pub fat: [Vec<usize>; 2],
    pub fat_len: usize,
    pub dir_list: usize,
}

fn w(b: &[u8], i: usize) -> usize {
    u16::from_le_bytes([b[i], b[i + 1]]) as usize
}

/// The boot sector of a disk that fits in `room` bytes, `None` when it is
/// not a sane BS-DOS boot sector.
pub fn check(b: &[u8], room: usize) -> Option<Boot> {
    let b = b.get(..SECTOR)?;
    if b[2..4] != SIGNATURE {
        return None;
    }
    let geometry = Geometry { tracks: w(b, 4) as u16, sectors: w(b, 6) as u16, sides: w(b, 8) as u16 };
    let total = geometry.total_sectors();
    let (fat_secs, fat_len) = (w(b, 0x0E), w(b, 0x10));
    let ok = geometry.tracks > 0
        && geometry.sectors > 0
        && (1..=2).contains(&geometry.sides)
        && total > 2
        && total * SECTOR <= room.min(SLOT_BYTES)
        && w(b, 0x0A) == 1
        && (1..=4).contains(&fat_secs)
        && fat_len.div_ceil(SECTOR) == fat_secs
        && fat_len >= 2 * total;
    if !ok {
        return None;
    }
    let one = [w(b, 0x12), b[0x1A] as usize, b[0x1C] as usize, b[0x1E] as usize];
    let two = [w(b, 0x14), b[0x1B] as usize, b[0x1D] as usize, b[0x1F] as usize];
    let fat = [one[..fat_secs].to_vec(), two[..fat_secs].to_vec()];
    let in_disk = |n: &usize| (2..total).contains(n);
    let dir_list = w(b, 0x0C);
    if !fat.iter().flatten().all(in_disk) || !in_disk(&dir_list) {
        return None;
    }
    Some(Boot { geometry, fat, fat_len, dir_list })
}

fn sum_ok(t: &[u8]) -> bool {
    t[2..].iter().fold(0u8, |a, &x| a.wrapping_add(x)) == t[1]
}

/// The raw table (`fat_len` bytes) of a disk (`disk` = its bytes): the
/// first copy whose checksum holds, else copy 1.
pub fn fat_table(disk: &[u8], boot: &Boot) -> Vec<u8> {
    let copy = |c: usize| -> Vec<u8> {
        let mut t = Vec::with_capacity(boot.fat[c].len() * SECTOR);
        for &s in &boot.fat[c] {
            t.extend_from_slice(&disk[s * SECTOR..(s + 1) * SECTOR]);
        }
        t.truncate(boot.fat_len);
        t
    };
    let one = copy(0);
    if sum_ok(&one) {
        return one;
    }
    let two = copy(1);
    if sum_ok(&two) {
        two
    } else {
        one
    }
}

/// The FAT of a disk, one word per logical sector (see [`fat_table`]).
pub fn load_fat(disk: &[u8], boot: &Boot) -> Vec<u16> {
    let t = fat_table(disk, boot);
    (0..boot.geometry.total_sectors()).map(|n| u16::from_le_bytes([t[2 * n], t[2 * n + 1]])).collect()
}

/// Writes `fat` (words 2.. of the disk's sectors) into the table both
/// copies are rebuilt from: the other bytes (word 0 low byte, word 1, the
/// words past the end of the disk) stay as in [`fat_table`]; the checksum
/// is recomputed and both copies written.
pub fn store_fat(disk: &mut [u8], boot: &Boot, fat: &[u16]) {
    let mut t = fat_table(disk, boot);
    for (n, v) in fat.iter().enumerate().skip(2) {
        t[2 * n..2 * n + 2].copy_from_slice(&v.to_le_bytes());
    }
    t[1] = t[2..].iter().fold(0u8, |a, &x| a.wrapping_add(x));
    for copy in &boot.fat {
        for (k, &s) in copy.iter().enumerate() {
            let part = &t[(k * SECTOR).min(t.len())..((k + 1) * SECTOR).min(t.len())];
            disk[s * SECTOR..s * SECTOR + part.len()].copy_from_slice(part);
        }
    }
}
