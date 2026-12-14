//! AMSDOS file header (Amstrad CPC): the first 128-byte record of a file
//! saved by CPC BASIC or AMSDOS, also found on dual-format +3/CPC disks.
//! Layout (CPC 6128 firmware guide): user 0, name 1–8, extension 9–11, file
//! type 18, load address 21–22, logical length 24–25, entry address 26–27,
//! file length 64–66 (24 bits), checksum of bytes 0–66 at 67–68.

/// Fields shown for a file that starts with an AMSDOS header. The header stays
/// part of the file's data (CPC tools and emulators expect it there).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AmsdosHeader {
    /// Bits 1–3: 0 BASIC, 1 binary, 2 screen, 3 ASCII; bit 0 protected.
    pub typ: u8,
    pub load: u16,
    pub entry: u16,
    /// Data bytes after the header.
    pub length: u32,
}

pub const AMSDOS_LEN: usize = 128;

fn word(r: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([r[at], r[at + 1]])
}

/// The header at the start of `rec`, if its checksum holds (a zero record,
/// whose checksum is trivially 0, is none) and its user and name look like
/// AMSDOS wrote them.
pub fn parse(rec: &[u8]) -> Option<AmsdosHeader> {
    let rec = rec.get(..AMSDOS_LEN)?;
    let sum: u16 = rec[..67].iter().fold(0u16, |s, &b| s.wrapping_add(b as u16));
    if sum == 0 || sum != word(rec, 67) || rec[0] > 15 {
        return None;
    }
    if !rec[1..12].iter().all(|&c| c & 0x7F == 0 || (0x20..0x7F).contains(&(c & 0x7F))) {
        return None;
    }
    Some(AmsdosHeader {
        typ: rec[18],
        load: word(rec, 21),
        entry: word(rec, 26),
        length: u32::from_le_bytes([rec[64], rec[65], rec[66], 0]),
    })
}
