//! 128-byte `PLUS3DOS` file header.

pub const HEADER_LEN: usize = 128;
const SIG: &[u8; 8] = b"PLUS3DOS";

/// BASIC-style header carried in a `PLUS3DOS` record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plus3Header {
    /// 0 Program, 1 Numbers, 2 Chars, 3 Code.
    pub typ: u8,
    pub length: u16,
    pub param1: u16,
    pub param2: u16,
}

fn checksum(rec: &[u8]) -> u8 {
    rec.iter().fold(0u8, |a, &b| a.wrapping_add(b))
}

fn word(rec: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([rec[at], rec[at + 1]])
}

/// Parses a header record; returns the header and the file size including
/// the 128-byte header itself.
pub fn parse(rec: &[u8]) -> Option<(Plus3Header, u32)> {
    let rec = rec.get(..HEADER_LEN)?;
    if &rec[..8] != SIG || rec[8] != 0x1A || checksum(&rec[..127]) != rec[127] {
        return None;
    }
    let size = u32::from_le_bytes([rec[11], rec[12], rec[13], rec[14]]);
    let h = Plus3Header {
        typ: rec[15],
        length: word(rec, 16),
        param1: word(rec, 18),
        param2: word(rec, 20),
    };
    Some((h, size))
}

/// Builds a header record (issue 1, version 0) for `data_len` bytes of data.
pub fn build(h: &Plus3Header, data_len: usize) -> [u8; HEADER_LEN] {
    let mut rec = [0u8; HEADER_LEN];
    rec[..8].copy_from_slice(SIG);
    rec[8] = 0x1A;
    rec[9] = 1;
    rec[10] = 0;
    let size = (data_len as u64 + HEADER_LEN as u64).min(u32::MAX as u64) as u32;
    rec[11..15].copy_from_slice(&size.to_le_bytes());
    rec[15] = h.typ;
    rec[16..18].copy_from_slice(&h.length.to_le_bytes());
    rec[18..20].copy_from_slice(&h.param1.to_le_bytes());
    rec[20..22].copy_from_slice(&h.param2.to_le_bytes());
    rec[127] = checksum(&rec[..127]);
    rec
}

/// Replaces the BASIC header fields of an existing record in place and
/// recomputes the checksum; the file size and other bytes are kept.
pub(crate) fn patch(rec: &mut [u8], h: &Plus3Header) -> Option<()> {
    let rec = rec.get_mut(..HEADER_LEN)?;
    rec[15] = h.typ;
    rec[16..18].copy_from_slice(&h.length.to_le_bytes());
    rec[18..20].copy_from_slice(&h.param1.to_le_bytes());
    rec[20..22].copy_from_slice(&h.param2.to_le_bytes());
    rec[127] = checksum(&rec[..127]);
    Some(())
}
