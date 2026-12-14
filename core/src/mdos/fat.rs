//! MDOS allocation table: 12-bit entries, one per logical sector, in
//! sectors 1–5. Each FAT sector holds 341 entries; a pair A,B takes three
//! bytes (low A, high A << 4 | high B, low B), and the last entry of a
//! sector uses the two final bytes (the low nibble of byte 511 is unused,
//! 0xD on the disks seen).

use super::SECTOR;

/// First FAT sector.
pub const FAT_FIRST: usize = 1;
/// Entries per FAT sector.
pub const PER_SECTOR: usize = 341;
/// Entries in the whole table (5 sectors); the most sectors a disk may have.
pub const FAT_ENTRIES: usize = 5 * PER_SECTOR;

/// Free sector.
pub const FREE: u16 = 0x000;
/// The only sector of an empty (zero-length) file.
pub const EMPTY_FILE: u16 = 0xC00;
/// Boot, FAT, directory and sectors past the end of the disk.
pub const RESERVED: u16 = 0xDDD;
/// Sector marked bad when formatting.
pub const BAD: u16 = 0xDFF;
/// Last sector of a file: `END + length % 512` (0xE00–0xFFF).
pub const END: u16 = 0xE00;

/// Entry `n`, `None` past the table or the image.
pub fn get(img: &[u8], n: usize) -> Option<u16> {
    if n >= FAT_ENTRIES {
        return None;
    }
    let (k, l) = (n / PER_SECTOR, n % PER_SECTOR);
    let off = (FAT_FIRST + k) * SECTOR + l + l / 2;
    let (a, b) = (*img.get(off)? as u16, *img.get(off + 1)? as u16);
    Some(if l % 2 == 0 {
        (b >> 4) << 8 | a
    } else {
        (a & 0x0F) << 8 | b
    })
}

/// Sets entry `n` (the other entry sharing its middle byte is kept);
/// ignored past the table or the image.
pub fn set(img: &mut [u8], n: usize, v: u16) {
    if n >= FAT_ENTRIES {
        return;
    }
    let (k, l) = (n / PER_SECTOR, n % PER_SECTOR);
    let off = (FAT_FIRST + k) * SECTOR + l + l / 2;
    if off + 1 >= img.len() {
        return;
    }
    if l % 2 == 0 {
        img[off] = v as u8;
        img[off + 1] = (img[off + 1] & 0x0F) | ((v >> 4) as u8 & 0xF0);
    } else {
        img[off] = (img[off] & 0xF0) | ((v >> 8) as u8 & 0x0F);
        img[off + 1] = v as u8;
    }
}
