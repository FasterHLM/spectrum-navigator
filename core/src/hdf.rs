//! HDF: hard disk images of the RS-IDE family (Ramsoft RealSpectrum, Fuse, ZEsarUX, EightyOne,
//! hdfmonkey): a header, then the sectors of an IDE disk, one after another.
//!
//! Header (all numbers little-endian, specification HDF 1.0 by Ramsoft):
//!
//! - `0x00` `RS-IDE` and `0x1A`;
//! - `0x07` revision, BCD: `0x10` (1.0) or `0x11` (1.1);
//! - `0x08` flags, bit 0: only the low byte of every 16-bit word is stored, so a sector takes half
//!   the space in the file ("halved", 8-bit interfaces);
//! - `0x09` offset of the disk data in the file (normally `0x80`);
//! - `0x0B` 11 reserved bytes;
//! - `0x16` the first `0x6A` bytes of the ATA `IDENTIFY DEVICE` answer (words 0 to 52): the
//!   geometry (words 1, 3, 6), serial number (10-19), model (27-46).
//!
//! What lies in the data is a FAT volume (esxDOS, DivMMC: read and written through the SD layer,
//! see [`crate::sd`]) or a +3e IDEDOS disk ([`crate::idedos`]).

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

use crate::{Error, Result};

pub const SIGNATURE: &[u8; 7] = b"RS-IDE\x1A";
/// Bytes of the header a file needs to be recognised: up to the end of the IDENTIFY block.
pub const HEADER_LEN: usize = 0x80;
const IDENTIFY_AT: usize = 0x16;
const IDENTIFY_LEN: usize = 0x6A;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HdfHeader {
    /// BCD: `0x10`, `0x11`.
    pub revision: u8,
    /// Only the low byte of each 16-bit word is stored.
    pub halved: bool,
    /// Where the disk data starts in the file.
    pub data_offset: u64,
    pub cylinders: u16,
    pub heads: u16,
    pub sectors: u16,
    pub model: String,
    pub serial: String,
}

/// An IDENTIFY string: 16-bit words with the characters swapped, space padded.
fn ata_string(id: &[u8], first_word: usize, words: usize) -> String {
    let mut out = Vec::new();
    for w in first_word..first_word + words {
        let (Some(&lo), Some(&hi)) = (id.get(2 * w), id.get(2 * w + 1)) else { break };
        out.push(hi);
        out.push(lo);
    }
    let s: String = out.iter().map(|&c| if (0x20..0x7F).contains(&c) { c as char } else { ' ' }).collect();
    s.trim().to_string()
}

impl HdfHeader {
    /// True if `bytes` start with the HDF signature.
    pub fn is_hdf(bytes: &[u8]) -> bool {
        bytes.starts_with(SIGNATURE)
    }

    /// Parses the header at the start of `head` (at least [`HEADER_LEN`] bytes). `file_len` is the
    /// size of the file, the data must start inside it.
    pub fn parse(head: &[u8], file_len: u64) -> Result<HdfHeader> {
        if !Self::is_hdf(head) {
            return Err(Error::Format("not an HDF image".into()));
        }
        if head.len() < HEADER_LEN {
            return Err(Error::Format("HDF header is truncated".into()));
        }
        let revision = head[7];
        if revision != 0x10 && revision != 0x11 {
            return Err(Error::Format(format!("HDF revision {:X}.{:X} is not supported", revision >> 4, revision & 15)));
        }
        let data_offset = u64::from(u16::from_le_bytes([head[9], head[10]]));
        if data_offset < HEADER_LEN as u64 || data_offset > file_len {
            return Err(Error::Format(format!("HDF data offset {data_offset} is outside the file")));
        }
        let id = &head[IDENTIFY_AT..IDENTIFY_AT + IDENTIFY_LEN];
        let word = |w: usize| u16::from_le_bytes([id[2 * w], id[2 * w + 1]]);
        Ok(HdfHeader {
            revision,
            halved: head[8] & 1 != 0,
            data_offset,
            cylinders: word(1),
            heads: word(3),
            sectors: word(6),
            model: ata_string(id, 27, 20),
            serial: ata_string(id, 10, 10),
        })
    }

    /// Reads and parses the header of an open file; `None` for a file that is not an HDF.
    pub fn read(f: &mut File) -> Option<HdfHeader> {
        let len = f.metadata().ok()?.len();
        let mut head = [0u8; HEADER_LEN];
        f.seek(SeekFrom::Start(0)).ok()?;
        f.read_exact(&mut head).ok()?;
        HdfHeader::parse(&head, len).ok()
    }

    /// Sectors of the geometry in the IDENTIFY block.
    pub fn geometry_sectors(&self) -> u64 {
        u64::from(self.cylinders) * u64::from(self.heads) * u64::from(self.sectors)
    }

