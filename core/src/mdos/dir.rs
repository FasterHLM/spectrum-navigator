//! MDOS boot sector geometry and directory entries.

use super::SECTOR;

/// Directory: logical sectors 6–13, 128 entries of 32 bytes.
pub const DIR_FIRST: usize = 6;
pub const DIR_SLOTS: usize = 128;
pub const ENTRY_LEN: usize = 32;
/// First data sector (after boot, FAT and directory).
pub const FIRST_DATA: usize = 14;
/// Type byte of a deleted entry; a never-used slot is all 0xE5.
pub const DELETED: u8 = 0xE5;

/// Boot sector offsets.
pub const LABEL_AT: usize = 192;
pub const LABEL_LEN: usize = 10;
pub const SIGNATURE_AT: usize = 204;
pub const SIGNATURE: &[u8; 4] = b"SDOS";
/// Format of the disk: flags (bit 4 double-sided, bit 3 D40), tracks per
/// side, sectors per track; 0 at 180, a copy at 181–183.
pub const FORMAT_AT: usize = 177;

/// Disk format from the boot sector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geometry {
    pub tracks: u8,
    pub sides: u8,
    pub sectors: u8,
    /// Formatted on a Didaktik 40 (boot flag bit 3).
    pub d40: bool,
}

impl Geometry {
    pub fn from_boot(boot: &[u8]) -> Option<Geometry> {
        let f = boot.get(FORMAT_AT..FORMAT_AT + 3)?;
        Some(Geometry {
            tracks: f[1],
            sides: if f[0] & 0x10 != 0 { 2 } else { 1 },
            sectors: f[2],
            d40: f[0] & 0x08 != 0,
        })
    }

    /// Logical sectors on the disk (tracks × sides × sectors).
    pub fn total_sectors(&self) -> usize {
        self.tracks as usize * self.sides as usize * self.sectors as usize
    }
}

/// One directory slot as listed by `Mdos::entries`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MdosEntry {
    /// Slot in the directory (0–127).
    pub slot: u8,
    /// `P` program, `B` bytes, `N` number array, `C` character array,
    /// `S` snapshot, `Q` sequence; 0xE5 when deleted.
    pub typ: u8,
    /// Zero-padded.
    pub name: [u8; 10],
    /// 24 bits: bytes 11–12 and 21.
    pub length: u32,
    /// Start address (program: autostart line).
    pub param1: u16,
    /// Program: length without variables; otherwise unused.
    pub param2: u16,
    /// First logical sector of the file.
    pub first: u16,
    /// Attribute bits HSPARWED (bit 7 = H … bit 0 = D).
    pub attr: u8,
    pub deleted: bool,
    /// Occupied slot whose type byte is neither 0xE5 nor a printable letter
    /// (damaged directory): listed, never read, reused or changed.
    pub odd: bool,
}

/// Slot never used: all 0xE5 (fresh format) or all zero.
fn unused(raw: &[u8]) -> bool {
    raw.iter().all(|&b| b == DELETED) || raw.iter().all(|&b| b == 0)
}

/// Entry from slot bytes; `None` for an unused slot. A type byte that is
/// neither 0xE5 nor printable ASCII gives an `odd` entry (raw type kept).
pub fn parse_entry(slot: usize, raw: &[u8]) -> Option<MdosEntry> {
    if raw.len() < ENTRY_LEN || unused(&raw[..ENTRY_LEN]) {
        return None;
    }
    let typ = raw[0];
    let deleted = typ == DELETED;
    let odd = !deleted && !(0x21..=0x7E).contains(&typ);
    let w = |i: usize| u16::from_le_bytes([raw[i], raw[i + 1]]);
    let mut name = [0u8; 10];
    name.copy_from_slice(&raw[1..11]);
    Some(MdosEntry {
        slot: slot as u8,
        typ,
        name,
        length: w(11) as u32 | (raw[21] as u32) << 16,
        param1: w(13),
        param2: w(15),
        first: w(17),
        attr: raw[20],
        deleted,
        odd,
    })
}

/// Byte offset of logical sector `n` in the image (sides interleaved per
/// cylinder, which is also the order of a .d80/.d40 file).
pub fn sector_off(n: usize) -> usize {
    n * SECTOR
}
