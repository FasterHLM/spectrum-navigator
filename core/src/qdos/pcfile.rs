//! QL files on a PC, where the 64-byte QDOS header has nowhere to go.
//! Two conventions keep the type and data space an executable needs:
//!
//! - Q-emuLator (also QPC2 v5, SMSQmulator): the file starts with
//!   `]!QDOS File Header` (18 bytes), a reserved byte, the header length
//!   in 16-bit words (15 → 30 bytes, 22 → 44 with a Microdrive sector
//!   header after), then QDOS header bytes 4–13 (access, type, data space,
//!   extra) and the data.
//! - XTcc (the XTC68 compiler, qltools `-x`): the data, then `XTcc` and
//!   the data space as a big-endian long (8 bytes at the end); the type
//!   is 1.
//!
//! Export writes the Q-emuLator header for any type but 0 (what the
//! user's QL programs carry), data files plain. Import takes either.

use super::be32;

pub const QEMU_MAGIC: &[u8; 18] = b"]!QDOS File Header";
/// The 30-byte header: magic, reserved, length 15 words, 10 header bytes.
pub const QEMU_LEN: usize = 30;
pub const XTCC: &[u8; 4] = b"XTcc";

/// Type and header fields recovered from a PC file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PcFile {
    pub access: u8,
    pub typ: u8,
    pub data_space: u32,
    pub extra: u32,
    pub data: Vec<u8>,
}

/// The bytes a QL file gets on a PC: a 30-byte Q-emuLator header and the
/// data for type ≠ 0, the data alone for type 0.
pub fn to_pc(access: u8, typ: u8, data_space: u32, extra: u32, data: &[u8]) -> Vec<u8> {
    if typ == 0 {
        return data.to_vec();
    }
    let mut out = Vec::with_capacity(QEMU_LEN + data.len());
    out.extend_from_slice(QEMU_MAGIC);
    out.extend_from_slice(&[0, (QEMU_LEN / 2) as u8, access, typ]);
    out.extend_from_slice(&data_space.to_be_bytes());
    out.extend_from_slice(&extra.to_be_bytes());
    out.extend_from_slice(data);
    out
}

/// A PC file as QL contents: a Q-emuLator header (its length byte at
/// least 15 words and within the file) is cut off and gives access,
/// type, data space and extra (a type past 2: data, no data space); else an `XTcc` trailer is cut off and
/// gives type 1 and the data space; else type 0 data as it is.
pub fn from_pc(bytes: &[u8]) -> PcFile {
    if bytes.len() >= QEMU_LEN && bytes.starts_with(QEMU_MAGIC) {
        let hl = bytes[19] as usize * 2;
        if hl >= QEMU_LEN && hl <= bytes.len() {
            // Only data, executable and relocatable files are written: any
            // other type (255 a directory) comes in as data.
            let known = bytes[21] <= 2;
            return PcFile {
                access: bytes[20],
                typ: if known { bytes[21] } else { 0 },
                data_space: if known { be32(bytes, 22) } else { 0 },
                extra: be32(bytes, 26),
                data: bytes[hl..].to_vec(),
            };
        }
    }
    let n = bytes.len();
    if n >= 8 && &bytes[n - 8..n - 4] == XTCC {
        return PcFile { access: 0, typ: 1, data_space: be32(bytes, n - 4), extra: 0, data: bytes[..n - 8].to_vec() };
    }
    PcFile { access: 0, typ: 0, data_space: 0, extra: 0, data: bytes.to_vec() }
}

/// `data` with an XTcc trailer for `data_space` (for tools that want it).
pub fn xtcc_append(data: &[u8], data_space: u32) -> Vec<u8> {
    let mut out = data.to_vec();
    out.extend_from_slice(XTCC);
    out.extend_from_slice(&data_space.to_be_bytes());
    out
}

impl super::QdosFile {
    /// As [`to_pc`].
    pub fn to_pc(&self) -> Vec<u8> {
        to_pc(self.access, self.typ, self.data_space, self.extra, &self.data)
    }

    /// As [`from_pc`], named `name`, dated now.
    pub fn from_pc(name: &[u8], bytes: &[u8]) -> super::QdosFile {
        let p = from_pc(bytes);
        super::QdosFile {
            access: p.access,
            typ: p.typ,
            data_space: p.data_space,
            extra: p.extra,
            ..super::QdosFile::data(name, p.data)
        }
    }
}
