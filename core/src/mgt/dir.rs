//! MGT directory entries (256 bytes):
//! 0 type (bits 0–4; bit 6 protected, bit 7 hidden; 0 = free/erased),
//! 1–10 name (space-padded), 11–12 sector count (big-endian), 13–14 first
//! track/sector, 15–209 sector map (bit 0 of byte 15 = track 4 sector 1),
//! 210–255 by type. For BASIC, arrays, code and SCREEN$ bytes 211–219 are
//! the file header, also the first 9 bytes of the file's first sector:
//! tape type (0–3), length, start, then BASIC: length without variables,
//! autostart line; arrays: array name, unused; code: unused, autorun
//! address. Snapshots keep their registers in 220–241.

use super::DATA_PER_SECTOR;

pub const SLOTS: usize = 80;
pub const ENTRY_LEN: usize = 256;
pub const NAME_LEN: usize = 10;
pub const MAP_AT: usize = 15;
pub const MAP_LEN: usize = 195;
/// Bytes 210–255 of an entry, kept as they are.
pub const TAIL_AT: usize = 210;
pub const TAIL_LEN: usize = ENTRY_LEN - TAIL_AT;
/// The file header (entry bytes 211–219) that starts a tape-type file.
pub const HEADER_LEN: usize = 9;

/// +D types.
pub const BASIC: u8 = 1;
pub const NUM_ARRAY: u8 = 2;
pub const CHR_ARRAY: u8 = 3;
pub const CODE: u8 = 4;
pub const SNAP48: u8 = 5;
pub const SCREEN: u8 = 7;
pub const SNAP128: u8 = 9;

/// SAM types that start with SAMDOS's 9-byte header: BASIC, number /
/// string array, CODE, SCREEN$ (16–20).
pub const SAM_BASIC: u8 = 16;
pub const SAM_SCREEN: u8 = 20;

/// A SAM file with a 9-byte header (type, length mod 16384, start offset,
/// 0xFF 0xFF, length in pages, start page).
pub fn sam_header_type(typ: u8) -> bool {
    (SAM_BASIC..=SAM_SCREEN).contains(&base_type(typ))
}

/// Length of a SAM file from directory bytes 239 (pages) and 240–241
/// (mod 16384, bits 14–15 ignored), if `typ` has a SAM header.
pub fn sam_len(typ: u8, tail: &[u8]) -> Option<u32> {
    if !sam_header_type(typ) {
        return None;
    }
    let pages = tail[239 - TAIL_AT] as u32;
    Some(pages * 16384 + (word(tail, 240) & 0x3FFF) as u32)
}

/// Length of a SAM file whose header and data fit in `sectors`; `None` for
/// other types and for a length the chain cannot hold (then the whole
/// chain is the file, header included).
pub fn sam_body(typ: u8, tail: &[u8], sectors: u16) -> Option<u32> {
    sam_len(typ, tail).filter(|&l| l as usize + HEADER_LEN <= sectors as usize * DATA_PER_SECTOR)
}

/// Type bits of a directory type byte.
pub fn base_type(raw: u8) -> u8 {
    raw & 0x1F
}

/// BASIC, arrays, code, SCREEN$: a 9-byte header starts the data.
pub fn has_header(typ: u8) -> bool {
    matches!(base_type(typ), BASIC | NUM_ARRAY | CHR_ARRAY | CODE | SCREEN)
}

/// Tape type (0 program, 1 number array, 2 character array, 3 code) of a
/// header type.
pub fn tape_type(typ: u8) -> Option<u8> {
    match base_type(typ) {
        BASIC => Some(0),
        NUM_ARRAY => Some(1),
        CHR_ARRAY => Some(2),
        CODE | SCREEN => Some(3),
        _ => None,
    }
}

/// Types G+DOS, UNI-DOS and the SAM DOSes write (bits 0–4): +D 1–11,
/// UNI-DOS 12–13, SAM 16–31.
pub fn known_type(typ: u8) -> bool {
    matches!(base_type(typ), 1..=13 | 16..=31)
}