    /// `"8 MB, 16 heads, 63 sectors per track, 16 cylinders, model"`, for messages.
    pub fn summary(&self, file_len: u64) -> String {
        let mut s = format!(
            "HDF {}.{} {} KB, {} cylinders, {} heads, {} sectors per track",
            self.revision >> 4,
            self.revision & 15,
            file_len / 1024,
            self.cylinders,
            self.heads,
            self.sectors
        );
        if self.halved {
            s.push_str(", 8-bit (halved sectors)");
        }
        if !self.model.is_empty() {
            s.push_str(", ");
            s.push_str(&self.model);
        }
        s
    }

    /// Lines for the F3 information of an HDF file.
    pub fn info_lines(&self, file_len: u64) -> Vec<String> {
        let mut out = vec![format!("HDF (RS-IDE) {}.{}", self.revision >> 4, self.revision & 15)];
        if !self.model.is_empty() {
            out.push(format!("Model: {}", self.model));
        }
        if !self.serial.is_empty() {
            out.push(format!("Serial: {}", self.serial));
        }
        out.push(format!("Geometry: {} cylinders, {} heads, {} sectors per track", self.cylinders, self.heads, self.sectors));
        out.push(format!("Disk data: {} KB from offset {}", file_len.saturating_sub(self.data_offset) / 1024, self.data_offset));
        if self.halved {
            out.push("8-bit image: the file stores half of each sector".to_string());
        }
        out
    }

    /// The 0x80 header bytes of a new disk of `sectors` 512-byte sectors (revision 1.1, whole
    /// sectors, data at 0x80): a geometry of 16 heads and 63 sectors per track.
    pub fn new_bytes(sectors: u64) -> [u8; HEADER_LEN] {
        let heads: u64 = 16;
        let spt: u64 = 63;
        let cyl = (sectors / (heads * spt)).clamp(1, 16383) as u16;
        let mut h = [0u8; HEADER_LEN];
        h[..7].copy_from_slice(SIGNATURE);
        h[7] = 0x11;
        h[9..11].copy_from_slice(&(HEADER_LEN as u16).to_le_bytes());
        let id = &mut h[IDENTIFY_AT..IDENTIFY_AT + IDENTIFY_LEN];
        let mut set = |w: usize, v: u16| id[2 * w..2 * w + 2].copy_from_slice(&v.to_le_bytes());
        set(0, 0x0040);
        set(1, cyl);
        set(3, heads as u16);
        set(6, spt as u16);
        set(47, 1);
        set(49, 0x0200);
        // Model, 40 characters with each pair swapped.
        let model = b"ZXSN HDF                                ";
        for (i, pair) in model.chunks(2).enumerate().take(20) {
            let o = 2 * (27 + i);
            if o + 1 < id.len() {
                id[o] = pair[1];
                id[o + 1] = pair[0];
            }
        }
        h
    }
}

/// What F3 shows for an HDF file: its header, and the FAT volume or the IDEDOS partitions in it;
/// `None` if the file is not an HDF.
pub fn describe_file(path: &std::path::Path) -> Option<Vec<String>> {
    let mut f = File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let h = HdfHeader::read(&mut f)?;
    drop(f);
    if let Some(l) = crate::sd::probe(path) {
        let mut out = h.info_lines(len);
        out.push(String::new());
        out.push(format!("FAT volume: {} KB from offset {}", l.len / 1024, l.start));
        return Some(out);
    }
    if let Ok(d) = crate::idedos::Idedos::open_file(path) {
        let mut out = d.info_lines(len);
        out.push(String::new());
        out.extend(d.partition_lines());
        return Some(out);
    }
    let mut out = h.info_lines(len);
    out.push(String::new());
    out.push("No FAT volume or +3e IDEDOS partition table that zxsn opens".to_string());
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_header_parses() {
        let h = HdfHeader::new_bytes(16 * 63 * 100);
        let p = HdfHeader::parse(&h, 1 << 20).unwrap();
        assert_eq!((p.revision, p.halved, p.data_offset), (0x11, false, 0x80));
        assert_eq!((p.cylinders, p.heads, p.sectors), (100, 16, 63));
    }

    #[test]
    fn bad_offset_and_revision_are_refused() {
        let mut h = HdfHeader::new_bytes(100_000);
        h[9] = 0x10;
        h[10] = 0;
        assert!(HdfHeader::parse(&h, 1 << 20).is_err());
        let mut h = HdfHeader::new_bytes(100_000);
        h[7] = 0x20;
        assert!(HdfHeader::parse(&h, 1 << 20).is_err());
        let h = HdfHeader::new_bytes(100_000);
        assert!(HdfHeader::parse(&h, 0x70).is_err());
    }
}
