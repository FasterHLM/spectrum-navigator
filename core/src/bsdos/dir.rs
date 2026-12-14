//! BS-DOS directories.
//!
//! Directory list (chain from boot 0x0C): 4 bytes per directory number:
//! flags (bit 7 = the directory exists), a byte of unknown meaning, and a
//! word whose bits 0–13 are the first sector of the directory.
//!
//! Directory: chain of sectors, 32 entries of 32 bytes each. Slot 0 is the
//! header of the directory itself: flags 0x80, time, date (MS-DOS words at
//! 1 and 3), the number of the parent directory at 5 (a directory that is
//! its own parent is top-level; seen on the MBD plugin's template disks),
//! the 26-char name at 6. Other slots are files:
//! 0 flags (bit 7 entry in use, bit 5 tape header valid, bit 4 body
//! present); 1 time, 3 date; 5–21 the 17-byte tape header (type, 10-char
//! name, length, param 1, param 2); 22 address the body was saved from;
//! 24 body length (32 bits); 28 flag byte of the body block (0xFF);
//! 29 attributes (0 on the disks seen); 30 first sector.

pub const ENTRY_LEN: usize = 32;
pub const NAME_LEN: usize = 26;

pub const F_USED: u8 = 0x80;
pub const F_HEADER: u8 = 0x20;
pub const F_BODY: u8 = 0x10;

/// One item of a directory as listed by `Bsdos::list`: a subdirectory
/// (`is_dir`) or a directory slot with a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BsdosEntry {
    pub is_dir: bool,
    /// Subdirectory: its number; file: the directory holding it.
    pub dir: u16,
    /// File: slot in its directory (1.., 32 per sector); subdirectory: 0.
    pub slot: u16,
    /// Byte 0 of the entry (of the header, for a subdirectory).
    pub flags: u8,
    /// Tape type: 0 program, 1 number array, 2 character array, 3 bytes.
    pub typ: u8,
    /// File: the 10 bytes of the tape name; subdirectory: the 26-char name.
    pub name: Vec<u8>,
    /// Body length (bytes 24–27).
    pub length: u32,
    /// Length in the tape header (bytes 16–17).
    pub header_len: u16,
    /// Start address (program: autostart line).
    pub param1: u16,
    /// Program: length without variables.
    pub param2: u16,
    /// Bytes 22–23: where the body was saved from (PROG for programs).
    pub addr: u16,
    pub body_flag: u8,
    pub attr: u8,
    pub first: u16,
    /// MS-DOS time and date words.
    pub time: u16,
    pub date: u16,
    pub has_header: bool,
    pub has_body: bool,
    /// Non-empty slot with bit 7 clear: listed, never read.
    pub deleted: bool,
    /// In use but with neither header nor body: listed, never read.
    pub odd: bool,
}

fn w(raw: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([raw[i], raw[i + 1]])
}

/// File entry from slot bytes; `None` for an unused (all-zero) slot.
pub fn parse_entry(dir: u16, slot: usize, raw: &[u8]) -> Option<BsdosEntry> {
    let raw = raw.get(..ENTRY_LEN)?;
    if raw.iter().all(|&b| b == 0) {
        return None;
    }
    let flags = raw[0];
    let deleted = flags & F_USED == 0;
    Some(BsdosEntry {
        is_dir: false,
        dir,
        slot: slot as u16,
        flags,
        typ: raw[5],
        name: raw[6..16].to_vec(),
        length: u32::from_le_bytes([raw[24], raw[25], raw[26], raw[27]]),
        header_len: w(raw, 16),
        param1: w(raw, 18),
        param2: w(raw, 20),
        addr: w(raw, 22),
        body_flag: raw[28],
        attr: raw[29],
        first: w(raw, 30),
        time: w(raw, 1),
        date: w(raw, 3),
        has_header: flags & F_HEADER != 0,
        has_body: flags & F_BODY != 0,
        deleted,
        odd: !deleted && flags & (F_HEADER | F_BODY) == 0,
    })
}

/// Entry that stands for subdirectory `num` with header `raw` (slot 0).
pub fn dir_entry(num: u16, raw: &[u8]) -> BsdosEntry {
    BsdosEntry {
        is_dir: true,
        dir: num,
        slot: 0,
        flags: raw[0],
        typ: 0,
        name: raw[6..6 + NAME_LEN].to_vec(),
        length: 0,
        header_len: 0,
        param1: 0,
        param2: 0,
        addr: 0,
        body_flag: 0,
        attr: 0,
        first: 0,
        time: w(raw, 1),
        date: w(raw, 3),
        has_header: false,
        has_body: false,
        deleted: false,
        odd: false,
    }
}