/// Short type name as the DOS catalogues show it (flags ignored).
pub fn type_name(raw: u8) -> &'static str {
    match base_type(raw) {
        1 => "BAS",
        2 => "D.ARRAY",
        3 => "$.ARRAY",
        4 => "CDE",
        5 => "SNP 48k",
        6 => "MD.FILE",
        7 => "SCREEN$",
        8 => "SPECIAL",
        9 => "SNP 128k",
        10 => "OPENTYPE",
        11 => "EXECUTE",
        12 => "SUBDIR",
        13 => "CREATE",
        16 => "SAM BASIC",
        17 => "SAM D.ARRAY",
        18 => "SAM $.ARRAY",
        19 => "SAM CODE",
        20 => "SAM SCREEN$",
        21 => "SAM DIR",
        22..=31 => "SAM",
        _ => "?",
    }
}

/// [`type_name`] in at most 8 characters, for the panel's start column
/// (`SAM BAS`, `SAM N()`, `SAM $()`, `SAM CODE`, `SAM SCR$`).
pub fn short_type_name(raw: u8) -> &'static str {
    match base_type(raw) {
        16 => "SAM BAS",
        17 => "SAM N()",
        18 => "SAM $()",
        19 => "SAM CODE",
        20 => "SAM SCR$",
        _ => type_name(raw),
    }
}

/// One used directory slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MgtEntry {
    /// Slot in the directory (0–79).
    pub slot: u8,
    /// Byte 0 as stored (type and flags).
    pub raw_type: u8,
    /// Type bits (0–31).
    pub typ: u8,
    pub protected: bool,
    pub hidden: bool,
    /// Space-padded.
    pub name: [u8; NAME_LEN],
    pub sectors: u16,
    pub first_track: u8,
    pub first_sector: u8,
    /// Bytes 210–255.
    pub tail: [u8; TAIL_LEN],
    /// Bytes `Mgt::read` gives: the header length for tape types, 49152 /
    /// 131073 for snapshots, SAM BASIC / arrays / CODE / SCREEN$ their
    /// length from bytes 239–241 when the sectors hold it with the 9-byte
    /// SAM header, else the chain (sectors × 510); never more
    /// than the sectors hold, except for tape types (where it is an error).
    pub length: u32,
    /// As on tape: autostart line (BASIC), start (code, SCREEN$), array
    /// name word (arrays); 0 for other types.
    pub param1: u16,
    /// As on tape: length without variables (BASIC), 32768 for code and
    /// arrays; 0 for other types.
    pub param2: u16,
    /// Used slot whose type is not one any DOS writes (damaged
    /// directory): listed, never read or changed, its sectors kept.
    pub odd: bool,
}

pub(crate) fn word(tail: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([tail[at - TAIL_AT], tail[at - TAIL_AT + 1]])
}

/// Tape parameters from entry bytes 210–255 for a header type.
pub(crate) fn params(typ: u8, tail: &[u8]) -> (u16, u16) {
    match tape_type(typ) {
        Some(0) => (word(tail, 218), word(tail, 216)),
        Some(1 | 2) => (word(tail, 216), 0x8000),
        Some(_) => (word(tail, 214), 0x8000),
        None => (0, 0),
    }
}

/// Entry from slot bytes; `None` for a free slot (type byte 0).
pub fn parse_entry(slot: usize, raw: &[u8]) -> Option<MgtEntry> {
    if raw.len() < ENTRY_LEN || raw[0] == 0 {
        return None;
    }
    let raw_type = raw[0];
    let typ = base_type(raw_type);
    let mut name = [0u8; NAME_LEN];
    name.copy_from_slice(&raw[1..11]);
    let mut tail = [0u8; TAIL_LEN];
    tail.copy_from_slice(&raw[TAIL_AT..ENTRY_LEN]);
    let sectors = u16::from_be_bytes([raw[11], raw[12]]);
    let room = sectors as u32 * DATA_PER_SECTOR as u32;
    let length = match typ {
        _ if has_header(typ) => word(&tail, 212) as u32,
        SNAP48 => room.min(49152),
        SNAP128 => room.min(131073),
        _ => sam_body(typ, &tail, sectors).unwrap_or(room),
    };
    let (param1, param2) = params(typ, &tail);
    Some(MgtEntry {
        slot: slot as u8,
        raw_type,
        typ,
        protected: raw_type & 0x40 != 0,
        hidden: raw_type & 0x80 != 0,
        name,
        sectors,
        first_track: raw[13],
        first_sector: raw[14],
        tail,
        length,
        param1,
        param2,
        odd: !known_type(raw_type),
    })
}
